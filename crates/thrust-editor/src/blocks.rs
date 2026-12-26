mod ask;
mod canvas;
mod frame;
mod nodes;
mod shelf;
mod stacks;
mod tree;

use crate::palette::{is_picture, is_sound};
use crate::work::Work;
use ask::{Answer, Ask, Deed, Want};
use canvas::{Canvas, What};
use frame::{dots, fitted, listing, tools};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thrust_play_build::blocks::{Block, Fill, Program, Slot, part_name};
use thrust_ui::{Rect, Stroke, Theme, Typed, Ui, id};
use tree::{Ref, Spot, Step};

const NEAR: f32 = 46.0;
const NARROW: f32 = 760.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    #[default]
    Blocks,
    Nodes,
    Code,
}

pub struct Known {
    pub things: Vec<String>,
    pub pictures: Vec<String>,
    pub actions: Vec<String>,
    pub sounds: Vec<String>,
    pub scenes: Vec<String>,
}

struct Drag {
    blocks: Vec<Block>,
    grip: [f32; 2],
    left: Program,
}

#[derive(Default)]
pub struct Bench {
    pub look: Look,
    sights: HashMap<(PathBuf, bool), ([f32; 2], f32)>,
    drag: Option<Drag>,
    pressed: Option<What>,
    chosen: Option<Ref>,
    wire: Option<(Spot, [f32; 2])>,
    ask: Option<Ask>,
    wanted: String,
    copied: Vec<Block>,
    pub hidden: bool,
    flyout: bool,
}

fn known(work: &Work) -> Known {
    let things = &work.document.state.things;
    let mut names: Vec<String> = Vec::new();
    for thing in things {
        if !thing.name().is_empty() && !names.iter().any(|known| known == thing.name()) {
            names.push(thing.name().to_owned());
        }
    }
    let files = |fits: fn(&str) -> bool| work.assets.iter().filter(move |path| fits(path)).cloned();
    Known {
        things: names,
        pictures: files(is_picture).collect(),
        actions: work.actions().split_off(thrust_play::USUAL.len()),
        sounds: files(is_sound).collect(),
        scenes: work.scenes.clone(),
    }
}

fn running(work: &Work, path: &Path, program: &Program) -> Vec<*const Block> {
    if !work.playing {
        return Vec::new();
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let flows = work.live.get("parts").and_then(|parts| {
        let part = parts.get(part_name(&name))?;
        part.get("memory")?.get("flows")?.as_array()
    });
    let states = flows.into_iter().flatten().map(|flow| {
        let at = flow.get("at").and_then(Value::as_u64);
        at.unwrap_or(0) as usize
    });
    let blocks = states
        .enumerate()
        .filter_map(|(flow, at)| thrust_play_build::blocks::running(program, flow, at));
    blocks.map(std::ptr::from_ref).collect()
}

fn nearest(
    canvas: &Canvas,
    program: &Program,
    blocks: &[Block],
    corner: [f32; 2],
    at: [f32; 2],
) -> Option<Spot> {
    let away = |place: &Rect, [x, y]: [f32; 2]| {
        let across = (place.x - x).max(x - place.right()).max(0.0);
        let down = (place.y - y).max(y - place.bottom()).max(0.0);
        across.hypot(down)
    };
    let value = blocks.first().is_some_and(tree::is_value);
    let mut best = (NEAR * canvas.zoom.max(0.7), None);
    for socket in &canvas.sockets {
        let far = if value {
            away(&socket.place, at)
        } else {
            away(&socket.place, corner)
        };
        let closer = far < best.0 || (value && far == 0.0 && best.0 == 0.0);
        if closer && tree::accepts(program, &socket.spot, blocks) {
            best = (far, Some(socket.spot.clone()));
        }
    }
    best.1
}

impl Bench {
    fn deed(&mut self, program: &mut Program, at: &Ref, deed: Deed) -> bool {
        match deed {
            Deed::Copy | Deed::Duplicate => {
                let Some(block) = tree::get(program, at).cloned() else {
                    return false;
                };
                if deed == Deed::Copy {
                    self.copied = vec![block];
                    return false;
                }
                let inside = !tree::is_value(&block) && !tree::is_event(&block);
                let [x, y] = program.stacks[at.stack].at;
                let spot = if inside {
                    Spot::Before(at.moved(1))
                } else {
                    Spot::Free([x + 40.0, y + 60.0])
                };
                tree::put(program, &spot, vec![block]);
                true
            }
            Deed::Delete | Deed::DeleteAll => {
                self.chosen = None;
                !tree::take(program, at, deed == Deed::DeleteAll).is_empty()
            }
        }
    }

    fn keys(&mut self, ui: &mut Ui, program: &mut Program, middle: [f32; 2]) -> (bool, Option<bool>) {
        let (mut changed, mut travel) = (false, None);
        for stroke in std::mem::take(&mut ui.pointer.typed) {
            let Stroke { typed, modifiers } = stroke;
            let chosen = self.chosen.clone();
            match (typed, chosen) {
                (Typed::Shortcut('z'), _) => travel = Some(!modifiers.shift),
                (Typed::Shortcut('y'), _) => travel = Some(false),
                (Typed::Delete | Typed::Backspace, Some(at)) => {
                    changed |= self.deed(program, &at, Deed::Delete)
                }
                (Typed::Shortcut('d'), Some(at)) => changed |= self.deed(program, &at, Deed::Duplicate),
                (Typed::Shortcut('c'), Some(at)) => changed |= self.deed(program, &at, Deed::Copy),
                (Typed::Shortcut('x'), Some(at)) => {
                    self.deed(program, &at, Deed::Copy);
                    changed |= self.deed(program, &at, Deed::Delete);
                }
                (Typed::Shortcut('v'), _) if !self.copied.is_empty() => {
                    tree::put(program, &Spot::Free(middle), self.copied.clone());
                    changed = true;
                }
                (Typed::Escape, _) => {
                    self.chosen = None;
                    if let Some(drag) = self.drag.take() {
                        *program = drag.left;
                    }
                }
                _ => ui.pointer.typed.push(stroke),
            }
        }
        (changed, travel)
    }

    fn follow(&mut self, program: &mut Program, known: &Known, want: Want, answer: Answer) -> bool {
        match (want, answer) {
            (Want::Fill(at, number), Answer::Fill(text)) => {
                let Some(block) = tree::get_mut(program, &at) else {
                    return false;
                };
                let slot = block.is.slots[number];
                let text = match slot {
                    Slot::Number(_) if text.trim().replace(',', ".").parse::<f32>().is_err() => return false,
                    Slot::Number(_) => text.trim().replace(',', "."),
                    _ => text,
                };
                let head = block.is.id == "define";
                let next = Fill::Plain(text.clone());
                if block.slots[number] == next || (head && text.trim().is_empty()) {
                    return false;
                }
                let old = std::mem::replace(&mut block.slots[number], next);
                if let (true, Fill::Plain(old)) = (head, old)
                    && program.defined(&old).is_none()
                {
                    tree::rename_block(program, &old, &text);
                }
                true
            }
            (Want::Add(spot), Answer::Add(kind)) => {
                let mut block = shelf::fresh(kind, program, known);
                shelf::ensure_variable(program, &mut block);
                let blocks = vec![block];
                let spot = if tree::accepts(program, &spot, &blocks) {
                    spot
                } else {
                    let place = match &spot {
                        Spot::Free(at) => *at,
                        Spot::Before(at) | Spot::Slot(at, _) => program
                            .stacks
                            .get(at.stack)
                            .map_or([0.0; 2], |stack| [stack.at[0] + 40.0, stack.at[1] - 70.0]),
                    };
                    Spot::Free(place)
                };
                tree::put(program, &spot, blocks);
                true
            }
            (Want::Block(at), Answer::Deed(deed)) => self.deed(program, &at, deed),
            _ => false,
        }
    }

    fn lift(&mut self, program: &mut Program, from: &What, canvas: (&[(Rect, What)], f32), ui: &Ui) {
        let at = match from {
            What::Block(at) | What::Slot(at, _) => at.clone(),
            What::Pin(_) => return,
        };
        let (hits, zoom) = canvas;
        let own = hits.iter().find(|(_, what)| *what == What::Block(at.clone()));
        let grip = own.map_or([10.0, 10.0], |(place, _)| {
            let [x, y] = ui.pressed_place();
            [(x - place.x) / zoom, (y - place.y) / zoom]
        });
        let left = program.clone();
        let blocks = tree::take(program, &at, !ui.pointer.modifiers.control);
        self.chosen = None;
        if !blocks.is_empty() {
            self.drag = Some(Drag { blocks, grip, left });
        }
    }

    fn free_place(program: &Program, chosen: Option<&Ref>, middle: [f32; 2], block: &Block) -> Spot {
        let blocks = std::slice::from_ref(block);
        if let Some(at) = chosen {
            let last = |at: &Ref| match at.steps.last() {
                Some(Step::Slot(_)) => None,
                _ => Some(Spot::Before(at.moved(1))),
            };
            if let Some(spot) = last(at).filter(|spot| tree::accepts(program, spot, blocks)) {
                return spot;
            }
        }
        Spot::Free(middle)
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let mut bench = std::mem::take(&mut work.bench);
    let Some(page) = work.desk.page() else {
        work.bench = bench;
        return;
    };
    let path = page.path.clone();
    let Some(mut program) = page.take_program() else {
        work.bench = bench;
        return;
    };
    let known = known(work);
    let mut rest = rect;
    let (travel, home) = tools(ui, &mut bench, work, rest.take_top(36.0));
    let mut travel = travel;
    let mut changed = false;
    if bench.look == Look::Code {
        listing(ui, &program, rest);
    } else {
        let narrow = rest.w < NARROW;
        let shelf = (!bench.hidden).then(|| {
            let strip = rest.take_left(shelf::STRIP);
            let list = if narrow {
                Rect::new(rest.x, rest.y, shelf::LIST.min(rest.w), rest.h)
            } else {
                rest.take_left(shelf::LIST)
            };
            (strip, (!narrow || bench.flyout).then_some(list))
        });
        let cover = shelf.and_then(|(_, list)| list).filter(|_| narrow);
        ui.covers.extend(cover);
        let nodes = bench.look == Look::Nodes;
        let sight = bench.sights.get(&(path.clone(), nodes)).copied();
        let home = home || sight.is_none();
        let (mut pan, mut zoom) = sight.unwrap_or(([30.0, 30.0], 1.0));
        if home && !program.stacks.is_empty() {
            (pan, zoom) = fitted(ui, &program, nodes, rest);
        }
        let at = ui.pointer.at;
        let inside = |pan: [f32; 2], zoom: f32, at: [f32; 2]| {
            [(at[0] - rest.x - pan[0]) / zoom, (at[1] - rest.y - pan[1]) / zoom]
        };
        let over = ui.over(rest);
        if over && ui.pointer.scroll != 0.0 {
            let [x, y] = inside(pan, zoom, at);
            zoom = (zoom * 1.12f32.powf(ui.pointer.scroll)).clamp(0.3, 2.0);
            pan = [at[0] - rest.x - x * zoom, at[1] - rest.y - y * zoom];
        }
        ui.draw.push_clip(rest);
        dots(ui, rest, [pan, [zoom; 2]]);
        let origin = [rest.x + pan[0], rest.y + pan[1]];
        let lit = running(work, &path, &program);
        let mut canvas = Canvas::new(ui, origin, zoom);
        canvas.chosen.clone_from(&bench.chosen);
        canvas.running = lit;
        if nodes {
            canvas.nodes(&program);
        } else {
            canvas.stacks(&program);
        }
        let aimed = bench.drag.as_ref().and_then(|drag| {
            let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
            nearest(&canvas, &program, &drag.blocks, corner, at)
        });
        let (hits, sockets) = (
            std::mem::take(&mut canvas.hits),
            std::mem::take(&mut canvas.sockets),
        );
        if let Some(spot) = &aimed
            && let Some(socket) = sockets.iter().find(|socket| socket.spot == *spot)
        {
            ui.draw
                .fill(socket.place.inset(-2.0, -1.0), 4.0, [255, 255, 255, 230]);
        }
        if program.stacks.is_empty() && bench.drag.is_none() {
            ui.draw
                .label(rest, work.t("blocks.empty"), Theme::SIZE, Theme::faint(), 0.5);
        }
        let hit = hits
            .iter()
            .rev()
            .find(|(place, _)| place.contains(at))
            .map(|(_, what)| what.clone());
        let held = ui.touch(id("bench"), rest);
        if held.started {
            bench.flyout = false;
            ui.stop_typing();
            work.desk.focused = true;
            bench.pressed.clone_from(&hit);
            if let Some(What::Pin(spot)) = &hit {
                bench.wire = Some((spot.clone(), at));
            }
        }
        if held.down && ui.travelled() && bench.drag.is_none() && bench.wire.is_none() {
            match bench.pressed.take() {
                Some(from) => bench.lift(&mut program, &from, (&hits, zoom), ui),
                None if bench.drag.is_none() => {
                    let [x, y] = held.moved;
                    pan = [pan[0] + x, pan[1] + y];
                }
                None => {}
            }
        }
        if over && ui.pointer.right {
            let [x, y] = ui.movement();
            pan = [pan[0] + x, pan[1] + y];
        }
        if held.clicked && !ui.travelled() {
            match &hit {
                Some(What::Slot(own, number)) => {
                    let block = tree::get(&program, own);
                    if let Some((slot, text)) = block.and_then(|block| {
                        Some((block.is.slots[*number], canvas::plain(&block.slots[*number])?))
                    }) {
                        let rows = ask::choices(slot, &program, &known);
                        bench.ask = Some(Ask::fill(
                            [at[0] - 20.0, at[1] + 14.0],
                            own.clone(),
                            *number,
                            slot,
                            text,
                            rows,
                        ));
                    }
                    bench.chosen = Some(own.clone());
                }
                Some(What::Block(own)) => bench.chosen = Some(own.clone()),
                Some(What::Pin(_)) => {}
                None => bench.chosen = None,
            }
        }
        if let Some((spot, from)) = bench.wire.clone() {
            ui.draw.line(from, at, 2.5, Theme::text());
            if !ui.pointer.down {
                bench.wire = None;
                changed |= join(&mut bench, &mut program, spot, hit.as_ref(), at);
            }
        }
        if over && ui.right_clicked() {
            match &hit {
                Some(What::Block(own) | What::Slot(own, _)) => {
                    let names =
                        ["act.duplicate", "act.copy", "act.delete", "blocks.tail"].map(|key| work.t(key));
                    bench.chosen = Some(own.clone());
                    bench.ask = Some(Ask::menu(at, own.clone(), names));
                }
                _ => bench.ask = Some(Ask::finder(at, Spot::Free(inside(pan, zoom, at)))),
            }
        }
        ui.draw.pop_clip();
        let middle = [rest.w * 0.35, rest.h * 0.3];
        let middle = inside(pan, zoom, [rest.x + middle[0], rest.y + middle[1]]);
        if cover.is_some() {
            ui.covers.pop();
        }
        if let Some(shelf) = shelf {
            let (edited, taken) = bench.shelf(ui, &mut program, &known, shelf, work.language);
            changed |= edited;
            if let Some((mut block, grip, dragged)) = taken {
                bench.flyout = false;
                let left = program.clone();
                shelf::ensure_variable(&mut program, &mut block);
                if dragged {
                    let blocks = vec![block];
                    bench.drag = Some(Drag { blocks, grip, left });
                } else {
                    let spot = Bench::free_place(&program, bench.chosen.as_ref(), middle, &block);
                    let next = match &spot {
                        Spot::Before(at) => Some(at.clone()),
                        _ => Some(Ref::new(program.stacks.len(), 0)),
                    };
                    tree::put(&mut program, &spot, vec![block]);
                    (bench.chosen, changed) = (next, true);
                    work.desk.focused = true;
                }
            }
        }
        if let Some(drag) = &bench.drag {
            let was = ui.draw.lift(true);
            ui.draw.push_clip(ui.screen);
            let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
            let mut canvas = Canvas::new(ui, corner, zoom);
            if nodes {
                canvas.flow(&program, &drag.blocks, [0.0; 2], &Ref::new(usize::MAX, 0));
            } else {
                canvas.chain(&drag.blocks, [0.0; 2], &Ref::new(usize::MAX, 0));
            }
            ui.draw.pop_clip();
            ui.draw.lift(was);
        }
        if !ui.pointer.down
            && let Some(drag) = bench.drag.take()
        {
            if rest.contains(at) {
                let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
                let spot = aimed.unwrap_or_else(|| Spot::Free(inside(pan, zoom, corner)));
                tree::put(&mut program, &spot, drag.blocks);
            }
            changed = true;
        }
        if let Some((want, answer)) = bench.answer(ui) {
            changed |= bench.follow(&mut program, &known, want, answer);
        }
        if (ui.pressed() || ui.right_pressed()) && !ui.over(rect) && bench.ask.is_none() {
            work.desk.focused = false;
        }
        if work.desk.focused && !ui.is_typing() && !ui.blocked() && bench.ask.is_none() {
            let (edited, asked) = bench.keys(ui, &mut program, middle);
            changed |= edited;
            travel = travel.or(asked);
        }
        bench.sights.insert((path, nodes), (pan, zoom));
    }
    let now = ui.now();
    let moving = bench.drag.is_some();
    if let Some(page) = work.desk.page() {
        if let Some(back) = travel {
            page.travel(back, now);
            bench.chosen = None;
        } else if changed && !moving {
            page.rewrite(program, now);
        } else {
            page.give_program(program);
        }
    }
    work.bench = bench;
}

fn join(bench: &mut Bench, program: &mut Program, spot: Spot, hit: Option<&What>, at: [f32; 2]) -> bool {
    let target = match hit {
        Some(What::Block(at) | What::Slot(at, _)) => Some(at.clone()),
        Some(What::Pin(Spot::Slot(at, _))) => Some(at.clone()),
        _ => None,
    };
    let owner = match &spot {
        Spot::Before(at) | Spot::Slot(at, _) => at.stack,
        Spot::Free(_) => return false,
    };
    let Some(target) = target else {
        bench.ask = Some(Ask::finder(at, spot));
        return false;
    };
    if target.stack == owner || !target.steps.is_empty() || target.index != 0 {
        return false;
    }
    let left = program.clone();
    let blocks = tree::take(program, &target, true);
    let shift = |at: &Ref| {
        let mut next = at.clone();
        if next.stack > target.stack {
            next.stack -= 1;
        }
        next
    };
    let spot = match &spot {
        Spot::Before(at) => Spot::Before(shift(at)),
        Spot::Slot(at, slot) => Spot::Slot(shift(at), *slot),
        Spot::Free(at) => Spot::Free(*at),
    };
    if !tree::accepts(program, &spot, &blocks) {
        *program = left;
        return false;
    }
    tree::put(program, &spot, blocks);
    true
}
