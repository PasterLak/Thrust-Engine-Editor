use super::super::canvas::Canvas;
use super::links::{Seated, each};
use super::{Graph, HEAD, Hit};
use thrust_play_build::blocks::{Note, Program};
use thrust_ui::{Color, Rect, Theme, with_alpha};

const WIDE: f32 = 176.0;
const HIGH: f32 = 112.0;
const EDGE: f32 = 26.0;
pub const PAINTS: [Color; 6] = [
    [120, 128, 146, 255],
    [66, 124, 232, 255],
    [74, 156, 70, 255],
    [226, 118, 32, 255],
    [206, 72, 128, 255],
    [136, 92, 232, 255],
];

pub fn paint(note: &Note) -> Color {
    PAINTS[usize::from(note.paint) % PAINTS.len()]
}

pub fn notes(canvas: &mut Canvas, program: &Program, empty: &str) -> Vec<(Rect, Hit)> {
    let mut hits = Vec::new();
    for (index, note) in program.notes.iter().enumerate() {
        let [x, y, w, h] = note.place;
        let rect = canvas.rect(x, y, w, h);
        if !canvas.seen(rect) {
            continue;
        }
        let (ink, round) = (paint(note), 8.0 * canvas.zoom);
        let head = canvas.rect(x, y, w, HEAD + 4.0);
        canvas.ui.draw.fill(rect, round, with_alpha(ink, 36));
        canvas.ui.draw.fill(head, round, with_alpha(ink, 120));
        canvas.ui.draw.frame(rect, round, 1.0, with_alpha(ink, 150));
        let (words, shade) = if note.text.is_empty() {
            (empty, 130)
        } else {
            (note.text.as_str(), 255)
        };
        let words = canvas.ui.draw.cut(words, w - 24.0, 13.0);
        canvas.words(&words, x + 12.0, y + HEAD * 0.5 + 2.0, [255, 255, 255, shade]);
        let corner = canvas.rect(x + w - 18.0, y + h - 18.0, 18.0, 18.0);
        let [right, low] = [corner.right() - 4.0, corner.bottom() - 4.0];
        let side = 9.0 * canvas.zoom;
        let over = canvas.ui.over(corner);
        let shape = [[right, low - side], [right, low], [right - side, low]];
        canvas
            .ui
            .draw
            .triangle(shape, with_alpha(ink, if over { 255 } else { 170 }));
        hits.push((head, Hit::Note(index)));
        hits.push((corner, Hit::Corner(index)));
    }
    hits
}

pub fn inside(program: &Program, graph: &Graph, index: usize) -> Vec<Seated> {
    let [x, y, w, h] = program.notes[index].place;
    let whole = Rect::new(x, y, w, h);
    let cards = graph.cards.iter().map(|card| (card.at, card.rect()));
    cards
        .filter(|(at, rect)| whole.contains(*at) && whole.contains([rect.right(), rect.bottom()]))
        .map(|(at, _)| at)
        .collect()
}

pub fn around(graph: &Graph, picked: &[Seated], paint: u8) -> Option<Note> {
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for card in graph.cards.iter().filter(|card| picked.contains(&card.at)) {
        let rect = card.rect();
        low = [low[0].min(rect.x), low[1].min(rect.y)];
        high = [high[0].max(rect.right()), high[1].max(rect.bottom())];
    }
    (low[0] <= high[0]).then(|| Note {
        place: [
            low[0] - EDGE,
            low[1] - EDGE - HEAD,
            high[0] - low[0] + EDGE * 2.0,
            high[1] - low[1] + EDGE * 2.0 + HEAD,
        ],
        text: String::new(),
        paint,
    })
}

pub fn map(canvas: &mut Canvas, program: &Program, graph: &Graph, picked: &[Seated]) -> Option<[f32; 2]> {
    let bounds = graph.bounds()?;
    let view = canvas.ui.draw.clip();
    let zoom = canvas.zoom;
    let [left, top] = [0, 1].map(|axis| ([view.x, view.y][axis] - canvas.origin[axis]) / zoom);
    let [wide, high] = [view.w / zoom, view.h / zoom];
    let hidden =
        bounds.x < left || bounds.y < top || bounds.right() > left + wide || bounds.bottom() > top + high;
    if !hidden || view.w < WIDE * 2.5 || view.h < HIGH * 2.2 {
        return None;
    }
    let place = Rect::new(
        view.right() - WIDE - 12.0,
        view.bottom() - HIGH - 12.0,
        WIDE,
        HIGH,
    );
    let ink = with_alpha(Theme::panel(), 235);
    canvas.ui.draw.fill(place, 6.0, ink);
    canvas.ui.draw.frame(place, 6.0, 1.0, Theme::edge());
    let inner = place.inset(6.0, 6.0);
    let scale = (inner.w / bounds.w.max(1.0)).min(inner.h / bounds.h.max(1.0));
    let start = [
        inner.x + (inner.w - bounds.w * scale) * 0.5,
        inner.y + (inner.h - bounds.h * scale) * 0.5,
    ];
    let small = |[x, y, w, h]: [f32; 4]| {
        Rect::new(
            start[0] + (x - bounds.x) * scale,
            start[1] + (y - bounds.y) * scale,
            (w * scale).max(2.0),
            (h * scale).max(2.0),
        )
    };
    canvas.ui.draw.push_clip(place);
    for note in &program.notes {
        let ink = with_alpha(paint(note), 90);
        canvas.ui.draw.fill(small(note.place), 1.0, ink);
    }
    each(program, |_, block| {
        if let Some(card) = block.seat.at.and_then(|at| graph.card(at)) {
            let ink = if picked.contains(&card.at) {
                Theme::accent()
            } else {
                super::super::canvas::ink_of_block(block.is)
            };
            let [w, h] = card.size;
            let place = small([card.at[0], card.at[1], w, h]);
            canvas.ui.draw.fill(place, 1.0, ink);
        }
    });
    let seen = small([left, top, wide, high]);
    canvas.ui.draw.fill(seen, 2.0, with_alpha(Theme::text(), 24));
    canvas
        .ui
        .draw
        .frame(seen, 2.0, 1.0, with_alpha(Theme::text(), 170));
    canvas.ui.draw.pop_clip();
    let held = canvas.ui.touch(thrust_ui::id("bench-map"), place);
    let at = canvas.ui.pointer.at;
    held.down.then(|| {
        [
            bounds.x + (at[0] - start[0]) / scale,
            bounds.y + (at[1] - start[1]) / scale,
        ]
    })
}
