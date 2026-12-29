use super::net::Net;

pub trait Ways {
    fn node(&mut self, me: &str, name: &str) -> Option<u32>;
    fn name_of(&self, node: u32) -> String;
    fn net(&mut self) -> &mut Net;

    fn both(&mut self, me: &str, [from, to]: [&str; 2]) -> Option<[u32; 2]> {
        Some([self.node(me, from)?, self.node(me, to)?])
    }

    fn way_as(&mut self, me: &str, from: &str, to: &str) -> Vec<String> {
        let Some([from, to]) = self.both(me, [from, to]) else {
            return Vec::new();
        };
        let nodes = self.net().way(from, to).to_vec();
        nodes.into_iter().map(|node| self.name_of(node)).collect()
    }

    fn cost_as(&mut self, me: &str, from: &str, to: &str) -> Option<f32> {
        let [from, to] = self.both(me, [from, to])?;
        self.net().cost(from, to)
    }

    fn step_as(&mut self, me: &str, from: &str, to: &str) -> Option<String> {
        let [from, to] = self.both(me, [from, to])?;
        let node = self.net().step(from, to)?;
        Some(self.name_of(node))
    }

    fn reach_as(&mut self, me: &str, from: &str, most: f32) -> Vec<(String, f32)> {
        let Some(from) = self.node(me, from) else {
            return Vec::new();
        };
        let found: Vec<_> = self.net().within(from, most).collect();
        let others = found.into_iter().filter(|(node, _)| *node != from);
        others.map(|(node, cost)| (self.name_of(node), cost)).collect()
    }

    fn way(&mut self, from: &str, to: &str) -> Vec<String> {
        self.way_as("", from, to)
    }

    fn cost(&mut self, from: &str, to: &str) -> Option<f32> {
        self.cost_as("", from, to)
    }

    fn step(&mut self, from: &str, to: &str) -> Option<String> {
        self.step_as("", from, to)
    }

    fn reach(&mut self, from: &str, most: f32) -> Vec<(String, f32)> {
        self.reach_as("", from, most)
    }

    fn is_connected(&mut self, from: &str, to: &str) -> bool {
        self.cost(from, to).is_some()
    }

    fn neighbours(&mut self, from: &str) -> Vec<(String, f32)> {
        let Some(from) = self.node("", from) else {
            return Vec::new();
        };
        let found: Vec<_> = self.net().next(from).collect();
        let named = found.into_iter().map(|(node, cost)| (self.name_of(node), cost));
        named.collect()
    }

    fn nearest(&mut self, from: &str, ends: &[&str]) -> Option<(String, f32)> {
        let from = self.node("", from)?;
        let ends: Vec<_> = ends.iter().filter_map(|end| self.node("", end)).collect();
        let (node, cost) = self.net().nearest(from, &ends)?;
        Some((self.name_of(node), cost))
    }
}
