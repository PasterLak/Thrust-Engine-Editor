mod aim;
pub use aim::chip;
mod ask;
mod canvas;
mod deeds;
pub mod frame;
pub mod nodes;
mod pane;
mod shapes;
mod shelf;
mod stacks;
mod tips;
mod tree;

use crate::convert::{Listing, listing};
use crate::palette::{is_picture, is_sound};
use crate::words::Language;
use crate::work::Work;
use ask::Ask;
use canvas::{Canvas, What, kind_among};
use frame::{dots, fitted, tools};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thrust_play_build::blocks::{Block, Program, part_name};
use thrust_ui::{Rect, Theme, Ui};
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
    language: Language,
    sights: HashMap<(PathBuf, bool), ([f32; 2], f32)>,
    drag: Option<Drag>,
    pressed: Option<What>,
    chosen: Option<Ref>,
    net: nodes::net::Net,
    landing: Option<nodes::links::Seated>,
    slots: Vec<(Rect, nodes::links::Pin)>,
    clicked: bool,
    rest: Rect,
    ask: Option<Ask>,
    wanted: String,
    copied: Vec<Block>,
    pub hidden: bool,
    flyout: bool,
    tidying: bool,
    homing: bool,
    pub told: Option<Listing>,
    wish: Option<Wish>,
}

pub enum Wish {
    Save(usize),
    Open(&'static str),
    Make,
}

pub struct View {
    pub rest: Rect,
    pub pan: [f32; 2],
    pub zoom: f32,
}

impl View {
    pub fn origin(&self) -> [f32; 2] {
        [self.rest.x + self.pan[0], self.rest.y + self.pan[1]]
    }

    pub fn inside(&self, at: [f32; 2]) -> [f32; 2] {
        let origin = self.origin();
        [(at[0] - origin[0]) / self.zoom, (at[1] - origin[1]) / self.zoom]
    }

    pub fn scale(&mut self, at: [f32; 2], scroll: f32) {
        let [x, y] = self.inside(at);
        self.zoom = (self.zoom * 1.12f32.powf(scroll)).clamp(0.2, 2.0);
        self.pan = [
            at[0] - self.rest.x - x * self.zoom,
            at[1] - self.rest.y - y * self.zoom,
        ];
    }

    pub fn follow(&mut self, at: [f32; 2], border: f32) {
        let ends = [
            [self.rest.x, self.rest.right()],
            [self.rest.y, self.rest.bottom()],
        ];
        for (axis, [low, high]) in ends.into_iter().enumerate() {
            let past = (low + border - at[axis]).max(0.0) - (at[axis] - high + border).max(0.0);
            self.pan[axis] += past.clamp(-border, border) * 0.4;
        }
    }
}

const EXACT: usize = 200;

fn known(work: &Work) -> Known {
    let things = &work.document.state.things;
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    for thing in things.iter().filter(|thing| !thing.name().is_empty()) {
        let count = counts.entry(thing.name()).or_default();
        *count += 1;
        if *count == 1 {
            names.push(thing.name().to_owned());
        }
    }
    let many = things
        .iter()
        .filter(|thing| counts.get(thing.name()).is_some_and(|count| *count > 1));
    names.extend(
        many.take(EXACT)
            .map(|thing| thrust_play::reference(thing.name(), thing.id)),
    );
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
    if !work.playing || program.has_lua() {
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

pub fn draw_program(ui: &mut Ui, program: &Program, view: &View, language: Language) {
    let mut canvas = Canvas::new(ui, view.origin(), view.zoom, language).knowing(program);
    canvas.stacks(program);
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let mut bench = std::mem::take(&mut work.bench);
    bench.language = work.language;
    let Some(page) = work.desk.page() else {
        work.bench = bench;
        return;
    };
    let (path, edition) = (page.path.clone(), page.text.edition);
    let Some(mut program) = page.take_program() else {
        work.bench = bench;
        return;
    };
    let known = known(work);
    let mut rest = rect;
    let (travel, home) = tools(ui, &mut bench, work, rest.take_top(36.0));
    let mut travel = travel;
    let mut changed = false;
    let mut unsettled = None;
    let mut turn = false;
    let own = path.clone();
    if bench.look == Look::Code {
        let told = bench.told.take().filter(|told| told.fits(&path, edition));
        let told = told.unwrap_or_else(|| Listing::of(path.clone(), edition, &program));
        turn = listing(ui, work, &told, rest);
        bench.told = Some(told);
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
        if nodes {
            let raw = program.clone();
            let mut canvas = Canvas::new(ui, [0.0; 2], 1.0, work.language).knowing(&program);
            if nodes::place::settle(&mut canvas, &mut program) {
                unsettled = Some(raw);
            }
        }
        let (mut pan, mut zoom) = sight.unwrap_or(([30.0, 30.0], 1.0));
        if home && !program.stacks.is_empty() {
            (pan, zoom) = fitted(ui, &program, (nodes, &bench.net.picked), rest, work.language);
        }
        let at = ui.pointer.at;
        let mut view = View { rest, pan, zoom };
        if ui.over(rest) && ui.pointer.scroll != 0.0 {
            view.scale(at, ui.pointer.scroll);
        }
        ui.draw.fill(rest, 0.0, Theme::ground());
        ui.draw.push_clip(rest);
        dots(ui, rest, [view.pan, [view.zoom; 2]]);
        pane::follow_shelf(&mut bench, &program);
        let mut aimed = None;
        if nodes {
            changed |= bench.work_on_nodes(ui, work, &mut program, (&known, &path), &mut view);
        } else {
            let (edited, found) = bench.work_on_stacks(ui, work, &mut program, (&known, &path), &mut view);
            changed |= edited;
            aimed = found;
        }
        ui.draw.pop_clip();
        let middle = [rest.w * 0.35, rest.h * 0.3];
        let middle = view.inside([rest.x + middle[0], rest.y + middle[1]]);
        let zoom = view.zoom;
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
                    bench.clicked = nodes;
                    work.desk.focused = true;
                }
            }
        }
        if let Some(drag) = &bench.drag {
            let was = ui.draw.lift(true);
            ui.draw.push_clip(ui.screen);
            let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
            let mut canvas = Canvas::new(ui, corner, zoom, work.language).knowing(&program);
            if !nodes {
                let [wide, high] = canvas.extent(&drag.blocks);
                let place = canvas.rect(0.0, 0.0, wide, high);
                canvas.ui.draw.shadow(place, 6.0, 12.0 * zoom);
            }
            if nodes {
                drag.blocks.iter().for_each(|block| {
                    canvas.loose(block);
                });
            } else {
                canvas.chain(&drag.blocks, [0.0; 2], &Ref::new(usize::MAX, 0));
            }
            let kind = drag.blocks.first();
            let kind = kind.map_or(thrust_play_build::blocks::Type::Number, |block| {
                kind_among(block, &canvas.kinds)
            });
            let aimed = aimed.is_some() || bench.landing.is_some();
            let key = aim::advice(&drag.blocks, aimed, over_bin, kind);
            let ink = match (over_bin, aimed) {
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
            if nodes && rest.contains(at) {
                let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
                for block in drag.blocks {
                    bench.drop_on_nodes(&mut program, block, view.inside(corner), at);
                }
            } else if rest.contains(at) {
                let corner = [at[0] - drag.grip[0] * zoom, at[1] - drag.grip[1] * zoom];
                let spot = aimed.map_or_else(|| Spot::Free(view.inside(corner)), |aimed| aimed.spot);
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
            changed |= if nodes {
                bench.follow_nodes(ui, &mut program, &known, (place, told.0, told.1))
            } else {
                bench.follow(&mut program, &known, place, told)
            };
        }
        if let Some(Wish::Save(stack)) = bench.wish {
            bench.wish = None;
            changed |= work.save_block(&mut program, stack);
        }
        if (ui.pressed() || ui.right_pressed()) && !ui.over(rect) && bench.ask.is_none() {
            work.desk.focused = false;
        }
        if work.desk.focused && !ui.is_typing() && !ui.blocked() && bench.ask.is_none() {
            let (edited, asked) = if nodes {
                bench.node_keys(ui, &mut program, &view)
            } else {
                bench.keys(ui, &mut program, middle)
            };
            changed |= edited;
            travel = travel.or(asked);
        }
        bench.sights.insert((path, nodes), (view.pan, view.zoom));
        bench.rest = rest;
    }
    let now = ui.now();
    let moving = bench.drag.is_some();
    if let Some(page) = work.desk.page() {
        if let Some(back) = travel {
            page.travel(back, now);
            bench.chosen = None;
        } else if changed && !moving {
            program.settle();
            page.rewrite(program, now);
        } else {
            page.give_program(unsettled.unwrap_or(program));
        }
    }
    let wish = bench.wish.take();
    work.bench = bench;
    match wish {
        Some(Wish::Open(id)) => work.open_block(id),
        Some(Wish::Make) => work.act(crate::work::Act::NewBlock),
        _ => {}
    }
    if turn {
        work.turn_script(&own);
    }
}
