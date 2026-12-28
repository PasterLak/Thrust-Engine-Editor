use super::super::speech::{FORMS, Form as Told, Holes, SAYINGS, Saying, fits, said as number_of, texts};
use super::super::to_lua::decimal;
use super::super::{Block, Fill, Form, Slot, Type, find};
use super::{Reader, STAND_IN, Seen, exchanged, made, said};
use crate::script::flows::{global, method};
use crate::script::names::Names;
use crate::script::print;
use crate::script::tree::{Expr, What};

const RAW: [(Type, &str); 3] = [
    (Type::Number, "lua_number"),
    (Type::Text, "lua_text"),
    (Type::Flag, "lua_flag"),
];

fn is_call(form: &Expr) -> bool {
    matches!(form.what, What::Call(..) | What::Method(..))
}

impl Reader {
    pub(super) fn touched(&mut self, look: impl FnOnce(&mut Names)) {
        let mut found = Vec::new();
        look(&mut Names::new(&mut |name, _| found.push(name.to_owned())));
        for name in found {
            match self.seen.iter().rev().find(|(own, _)| *own == name) {
                Some((_, Seen::Variable(_, place))) => {
                    self.bad_locals.insert(*place);
                }
                Some((_, Seen::Input)) => {
                    self.bad_owns.insert(self.now.clone());
                }
                _ => {}
            }
        }
    }

    pub(super) fn raw_text(&self, text: &str) -> String {
        let text = exchanged(text, &self.me, STAND_IN);
        let delta = self.seen.iter().find(|(_, own)| matches!(own, Seen::Delta));
        print::line(&match delta {
            Some((name, _)) => exchanged(&text, name, "self.delta"),
            None => text,
        })
    }

    pub(super) fn raw_value(&mut self, own: &Expr, wanted: Type) -> Fill {
        self.touched(|names| names.expr(own));
        let text = self.raw_text(&print::expr(own, 0, 0));
        let id = RAW.iter().find(|(kind, _)| *kind == wanted);
        let id = id.map_or("lua_text", |(_, id)| id);
        Fill::Block(Box::new(made(id, vec![said(text)])))
    }

    pub(super) fn fill(&mut self, own: &Expr, wanted: Type) -> Fill {
        match self.value(own, wanted) {
            Some((fill, kind)) if kind == wanted || (wanted == Type::Text && kind == Type::Number) => fill,
            _ => self.raw_value(own, wanted),
        }
    }

    pub(super) fn holder(&self, own: &Expr) -> Option<(String, Type)> {
        match &own.what {
            What::Name(name) => match self.seen.iter().rev().find(|(own, _)| own == name)? {
                (_, Seen::Variable(name, _)) => {
                    let kind = self.program.variable(name)?.kind;
                    Some((name.clone(), kind))
                }
                _ => None,
            },
            What::Index(from, key) => {
                let (What::Name(home), What::Text(name)) = (&from.what, &key.what) else {
                    return None;
                };
                let list = match home.as_str() {
                    "self" => &self.part,
                    "shared" => &self.shared,
                    _ => return None,
                };
                let kind = list.iter().find(|(own, _)| own == name)?.1?;
                Some((name.clone(), kind))
            }
            _ => None,
        }
    }

    fn hides(&self, own: &Expr) -> bool {
        match &own.what {
            What::Index(from, key) => {
                let (What::Name(home), What::Text(name)) = (&from.what, &key.what) else {
                    return false;
                };
                home == "self" && self.part.iter().any(|(own, _)| own == name)
            }
            What::Method(from, name, _) => {
                from.what == What::Name("self".into()) && self.owns.iter().any(|(own, _)| own == name)
            }
            _ => false,
        }
    }

    pub(super) fn value(&mut self, own: &Expr, wanted: Type) -> Option<(Fill, Type)> {
        if let What::Inner(inner) = &own.what {
            return self.value(inner, wanted);
        }
        if let Some(number) = number_of(own) {
            return Some((said(decimal(number as f32)), Type::Number));
        }
        match &own.what {
            What::Text(text) => return Some((said(text.as_str()), Type::Text)),
            What::Flag(flag) => return Some((said(if *flag { "yes" } else { "no" }), Type::Flag)),
            What::Name(name) => {
                let seen = self.seen.iter().rev().find(|(own, _)| own == name)?.1.clone();
                match seen {
                    Seen::Input if wanted == Type::Number => {
                        let block = made("given", vec![said(name.as_str())]);
                        return Some((Fill::Block(Box::new(block)), Type::Number));
                    }
                    Seen::Delta => {
                        return Some((Fill::Block(Box::new(made("delta", Vec::new()))), Type::Number));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if let Some((name, kind)) = self.holder(own) {
            let block = made("variable", vec![said(name)]);
            return Some((Fill::Block(Box::new(block)), kind));
        }
        if let Some(found) = self.turned(own, wanted) {
            return Some(found);
        }
        if self.hides(own) {
            return None;
        }
        if let Some(block) = self.pack(own) {
            let Form::Value(kind) = block.is.form else {
                return None;
            };
            return Some((Fill::Block(Box::new(block)), kind));
        }
        for (index, form) in FORMS.iter() {
            let (saying, Told::Value(form)) = (&SAYINGS[*index], form) else {
                continue;
            };
            let mut holes = Holes::default();
            if !fits(form, own, &mut holes) {
                continue;
            }
            let Some(Form::Value(kind)) = find(saying.id).map(|kind| kind.form) else {
                continue;
            };
            if let Some(slots) = self.slots(
                saying,
                &holes,
                is_call(form) || (wanted == Type::Flag && matches!(saying.id, "and" | "or" | "not")),
            ) {
                return Some((Fill::Block(Box::new(made(saying.id, slots))), kind));
            }
        }
        None
    }

    pub(super) fn pack(&mut self, own: &Expr) -> Option<Block> {
        let (name, given) = method(own, "self")?;
        let kind = &self.packs.iter().find(|pack| pack.name() == name)?.kind;
        if kind.slots.len() != given.len() {
            return None;
        }
        let mut slots = Vec::new();
        for (slot, own) in kind.slots.iter().zip(given) {
            slots.push(match (slot, &own.what) {
                (Slot::Pick(choices), What::Text(text)) if choices.contains(&text.as_str()) => {
                    said(text.as_str())
                }
                (Slot::Pick(_), _) => return None,
                _ => self.fill(own, slot.wants()),
            });
        }
        Some(made(kind.id, slots))
    }

    fn turned(&mut self, own: &Expr, wanted: Type) -> Option<(Fill, Type)> {
        let What::Call(from, given) = &own.what else {
            return None;
        };
        let What::Index(home, name) = &from.what else {
            return None;
        };
        let (What::Name(home), What::Text(name)) = (&home.what, &name.what) else {
            return None;
        };
        let kind = match (home.as_str(), name.as_str()) {
            ("blocks", "number") => Type::Number,
            ("blocks", "text") | ("table", "concat") => Type::Text,
            ("blocks", "flag") => Type::Flag,
            _ => return None,
        };
        if kind != wanted || (home == "table") != (given.len() == 2) {
            return None;
        }
        let (fill, _) = self.value(given.first()?, wanted)?;
        matches!(fill, Fill::Block(_)).then_some((fill, kind))
    }

    pub(super) fn slots(&mut self, saying: &Saying, holes: &Holes, loose: bool) -> Option<Vec<Fill>> {
        let kind = find(saying.id)?;
        let mut slots = Vec::new();
        for (index, slot) in kind.slots.iter().enumerate() {
            if let Some((_, text)) = saying.fixed.iter().find(|(place, _)| *place == index) {
                slots.push(said(*text));
                continue;
            }
            let own = (*holes.get(index)?)?;
            slots.push(match slot {
                Slot::Pick(choices) => {
                    let What::Text(text) = &own.what else { return None };
                    let axis = choices.iter().find(|choice| {
                        **choice == text || (choice.starts_with("around") && choice.ends_with(text.as_str()))
                    });
                    said(*axis?)
                }
                Slot::List => match self.holder(own)? {
                    (name, Type::List) => said(name),
                    _ => return None,
                },
                _ => self.given(own, slot.wants(), saying.id == "same", loose)?,
            });
        }
        Some(slots)
    }

    fn given(&mut self, own: &Expr, wanted: Type, same: bool, loose: bool) -> Option<Fill> {
        let found = self.value(own, wanted);
        match found {
            Some((fill, kind)) if kind == wanted || (wanted == Type::Text && kind == Type::Number) => {
                Some(fill)
            }
            Some((fill, Type::Flag)) if same => Some(fill),
            _ if loose && texts(own).is_none() && global(own, "function").is_none() => {
                Some(self.raw_value(own, wanted))
            }
            _ => None,
        }
    }
}
