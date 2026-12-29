use super::super::speech::{FORMS, Form as Told, Holes, SAYINGS, fits_stat, said as number_of, texts};
use super::super::to_lua::decimal;
use super::super::{Block, Fill, Form, Type, Variable};
use super::{Reader, Seen, made, said, starting};
use crate::script::flows::{global, method, pausing, rests};
use crate::script::names::{declared, mentions};
use crate::script::print;
use crate::script::tree::{Block as Body, Do, Expr, Key, Stat, What};

fn is_wait(own: &Stat) -> bool {
    matches!(&own.what, Do::Call(call) if global(call, "wait").is_some_and(<[Expr]>::is_empty))
}

fn is_end(own: &Stat) -> bool {
    match &own.what {
        Do::Return(values) => values.is_empty(),
        Do::Call(call) => global(call, "stop").is_some(),
        _ => false,
    }
}

fn is_remove(own: &Stat) -> bool {
    matches!(&own.what, Do::Call(call) if method(call, "self") == Some(("remove", &[])))
}

fn with(id: &str, slots: Vec<Fill>, arms: Vec<Vec<Block>>) -> Block {
    let mut block = made(id, slots);
    for (own, arm) in block.arms.iter_mut().zip(arms) {
        *own = arm;
    }
    block
}

impl Reader {
    pub(super) fn arm(&mut self, list: &[Stat]) -> Vec<Block> {
        let known = self.seen.len();
        let blocks = self.stats(list);
        self.seen.truncate(known);
        blocks
    }

    fn stats(&mut self, list: &[Stat]) -> Vec<Block> {
        let mut out: Vec<Block> = Vec::new();
        let mut at = 0;
        while let Some(own) = list.get(at) {
            at += 1;
            let rest = &list[at..];
            if is_remove(own) && !self.owns.iter().any(|(name, _)| name == "remove") {
                let calm = rest.iter().all(|own| is_end(own) || !self.waits(own));
                if calm {
                    let rest: Vec<_> = rest.iter().take_while(|own| !is_end(own)).cloned().collect();
                    out.extend(self.stats(&rest));
                    out.push(made("remove", Vec::new()));
                    return out;
                }
            }
            if let Some(block) = self.talk(own, rest.first()) {
                out.push(block);
                at += 1;
                continue;
            }
            let more = self.stat(own).unwrap_or_else(|| vec![self.raw(own)]);
            for block in more {
                match out.last_mut() {
                    Some(last) if last.is.id == "lua" && block.is.id == "lua" => {
                        let text = format!("{} {}", last.plain(0), block.plain(0));
                        last.slots[0] = said(text);
                    }
                    _ => out.push(block),
                }
            }
        }
        out
    }

    fn waits(&self, own: &Stat) -> bool {
        pausing(
            own,
            "self",
            &|name| self.waiting.iter().any(|own| own == name),
            true,
        )
    }

    fn rests(&self, own: &Body) -> bool {
        rests(own, "self", &|name| self.waiting.iter().any(|own| own == name))
    }

    fn raw(&mut self, own: &Stat) -> Block {
        self.touched(|names| names.stat(own));
        let names: Vec<_> = declared(own).into_iter().cloned().collect();
        self.seen.extend(names.into_iter().map(|name| (name, Seen::Raw)));
        let text = self.raw_text(&print::stat(own, 0));
        made("lua", vec![said(text)])
    }

    fn talk(&mut self, own: &Stat, next: Option<&Stat>) -> Option<Block> {
        let (Do::Call(say), Do::Call(wait)) = (&own.what, &next?.what) else {
            return None;
        };
        let (Some(("say", [text, time])), Some([pause])) = (method(say, "self"), global(wait, "wait")) else {
            return None;
        };
        if print::expr(time, 0, 0) != print::expr(pause, 0, 0) {
            return None;
        }
        let slots = vec![self.fill(text, Type::Text), self.fill(time, Type::Number)];
        Some(made("say_for", slots))
    }

    fn fresh(&self, name: &str) -> String {
        let mut own = super::field(name);
        while self.program.variable(&own).is_some()
            || self
                .part
                .iter()
                .chain(&self.shared)
                .any(|(known, _)| *known == own)
        {
            own.push('_');
        }
        own
    }

    fn local(&mut self, own: &Stat, name: &str, value: &Expr) -> Option<Vec<Block>> {
        if self.bad_locals.contains(&own.from) {
            return None;
        }
        let found = [Type::Number, Type::Text, Type::Flag]
            .into_iter()
            .find_map(|wanted| self.value(value, wanted).filter(|(_, kind)| *kind == wanted));
        let sure = |fill: &Fill| match fill {
            Fill::Block(block) => {
                let mut sure = true;
                block.walk(&mut |block| sure &= !block.is.id.starts_with("lua"));
                sure
            }
            Fill::Plain(_) => true,
        };
        let Some((fill, kind)) = found.filter(|(fill, _)| sure(fill)) else {
            self.bad_locals.insert(own.from);
            return None;
        };
        let fresh = self.fresh(name);
        self.program.variables.push(Variable {
            name: fresh.clone(),
            kind,
            start: match kind {
                Type::Number => "0".into(),
                Type::Flag => "no".into(),
                _ => String::new(),
            },
            shared: false,
        });
        self.seen
            .push((name.to_owned(), Seen::Variable(fresh.clone(), own.from)));
        Some(vec![made("set", vec![said(fresh), fill])])
    }

    fn set(&mut self, target: &Expr, value: &Expr) -> Option<Block> {
        let (name, kind) = self.holder(target)?;
        if kind == Type::List {
            let fill = match texts(value) {
                Some(list) if list.is_empty() => return Some(made("list_clear", vec![said(name)])),
                Some(_) => said(starting(value)?.1),
                None => match self.value(value, Type::List)? {
                    (fill, Type::List) => fill,
                    _ => return None,
                },
            };
            return Some(made("set", vec![said(name), fill]));
        }
        let shown = print::expr(target, 0, 0);
        if let What::Two(sign @ ("+" | "-"), left, more) = &value.what
            && kind == Type::Number
            && print::expr(left, 0, 0) == shown
        {
            let fill = match (*sign, number_of(more)) {
                ("-", Some(number)) => Some(said(decimal(-number as f32))),
                ("-", None) => None,
                _ => Some(self.fill(more, Type::Number)),
            };
            if let Some(fill) = fill {
                return Some(made("change", vec![said(name), fill]));
            }
        }
        let fill = self.fill(value, kind);
        Some(made("set", vec![said(name), fill]))
    }

    fn stat(&mut self, own: &Stat) -> Option<Vec<Block>> {
        let one = |block: Block| Some(vec![block]);
        match &own.what {
            Do::Local(names, values) => match (names.as_slice(), values.as_slice()) {
                ([(name, None)], [value]) => return self.local(own, name, value),
                _ => return None,
            },
            Do::Set(targets, values) => {
                if let ([target], [value]) = (targets.as_slice(), values.as_slice())
                    && let Some(block) = self.set(target, value)
                {
                    return one(block);
                }
            }
            Do::If(arms, other) => {
                let mut rest = other.as_ref().map(|body| self.arm(&body.list));
                for (when, body) in arms.iter().rev() {
                    let when = self.fill(when, Type::Flag);
                    let body = self.arm(&body.list);
                    let block = match rest.take() {
                        Some(other) => with("if_else", vec![when], vec![body, other]),
                        None => with("if", vec![when], vec![body]),
                    };
                    rest = Some(vec![block]);
                }
                return rest;
            }
            Do::Inside(body) if let Some(block) = self.choice(body) => return one(block),
            Do::Inside(body) => return Some(self.arm(&body.list)),
            Do::While(when, body) => return self.turns(when, body).and_then(one),
            Do::For(name, limits, body) => {
                let first = limits.first().and_then(number_of) == Some(1.0) && limits.len() == 2;
                if !first || mentions(&body.list, name) {
                    return None;
                }
                let (list, rests) = self.cycle(body);
                let count = self.fill(&limits[1], Type::Number);
                let id = if rests { "repeat" } else { "at_once" };
                let arm = self.arm(list);
                return one(with(id, vec![count], vec![arm]));
            }
            Do::Return(values) if values.is_empty() => {
                return one(made(if self.inside { "back" } else { "stop" }, Vec::new()));
            }
            Do::Return(_) => {
                self.bad_owns.insert(self.now.clone());
            }
            Do::Call(call) if global(call, "stop").is_some() => return one(made("stop", Vec::new())),
            Do::Call(call) => {
                if let Some((name, given)) = method(call, "self")
                    && let Some((_, count)) = self.owns.iter().find(|(own, _)| own == name)
                {
                    if self.bad_owns.contains(name) || *count != given.len() {
                        return None;
                    }
                    let mut slots = vec![said(name)];
                    for value in given {
                        match self.value(value, Type::Number) {
                            Some((fill, Type::Number)) => slots.push(fill),
                            _ => {
                                self.bad_owns.insert(name.to_owned());
                                return None;
                            }
                        }
                    }
                    return one(made("do", slots));
                }
                if let Some(block) = self.pack(call) {
                    return (block.is.form == Form::Action).then(|| vec![block]);
                }
                if let Some(("paint", given)) = method(call, "self") {
                    return color(given).and_then(|text| one(made("color", vec![said(text)])));
                }
            }
            _ => return None,
        }
        for (index, form) in FORMS.iter() {
            let (saying, Told::Action(form)) = (&SAYINGS[*index], form) else {
                continue;
            };
            let mut holes = Holes::default();
            if fits_stat(form, own, &mut holes)
                && let Some(slots) = self.slots(saying, &holes, saying.id != "go_to")
            {
                return one(made(saying.id, slots));
            }
        }
        None
    }

    fn choice(&mut self, body: &Body) -> Option<Block> {
        let [first, again, answer] = body.list.as_slice() else {
            return None;
        };
        let (Do::Local(names, values), Do::While(when, turns), Do::If(arms, Some(other))) =
            (&first.what, &again.what, &answer.what)
        else {
            return None;
        };
        let ([(name, None)], [value], [pause, repeat]) =
            (names.as_slice(), values.as_slice(), turns.list.as_slice())
        else {
            return None;
        };
        let is_name = |own: &Expr| matches!(&own.what, What::Name(own) if own == name);
        let waits = matches!(&when.what, What::One("not", inner) if is_name(inner)) && is_wait(pause);
        let asks = matches!(&repeat.what, Do::Set(targets, values)
            if matches!((targets.as_slice(), values.as_slice()), ([target], [again])
                if is_name(target) && print::expr(again, 0, 0) == print::expr(value, 0, 0)));
        let Some(("ask", [list])) = method(value, "self") else {
            return None;
        };
        let What::Table(words) = &list.what else {
            return None;
        };
        let known = arms.iter().enumerate().all(|(place, (when, body))| {
            let own = matches!(&when.what, What::Two("==", one, two)
                if is_name(one) && number_of(two) == Some(place as f64 + 1.0));
            own && !mentions(&body.list, name)
        });
        let id = match words.len() {
            2 => "ask_two",
            3 => "ask_three",
            _ => return None,
        };
        let plain = words.iter().all(|(key, _)| *key == Key::Next);
        if !(waits && asks && known && plain) || arms.len() + 1 != words.len() || mentions(&other.list, name)
        {
            return None;
        }
        let slots = words.iter().map(|(_, own)| self.fill(own, Type::Text)).collect();
        let mut inner: Vec<_> = arms.iter().map(|(_, body)| self.arm(&body.list)).collect();
        inner.push(self.arm(&other.list));
        Some(with(id, slots, inner))
    }

    fn cycle<'b>(&self, body: &'b Body) -> (&'b [Stat], bool) {
        match body.list.split_last() {
            Some((last, list)) if is_wait(last) => (list, true),
            _ => (&body.list, self.rests(body)),
        }
    }

    fn turns(&mut self, when: &Expr, body: &Body) -> Option<Block> {
        let (list, rests) = self.cycle(body);
        if !rests {
            return None;
        }
        if when.what == What::Flag(true) {
            let arm = self.arm(list);
            return Some(with("forever", Vec::new(), vec![arm]));
        }
        let until = match &when.what {
            What::One("not", inner) => self.fill(inner, Type::Flag),
            _ => {
                let own = self.fill(when, Type::Flag);
                Fill::Block(Box::new(made("not", vec![own])))
            }
        };
        if list.is_empty() {
            if let What::One("not", inner) = &when.what
                && let Some(("tell", [words])) = method(inner, "self")
            {
                return Some(made("tell", vec![self.fill(words, Type::Text)]));
            }
            return Some(made("wait_until", vec![until]));
        }
        let arm = self.arm(list);
        Some(with("repeat_until", vec![until], vec![arm]))
    }
}

fn color(given: &[Expr]) -> Option<String> {
    let sides: Vec<_> = given.iter().filter_map(number_of).collect();
    if sides.len() != 3 || given.len() != 3 || sides.iter().any(|side| !(0.0..=1.0).contains(side)) {
        return None;
    }
    let code = sides
        .iter()
        .map(|side| format!("{:02x}", (side * 255.0).round() as u8));
    Some(format!("#{}", code.collect::<String>()))
}
