mod aim;
mod ask;
mod canvas;
mod deeds;
mod frame;
mod nodes;
mod shapes;
mod shelf;
mod stacks;
mod tips;
mod tree;

use crate::palette::{is_picture, is_sound};
use crate::work::Work;
use ask::{Ask, Deed, Want};
use canvas::{Canvas, What, kind_among};
use frame::{dots, fitted, listing, tools};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thrust_play_build::blocks::{Block, Program, part_name};
use thrust_ui::{Rect, Theme, Ui, id};
use tree::{Ref, Spot};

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
    fresh: bool,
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
    tidying: bool,
    homing: bool,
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

impl Bench {
    fn lift(&mut self, program: &mut Program, from: &What, canvas: (&[(Rect, What)], f32), ui: &Ui) {
        let at = match from {
            What::Block(at) | What::Slot(at, _) => at.clone(),
            What::Pin(_) | What::More(_) => return,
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
            self.drag = Some(Drag {
                blocks,
                grip,
                left,
                fresh: false,
            });
        }
    }
}

fn hover(canvas: &mut Canvas, program: &Program, (place, what): &(Rect, What), work: &Work) {
    let words = match what {
        What::Slot(at, number) => {
            let Some(block) = tree::get(program, at) else {
                return;
            };
            work.t(tips::of_slot(block.is.slots[*number])).to_owned()
        }
        What::Block(at) => {
            let Some(block) = tree::get(program, at) else {
                return;
            };
            if block.arms.is_empty() {
                aim::outline(canvas, *place, block);
            }
            format!(
                "{}\n{}",
                ask::title(block.is),
                work.t(tips::of_form(block.is.form))
            )
        }
        What::More(_) => work.t("bench.below").to_owned(),
        What::Pin(_) => work.t("bench.pin").to_owned(),
    };
    canvas.ui.tip = Some((*place, words));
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
        let home = home || sight.is_none() || std::mem::take(&mut bench.homing);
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
        ui.draw.fill(rest, 0.0, Theme::ground());
        ui.draw.push_clip(rest);
        dots(ui, rest, [pan, [zoom; 2]]);
        let origin = [rest.x + pan[0], rest.y + pan[1]];
        if std::mem::take(&mut bench.tidying) {
            let mut canvas = Canvas::new(ui, origin, zoom).knowing(&program);
            deeds::tidy(&mut canvas, &mut program);
            (bench.homing, changed) = (true, true);
        }
        let aimed = bench.drag.as_ref().and_then(|drag| {
            ui.draw.push_clip(Rect::new(rest.x, rest.y, 0.0, 0.0));
            let mut canvas = Canvas::new(ui, origin, zoom).knowing(&program);
            let aimed = aim::find(&mut canvas, &program, drag, nodes, at);
            ui.draw.pop_clip();
            aimed.filter(|_| rest.contains(at))
        });
        let lit = running(work, &path, &program);
        let mut canvas = Canvas::new(ui, origin, zoom).knowing(&program);
        canvas.chosen.clone_from(&bench.chosen);
        canvas.running = lit;
        let seen = aimed.as_ref().map_or(&program, |aimed| &aimed.program);
        canvas.ghost = aimed.as_ref().map(|aimed| aimed.ghost.clone());
        if bench.drag.is_none() {
            canvas.hint = work.t("bench.hollow");
        }
        if nodes {
            canvas.nodes(seen);
        } else {
            canvas.stacks(seen);
        }
        if let Some(drag) = &bench.drag {
            aim::light(&mut canvas, seen, &drag.blocks);
        }
        let hits = std::mem::take(&mut canvas.hits);
        let found = hits.iter().rev().find(|(place, _)| place.contains(at));
        if let Some(found) = found
            && canvas.ui.over(rest)
            && !canvas.ui.pointer.down
            && bench.drag.is_none()
        {
            hover(&mut canvas, &program, found, work);
        }
        let hit = found.map(|(_, what)| what.clone());
        if program.stacks.is_empty() && bench.drag.is_none() {
            ui.draw
                .label(rest, work.t("blocks.empty"), Theme::SIZE, Theme::faint(), 0.5);
        }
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
                Some(What::More(spot)) => bench.ask = Some(Ask::finder(at, spot.clone())),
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
            let word = |key| work.t(key);
            let (want, deeds) = match &hit {
                Some(What::Block(own)) => {
                    bench.chosen = Some(own.clone());
                    (Want::Block(own.clone()), ask::deeds_of(&program, own, None))
                }
                Some(What::Slot(own, number)) => {
                    bench.chosen = Some(own.clone());
                    let deeds = ask::deeds_of(&program, own, Some(*number));
                    (Want::Block(own.clone()), deeds)
                }
                _ => {
                    let mut deeds = vec![Deed::Find];
                    if !bench.copied.is_empty() {
                        deeds.push(Deed::Paste);
                    }
                    deeds.extend([Deed::Tidy, Deed::Home]);
                    (Want::Ground(inside(pan, zoom, at)), deeds)
                }
            };
            bench.ask = Some(Ask::menu(at, want, &deeds, word));
        }
        ui.draw.pop_clip();
        let middle = [rest.w * 0.35, rest.h * 0.3];
        let middle = inside(pan, zoom, [rest.x + middle[0], rest.y + middle[1]]);
        if cover.is_some() {
            ui.covers.pop();
        }
        let whole = shelf.map(|(strip, list)| {
            let wide = strip.w + list.map_or(0.0, |list| list.w);
            Rect::new(strip.x, strip.y, wide, strip.h)
        });
        let over_bin = whole.is_some_and(|whole| whole.contains(at));
        if let Some(shelf) = shelf {
            let (edited, taken) = bench.shelf(ui, &mut program, &known, shelf, work.language);
            if let Some(whole) =
                whole.filter(|_| bench.drag.as_ref().is_some_and(|drag| !drag.fresh || over_bin))
            {
                aim::bin(ui, whole, over_bin);
            }
            changed |= edited;
            if let Some((mut block, grip, dragged)) = taken {
                bench.flyout = false;
                let left = program.clone();
                shelf::ensure_variable(&mut program, &mut block);
                if dragged {
                    let blocks = vec![block];
                    bench.drag = Some(Drag {
                        blocks,
                        grip,
                        left,
                        fresh: true,
                    });
                } else {
                    let spot = Bench::free_place(&program, bench.chosen.as_ref(), middle, &block);
                    let next = match &spot {
                        Spot::Before(at) | Spot::Slot(at, _) => Some(at.clone()),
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
            let mut canvas = Canvas::new(ui, corner, zoom).knowing(&program);
            if !nodes {
                let [wide, high] = canvas.extent(&drag.blocks);
                let place = canvas.rect(0.0, 0.0, wide, high);
                canvas.ui.draw.shadow(place, 6.0, 12.0 * zoom);
            }
            if nodes {
                canvas.flow(&drag.blocks, [0.0; 2], &Ref::new(usize::MAX, 0));
            } else {
                canvas.chain(&drag.blocks, [0.0; 2], &Ref::new(usize::MAX, 0));
            }
            let kind = drag.blocks.first();
            let kind = kind.map_or(thrust_play_build::blocks::Type::Number, |block| {
                kind_among(block, &canvas.kinds)
            });
            let key = aim::advice(&drag.blocks, aimed.is_some(), over_bin, kind);
            let ink = match (over_bin, aimed.is_some()) {
                (true, _) => Theme::bad(),
                (_, true) => Theme::live(),
                _ => Theme::edge(),
            };
            aim::chip(ui, rest, work.t(key), ink);
            ui.draw.pop_clip();
            ui.draw.lift(was);
        }
        if !ui.pointer.down
            && let Some(drag) = bench.drag.take()
        {
            if rest.contains(at) {
                let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
                let spot = aimed.map_or_else(|| Spot::Free(inside(pan, zoom, corner)), |aimed| aimed.spot);
                bench.chosen = match &spot {
                    Spot::Before(at) => Some(at.clone()),
                    Spot::Slot(at, slot) => Some(at.inside(tree::Step::Slot(*slot))),
                    Spot::Free(_) => Some(Ref::new(program.stacks.len(), 0)),
                };
                tree::put(&mut program, &spot, drag.blocks);
            } else if !over_bin {
                program = drag.left;
            }
            changed = true;
        }
        if let Some((place, told)) = bench.answer(ui, ["blocks.find", "bench.nothing"].map(|key| work.t(key)))
        {
            changed |= bench.follow(&mut program, &known, place, told);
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
