use super::Me;
use crate::graph::Ways;
use crate::{Graphs, Name, Rulebook};
use std::borrow::Cow;
use thrust_core::{Error, EventLog, Result};

impl Me<'_> {
    fn meant<'t>(&self, name: &'t str) -> Cow<'t, str> {
        if !name.starts_with('\u{1}') {
            return name.into();
        }
        let entity = self.itself(name).or_else(|| self.find(name));
        let found = entity.and_then(|entity| self.world.get::<Name>(entity));
        found.map_or(Cow::Borrowed(""), |name| name.text.clone().into())
    }

    fn own_name(&self) -> String {
        let name = self.world.get::<Name>(self.own);
        name.map(|name| name.text.clone()).unwrap_or_default()
    }

    fn ways<R: Default>(&mut self, graph: &str, work: impl FnOnce(&mut dyn Ways, &str) -> R) -> Result<R> {
        let me = self.own_name();
        if let Some(mut graphs) = self.world.resource_mut::<Graphs>()
            && let Some(graph) = graphs.get(graph)
        {
            return Ok(work(graph, &me));
        }
        let Some(mut book) = self.world.resource_mut::<Rulebook>() else {
            return Ok(R::default());
        };
        let found = book.graph(graph)?;
        Ok(found.map(|mut graph| work(&mut graph, &me)).unwrap_or_default())
    }

    fn told<R>(&mut self, done: Result<R>, usual: R) -> R {
        done.unwrap_or_else(|error| {
            if let Some(mut log) = self.world.resource_mut::<EventLog>() {
                log.push("graph.error", error.message.to_string());
            }
            usual
        })
    }

    pub fn try_way(&mut self, graph: &str, from: &str, to: &str) -> Result<Vec<String>> {
        let (from, to) = (self.meant(from), self.meant(to));
        self.ways(graph, |ways, me| ways.way_as(me, &from, &to))
    }

    pub fn try_way_cost(&mut self, graph: &str, from: &str, to: &str) -> Result<f32> {
        let (from, to) = (self.meant(from), self.meant(to));
        let cost = self.ways(graph, |ways, me| ways.cost_as(me, &from, &to))?;
        Ok(cost.unwrap_or(-1.0))
    }

    pub fn try_next_on_way(&mut self, graph: &str, from: &str, to: &str) -> Result<String> {
        let (from, to) = (self.meant(from), self.meant(to));
        let next = self.ways(graph, |ways, me| ways.step_as(me, &from, &to))?;
        Ok(next.unwrap_or_default())
    }

    pub fn try_reach(&mut self, graph: &str, from: &str, cost: f32) -> Result<Vec<String>> {
        let from = self.meant(from);
        let found = self.ways(graph, |ways, me| ways.reach_as(me, &from, cost))?;
        Ok(found.into_iter().map(|(name, _)| name).collect())
    }

    pub fn try_link(&mut self, graph: &str, from: &str, to: &str, cost: f32) -> Result<()> {
        let (from, to, me) = (self.meant(from), self.meant(to), self.own_name());
        let missing = || Error::new("graph.missing", "this game has no graphs");
        if graph.trim().is_empty() {
            return Err(Error::new("graph.name", "a graph needs a name"));
        }
        let mine = self.world.resource_mut::<Graphs>();
        let mine = mine.is_some_and(|mut graphs| graphs.get(graph).is_some());
        let book = (!mine).then(|| self.world.resource_mut::<Rulebook>()).flatten();
        if book.is_some_and(|mut book| book.has_relation(graph)) {
            let text = format!("{graph} belongs to the rules, write know({graph}(...))");
            return Err(Error::new("graph.relation", text));
        }
        let mut graphs = self.world.resource_mut::<Graphs>().ok_or_else(missing)?;
        graphs.make(graph).link_as(&me, [&*from, &*to], cost)
    }

    pub fn way(&mut self, graph: &str, from: &str, to: &str) -> Vec<String> {
        let done = self.try_way(graph, from, to);
        self.told(done, Vec::new())
    }

    pub fn way_cost(&mut self, graph: &str, from: &str, to: &str) -> f32 {
        let done = self.try_way_cost(graph, from, to);
        self.told(done, -1.0)
    }

    pub fn next_on_way(&mut self, graph: &str, from: &str, to: &str) -> String {
        let done = self.try_next_on_way(graph, from, to);
        self.told(done, String::new())
    }

    pub fn reach(&mut self, graph: &str, from: &str, cost: f32) -> Vec<String> {
        let done = self.try_reach(graph, from, cost);
        self.told(done, Vec::new())
    }

    pub fn link(&mut self, graph: &str, from: &str, to: &str, cost: f32) {
        let done = self.try_link(graph, from, to, cost);
        self.told(done, ());
    }

    pub fn unlink(&mut self, graph: &str, from: &str, to: &str) {
        let (from, to, me) = (self.meant(from), self.meant(to), self.own_name());
        if let Some(mut graphs) = self.world.resource_mut::<Graphs>()
            && let Some(graph) = graphs.get(graph)
        {
            graph.unlink_as(&me, [&*from, &*to]);
        }
    }
}
