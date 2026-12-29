use super::edits::{self};
use super::field::New;
use super::read::{Is, Trail};
use super::show::parent;
use super::tokens::Dialect;
use super::tree::has_block;
use super::{Kinds, Visual};
use crate::blocks::View;
use crate::desk::float::sheet;
use crate::work::Work;
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};

const BUTTON: f32 = 25.0;
const LINE: f32 = 27.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Deed {
    Inside,
    Edit,
    Up,
    Down,
    Delete,
}

impl Visual {
    pub(super) fn offer_kinds(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        above: Trail,
        index: usize,
        plus: usize,
    ) {
        if above.is_empty() {
            let minds = self.sheet.dialect == Dialect::Minds;
            let new = if minds { New::Mind } else { New::Rule };
            return self.begin(ui, work, new, above, index, "");
        }
        let near = self.on_screen(self.plan.pluses[plus].place);
        self.offer_inside(ui, work, above, near);
    }

    pub(super) fn offer_inside(&mut self, ui: &mut Ui, work: &mut Work, above: Trail, near: Rect) {
        let Some(item) = self.sheet.at(&above) else {
            return;
        };
        let count = item.kids.len();
        if item.is == Is::Rule {
            return self.begin(ui, work, New::Condition, above, count, "");
        }
        if item.is == Is::Choose {
            return self.begin(ui, work, New::Want, above, count, "");
        }
        let kinds = [
            New::Deed,
            New::When,
            New::If,
            New::Choose,
            New::Repeat,
            New::Wait,
            New::Use,
        ];
        let mut rows: Vec<_> = kinds.map(|new| (new, above.clone(), count)).into();
        if item.is == Is::When && item.words.len() == 1 {
            rows.push((New::Until, above.clone(), usize::MAX));
        }
        if matches!(item.is, Is::If | Is::ElseIf | Is::Else) {
            let all = self.sheet.siblings(&above);
            let closed = all.last().is_some_and(|last| last.is == Is::Else);
            let fork = parent(&above);
            rows.push((New::ElseIf, fork.clone(), all.len() - usize::from(closed)));
            if !closed {
                rows.push((New::Else, fork, all.len()));
            }
        }
        self.kinds = Some(Kinds {
            near,
            rows,
            place: None,
        });
    }

    pub(super) fn menu(&mut self, ui: &mut Ui, work: &mut Work) {
        let Some(mut kinds) = self.kinds.take() else {
            return;
        };
        if ui.take(Typed::Escape) {
            return;
        }
        let texts: Vec<_> = kinds.rows.iter().map(|(new, ..)| work.t(new.key())).collect();
        let wide = texts.iter().map(|text| ui.draw.width(text, Theme::SIZE));
        let wide = wide.fold(0.0, f32::max) + 96.0;
        let high = kinds.rows.len() as f32 * LINE + 8.0;
        let low = kinds.near.bottom() + 4.0;
        let top = if low + high > ui.screen.h {
            (kinds.near.y - high - 4.0).max(4.0)
        } else {
            low
        };
        let left = kinds.near.x.min(ui.screen.w - wide - 6.0).max(6.0);
        let place = Rect::new(left, top, wide, high);
        let was = ui.draw.lift(true);
        sheet(ui, place);
        let mut rest = place.inset(4.0, 4.0);
        let mut taken = None;
        for (index, text) in texts.into_iter().enumerate() {
            let mut row = rest.take_top(LINE);
            let held = ui.touch(id(("visual-kind", index)), row);
            if held.over {
                ui.draw.fill(row, 4.0, with_alpha(Theme::accent(), 60));
            }
            let word = row.take_left(76.0).inset(10.0, 0.0);
            let ink = super::paint::ink_of(match kinds.rows[index].0 {
                New::When | New::Until => Is::When,
                New::If | New::ElseIf | New::Else => Is::If,
                New::Choose => Is::Choose,
                New::Repeat => Is::Repeat,
                New::Use => Is::Use,
                _ => Is::Deed,
            });
            ui.draw
                .label(word, kinds.rows[index].0.word(), Theme::SMALL, ink, 0.0);
            ui.draw.label(row, text, Theme::SIZE, Theme::text(), 0.0);
            if held.clicked {
                taken = Some(index);
            }
        }
        ui.draw.pop_clip();
        ui.draw.lift(was);
        let fresh = kinds.place.is_none();
        kinds.place = Some(place);
        if let Some(index) = taken {
            let (new, above, at) = kinds.rows.swap_remove(index);
            self.begin(ui, work, new, above, at, "");
        } else if fresh || !ui.pressed() || place.contains(ui.pointer.at) {
            self.kinds = Some(kinds);
        }
    }

    pub(super) fn deeds(&self) -> Vec<(Deed, Icon, &'static str)> {
        let Some(item) = self.chosen.as_ref().and_then(|own| self.sheet.at(own)) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let inside = has_block(item.is) && item.inside.is_some();
        if inside || item.is == Is::Rule {
            let words = if inside {
                "visual.inside"
            } else {
                "visual.condition"
            };
            found.push((Deed::Inside, Icon::Plus, words));
        }
        if !item.words.is_empty() {
            found.push((Deed::Edit, Icon::Pen, "visual.edit"));
        }
        if self.beside(false).is_some() {
            found.push((Deed::Up, Icon::Up, "visual.up"));
        }
        if self.beside(true).is_some() {
            found.push((Deed::Down, Icon::Down, "visual.down"));
        }
        found.push((Deed::Delete, Icon::Trash, "visual.delete"));
        found
    }

    pub(super) fn beside(&self, down: bool) -> Option<usize> {
        let trail = self.chosen.as_ref()?;
        let index = *trail.last()?;
        let all = self.sheet.siblings(trail);
        let own = all.get(index)?;
        let step = |at: usize| {
            if down {
                Some(at + 1).filter(|next| *next < all.len())
            } else {
                at.checked_sub(1)
            }
        };
        if own.is == Is::Rule {
            let name = self.sheet.relation(own);
            let mut next = step(index)?;
            while self.sheet.relation(&all[next]) != name {
                next = step(next)?;
            }
            return Some(next);
        }
        let next = step(index)?;
        (own.is != Is::Else && all[next].is != Is::Else).then_some(next)
    }

    pub(super) fn strip_place(&self, view: &View) -> Option<Rect> {
        let chosen = self.chosen.as_ref()?;
        let node = self.plan.nodes.iter().find(|node| node.trail == *chosen)?;
        let wide = self.deeds().len() as f32 * (BUTTON + 2.0) + 6.0;
        let own = self.on_screen(node.place);
        let left = if self.plan.groups.is_empty() {
            own.x
        } else {
            own.right() - wide
        };
        let above = own.y - BUTTON - 10.0;
        let top = if above < view.rest.y {
            own.bottom() + 4.0
        } else {
            above
        };
        let seen = view.rest.overlap(&own).h > 0.0;
        seen.then(|| Rect::new(left, top, wide, BUTTON + 6.0))
    }

    pub(super) fn strip(&mut self, ui: &mut Ui, work: &mut Work, view: &View) {
        if self.kinds.is_some() {
            return;
        }
        let Some(place) = self.strip_place(view) else {
            return;
        };
        let was = ui.draw.lift(true);
        sheet(ui, place);
        let mut rest = place.inset(3.0, 3.0);
        let mut taken = None;
        for (deed, icon, key) in self.deeds() {
            let own = rest.take_left(BUTTON);
            rest.take_left(2.0);
            if ui.icon_button(("visual-deed", key), own, icon, Tone::Quiet, work.t(key)) {
                taken = Some((deed, own));
            }
        }
        ui.draw.pop_clip();
        ui.draw.lift(was);
        if let Some((deed, near)) = taken {
            self.do_it(ui, work, deed, near);
        }
    }

    pub(super) fn do_it(&mut self, ui: &mut Ui, work: &mut Work, deed: Deed, near: Rect) {
        let Some(trail) = self.chosen.clone() else {
            return;
        };
        let now = ui.now();
        match deed {
            Deed::Inside => self.offer_inside(ui, work, trail, near),
            Deed::Edit => self.write(ui, &trail, 0),
            Deed::Up | Deed::Down => {
                if let Some(next) = self.beside(deed == Deed::Down) {
                    let done = edits::swap(&self.sheet, &trail, next);
                    self.try_on(work, done, now);
                }
            }
            Deed::Delete => {
                let done = edits::delete(&self.sheet, &trail);
                self.try_on(work, done, now);
            }
        }
    }
}
