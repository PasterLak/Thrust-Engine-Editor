use super::doubt::words_of;
use super::machine::{Machine, WIDEST};
use crate::graph::{Edge, Net, Ways, bare, number_of};
use std::cmp::Ordering;
use thrust_core::{Error, QuickMap, QuickSet, Result};
use thrust_rules::{Relation, Rules, Value};

pub struct Drawing {
    relation: Relation,
    stale: bool,
    nodes: Vec<Value>,
    places: QuickMap<Value, u32>,
    edges: Vec<Edge>,
    net: Net,
    #[cfg(test)]
    drawn: usize,
}

pub struct Related<'m> {
    machine: &'m mut Machine,
    place: usize,
}

pub fn relations_of(text: &str) -> QuickSet<String> {
    let called = words_of(text).filter(|(_, called)| *called);
    called.map(|(word, _)| word.to_owned()).collect()
}

fn order(rules: &Rules, one: Value, other: Value) -> Ordering {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => one.cmp(&other),
        (Value::Number(_), _) => Ordering::Less,
        (_, Value::Number(_)) => Ordering::Greater,
        _ => rules.text_of(one).cmp(&rules.text_of(other)),
    }
}

fn cost_of(row: &[Value]) -> Option<f32> {
    match row.get(2) {
        None => Some(1.0),
        Some(Value::Number(cost)) if *cost >= 0 => Some(*cost as f32),
        _ => None,
    }
}

impl Drawing {
    fn new(relation: Relation) -> Self {
        Self {
            relation,
            stale: true,
            nodes: Vec::new(),
            places: QuickMap::default(),
            edges: Vec::new(),
            net: Net::default(),
            #[cfg(test)]
            drawn: 0,
        }
    }

    pub fn notice(&mut self, rules: &Rules, failed: bool) {
        self.stale |= failed || rules.changed(self.relation);
    }

    fn draw(&mut self, rules: &Rules, name: &str) -> Result<()> {
        if !self.stale {
            return Ok(());
        }
        self.places.clear();
        self.nodes.clear();
        for row in rules.rows(self.relation) {
            if cost_of(row).is_none() {
                let text = format!("the third place of {name} is a cost: a whole number from 0");
                return Err(Error::new("graph.cost", text));
            }
            for value in &row[..2] {
                if self.places.insert(*value, 0).is_none() {
                    self.nodes.push(*value);
                }
            }
        }
        self.nodes
            .sort_unstable_by(|one, other| order(rules, *one, *other));
        for (place, value) in self.nodes.iter().enumerate() {
            self.places.insert(*value, place as u32);
        }
        let places = &self.places;
        let edges = rules
            .rows(self.relation)
            .filter_map(|row| Some((places[&row[0]], places[&row[1]], cost_of(row)?)));
        self.edges.clear();
        self.edges.extend(edges);
        self.net.fill(self.nodes.len(), &mut self.edges, &[]);
        self.stale = false;
        #[cfg(test)]
        {
            self.drawn += 1;
        }
        Ok(())
    }
}

impl Machine {
    pub fn is_relation(&self, name: &str) -> bool {
        self.relations.contains_key(name) || self.written_down.contains(name)
    }

    fn placed(&mut self, name: &str) -> Result<Option<(Relation, usize)>> {
        if let Some(known) = self.relations.get(name) {
            return Ok(Some(*known));
        }
        if !self.written_down.contains(name) {
            self.doubt.meet_relation(name);
            return Ok(None);
        }
        let mut widths = [2, 3].into_iter().chain(1..=WIDEST);
        Ok(widths.find_map(|width| Some((self.relation(name, width).ok()?, width))))
    }

    pub fn graph(&mut self, name: &str) -> Result<Option<Related<'_>>> {
        let Some((relation, width)) = self.placed(name)? else {
            return Ok(None);
        };
        if !matches!(width, 2 | 3) {
            let text = format!("{name} has {width} places, a graph needs 2, or 3 with the cost");
            return Err(Error::new("graph.relation", text));
        }
        self.solve()?;
        let known = self.drawings.iter().position(|own| own.relation == relation);
        let place = known.unwrap_or_else(|| {
            self.drawings.push(Drawing::new(relation));
            self.drawings.len() - 1
        });
        self.drawings[place].draw(&self.rules, name)?;
        Ok(Some(Related { machine: self, place }))
    }
}

#[cfg(test)]
impl Related<'_> {
    pub fn drawings(&self) -> usize {
        self.machine.drawings[self.place].drawn
    }
}

impl Ways for Related<'_> {
    fn node(&mut self, me: &str, name: &str) -> Option<u32> {
        let name = bare(me, name);
        let value = match number_of(name) {
            Some(number) => Value::Number(number),
            None => self.machine.asked_name(name),
        };
        self.machine.drawings[self.place].places.get(&value).copied()
    }

    fn name_of(&self, node: u32) -> String {
        let value = self.machine.drawings[self.place].nodes.get(node as usize);
        value.map(|value| self.machine.shown(*value)).unwrap_or_default()
    }

    fn net(&mut self) -> &mut Net {
        &mut self.machine.drawings[self.place].net
    }
}
