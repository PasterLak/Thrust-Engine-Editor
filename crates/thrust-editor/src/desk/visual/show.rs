use super::field::{Known, Said};
use super::paint::{Marks, Pen};
use super::plan::{Maker, Plan, Told};
use super::read::{Is, Sheet, Trail};
use super::tokens::Dialect;
use super::{Hit, Visual, dialect_of};
use crate::blocks::View;
use crate::blocks::frame::dots;
use crate::checks::bridges::read::Kind;
use crate::desk::deeds::short;
use crate::desk::think::same;
use crate::work::Work;
use thrust_ui::{Rect, Theme, Ui, id};

const LARGEST: usize = 200_000;
const EDGE: f32 = 16.0;

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let mut own = std::mem::take(&mut work.desk.visual);
    own.frame(ui, work, rect);
    work.desk.visual = own;
}

impl Visual {
    fn meet(&mut self, work: &mut Work) -> Option<bool> {
        let page = work.desk.page()?;
        let dialect = dialect_of(page)?;
        if self.path != page.path {
            self.put_aside();
            (self.chosen, self.kinds, self.pressed) = (None, None, None);
            self.path.clone_from(&page.path);
            self.edition = None;
        }
        if self.edition != Some(page.text.edition) {
            self.sheet = Sheet::read(&page.text.text, dialect);
            self.edition = Some(page.text.edition);
            if self
                .field
                .as_ref()
                .is_some_and(|own| !own.target.is_here(&self.sheet))
            {
                self.put_aside();
            }
        }
        if std::mem::take(&mut page.follow) {
            let line = page.text.line_of(page.text.caret);
            let found = (line > 0).then(|| self.sheet.trail_at_line(line)).flatten();
            self.reveal |= found.is_some();
            self.chosen = found.or(self.chosen.take());
        }
        if self
            .chosen
            .as_ref()
            .is_some_and(|own| self.sheet.at(own).is_none())
        {
            self.chosen = None;
        }
        Some(page.locked)
    }

    fn told(&self, work: &Work) -> Vec<Told> {
        let Some(page) = work.desk.pages.get(work.desk.shown) else {
            return Vec::new();
        };
        let own = work.problems.iter().filter(|own| own.line > 0 && page.owns(own));
        own.filter_map(|own| {
            Some(Told {
                trail: self.sheet.trail_at_line(own.line as usize - 1)?,
                text: format!("{} {}", own.text, own.detail).trim().to_owned(),
                severe: own.severe,
            })
        })
        .collect()
    }

    fn lay(&mut self, ui: &mut Ui, work: &Work, wide: f32) {
        let told = self.told(work);
        let faults: Vec<_> = told.iter().map(|own| (&own.trail, &own.text)).collect();
        let kept = self.drafts.iter().filter(|own| self.is_draft_here(own));
        let drafts: Vec<_> = kept
            .filter_map(|own| match &own.target {
                super::Target::Change { trail, slot, .. } => {
                    Some((trail.clone(), *slot, own.text.clone(), own.told))
                }
                super::Target::Add { .. } => None,
            })
            .collect();
        let rules = self.sheet.dialect == Dialect::Rules;
        let open = self.field.as_ref().map(|field| &field.target);
        let look = (
            &self.path,
            self.edition,
            work.language as usize,
            if rules { wide as i32 } else { 0 },
            work.desk.thoughts.round,
            ui.screen.w as i32,
        );
        let key = id((look, faults, &drafts, format!("{open:?}")));
        if key == self.key {
            return;
        }
        self.key = key;
        let page = work.desk.pages.get(work.desk.shown);
        let own = page.and_then(|page| short(&work.desk, page)).unwrap_or_default();
        let deeds = &work.desk.thoughts.deeds;
        let names = deeds.names(&own);
        let is_fact = |name: &str| deeds.bridges.word(&(Kind::Fact, name.to_owned())).is_some();
        let mut maker = Maker {
            ui,
            sheet: &self.sheet,
            names: &names,
            is_fact: &is_fact,
            language: work.language,
            told: &told,
            drafts: &drafts,
            open,
            plan: Plan::default(),
        };
        if rules {
            maker.cards(wide);
        } else {
            maker.tree();
        }
        self.plan = maker.plan;
    }

    fn light(&mut self, work: &Work) {
        let running = work.desk.thoughts.running.as_ref();
        let line = running.filter(|(path, _)| same(path, &self.path));
        let key = line.and_then(|(_, line)| Some((self.edition?, *line)));
        if self.lit.0 == key {
            return;
        }
        let mut found = Vec::new();
        if let Some((_, line)) = key {
            let line = (line as usize).saturating_sub(1);
            let mut trail = self.sheet.trail_at_line(line).unwrap_or_default();
            while let Some(own) = self.sheet.at(&trail) {
                let on_line = |kid: &super::read::Item| self.sheet.line_of(kid.whole[0]) == line;
                let mut kids = own.kids.iter().enumerate().filter(|(_, kid)| on_line(kid));
                match (kids.next(), kids.next()) {
                    (Some((index, kid)), None) => {
                        trail.push(index);
                        if kid.is == Is::Fork {
                            trail.push(0);
                        }
                    }
                    _ => break,
                }
            }
            found = (1..=trail.len()).map(|end| trail[..end].to_vec()).collect();
        }
        self.lit = (key, found);
    }

    fn view(&mut self, ui: &mut Ui, rest: Rect) -> View {
        let [wide, high] = self.plan.size;
        if self.sheet.dialect == Dialect::Rules {
            let path = self.path.clone();
            let name = ("visual", &path);
            if std::mem::take(&mut self.homing) {
                ui.scroll_to(name, 0.0);
            }
            let spot = self.spot();
            if let Some(spot) = spot {
                let now = ui.scrolled(name);
                if spot.y < now || spot.bottom() + 40.0 > now + rest.h {
                    ui.scroll_to(name, (spot.y - rest.h * 0.25).max(0.0));
                }
            }
            let down = ui.scroll(name, rest, high + EDGE);
            let pan = [EDGE, EDGE - down];
            return View { rest, pan, zoom: 1.0 };
        }
        if std::mem::take(&mut self.homing) {
            self.sights.remove(&self.path);
        }
        let known = self.sights.get(&self.path).copied();
        let (pan, zoom) = known.unwrap_or_else(|| home(rest, wide));
        let mut view = View { rest, pan, zoom };
        if let Some(spot) = self.spot() {
            let ends = [[spot.x, spot.right(), rest.w], [spot.y, spot.bottom(), rest.h]];
            for (axis, [low, high, room]) in ends.into_iter().enumerate() {
                let past = (high * zoom + view.pan[axis] - room + 50.0).max(0.0);
                view.pan[axis] -= past;
                view.pan[axis] += (40.0 - low * zoom - view.pan[axis]).max(0.0);
            }
        }
        if ui.over(rest) && ui.pointer.scroll != 0.0 {
            view.scale(ui.pointer.at, ui.pointer.scroll);
        }
        view
    }

    fn spot(&mut self) -> Option<Rect> {
        if !std::mem::take(&mut self.reveal) {
            return None;
        }
        if let Some(name) = &self.target
            && let Some(group) = self.plan.groups.iter().find(|group| group.name == *name)
        {
            return Some(group.place);
        }
        if self.field.is_some() {
            return self.plan.field;
        }
        let chosen = self.chosen.as_ref()?;
        let node = self.plan.nodes.iter().find(|node| node.trail == *chosen)?;
        Some(node.place)
    }

    fn frame(&mut self, ui: &mut Ui, work: &mut Work, rect: Rect) {
        ui.draw.fill(rect, 0.0, Theme::ground());
        let large = work.desk.page().is_none_or(|page| page.text.text.len() > LARGEST);
        if large {
            let words = work.t("visual.large");
            return ui.draw.label(rect, words, Theme::SIZE, Theme::faint(), 0.5);
        }
        let Some(locked) = self.meet(work) else {
            return;
        };
        let mut rest = rect;
        self.kept(ui, work, &mut rest);
        self.lay(ui, work, rest.w - EDGE * 2.0 - 6.0);
        self.light(work);
        let mut view = self.view(ui, rest);
        self.sight = (view.origin(), view.zoom);
        let busy = self.type_on(ui, work, &view);
        ui.draw.push_clip(rest);
        let rules = self.sheet.dialect == Dialect::Rules;
        if !rules {
            dots(ui, rest, [view.pan, [view.zoom; 2]]);
        }
        let covers = ui.covers.len();
        let strip = self
            .strip_place(&view)
            .filter(|_| !locked && self.field.is_none());
        let kinds = self.kinds.as_ref().and_then(|own| own.place);
        let list = self.field.as_ref().and_then(|field| field.reach());
        let field = self
            .plan
            .field
            .filter(|_| self.field.is_some())
            .map(|own| self.on_screen(own));
        ui.covers
            .extend([strip, kinds, list, field].into_iter().flatten());
        let hit = if busy { None } else { self.hit(ui, rest, locked) };
        if !busy {
            self.touch(ui, work, &mut view, (rest, locked), hit.as_ref());
        }
        self.sight = (view.origin(), view.zoom);
        let over = match &hit {
            Some(Hit::Node(trail, _)) => Some(trail.clone()),
            _ => None,
        };
        let link = matches!(hit, Some(Hit::Link(_)))
            .then(|| self.link_under(ui))
            .flatten();
        let say = |key: &'static str| work.t(key);
        let marks = Marks {
            chosen: self.chosen.as_deref(),
            over: over.as_deref(),
            lit: &self.lit.1,
            target: self.target.as_deref(),
            link,
            locked,
            say: &say,
        };
        let mut pen = Pen {
            ui,
            origin: view.origin(),
            zoom: view.zoom,
        };
        pen.paint(&self.plan, &marks);
        ui.covers.truncate(covers);
        if !busy && !locked && self.field.is_none() {
            self.strip(ui, work, &view);
            self.menu(ui, work);
        }
        ui.draw.pop_clip();
        if (ui.pressed() || ui.right_pressed()) && !ui.over(rect) && kinds.is_none() {
            work.desk.focused = false;
        }
        self.keys(ui, work, locked);
        if let Some(back) = self.travel.take()
            && let Some(page) = work.desk.page().filter(|page| !page.locked)
        {
            page.travel(back, ui.now());
            page.follow = false;
        }
        let sight = (view.pan, view.zoom);
        if !rules && sight != home(rest, self.plan.size[0]) {
            self.sights.insert(self.path.clone(), sight);
        }
    }

    pub(super) fn on_screen(&self, own: Rect) -> Rect {
        let ([x, y], zoom) = self.sight;
        Rect::new(x + own.x * zoom, y + own.y * zoom, own.w * zoom, own.h * zoom)
    }

    fn type_on(&mut self, ui: &mut Ui, work: &mut Work, view: &View) -> bool {
        let Some(place) = self.plan.field else {
            return self.field.is_some();
        };
        let place = self.on_screen(place);
        let Some(mut field) = self.field.take() else {
            return false;
        };
        let deeds: Vec<String> = short_names(work);
        let plans: Vec<String> = work.plans.iter().map(|plan| plan.name.clone()).collect();
        let known = Known {
            sheet: &self.sheet,
            words: &work.desk.words,
            deeds: &deeds,
            plans: &plans,
        };
        ui.draw.push_clip(view.rest);
        let hint = work.t("visual.hint");
        let said = field.show(ui, place, &known, hint);
        if let Some(told) = field.told {
            let words = work.t(told);
            let wide = ui.draw.width(words, Theme::SMALL) + 20.0;
            let left = place.x.min(view.rest.right() - wide - 8.0).max(view.rest.x + 4.0);
            let bar = Rect::new(left, place.y - 26.0, wide, 22.0);
            let was = ui.draw.lift(true);
            ui.draw.fill(bar, 5.0, Theme::bad());
            let ink = Theme::on(Theme::bad());
            ui.draw.label(bar.inset(10.0, 0.0), words, Theme::SMALL, ink, 0.0);
            ui.draw.lift(was);
        }
        ui.draw.pop_clip();
        match said {
            Said::Nothing => {
                self.field = Some(field);
                false
            }
            Said::Closed => true,
            Said::Done { text, away } => {
                self.commit(ui, work, field, &text, away);
                true
            }
        }
    }
}

fn home(rest: Rect, wide: f32) -> ([f32; 2], f32) {
    let zoom = ((rest.w - EDGE * 2.0) / wide.max(1.0)).clamp(0.72, 1.0);
    ([EDGE + 4.0, EDGE + 4.0], zoom)
}

fn short_names(work: &Work) -> Vec<String> {
    let page = work.desk.pages.get(work.desk.shown);
    let own = page.and_then(|page| short(&work.desk, page)).unwrap_or_default();
    work.desk.thoughts.deeds.names(&own).into_iter().collect()
}

pub fn parent(trail: &[usize]) -> Trail {
    trail[..trail.len().saturating_sub(1)].to_vec()
}
