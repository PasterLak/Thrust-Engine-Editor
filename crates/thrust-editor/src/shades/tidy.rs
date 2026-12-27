use super::graph::Graph;
use super::view::{WIDE, card};
use std::collections::HashMap;

const ACROSS: f32 = 56.0;
const DOWN: f32 = 22.0;

pub fn arrange(graph: &mut Graph, only: &[u32]) {
    let chosen = |id: u32| only.len() < 2 || only.contains(&id);
    let order: Vec<u32> = graph.order().into_iter().filter(|id| chosen(*id)).collect();
    let mut column: HashMap<u32, usize> = HashMap::new();
    for id in order.iter().rev() {
        let next = graph.wires.iter().filter(|wire| wire.from.0 == *id);
        let place = next
            .filter_map(|wire| column.get(&wire.to.0))
            .map(|column| column + 1)
            .max();
        column.insert(*id, place.unwrap_or(0));
    }
    let Some(last) = column.values().copied().max() else {
        return;
    };
    let mut low = [f32::MAX; 2];
    for node in graph.nodes.iter().filter(|node| chosen(node.id)) {
        low = [low[0].min(node.at[0]), low[1].min(node.at[1])];
    }
    let mut middles: HashMap<u32, f32> = HashMap::new();
    for depth in 0..=last {
        let mut ids: Vec<u32> = order.iter().copied().filter(|id| column[id] == depth).collect();
        let wish = |id: u32| {
            let ends: Vec<f32> = graph
                .wires
                .iter()
                .filter(|wire| wire.from.0 == id)
                .filter_map(|wire| Some(middles.get(&wire.to.0)? + wire.to.1 as f32 * 6.0))
                .collect();
            if ends.is_empty() {
                0.0
            } else {
                ends.iter().sum::<f32>() / ends.len() as f32
            }
        };
        ids.sort_by(|one, two| wish(*one).total_cmp(&wish(*two)));
        let highs: Vec<f32> = ids
            .iter()
            .filter_map(|id| graph.node(*id))
            .map(|node| card(node).rect.h)
            .collect();
        let whole: f32 = highs.iter().sum::<f32>() + DOWN * (highs.len().max(1) - 1) as f32;
        let middle = ids.iter().map(|id| wish(*id)).sum::<f32>() / ids.len().max(1) as f32;
        let mut y = middle - whole * 0.5;
        for (id, high) in ids.into_iter().zip(highs) {
            middles.insert(id, y + high * 0.5);
            if let Some(node) = graph.node_mut(id) {
                node.at = [(last - depth) as f32 * (WIDE + ACROSS), y.round()];
            }
            y += high + DOWN;
        }
    }
    let mut now = [f32::MAX; 2];
    for node in graph.nodes.iter().filter(|node| chosen(node.id)) {
        now = [now[0].min(node.at[0]), now[1].min(node.at[1])];
    }
    for node in graph.nodes.iter_mut().filter(|node| chosen(node.id)) {
        node.at = [0, 1].map(|axis| (node.at[axis] + low[axis] - now[axis]).round());
    }
}
