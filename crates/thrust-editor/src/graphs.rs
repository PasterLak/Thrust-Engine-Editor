use crate::work::{Act, Work};
use serde_json::{Value, json};
use std::collections::VecDeque;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, with_alpha};

const KEPT: usize = 600;
const SIZE: [f32; 2] = [270.0, 92.0];

pub struct Graph {
    pub thing: u32,
    pub part: String,
    pub field: String,
    samples: VecDeque<(u32, Vec<f32>)>,
}

fn sides(value: &Value) -> Vec<f32> {
    match value {
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_f64)
            .map(|side| side as f32)
            .collect(),
        Value::Bool(on) => vec![f32::from(u8::from(*on))],
        _ => value.as_f64().map(|side| side as f32).into_iter().collect(),
    }
}

impl Graph {
    fn put(&mut self, step: u32, value: &Value) {
        let sides = sides(value);
        if sides.is_empty() {
            return;
        }
        while self.samples.back().is_some_and(|(last, _)| *last >= step) {
            self.samples.pop_back();
        }
        self.samples.push_back((step, sides));
        if self.samples.len() > KEPT {
            self.samples.pop_front();
        }
    }

    fn range(&self) -> [f32; 2] {
        let all = self.samples.iter().flat_map(|(_, sides)| sides.iter().copied());
        let [low, high] = all.fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], side| {
            [low.min(side), high.max(side)]
        });
        if low > high {
            return [0.0, 1.0];
        }
        let gap = ((high - low) * 0.08).max(0.01);
        [low - gap, high + gap]
    }
}

impl Work {
    pub fn toggle_graph(&mut self, part: String, field: String) {
        let thing = self.selection;
        let count = self.graphs.len();
        self.graphs
            .retain(|graph| (graph.thing, &graph.part, &graph.field) != (thing, &part, &field));
        if self.graphs.len() == count {
            self.graphs.push(Graph {
                thing,
                part,
                field,
                samples: VecDeque::new(),
            });
        }
        self.tell_graphs();
    }

    pub fn has_graph(&self, part: &str, field: &str) -> bool {
        let own = |graph: &Graph| graph.thing == self.selection && graph.part == part && graph.field == field;
        self.graphs.iter().any(own)
    }

    pub fn show_buffer(&mut self, name: &'static str) {
        self.buffer = name;
        self.say(json!({ "do": "buffer", "name": name }));
    }

    pub fn tell_graphs(&mut self) {
        let row = |graph: &Graph| json!({ "id": graph.thing, "part": graph.part, "field": graph.field });
        let list: Vec<_> = self.graphs.iter().map(row).collect();
        self.say(json!({ "do": "graphs", "list": list }));
    }

    pub fn hear_samples(&mut self, message: &Value) {
        for row in message
            .get("rows")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let step = row.get(0).and_then(Value::as_u64).unwrap_or(0) as u32;
            let values = row.get(1).and_then(Value::as_array).into_iter().flatten();
            for (graph, value) in self.graphs.iter_mut().zip(values) {
                graph.put(step, value);
            }
        }
    }

    pub fn graph_lengths(&self) -> Vec<usize> {
        self.graphs.iter().map(|graph| graph.samples.len()).collect()
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) -> bool {
    let mut shut = None;
    let mut over = false;
    let now = thrust_wire::number(&work.status, "step") as u32;
    let columns = (((rect.h - 20.0) / (SIZE[1] + 8.0)) as usize).max(1);
    for (index, graph) in work.graphs.iter().enumerate() {
        let (column, row) = (index / columns, index % columns);
        let usual = Rect::new(
            rect.right() - (SIZE[0] + 10.0) * (column + 1) as f32,
            rect.y + 10.0 + row as f32 * (SIZE[1] + 8.0),
            SIZE[0],
            SIZE[1],
        );
        let name = (
            "graph-sheet",
            graph.thing,
            graph.part.as_str(),
            graph.field.as_str(),
        );
        let card = ui.sheet(name, usual, [160.0, 70.0]);
        over |= ui.over(card);
        ui.draw.fill(card, 8.0, with_alpha(Theme::panel(), 228));
        let mut inner = card.inset(10.0, 6.0);
        let mut head = inner.take_top(20.0);
        if ui.icon_button(
            ("graph", index),
            head.take_right(20.0),
            Icon::Cross,
            Tone::Quiet,
            "",
        ) {
            shut = Some(index);
        }
        ui.grip(name, Rect::new(card.x, card.y, card.w, 26.0), card);
        let name = work
            .document
            .state
            .find(graph.thing)
            .map(|thing| thing.name().to_owned());
        let name = name.unwrap_or_else(|| work.t("world").to_owned());
        let title = format!("{name} · {}", work.word("field", &graph.field));
        let last = graph
            .samples
            .back()
            .map(|(_, sides)| sides.clone())
            .unwrap_or_default();
        let value = last
            .iter()
            .map(|side| format!("{side:.2}"))
            .collect::<Vec<_>>()
            .join("  ");
        let wide = ui.draw.width(&value, 11.0) + 4.0;
        ui.draw
            .label(head.take_right(wide), &value, 11.0, Theme::text(), 1.0);
        ui.draw.label(head, &title, 11.0, Theme::soft(), 0.0);
        if graph.samples.is_empty() {
            ui.draw
                .label(inner, work.t("graph.wait"), 11.0, Theme::faint(), 0.5);
            continue;
        }
        let [low, high] = graph.range();
        let end = graph.samples.back().map_or(now, |(step, _)| (*step).max(now));
        let y = |side: f32| inner.bottom() - (side - low) / (high - low) * inner.h;
        let x = |step: u32| inner.right() - end.saturating_sub(step) as f32 / KEPT as f32 * inner.w;
        if low < 0.0 && high > 0.0 {
            let zero = Rect::new(inner.x, y(0.0), inner.w, 1.0);
            ui.draw.fill(zero, 0.0, Theme::edge());
        }
        let count = last.len();
        for side in 0..count {
            let ink = if count == 1 {
                Theme::accent()
            } else {
                Theme::AXES[side.min(2)]
            };
            let points = graph.samples.iter().step_by(2);
            let points = points.filter(|(step, _)| x(*step) >= inner.x);
            let points: Vec<_> = points
                .filter_map(|(step, sides)| Some([x(*step), y(*sides.get(side)?)]))
                .collect();
            ui.draw.path(&points, 1.5, ink);
        }
        let line = Rect::new(x(now), inner.y, 1.0, inner.h);
        ui.draw.fill(line, 0.0, with_alpha(Theme::text(), 90));
    }
    if let Some(index) = shut {
        work.graphs.remove(index);
        work.tell_graphs();
    }
    over
}

pub fn act_for(work: &Work, part: &str, field: &str) -> Option<Act> {
    let own = work.usual(part, field);
    let live = work
        .live_part(work.selection, part)
        .and_then(|value| value.get(field));
    let shown = live.unwrap_or(&own);
    let fits = part != "Material" && !sides(shown).is_empty();
    fits.then(|| Act::Graph(part.to_owned(), field.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewound_graph_forgets_the_future() {
        let mut graph = Graph {
            thing: 1,
            part: "Place".into(),
            field: "position".into(),
            samples: VecDeque::new(),
        };
        for step in 0..700 {
            graph.put(step, &json!([step, 1.0]));
        }
        assert_eq!(graph.samples.len(), KEPT);
        graph.put(300, &json!([5.0, 1.0]));
        assert_eq!(graph.samples.back().unwrap().0, 300);
        assert_eq!(graph.samples.len(), 201);
        graph.put(301, &json!("text"));
        assert_eq!(graph.samples.len(), 201);
        let [low, high] = graph.range();
        assert!(low < 1.0 && high > 299.0);
    }
}
