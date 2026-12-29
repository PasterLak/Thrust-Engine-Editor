use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use thrust_core::math::Vec3;

pub type Edge = (u32, u32, f32);

const NOBODY: u32 = u32::MAX;
const TRUSTED: f64 = 1.0 - 1e-6;

#[derive(Clone, Copy, PartialEq)]
struct Step {
    key: f64,
    far: f64,
    node: u32,
}

impl Eq for Step {}

impl Ord for Step {
    fn cmp(&self, other: &Self) -> Ordering {
        let key = self.key.total_cmp(&other.key);
        key.then(self.node.cmp(&other.node))
            .then(self.far.total_cmp(&other.far))
    }
}

impl PartialOrd for Step {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy)]
enum Goal<'a> {
    All,
    One(u32),
    Any(&'a [u32]),
}

#[derive(Default)]
struct Search {
    turn: u32,
    seen: Vec<u32>,
    far: Vec<f64>,
    from: Vec<u32>,
    open: BinaryHeap<Reverse<Step>>,
}

impl Search {
    fn begin(&mut self, count: usize) {
        self.seen.resize(count, 0);
        self.far.resize(count, 0.0);
        self.from.resize(count, NOBODY);
        self.open.clear();
        self.turn = self.turn.wrapping_add(1);
        if self.turn == 0 {
            self.seen.fill(0);
            self.turn = 1;
        }
    }

    fn reach(&mut self, node: u32, far: f64, from: u32, left: f64) {
        let place = node as usize;
        if self.seen[place] == self.turn && self.far[place] <= far {
            return;
        }
        self.seen[place] = self.turn;
        self.far[place] = far;
        self.from[place] = from;
        self.open.push(Reverse(Step {
            key: far + left,
            far,
            node,
        }));
    }
}

#[derive(Default)]
pub struct Net {
    offsets: Vec<u32>,
    targets: Vec<u32>,
    costs: Vec<f32>,
    spots: Vec<Vec3>,
    scale: f64,
    sorted: Vec<Edge>,
    search: Search,
    found: Vec<u32>,
}

fn away(one: Vec3, two: Vec3) -> f64 {
    one.as_dvec3().distance(two.as_dvec3())
}

fn sort(edges: &[Edge], out: &mut Vec<Edge>, offsets: &mut Vec<u32>, count: usize, of: fn(&Edge) -> u32) {
    offsets.clear();
    offsets.resize(count + 1, 0);
    for edge in edges {
        offsets[of(edge) as usize + 1] += 1;
    }
    for place in 0..count {
        offsets[place + 1] += offsets[place];
    }
    out.clear();
    out.resize(edges.len(), (0, 0, 0.0));
    for edge in edges {
        let next = &mut offsets[of(edge) as usize];
        out[*next as usize] = *edge;
        *next += 1;
    }
}

impl Net {
    pub fn fill(&mut self, count: usize, edges: &mut Vec<Edge>, spots: &[Vec3]) {
        sort(edges, &mut self.sorted, &mut self.offsets, count, |edge| edge.1);
        sort(&self.sorted, edges, &mut self.offsets, count, |edge| edge.0);
        self.offsets.clear();
        self.offsets.push(0);
        self.targets.clear();
        self.costs.clear();
        let mut last = None;
        for (from, to, cost) in edges.iter().copied() {
            if last == Some((from, to)) {
                if let Some(known) = self.costs.last_mut() {
                    *known = known.min(cost);
                }
                continue;
            }
            last = Some((from, to));
            while self.offsets.len() <= from as usize {
                self.offsets.push(self.targets.len() as u32);
            }
            self.targets.push(to);
            self.costs.push(cost);
        }
        self.offsets.resize(count + 1, self.targets.len() as u32);
        self.spots.clear();
        self.scale = 0.0;
        if spots.len() == count {
            self.spots.extend_from_slice(spots);
            self.scale = self.cheapest().unwrap_or(0.0) * TRUSTED;
        }
    }

    fn cheapest(&self) -> Option<f64> {
        let mut best: Option<f64> = None;
        for node in 0..self.len() as u32 {
            for (to, cost) in self.next(node) {
                let away = away(self.spots[node as usize], self.spots[to as usize]);
                if away > 0.0 {
                    let own = f64::from(cost) / away;
                    best = Some(best.map_or(own, |best| best.min(own)));
                }
            }
        }
        best.filter(|best| best.is_finite())
    }

    pub fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn next(&self, node: u32) -> impl Iterator<Item = (u32, f32)> {
        let place = node as usize;
        let own = self.offsets[place] as usize..self.offsets[place + 1] as usize;
        let costs = self.costs[own.clone()].iter().copied();
        self.targets[own].iter().copied().zip(costs)
    }

    fn run(&mut self, start: u32, goal: Goal, most: f32) -> Option<u32> {
        let mut search = std::mem::take(&mut self.search);
        let done = self.seek(&mut search, start, goal, most);
        self.search = search;
        done
    }

    fn seek(&mut self, search: &mut Search, start: u32, goal: Goal, most: f32) -> Option<u32> {
        self.found.clear();
        search.begin(self.len());
        let end = match goal {
            Goal::One(end) if self.scale > 0.0 => Some(self.spots[end as usize]),
            _ => None,
        };
        let left = |node: u32| end.map_or(0.0, |end| away(self.spots[node as usize], end) * self.scale);
        search.reach(start, 0.0, NOBODY, left(start));
        while let Some(Reverse(step)) = search.open.pop() {
            if step.far > search.far[step.node as usize] {
                continue;
            }
            if step.far as f32 > most {
                return None;
            }
            match goal {
                Goal::All => self.found.push(step.node),
                Goal::One(end) if end == step.node => return Some(end),
                Goal::Any(ends) if ends.contains(&step.node) => return Some(step.node),
                _ => {}
            }
            for (to, cost) in self.next(step.node) {
                search.reach(to, step.far + f64::from(cost), step.node, left(to));
            }
        }
        None
    }

    fn far(&self, node: u32) -> f32 {
        self.search.far[node as usize] as f32
    }

    pub fn cost(&mut self, from: u32, to: u32) -> Option<f32> {
        let end = self.run(from, Goal::One(to), f32::INFINITY)?;
        Some(self.far(end))
    }

    pub fn way(&mut self, from: u32, to: u32) -> &[u32] {
        if self.run(from, Goal::One(to), f32::INFINITY).is_some() {
            let mut node = to;
            while node != NOBODY {
                self.found.push(node);
                node = self.search.from[node as usize];
            }
            self.found.reverse();
        }
        &self.found
    }

    pub fn step(&mut self, from: u32, to: u32) -> Option<u32> {
        self.way(from, to).get(1).copied()
    }

    pub fn within(&mut self, from: u32, most: f32) -> impl Iterator<Item = (u32, f32)> {
        self.run(from, Goal::All, most);
        self.found.iter().map(|node| (*node, self.far(*node)))
    }

    pub fn nearest(&mut self, from: u32, ends: &[u32]) -> Option<(u32, f32)> {
        let end = self.run(from, Goal::Any(ends), f32::INFINITY)?;
        Some((end, self.far(end)))
    }

    #[cfg(test)]
    pub fn has_scale(&self) -> bool {
        self.scale > 0.0
    }

    pub fn bytes(&self) -> usize {
        let search = &self.search;
        let small = self.offsets.capacity()
            + self.targets.capacity()
            + self.costs.capacity()
            + self.found.capacity()
            + search.seen.capacity()
            + search.from.capacity();
        small * 4
            + search.far.capacity() * size_of::<f64>()
            + search.open.capacity() * size_of::<Step>()
            + self.sorted.capacity() * size_of::<Edge>()
            + self.spots.capacity() * size_of::<Vec3>()
    }
}
