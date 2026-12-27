use super::Drag;
use super::canvas::{Canvas, kind_among};
use super::shapes::{Shape, shape_of_slot};
use super::tree::{self, Ref, Spot, Step};
use thrust_play_build::blocks::{Block, Program, Type};
use thrust_ui::{Icon, Rect, Theme, Ui, with_alpha};

const NEAR: f32 = 46.0;
const NEAR_HOLE: f32 = 30.0;
const UNLIKE: f32 = 8.0;
const WHITE: [u8; 4] = [255; 4];

pub struct Aimed {
    pub spot: Spot,
    pub program: Program,
    pub ghost: (Ref, usize),
}

fn away(place: &Rect, [x, y]: [f32; 2]) -> f32 {
    let across = (place.x - x).max(x - place.right()).max(0.0);
    let down = (place.y - y).max(y - place.bottom()).max(0.0);
    across.hypot(down)
}

fn nearest(
    canvas: &Canvas,
    program: &Program,
    blocks: &[Block],
    corner: [f32; 2],
    high: f32,
    at: [f32; 2],
) -> Option<Spot> {
    let first = blocks.first()?;
    let value = tree::is_value(first);
    let kind = kind_among(first, &canvas.kinds);
    let room = if value { NEAR_HOLE } else { NEAR } * canvas.zoom.max(0.7);
    let mut best = (room, None);
    for socket in &canvas.sockets {
        let far = if value {
            let start = [corner[0] + 6.0, corner[1] + high * 0.5];
            let far = away(&socket.place, at).min(away(&socket.place, start));
            let unlike = socket.slot.is_some_and(|slot| slot.wants() != kind);
            let small = socket.place.w * socket.place.h * 1e-5;
            far + small + if unlike { UNLIKE } else { 0.0 }
        } else {
            let far = away(&socket.place, corner);
            match &socket.spot {
                Spot::Before(at) if at.steps.is_empty() && at.index == 0 => {
                    far.min(away(&socket.place, [corner[0], corner[1] + high]))
                }
                _ => far,
            }
        };
        if far < best.0 && tree::accepts(program, &socket.spot, blocks) {
            best = (far, Some(socket.spot.clone()));
        }
    }
    best.1
}

pub fn find(canvas: &mut Canvas, program: &Program, drag: &Drag, nodes: bool, at: [f32; 2]) -> Option<Aimed> {
    if nodes {
        canvas.nodes(program);
    } else {
        canvas.stacks(program);
    }
    let high = if nodes {
        0.0
    } else {
        canvas.extent(&drag.blocks)[1] * canvas.zoom
    };
    let corner = [0, 1].map(|axis| at[axis] - drag.grip[axis] * canvas.zoom);
    let spot = nearest(canvas, program, &drag.blocks, corner, high, at)?;
    let ghost = match &spot {
        Spot::Before(at) => (at.clone(), drag.blocks.len()),
        Spot::Slot(at, slot) => (at.inside(Step::Slot(*slot)), 1),
        Spot::Free(_) => return None,
    };
    let mut program = program.clone();
    tree::put(&mut program, &spot, drag.blocks.clone());
    Some(Aimed { spot, program, ghost })
}

pub fn light(canvas: &mut Canvas, program: &Program, blocks: &[Block]) {
    let Some(first) = blocks.first() else { return };
    let kind = kind_among(first, &canvas.kinds);
    let zoom = canvas.zoom;
    for socket in std::mem::take(&mut canvas.sockets) {
        if !tree::accepts(program, &socket.spot, blocks) {
            continue;
        }
        if let Some(slot) = socket.slot {
            let likes = slot.wants() == kind;
            let shape = shape_of_slot(slot);
            if likes {
                let wide = socket.place.inset(-3.0 * zoom, -3.0 * zoom);
                canvas.frame_shape(wide, shape, 3.0, with_alpha(WHITE, 70));
            }
            let ink = with_alpha(WHITE, if likes { 255 } else { 90 });
            canvas.frame_shape(socket.place, shape, if likes { 2.0 } else { 1.0 }, ink);
        } else {
            let [_, middle] = socket.place.center();
            let bar = Rect::new(socket.place.x, middle - 1.5, 54.0 * zoom, 3.0);
            canvas.ui.draw.fill(bar, 1.5, with_alpha(Theme::text(), 110));
        }
    }
}

pub fn advice(blocks: &[Block], aimed: bool, bin: bool, kind: Type) -> &'static str {
    let Some(first) = blocks.first() else {
        return "";
    };
    let value = tree::is_value(first);
    match (bin, aimed) {
        (true, _) => "bench.bin",
        (_, true) if value => "bench.fill",
        (_, true) => "bench.join",
        _ if value => match kind {
            Type::Number => "bench.number",
            Type::Flag => "bench.flag",
            _ => "bench.words",
        },
        _ if tree::is_event(first) => "bench.event",
        _ => "bench.free",
    }
}

pub fn chip(ui: &mut Ui, rect: Rect, text: &str, ink: [u8; 4]) {
    let wide = (ui.draw.width(text, Theme::SIZE) + 28.0).min(rect.w - 12.0);
    let place = Rect::new(rect.center()[0] - wide * 0.5, rect.bottom() - 42.0, wide, 30.0);
    ui.draw.shadow(place, 15.0, 8.0);
    ui.draw.fill(place, 15.0, Theme::panel());
    ui.draw.frame(place, 15.0, 1.5, ink);
    ui.draw
        .label(place.inset(12.0, 0.0), text, Theme::SIZE, Theme::text(), 0.5);
}

pub fn bin(ui: &mut Ui, rect: Rect, over: bool) {
    let ink = if over { Theme::bad() } else { Theme::soft() };
    ui.draw.fill(
        rect,
        0.0,
        with_alpha(Theme::panel(), if over { 235 } else { 120 }),
    );
    if over {
        ui.draw.fill(rect, 0.0, with_alpha(Theme::bad(), 40));
        ui.draw.frame(rect.inset(3.0, 3.0), 8.0, 2.0, ink);
    }
    ui.icon(Icon::Trash, rect.center(), if over { 34.0 } else { 24.0 }, ink);
}

pub fn outline(canvas: &mut Canvas, rect: Rect, block: &Block) {
    let shape = if tree::is_value(block) {
        super::shapes::shape_of(kind_among(block, &canvas.kinds))
    } else {
        Shape::Soft
    };
    canvas.frame_shape(rect, shape, 1.5, with_alpha(WHITE, 130));
}
