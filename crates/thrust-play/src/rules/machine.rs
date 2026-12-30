use super::doubt::Doubt;
use super::say::{Saying, Term};
use super::scene::{Want, wants};
use super::ways::{Drawing, relations_of};
use crate::Name;
use std::collections::HashMap;
use thrust_core::{Error, QuickMap, QuickSet, Result};
use thrust_ecs::{Entity, World};
use thrust_reflect::Registry;
use thrust_rules::{Limits, Relation, Rules, Value};

pub(super) const WIDEST: usize = 8;
const MOST_SAYINGS: usize = 1024;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wrong {
    pub file: usize,
    pub line: u32,
    pub text: String,
}

pub struct Watched {
    pub want: Want,
    pub width: usize,
    relation: Relation,
    read: Vec<Seen>,
}

pub type Seen = Row<2>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Row<const N: usize = WIDEST> {
    values: [Value; N],
    width: usize,
}

impl<const N: usize> Row<N> {
    pub fn of(given: &[Value]) -> Self {
        let mut values = [Value::Number(0); N];
        let width = given.len().min(N);
        values[..width].copy_from_slice(&given[..width]);
        Self { values, width }
    }

    pub fn all(&self) -> &[Value] {
        &self.values[..self.width]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Is(Value),
    Me,
    Like(usize),
    Any,
}

#[derive(Clone, Copy)]
struct Asked {
    relation: Relation,
    cells: [Cell; WIDEST],
    width: usize,
}

impl Asked {
    fn row(&self) -> Option<Row> {
        let mut values = [Value::Number(0); WIDEST];
        for (value, cell) in values.iter_mut().zip(&self.cells[..self.width]) {
            let Cell::Is(known) = cell else { return None };
            *value = *known;
        }
        Some(Row::of(&values[..self.width]))
    }

    fn fits(&self, row: &[Value]) -> bool {
        row.iter().zip(&self.cells).all(|(value, cell)| match cell {
            Cell::Is(known) => known == value,
            Cell::Like(place) => row[*place] == *value,
            Cell::Me | Cell::Any => true,
        })
    }
}

pub struct Named {
    pub entity: Entity,
    pub text: String,
    pub value: Value,
}

pub struct Machine {
    named: Vec<Named>,
    met: Option<usize>,
    pace: Option<f32>,
    pub edition: u64,
    pub(super) rules: Rules,
    pub(super) relations: HashMap<String, (Relation, usize)>,
    watched: Vec<Watched>,
    spoken: QuickMap<Value, String>,
    written: QuickMap<String, Value>,
    questions: QuickMap<String, Value>,
    sayings: QuickMap<String, Asked>,
    stale: bool,
    pub(super) written_down: QuickSet<String>,
    pub(super) drawings: Vec<Drawing>,
    pub doubt: Doubt,
    pub(super) laws: Vec<super::laws::Watch>,
}

pub fn placed(error: &Error) -> (u32, String) {
    let text = error.message.to_string();
    let rest = text.strip_prefix("line ").and_then(|rest| rest.split_once(": "));
    let found = rest.and_then(|(line, text)| Some((line.parse().ok()?, text.to_owned())));
    found.unwrap_or((1, text))
}

pub fn check(texts: &[&str]) -> Option<Wrong> {
    let error = Rules::new(
        &super::laws::with(&super::labels::read(&texts.join("\n")).0).0,
        Limits::default(),
    )
    .err()?;
    let (mut line, text) = placed(&error);
    for (file, own) in texts.iter().enumerate() {
        let count = own.matches('\n').count() as u32 + 1;
        if line <= count || file + 1 == texts.len() {
            return Some(Wrong { file, line, text });
        }
        line -= count;
    }
    None
}

impl Machine {
    pub fn new(text: &str, edition: u64, known: &[String], gone: &[String]) -> Result<Self> {
        let (text, labels) = super::labels::read(text);
        let (text, laws) = super::laws::with(&text);
        let text = text.as_str();
        let rules = Rules::new(text, Limits::default())?;
        let missing: Vec<_> = rules.undefined().map(str::to_owned).collect();
        let mut machine = Self {
            named: Vec::new(),
            met: None,
            pace: super::pace::read(text),
            edition,
            rules,
            relations: HashMap::new(),
            watched: Vec::new(),
            spoken: QuickMap::default(),
            written: QuickMap::default(),
            questions: QuickMap::default(),
            sayings: QuickMap::default(),
            stale: true,
            written_down: relations_of(text),
            drawings: Vec::new(),
            doubt: Doubt::new(text, &missing),
            laws: Vec::new(),
        };
        machine.swear(laws);
        for label in labels {
            let value = machine.rules.name(&super::plain(&label));
            machine.spoken.entry(value).or_insert(label);
        }
        for name in missing {
            let mut widths = 1..=WIDEST;
            let found = widths.find_map(|width| Some((machine.rules.relation(&name, width).ok()?, width)));
            let Some((relation, width)) = found else {
                continue;
            };
            machine.watched.push(Watched {
                want: wants(&name, width),
                width,
                relation,
                read: Vec::new(),
            });
            machine.relations.insert(name, (relation, width));
        }
        for fact in gone {
            machine.forget("", fact)?;
        }
        for fact in known {
            let _ = machine.know("", fact);
        }
        Ok(machine)
    }

    pub(super) fn relation(&mut self, name: &str, width: usize) -> Result<Relation> {
        if let Some((relation, known)) = self.relations.get(name)
            && *known == width
        {
            return Ok(*relation);
        }
        let relation = self.rules.relation(name, width)?;
        self.relations.insert(name.to_owned(), (relation, width));
        Ok(relation)
    }

    fn is_seen(&self, relation: Relation) -> bool {
        let mut own = self.watched.iter().filter(|own| own.relation == relation);
        own.any(|own| !own.read.is_empty())
    }

    pub fn name(&mut self, text: &str) -> Value {
        if let Some(value) = self.written.get(text) {
            return *value;
        }
        let short = super::plain(text);
        self.doubt.learn_name(&short);
        let value = self.rules.name(&short);
        self.written.insert(text.to_owned(), value);
        if short != text && !self.spoken.contains_key(&value) {
            self.spoken.insert(value, text.to_owned());
        }
        value
    }

    pub(super) fn asked_name(&mut self, text: &str) -> Value {
        let known = self.written.get(text).or_else(|| self.questions.get(text));
        if let Some(value) = known {
            return *value;
        }
        let short = super::plain(text);
        self.doubt.meet_name(&short);
        let value = self.rules.name(&short);
        if self.questions.len() >= MOST_SAYINGS {
            self.questions.clear();
        }
        self.questions.insert(text.to_owned(), value);
        value
    }

    fn asked(&mut self, me: &str, text: &str, fresh: bool) -> Result<Asked> {
        let asked = match self.sayings.get(text) {
            Some(asked) => *asked,
            None => {
                let asked = self.read(text, fresh)?;
                if self.sayings.len() >= MOST_SAYINGS {
                    self.sayings.clear();
                }
                self.sayings.insert(text.to_owned(), asked);
                asked
            }
        };
        let mut asked = asked;
        if asked.cells[..asked.width].contains(&Cell::Me) {
            let own = Cell::Is(self.name(me));
            let mine = asked.cells.iter_mut().filter(|cell| **cell == Cell::Me);
            mine.for_each(|cell| *cell = own);
        }
        Ok(asked)
    }

    fn read(&mut self, text: &str, fresh: bool) -> Result<Asked> {
        let saying = Saying::read(text)?;
        self.doubt.meet_relation(&saying.relation);
        for term in &saying.terms {
            match term {
                Term::Name(name) if fresh => self.doubt.learn_name(name),
                Term::Name(name) => self.doubt.meet_name(name),
                _ => {}
            }
        }
        let mut cells = [Cell::Any; WIDEST];
        let relation = self.relation(&saying.relation, saying.terms.len())?;
        for (place, term) in saying.terms.iter().enumerate() {
            cells[place] = match term {
                Term::Me => Cell::Me,
                Term::Name(name) => Cell::Is(self.rules.name(name)),
                Term::Number(number) => Cell::Is(Value::Number(*number)),
                Term::Any(name) if name == "_" => Cell::Any,
                Term::Any(_) => {
                    let first = saying.terms.iter().position(|other| other == term);
                    Cell::Like(first.unwrap_or(place))
                }
            };
        }
        Ok(Asked {
            relation,
            cells,
            width: saying.terms.len(),
        })
    }

    fn matching(&self, asked: &Asked) -> impl Iterator<Item = &[Value]> {
        let asked = *asked;
        let rows = self.rules.rows(asked.relation);
        rows.filter(move |row| asked.fits(row))
    }

    fn text(&self, asked: &Asked, row: &[Value]) -> String {
        let mut known = self.relations.iter();
        let name = known.find(|(_, (relation, _))| *relation == asked.relation);
        let terms = row.iter().map(|value| match value {
            Value::Number(number) => Term::Number(*number),
            value => Term::Name(self.rules.text_of(*value).unwrap_or_default().to_owned()),
        });
        let own = Saying {
            relation: name.map(|(name, _)| name.clone()).unwrap_or_default(),
            terms: terms.collect(),
        };
        own.show()
    }

    fn told(&self, asked: &Asked, text: &str) -> Result<()> {
        if self.is_seen(asked.relation) {
            let text = format!("{text} is read from the scene");
            return Err(Error::new("rules.scene", text));
        }
        Ok(())
    }

    pub fn know(&mut self, me: &str, fact: &str) -> Result<Option<String>> {
        let asked = self.asked(me, fact, true)?;
        self.told(&asked, fact)?;
        let row = asked.row().ok_or_else(|| {
            let text = format!("{fact} has an open place, a fact needs names");
            Error::new("rules.saying", text)
        })?;
        let known = self.rules.has(asked.relation, row.all());
        self.rules.put(asked.relation, row.all())?;
        if known {
            return Ok(None);
        }
        self.stale = true;
        Ok(Some(self.text(&asked, row.all())))
    }

    fn remove(&mut self, asked: &Asked, keep: Option<Row>) -> Result<Vec<String>> {
        let rows = self.matching(asked).map(Row::of);
        let rows: Vec<_> = rows.filter(|row| Some(*row) != keep).collect();
        let mut removed = Vec::new();
        for row in rows {
            if self.rules.remove(asked.relation, row.all())? {
                self.stale = true;
                removed.push(self.text(asked, row.all()));
            }
        }
        Ok(removed)
    }

    pub fn forget(&mut self, me: &str, fact: &str) -> Result<Vec<String>> {
        let asked = self.asked(me, fact, false)?;
        self.told(&asked, fact)?;
        self.remove(&asked, None)
    }

    pub fn forget_others(&mut self, me: &str, fact: &str) -> Result<Vec<String>> {
        let mut asked = self.asked(me, fact, true)?;
        self.told(&asked, fact)?;
        let keep = asked.row();
        asked.cells[asked.width - 1] = Cell::Any;
        self.remove(&asked, keep)
    }

    pub fn solve(&mut self) -> Result<()> {
        if self.stale {
            let done = self.rules.solve();
            for drawing in &mut self.drawings {
                drawing.notice(&self.rules, done.is_err());
            }
            done?;
            self.stale = false;
        }
        Ok(())
    }

    pub fn is_true(&mut self, me: &str, question: &str) -> Result<bool> {
        let asked = self.asked(me, question, false)?;
        self.solve()?;
        Ok(match asked.row() {
            Some(row) => self.rules.has(asked.relation, row.all()),
            None => self.matching(&asked).next().is_some(),
        })
    }

    pub fn count(&mut self, me: &str, question: &str) -> Result<usize> {
        let asked = self.asked(me, question, false)?;
        self.solve()?;
        Ok(self.matching(&asked).count())
    }

    pub fn find(&mut self, me: &str, question: &str, most: usize) -> Result<Vec<String>> {
        let asked = self.asked(me, question, false)?;
        self.solve()?;
        let open = |cell: &Cell| matches!(cell, Cell::Like(_));
        let place = asked.cells[..asked.width].iter().position(open);
        let place = place.ok_or_else(|| {
            let text = format!("write Who for the place you ask for in {question}");
            Error::new("rules.saying", text)
        })?;
        let mut seen = QuickSet::default();
        let values = self.matching(&asked).map(|row| row[place]);
        let values = values.filter(|value| seen.insert(*value)).take(most);
        Ok(values.map(|value| self.shown(value)).collect())
    }

    pub(super) fn shown(&self, value: Value) -> String {
        match value {
            Value::Number(number) => number.to_string(),
            value => {
                let known = self.spoken.get(&value).map(String::as_str);
                known.or(self.rules.text_of(value)).unwrap_or_default().to_owned()
            }
        }
    }

    pub fn why(&mut self, me: &str, question: &str) -> Result<String> {
        let asked = self.asked(me, question, false)?;
        self.solve()?;
        let row = self.matching(&asked).next();
        let reason = row.and_then(|row| self.rules.explain(asked.relation, row));
        let missing = || format!("not true: {question}");
        Ok(reason.map_or_else(missing, |reason| reason.to_string()))
    }

    pub fn look(&mut self, world: &World, registry: &Registry) -> Result<()> {
        let listens = || self.watched.iter().any(|own| matches!(own.want, Want::Heard));
        if self.met == Some(world.len()) && super::pace::rests(self.pace, world) && !listens() {
            return Ok(());
        }
        if !self.watched.is_empty() || self.met != Some(world.len()) {
            self.meet(world);
            self.met = Some(world.len());
        }
        let named = std::mem::take(&mut self.named);
        let mut watched = std::mem::take(&mut self.watched);
        let done = watched.iter_mut().try_for_each(|own| {
            let rows = super::scene::rows(self, own, world, registry, &named);
            self.replace(own, rows)
        });
        self.watched = watched;
        self.named = named;
        done
    }

    fn meet(&mut self, world: &World) {
        let mut count = 0;
        for entity in world.entities() {
            let Some(name) = world.get::<Name>(entity).filter(|name| !name.text.is_empty()) else {
                continue;
            };
            let known = self.named.get(count);
            if known.is_none_or(|known| known.entity != entity || known.text != name.text) {
                let named = Named {
                    entity,
                    text: name.text.clone(),
                    value: self.name(&name.text),
                };
                match self.named.get_mut(count) {
                    Some(known) => *known = named,
                    None => self.named.push(named),
                }
            }
            count += 1;
        }
        self.named.truncate(count);
    }

    fn replace(&mut self, own: &mut Watched, rows: Vec<Seen>) -> Result<()> {
        if rows == own.read {
            return Ok(());
        }
        let fresh: QuickSet<Seen> = rows.iter().copied().collect();
        let known = self.rules.rows(own.relation).map(Seen::of);
        let gone: Vec<_> = known.filter(|row| !fresh.contains(row)).collect();
        for row in &gone {
            self.stale |= self.rules.remove(own.relation, row.all())?;
        }
        for row in &rows {
            if !self.rules.has(own.relation, row.all()) {
                self.rules.put(own.relation, row.all())?;
                self.stale = true;
            }
        }
        own.read = rows;
        Ok(())
    }
}
