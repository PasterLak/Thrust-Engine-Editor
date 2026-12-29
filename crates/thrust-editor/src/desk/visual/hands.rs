use super::edits::{self, Done, Outcome};
use super::field::{Field, New, Target, carry_out};
use super::paint::group_plus;
use super::plan::SIZE;
use super::read::{Is, Trail};
use super::strip::Deed;
use super::tokens::Dialect;
use super::{Draft, Hit, Visual};
use crate::blocks::View;
use crate::checks::bridges::read::Kind;
use crate::desk::IDLE;
use crate::desk::deeds::short;
use crate::work::{Act, Mood, Work};
use thrust_ui::{Cursor, Icon, Rect, Stroke, Theme, Tone, Typed, Ui, id, with_alpha};

fn tip_of(is: Is) -> &'static str {
    match is {
        Is::Mind => "visual.is.mind",
        Is::When => "visual.is.when",
        Is::Fork | Is::If | Is::ElseIf | Is::Else => "visual.is.if",
        Is::Repeat => "visual.is.repeat",
        Is::Choose => "visual.is.choose",
        Is::Want => "visual.is.want",
        Is::Wait => "visual.is.wait",
        Is::Use => "visual.is.use",
        Is::Deed => "visual.is.deed",
        Is::Rule => "visual.is.rule",
        Is::Holds => "visual.is.holds",
        Is::Fails => "visual.is.fails",
        Is::Compares => "visual.is.compares",
        Is::Broken => "visual.wrong.unknown",
    }
}

impl Visual {
    pub(super) fn put_aside(&mut self) {
        let Some(field) = self.field.take() else {
            return;
        };
        let started = match &field.target {
            Target::Change { was, .. } => was.as_str(),
            Target::Add { .. } => "",
        };
        if field.text.trim() != started {
            self.keep(field.target, field.text, field.told.unwrap_or("visual.breaks"));
        }
    }

    fn keep(&mut self, target: Target, text: String, told: &'static str) {
        self.forget(&target);
        self.drafts.push(Draft {
            path: self.path.clone(),
            target,
            text,
            told,
        });
    }

    fn forget(&mut self, target: &Target) {
        let path = &self.path;
        self.drafts
            .retain(|own| own.path != *path || own.target != *target);
    }

    pub(super) fn kept(&mut self, ui: &mut Ui, work: &Work, rest: &mut Rect) {
        let lost = |own: &Draft| own.path == self.path && !self.is_draft_here(own);
        let Some(index) = self.drafts.iter().position(lost) else {
            return;
        };
        let bar = rest.take_bottom(32.0);
        ui.draw.fill(bar, 0.0, with_alpha(Theme::bad(), 40));
        let mut bar = bar.inset(8.0, 3.0);
        let cross = bar.take_right(28.0);
        if ui.icon_button(
            "visual-drop",
            cross,
            Icon::Cross,
            Tone::Quiet,
            work.t("visual.drop"),
        ) {
            self.drafts.remove(index);
            return;
        }
        let words = work.t("visual.again");
        let wide = ui.sign_width(words);
        let again = ui.sign_button(
            "visual-again",
            bar.take_right(wide),
            Icon::Pen,
            words,
            Tone::Plain,
        );
        let draft = &self.drafts[index];
        let text = format!("{}: {}", work.t("visual.kept"), draft.text);
        ui.draw
            .label(bar.inset(6.0, 0.0), &text, Theme::SIZE, Theme::text(), 0.0);
        if again && draft.target.is_here(&self.sheet) {
            let (target, text) = (draft.target.clone(), draft.text.clone());
            self.drafts.remove(index);
            self.field = Some(Field::open(ui, target, &text));
            self.reveal = true;
        }
    }

    pub(super) fn commit(&mut self, ui: &mut Ui, work: &mut Work, mut field: Field, text: &str, away: bool) {
        match carry_out(&self.sheet, &field.target, text) {
            Ok(done) => {
                self.forget(&field.target);
                self.apply(work, done, ui.now());
            }
            Err(told) if away => self.keep(field.target, text.to_owned(), told),
            Err(told) => {
                field = Field::open(ui, field.target, text);
                field.told = Some(told);
                self.field = Some(field);
            }
        }
    }

    pub(super) fn apply(&mut self, work: &mut Work, done: Done, now: f64) {
        let Some(page) = work.desk.page().filter(|page| !page.locked) else {
            return;
        };
        if let Some((span, new)) = edits::smallest(&page.text.text, &done.text) {
            page.text.choose(span);
            page.text.put(&new, now);
            page.touched = now - IDLE * 0.6;
        }
        self.target = None;
        self.chosen = Some(done.trail).filter(|trail| !trail.is_empty());
        self.reveal = true;
    }

    pub(super) fn try_on(&mut self, work: &mut Work, done: Outcome, now: f64) {
        if let Ok(done) = done {
            self.apply(work, done, now);
        }
    }

    pub(super) fn write(&mut self, ui: &mut Ui, trail: &[usize], slot: usize) {
        let Some(target) = Target::change(&self.sheet, trail, slot) else {
            return;
        };
        let known = self
            .drafts
            .iter()
            .find(|own| own.path == self.path && own.target == target);
        let was = match &target {
            Target::Change { was, .. } => was.clone(),
            Target::Add { .. } => String::new(),
        };
        let (text, told) = known.map_or((was, None), |own| (own.text.clone(), Some(own.told)));
        let mut field = Field::open(ui, target, &text);
        field.told = told;
        self.field = Some(field);
        self.chosen = Some(trail.to_vec());
        (self.target, self.reveal) = (None, true);
    }

    pub(super) fn begin(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        new: New,
        above: Trail,
        index: usize,
        kin: &str,
    ) {
        let target = Target::Add {
            above,
            index,
            new,
            kin: kin.to_owned(),
        };
        if new.asks() {
            let start = if kin.is_empty() {
                String::new()
            } else {
                format!("{kin}(")
            };
            self.field = Some(Field::open(ui, target, &start));
            (self.target, self.reveal) = (None, true);
        } else {
            let done = carry_out(&self.sheet, &target, "");
            self.try_on(work, done, ui.now());
        }
    }

    pub(super) fn hit(&self, ui: &Ui, rest: Rect, locked: bool) -> Option<Hit> {
        if !ui.over(rest) {
            return None;
        }
        let over = |own: Rect| ui.over(self.on_screen(own));
        if !locked {
            if let Some(index) = self.plan.pluses.iter().position(|plus| over(plus.place)) {
                return Some(Hit::Plus(index));
            }
            let kin = |group: &super::plan::Group| over(group_plus(group.place));
            if let Some(index) = self.plan.groups.iter().position(kin) {
                return Some(Hit::Kin(index));
            }
        }
        let node = self.plan.nodes.iter().rfind(|node| over(node.place))?;
        if let Some((name, place)) = self.named(node)
            && over(place)
        {
            return Some(Hit::Link(name));
        }
        let at = (ui.pointer.at[1] - self.sight.0[1]) / self.sight.1;
        let row = node.rows.iter().rposition(|row| at >= row.place.y).unwrap_or(0);
        Some(Hit::Node(node.trail.clone(), node.rows[row].slot))
    }

    fn named(&self, node: &super::plan::Node) -> Option<(String, Rect)> {
        let item = self.sheet.at(&node.trail)?;
        if !matches!(item.is, Is::Holds | Is::Fails) {
            return None;
        }
        let name = self.sheet.relation(item)?;
        let row = node.rows.first()?;
        let (text, _, x) = row
            .lines
            .first()?
            .iter()
            .find(|(text, ..)| text.trim_end() == name)?;
        let next = row.lines.first()?.iter().map(|own| own.2).find(|next| next > x);
        let wide = next.map_or(text.chars().count() as f32 * SIZE * 0.55, |next| next - x);
        let place = Rect::new(row.place.x + x, row.place.y, wide, SIZE + 6.0);
        Some((name.to_owned(), place))
    }

    pub(super) fn link_under(&self, ui: &Ui) -> Option<Rect> {
        let nodes = self.plan.nodes.iter().filter_map(|node| self.named(node));
        let mut places = nodes.map(|(_, place)| self.on_screen(place));
        places.find(|place| ui.over(*place))
    }

    pub(super) fn touch(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        view: &mut View,
        (rest, locked): (Rect, bool),
        hit: Option<&Hit>,
    ) {
        let held = ui.touch(id("visual"), rest);
        let tree = self.sheet.dialect == Dialect::Minds;
        if held.started {
            (work.desk.focused, self.kinds) = (true, None);
            self.pressed = hit.cloned();
        }
        let pans = held.down && ui.travelled() || ui.over(rest) && (ui.pointer.right || ui.pointer.middle);
        if pans {
            let moved = ui.movement();
            if tree {
                view.pan = std::array::from_fn(|axis| view.pan[axis] + moved[axis]);
            } else {
                let name = ("visual", &self.path);
                let now = ui.scrolled(name);
                ui.scroll_to(name, (now - moved[1]).max(0.0));
            }
        }
        if let Some(Hit::Node(trail, _)) = hit
            && !ui.pointer.down
            && let Some(item) = self.sheet.at(trail)
            && let Some(node) = self.plan.nodes.iter().find(|node| node.trail == *trail)
        {
            ui.tip = Some((self.on_screen(node.place), work.t(tip_of(item.is)).to_owned()));
        }
        if matches!(hit, Some(Hit::Link(_))) {
            ui.cursor = Cursor::Hand;
        }
        if !held.clicked || ui.travelled() || self.pressed.as_ref() != hit {
            return;
        }
        match hit.cloned() {
            None => (self.chosen, self.target) = (None, None),
            Some(Hit::Link(name)) => self.jump(work, &name),
            Some(Hit::Plus(index)) => {
                let (above, at) = {
                    let plus = &self.plan.pluses[index];
                    (plus.above.clone(), plus.index)
                };
                self.offer_kinds(ui, work, above, at, index);
            }
            Some(Hit::Kin(index)) => {
                let group = &self.plan.groups[index];
                let (name, last) = (group.name.clone(), group.last);
                self.begin(ui, work, New::Rule, Vec::new(), last + 1, &name);
            }
            Some(Hit::Node(trail, slot)) => {
                self.target = None;
                let again = self.chosen.as_ref() == Some(&trail);
                let uses = self.sheet.at(&trail).is_some_and(|own| own.is == Is::Use);
                if uses && held.doubled {
                    self.visit(work, &trail);
                } else if again && !uses && !locked && slot != usize::MAX {
                    self.write(ui, &trail, slot);
                }
                self.chosen = Some(trail);
            }
        }
    }

    fn visit(&mut self, work: &mut Work, trail: &[usize]) {
        let item = self.sheet.at(trail);
        let name = item
            .map(|own| edits::shown(&self.sheet, own, 0))
            .unwrap_or_default();
        let plan = work.plans.iter().find(|plan| plan.name == name);
        match plan.map(|plan| (plan.path.clone(), plan.line)) {
            Some((path, line)) => work.act(Act::OpenFile(path, line)),
            None => work.tell(format!("{}: {name}", work.t("visual.no.mind")), Mood::Bad),
        }
    }

    fn jump(&mut self, work: &mut Work, name: &str) {
        if self.plan.groups.iter().any(|group| group.name == name) {
            (self.target, self.reveal, self.chosen) = (Some(name.to_owned()), true, None);
            return;
        }
        let page = work.desk.pages.get(work.desk.shown);
        let own = page.and_then(|page| short(&work.desk, page)).unwrap_or_default();
        let word = work
            .desk
            .thoughts
            .deeds
            .bridges
            .word(&(Kind::Fact, name.to_owned()));
        let born = word.map_or(&[][..], |word| &word.born);
        let away = || born.iter().filter(|spot| spot.line > 0 && spot.file != own);
        let rule = away().find(|spot| spot.file.ends_with(".rules"));
        match rule.or_else(|| away().next()).cloned() {
            Some(spot) => {
                self.target = Some(name.to_owned());
                work.act(Act::OpenFile(work.project.root.join(&spot.file), spot.line));
            }
            None => work.tell(format!("{name}: {}", work.t("visual.scene")), Mood::Good),
        }
    }

    pub(super) fn keys(&mut self, ui: &mut Ui, work: &mut Work, locked: bool) {
        if !work.desk.focused || ui.is_typing() || ui.blocked() || self.field.is_some() {
            return;
        }
        for stroke in std::mem::take(&mut ui.pointer.typed) {
            let Stroke { typed, modifiers } = stroke;
            let deed = match typed {
                Typed::Shortcut('z') => {
                    self.travel = Some(!modifiers.shift);
                    continue;
                }
                Typed::Shortcut('y') => {
                    self.travel = Some(false);
                    continue;
                }
                Typed::Shortcut('s') => {
                    if let Err(error) = work.desk.save() {
                        work.tell(error.message, Mood::Bad);
                    }
                    continue;
                }
                Typed::Escape => {
                    (self.chosen, self.target) = (None, None);
                    continue;
                }
                Typed::Up | Typed::Down if !modifiers.alt => {
                    self.walk(typed == Typed::Down);
                    continue;
                }
                Typed::Up => Deed::Up,
                Typed::Down => Deed::Down,
                Typed::Enter => Deed::Edit,
                Typed::Delete | Typed::Backspace => Deed::Delete,
                _ => {
                    ui.pointer.typed.push(stroke);
                    continue;
                }
            };
            let can = self.deeds().iter().any(|(own, ..)| *own == deed);
            if !locked && can {
                self.do_it(ui, work, deed, Rect::default());
                break;
            }
        }
    }

    fn walk(&mut self, down: bool) {
        let nodes = &self.plan.nodes;
        let own = nodes
            .iter()
            .position(|node| Some(&node.trail) == self.chosen.as_ref());
        let next = match own {
            Some(own) if down => (own + 1).min(nodes.len().saturating_sub(1)),
            Some(own) => own.saturating_sub(1),
            None => 0,
        };
        if let Some(node) = nodes.get(next) {
            self.chosen = Some(node.trail.clone());
            (self.target, self.reveal) = (None, true);
        }
    }
}
