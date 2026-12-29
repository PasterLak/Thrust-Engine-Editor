mod net;
mod ways;

pub use net::{Edge, Net};
pub use ways::Ways;

use crate::rules::plain_into;
use crate::{described, resource};
use thrust_core::math::Vec3;
use thrust_core::{Error, QuickMap, Result};
use thrust_reflect::{Reflect, Value};

#[derive(Default)]
struct Drawn {
    places: QuickMap<String, u32>,
    links: QuickMap<(u32, u32), usize>,
    order: Vec<u32>,
    ranks: Vec<u32>,
    edges: Vec<Edge>,
    net: Net,
    word: String,
    met: bool,
    fresh: bool,
}

#[derive(Default)]
pub struct Cache(Box<Drawn>);

impl Reflect for Cache {
    fn kind() -> String {
        "null".into()
    }

    fn show(&self) -> Value {
        Value::Null
    }

    fn parse(_: &Value) -> Result<Self> {
        Ok(Self::default())
    }

    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &mut &[u8]) -> Result<Self> {
        Ok(Self::default())
    }

    fn adapt(_: Option<&Value>) -> Result<Self> {
        Ok(Self::default())
    }
}

pub struct Graph {
    pub name: String,
    names: Vec<String>,
    spots: Vec<Vec3>,
    from: Vec<u32>,
    to: Vec<u32>,
    costs: Vec<f32>,
    cache: Cache,
}
described!(Graph {
    name: String::new(),
    names: Vec::new(),
    spots: Vec::new(),
    from: Vec::new(),
    to: Vec::new(),
    costs: Vec::new(),
    cache: Cache::default(),
});

pub struct Graphs {
    pub list: Vec<Graph>,
}
resource!(Graphs { list: Vec::new() });

pub fn number_of(text: &str) -> Option<i64> {
    let numeric = text.starts_with(|first: char| first.is_ascii_digit() || first == '-');
    let number = numeric.then(|| text.parse::<f64>().ok()).flatten();
    let number = number.filter(|number| number.is_finite())?;
    Some(number.round() as i64)
}

pub fn bare<'t>(me: &'t str, text: &'t str) -> &'t str {
    match text.trim() {
        "me" => me,
        text => text
            .strip_prefix('\'')
            .and_then(|text| text.strip_suffix('\''))
            .unwrap_or(text),
    }
}

pub fn good_cost(cost: f32) -> Result<f32> {
    if cost.is_finite() && cost >= 0.0 {
        return Ok(cost.abs());
    }
    let text = format!("a way costs 0 or more, not {cost}");
    Err(Error::new("graph.cost", text))
}

impl Graph {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.trim().to_owned(),
            ..Self::default()
        }
    }

    fn meet(&mut self) {
        let cache = &mut *self.cache.0;
        if std::mem::replace(&mut cache.met, true) {
            return;
        }
        let count = self.names.len();
        let links = self.from.len().min(self.to.len()).min(self.costs.len());
        let known = |place: &usize| {
            let [from, to] = [self.from[*place], self.to[*place]];
            (from.max(to) as usize) < count && good_cost(self.costs[*place]).is_ok()
        };
        let kept: Vec<_> = (0..links).filter(known).collect();
        let costs = kept.iter().map(|place| self.costs[*place]).collect();
        let from = kept.iter().map(|place| self.from[*place]).collect();
        let to = kept.iter().map(|place| self.to[*place]).collect();
        (self.from, self.to, self.costs) = (from, to, costs);
        for (place, name) in self.names.iter().enumerate() {
            plain_into(name, &mut cache.word);
            cache.places.insert(cache.word.clone(), place as u32);
        }
        for (place, ends) in self.from.iter().zip(&self.to).enumerate() {
            cache.links.insert((*ends.0, *ends.1), place);
        }
    }

    fn place(&mut self, me: &str, name: &str) -> Option<u32> {
        self.meet();
        let cache = &mut *self.cache.0;
        let name = bare(me, name);
        match number_of(name) {
            Some(number) => {
                use std::fmt::Write;
                cache.word.clear();
                write!(cache.word, "{number}").ok()?;
            }
            None => plain_into(name, &mut cache.word),
        }
        cache.places.get(cache.word.as_str()).copied()
    }

    fn make(&mut self, me: &str, name: &str) -> Result<u32> {
        if let Some(place) = self.place(me, name) {
            return Ok(place);
        }
        let cache = &mut *self.cache.0;
        if cache.word.is_empty() {
            return Err(Error::new("graph.name", "a place of a graph needs a name"));
        }
        let place = self.names.len() as u32;
        cache.places.insert(cache.word.clone(), place);
        cache.fresh = false;
        let shown = if number_of(bare(me, name)).is_some() {
            cache.word.clone()
        } else {
            bare(me, name).to_owned()
        };
        self.names.push(shown);
        Ok(place)
    }

    pub fn link(&mut self, from: &str, to: &str, cost: f32) -> Result<()> {
        self.link_as("", [from, to], cost)
    }

    pub fn link_as(&mut self, me: &str, [from, to]: [&str; 2], cost: f32) -> Result<()> {
        let cost = good_cost(cost)?;
        let ends = (self.make(me, from)?, self.make(me, to)?);
        let cache = &mut *self.cache.0;
        if let Some(place) = cache.links.get(&ends) {
            cache.fresh &= self.costs[*place] == cost;
            self.costs[*place] = cost;
            return Ok(());
        }
        cache.links.insert(ends, self.costs.len());
        cache.fresh = false;
        self.from.push(ends.0);
        self.to.push(ends.1);
        self.costs.push(cost);
        Ok(())
    }

    pub fn unlink(&mut self, from: &str, to: &str) -> bool {
        self.unlink_as("", [from, to])
    }

    pub fn unlink_as(&mut self, me: &str, [from, to]: [&str; 2]) -> bool {
        let (Some(from), Some(to)) = (self.place(me, from), self.place(me, to)) else {
            return false;
        };
        let cache = &mut *self.cache.0;
        let Some(place) = cache.links.remove(&(from, to)) else {
            return false;
        };
        cache.fresh = false;
        self.from.swap_remove(place);
        self.to.swap_remove(place);
        self.costs.swap_remove(place);
        if place < self.costs.len() {
            cache.links.insert((self.from[place], self.to[place]), place);
        }
        if self.costs.is_empty() {
            *self = Self::new(&self.name);
        }
        true
    }

    pub fn put(&mut self, name: &str, spot: Vec3) -> Result<()> {
        if !spot.is_finite() {
            return Err(Error::new("graph.spot", "a place needs finite numbers"));
        }
        let place = self.make("", name)? as usize;
        if self.spots.len() <= place {
            self.spots.resize(place + 1, Vec3::NAN);
        }
        self.spots[place] = spot;
        self.cache.0.fresh = false;
        Ok(())
    }

    pub fn links(&self) -> usize {
        self.costs.len()
    }

    fn draw(&mut self) {
        self.meet();
        let cache = &mut *self.cache.0;
        if std::mem::replace(&mut cache.fresh, true) {
            return;
        }
        let mut words: Vec<_> = cache.places.iter().collect();
        words.sort_unstable();
        cache.order.clear();
        cache.order.extend(words.into_iter().map(|(_, place)| *place));
        cache.ranks.clear();
        cache.ranks.resize(self.names.len(), 0);
        for (rank, place) in cache.order.iter().enumerate() {
            cache.ranks[*place as usize] = rank as u32;
        }
        let ranks = &cache.ranks;
        let ends = self.from.iter().zip(&self.to).zip(&self.costs);
        let edges = ends.map(|((from, to), cost)| (ranks[*from as usize], ranks[*to as usize], *cost));
        cache.edges.clear();
        cache.edges.extend(edges);
        let spot = |place: &u32| self.spots.get(*place as usize).copied();
        let spots = cache
            .order
            .iter()
            .map(|place| spot(place).filter(|spot| spot.is_finite()));
        let spots: Option<Vec<_>> = spots.collect();
        let spots = spots.unwrap_or_default();
        cache.net.fill(cache.order.len(), &mut cache.edges, &spots);
    }
}

impl Ways for Graph {
    fn node(&mut self, me: &str, name: &str) -> Option<u32> {
        self.draw();
        let place = self.place(me, name)?;
        self.cache.0.ranks.get(place as usize).copied()
    }

    fn name_of(&self, node: u32) -> String {
        let place = self.cache.0.order.get(node as usize);
        let name = place.and_then(|place| self.names.get(*place as usize));
        name.cloned().unwrap_or_default()
    }

    fn net(&mut self) -> &mut Net {
        self.draw();
        &mut self.cache.0.net
    }
}

impl Graphs {
    pub fn get(&mut self, name: &str) -> Option<&mut Graph> {
        self.list.iter_mut().find(|graph| graph.name == name.trim())
    }

    pub fn make(&mut self, name: &str) -> &mut Graph {
        let known = self.list.iter().position(|graph| graph.name == name.trim());
        let place = known.unwrap_or_else(|| {
            self.list.push(Graph::new(name));
            self.list.len() - 1
        });
        &mut self.list[place]
    }
}

#[cfg(test)]
mod tests;
