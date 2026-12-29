use super::ask::{self, Ask, Deed, Want};
use super::canvas::{self, Canvas, What};
use super::nodes::links::{self, Seated};
use super::tree::{self, Ref};
use super::{Bench, Drag, Known, View, aim, deeds, running, tips};
use crate::carry;
use crate::library::Cargo;
use crate::words::blocks as speech;
use crate::work::Work;
use std::path::Path;
use thrust_play_build::blocks::{Program, Slot};
use thrust_ui::{Rect, Theme, Ui, id};

pub fn give(ui: &mut Ui, work: &mut Work, program: &mut Program, place: Rect, slot: (&Ref, usize)) -> bool {
    let known = tree::get(program, slot.0).map(|block| block.slot(slot.1));
    if !matches!(known, Some(Slot::Thing(_) | Slot::Text(_))) {
        return false;
    }
    let Some(Cargo::Thing(id)) = carry::accept(ui, work, place, |cargo| matches!(cargo, Cargo::Thing(_)))
    else {
        return false;
    };
    Bench::fill(program, slot.0, slot.1, &work.reference_to(id, false))
}

impl Bench {
    fn lift(&mut self, program: &mut Program, from: &What, canvas: (&[(Rect, What)], f32), ui: &Ui) {
        let at = match from {
            What::Block(at) | What::Slot(at, _) => at.clone(),
            What::More(_) => return,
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

pub fn follow_shelf(bench: &mut Bench, program: &Program) {
    let known = |at: &Seated| links::get(program, *at).is_some();
    bench.net.picked.retain(known);
    if std::mem::take(&mut bench.clicked)
        && let Some(at) = bench
            .chosen
            .as_ref()
            .and_then(|own| tree::get(program, own)?.seat.at)
    {
        (bench.net.picked, bench.net.room) = (vec![at], true);
    }
    bench.landing = None;
}

fn hover(canvas: &mut Canvas, program: &Program, (place, what): &(Rect, What), work: &Work) {
    let words = match what {
        What::Slot(at, number) => {
            let Some(block) = tree::get(program, at) else {
                return;
            };
            work.t(tips::of_slot(block.slot(*number))).to_owned()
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
                speech::title(work.language, block.is),
                work.t(tips::of_form(block.is.form))
            )
        }
        What::More(_) => work.t("bench.below").to_owned(),
    };
    canvas.ui.tip = Some((*place, words));
}

impl Bench {
    pub(super) fn work_on_stacks(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        program: &mut Program,
        (known, path): (&Known, &Path),
        view: &mut View,
    ) -> (bool, Option<aim::Aimed>) {
        let rest = view.rest;
        let at = ui.pointer.at;
        let (origin, zoom) = (view.origin(), view.zoom);
        let mut changed = false;
        let bench = self;
        if std::mem::take(&mut bench.tidying) {
            let mut canvas = Canvas::new(ui, origin, zoom, work.language).knowing(program);
            deeds::tidy(&mut canvas, program);
            (bench.homing, changed) = (true, true);
        }
        let aimed = bench.drag.as_ref().and_then(|drag| {
            ui.draw.push_clip(Rect::new(rest.x, rest.y, 0.0, 0.0));
            let mut canvas = Canvas::new(ui, origin, zoom, work.language).knowing(program);
            let aimed = aim::find(&mut canvas, program, drag, at);
            ui.draw.pop_clip();
            aimed.filter(|_| rest.contains(at))
        });
        let lit = running(work, path, program);
        let mut canvas = Canvas::new(ui, origin, zoom, work.language).knowing(program);
        canvas.chosen.clone_from(&bench.chosen);
        canvas.running = lit;
        let seen = aimed.as_ref().map_or(&*program, |aimed| &aimed.program);
        canvas.ghost = aimed.as_ref().map(|aimed| aimed.ghost.clone());
        if bench.drag.is_none() {
            canvas.hint = work.t("bench.hollow");
        }
        canvas.stacks(seen);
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
            hover(&mut canvas, program, found, work);
        }
        let hit = found.map(|(_, what)| what.clone());
        if let Some((place, What::Slot(own, number))) = found {
            changed |= give(ui, work, program, *place, (own, *number));
        }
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
        }
        if held.down && ui.travelled() && bench.drag.is_none() {
            match bench.pressed.take() {
                Some(from) => bench.lift(program, &from, (&hits, zoom), ui),
                None if bench.drag.is_none() => {
                    let [x, y] = held.moved;
                    view.pan = [view.pan[0] + x, view.pan[1] + y];
                }
                None => {}
            }
        }
        let over = ui.over(rest);
        if over && (ui.pointer.right || ui.pointer.middle) {
            let [x, y] = ui.movement();
            view.pan = [view.pan[0] + x, view.pan[1] + y];
        }
        if held.clicked && !ui.travelled() {
            match &hit {
                Some(What::Slot(own, number)) => {
                    let block = tree::get(program, own);
                    if let Some((slot, text)) = block
                        .and_then(|block| Some((block.slot(*number), canvas::plain(&block.slots[*number])?)))
                    {
                        let rows = ask::choices(slot, program, known);
                        bench.ask = Some(Ask::fill(
                            [at[0] - 20.0, at[1] + 14.0],
                            (own.clone(), *number),
                            (slot, text),
                            rows,
                            work.language,
                        ));
                    }
                    bench.chosen = Some(own.clone());
                }
                Some(What::Block(own)) => bench.chosen = Some(own.clone()),
                Some(What::More(spot)) => bench.ask = Some(Ask::finder(at, spot.clone(), work.language)),
                None => bench.chosen = None,
            }
        }
        if over && ui.right_clicked() {
            let word = |key| work.t(key);
            let (want, deeds) = match &hit {
                Some(What::Block(own)) => {
                    bench.chosen = Some(own.clone());
                    (Want::Block(own.clone()), ask::deeds_of(program, own, None))
                }
                Some(What::Slot(own, number)) => {
                    bench.chosen = Some(own.clone());
                    let deeds = ask::deeds_of(program, own, Some(*number));
                    (Want::Block(own.clone()), deeds)
                }
                _ => {
                    let mut deeds = vec![Deed::Find];
                    if !bench.copied.is_empty() {
                        deeds.push(Deed::Paste);
                    }
                    deeds.extend([Deed::Tidy, Deed::Home]);
                    (Want::Ground(view.inside(at)), deeds)
                }
            };
            bench.ask = Some(Ask::menu(at, want, &deeds, word));
        }
        (changed, aimed)
    }
}
