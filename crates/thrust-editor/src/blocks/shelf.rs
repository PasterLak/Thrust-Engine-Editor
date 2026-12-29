use super::canvas::{Canvas, ink_of, plain};
use super::nodes::tall;
use super::stacks::{ELSE, EMPTY, FOOT};
use super::tips;
use super::tree::{Ref, free_block, free_name, lists, rename};
use super::{Bench, Known, Look, Wish, ask};
use crate::words::{Language, blocks as speech, find};
use thrust_play_build::blocks::{
    Block, Fill, Form, Group, Program, Slot, Type, Variable, all as all_kinds, inputs_of, packs,
};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};

pub const STRIP: f32 = 66.0;
pub const LIST: f32 = 326.0;
const HEAD: f32 = 32.0;
const ROW: f32 = 45.0;
const SMALL: f32 = 0.94;
const VARIABLE: f32 = 70.0;

enum Line {
    Head(Group),
    Block(Block),
    Add,
    Make,
    Variable(usize),
}

impl Line {
    fn high(&self, nodes: bool) -> f32 {
        match self {
            Self::Head(_) => HEAD,
            Self::Block(block) if nodes => tall(block) * SMALL + 14.0,
            Self::Block(block) => match block.is.form {
                Form::Wrap(arms) => {
                    let more = arms.len() as f32 * (EMPTY + ELSE) - ELSE + FOOT;
                    ROW + more * SMALL
                }
                Form::Event => ROW + 11.0,
                Form::Value(_) => ROW - 6.0,
                _ => ROW,
            },
            Self::Add | Self::Make => 38.0,
            Self::Variable(_) => VARIABLE,
        }
    }
}

pub fn fresh(kind: &'static thrust_play_build::blocks::Kind, program: &Program, known: &Known) -> Block {
    let mut block = Block::new(kind);
    for (slot, fill) in kind.slots.iter().zip(&mut block.slots) {
        let first = match slot {
            Slot::Thing("") => known.things.first(),
            Slot::Picture => known.pictures.first(),
            Slot::Sound => known.sounds.first(),
            Slot::Scene => known.scenes.first(),
            Slot::Variable => program.variables.first().map(|variable| &variable.name),
            Slot::List => lists(program).next().map(|variable| &variable.name),
            _ => None,
        };
        if let Some(first) = first {
            *fill = Fill::Plain(first.clone());
        }
    }
    let heads = program.stacks.iter().filter_map(|stack| stack.blocks.first());
    match kind.id {
        "define" => block.slots[0] = Fill::Plain(free_block(program, "dance")),
        "do" => {
            if let Some(head) = heads.into_iter().find(|head| head.is.id == "define") {
                block.slots[0] = head.slots[0].clone();
                if let Some(text) = plain(&head.slots[1]) {
                    block.names = inputs_of(text);
                    let empty = Fill::Plain("0".into());
                    block.slots.resize(1 + block.names.len(), empty);
                }
            }
        }
        "given" => {
            if let Some(name) = ask::choices(Slot::Input, program, known).into_iter().next() {
                block.slots[0] = Fill::Plain(name);
            }
        }
        _ => {}
    }
    block
}

pub fn ensure_variable(program: &mut Program, block: &mut Block) {
    for (slot, fill) in block.kinds().zip(&mut block.slots) {
        if *fill != Fill::Plain(String::new()) {
            continue;
        }
        if matches!(slot, Slot::List) {
            if lists(program).next().is_none() {
                program.variables.push(Variable {
                    name: free_name(program, "list"),
                    kind: Type::List,
                    start: String::new(),
                    shared: false,
                });
            }
            let first = lists(program).next().map(|known| known.name.clone());
            *fill = Fill::Plain(first.unwrap_or_default());
        }
        if matches!(slot, Slot::Variable) {
            if program.variables.is_empty() {
                program.variables.push(blank(program));
            }
            *fill = Fill::Plain(program.variables[0].name.clone());
        }
    }
}

pub fn title(language: Language, group: Group) -> &'static str {
    find(language, about(group)).map_or(group.title(), |words| words.split(':').next().unwrap_or(words))
}

fn about(group: Group) -> &'static str {
    match group {
        Group::Events => "shelf.events",
        Group::Motion => "shelf.motion",
        Group::Physics => "shelf.physics",
        Group::Looks => "shelf.looks",
        Group::Sound => "shelf.sound",
        Group::Control => "shelf.control",
        Group::Sensing => "shelf.sensing",
        Group::Math => "shelf.math",
        Group::Data => "shelf.data",
        Group::Rules => "shelf.rules",
        Group::Own => "shelf.own",
    }
}

fn blank(program: &Program) -> Variable {
    Variable {
        name: free_name(program, "score"),
        kind: Type::Number,
        start: "0".into(),
        shared: false,
    }
}

fn lines(program: &Program, known: &Known, wanted: &str, language: Language) -> Vec<Line> {
    let mut all = Vec::new();
    for group in Group::ALL {
        let kinds = all_kinds().filter(|kind| kind.group == group);
        let fits = kinds.filter(|kind| speech::fits(language, kind, wanted));
        let mut fits: Vec<_> = fits.collect();
        fits.sort_by_key(|kind| !kind.id.starts_with(packs::MARK));
        let blocks: Vec<_> = fits
            .into_iter()
            .map(|kind| Line::Block(fresh(kind, program, known)))
            .collect();
        if blocks.is_empty() {
            continue;
        }
        all.push(Line::Head(group));
        if group == Group::Data && wanted.is_empty() {
            all.push(Line::Add);
            all.extend((0..program.variables.len()).map(Line::Variable));
        }
        if group == Group::Own && wanted.is_empty() {
            all.push(Line::Make);
        }
        all.extend(blocks);
    }
    all
}

fn variable(ui: &mut Ui, program: &mut Program, index: usize, place: Rect, language: Language) -> bool {
    let t = |key: &'static str| find(language, key).unwrap_or(key);
    let own = program.variables[index].clone();
    ui.draw.fill(place, 6.0, with_alpha(ink_of(Group::Data), 50));
    let mut rest = place.inset(6.0, 5.0);
    let mut line = rest.take_top(27.0);
    rest.take_top(5.0);
    let mut changed = false;
    if ui.icon_button(
        ("var-trash", index),
        line.take_right(26.0),
        Icon::Trash,
        Tone::Quiet,
        t("act.delete"),
    ) {
        program.variables.remove(index);
        return true;
    }
    let tone = if own.shared { Tone::Main } else { Tone::Quiet };
    if ui.icon_button(
        ("var-all", index),
        line.take_right(26.0),
        Icon::Globe,
        tone,
        t("blocks.shared"),
    ) {
        program.variables[index].shared = !own.shared;
        changed = true;
    }
    line.take_right(4.0);
    if let Some(name) = ui.text_field(("var-name", index), line, &own.name, "") {
        changed |= rename(program, &own.name, &name);
    }
    let kinds = [Type::Number, Type::Text, Type::Flag, Type::List];
    if ui.button(
        ("var-kind", index),
        rest.take_left(92.0),
        speech::kind(language, own.kind),
        Tone::Plain,
    ) {
        let now = kinds.iter().position(|kind| *kind == own.kind).unwrap_or(0);
        let next = kinds[(now + 1) % kinds.len()];
        program.variables[index].kind = next;
        let start = match next {
            Type::Number => "0",
            Type::Text | Type::List => "",
            Type::Flag => "no",
        };
        start.clone_into(&mut program.variables[index].start);
        return true;
    }
    rest.take_left(5.0);
    if own.kind == Type::Flag {
        let on = own.start == "yes";
        if ui.toggle(("var-start", index), rest, on) {
            program.variables[index].start = if on { "no" } else { "yes" }.into();
            changed = true;
        }
        return changed;
    }
    let hint = t(if own.kind == Type::List {
        "blocks.items"
    } else {
        "blocks.start"
    });
    if let Some(start) = ui.text_field(("var-start", index), rest, &own.start, hint) {
        program.variables[index].start = start;
        changed = true;
    }
    changed
}

impl Bench {
    pub(super) fn shelf(
        &mut self,
        ui: &mut Ui,
        program: &mut Program,
        known: &Known,
        (mut strip, list): (Rect, Option<Rect>),
        language: Language,
    ) -> (bool, Option<(Block, [f32; 2], bool)>) {
        ui.draw.fill(strip, 0.0, Theme::ground());
        let edge = Rect::new(strip.right() - 1.0, strip.y, 1.0, strip.h);
        ui.draw.fill(edge, 0.0, Theme::edge());
        let nodes = self.look == Look::Nodes;
        let mut all = lines(program, known, &self.wanted, language);
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        let seen = ui.scrolled("bench-shelf") + 4.0;
        let mut top = 0.0;
        let mut now = None;
        for line in &all {
            if let Line::Head(group) = line
                && top <= seen
            {
                now = Some(*group);
            }
            top += line.high(nodes);
        }
        strip.take_top(4.0);
        let high = (strip.h / Group::ALL.len() as f32).clamp(30.0, 46.0);
        for group in Group::ALL {
            let place = strip.take_top(high);
            let held = ui.touch(id(("bench-group", group.title())), place);
            if held.over {
                ui.draw.fill(place.inset(3.0, 1.0), 6.0, Theme::raised());
            }
            let [x, y] = place.center();
            ui.draw.dot([x, y - 8.0], 8.0, ink_of(group));
            let name = Rect::new(place.x, y + 3.0, place.w, 14.0);
            let own = now == Some(group);
            if own {
                ui.draw.fill(
                    Rect::new(place.x, place.y + 4.0, 3.0, high - 8.0),
                    1.5,
                    ink_of(group),
                );
            }
            let ink = if own { Theme::text() } else { Theme::soft() };
            ui.draw.label(name, title(language, group), 11.0, ink, 0.5);
            ui.tooltip(held, place, t(about(group)));
            if held.clicked {
                if !all
                    .iter()
                    .any(|line| matches!(line, Line::Head(own) if *own == group))
                {
                    ui.stop_typing();
                    self.wanted.clear();
                    all = lines(program, known, "", language);
                }
                let before = all
                    .iter()
                    .take_while(|line| !matches!(line, Line::Head(own) if *own == group));
                let top: f32 = before.map(|line| line.high(nodes)).sum();
                ui.scroll_to("bench-shelf", top);
                self.flyout = now != Some(group) || list.is_none();
            }
        }
        let Some(mut rest) = list else {
            return (false, None);
        };
        let rect = rest;
        ui.draw.fill(rect, 0.0, Theme::panel());
        let mut head = rest.take_top(38.0).inset(6.0, 5.0);
        let mark = head.take_left(20.0);
        ui.icon(Icon::Search, mark.center(), 12.0, Theme::soft());
        let hint = find(language, "blocks.find").unwrap_or_default();
        if ui.typed_in("bench-find").is_some() {
            ui.live_field("bench-find", head, hint);
            self.wanted = ui.typed_in("bench-find").unwrap_or_default().to_owned();
            if ui.take(thrust_ui::Typed::Escape) || (ui.pressed() && !head.contains(ui.pointer.at)) {
                ui.stop_typing();
            }
        } else {
            ui.text_field("bench-find", head, &self.wanted, hint);
        }
        let content: f32 = all.iter().map(|line| line.high(nodes)).sum::<f32>() + rest.h - HEAD;
        let offset = ui.scroll("bench-shelf", rest, content);
        ui.draw.push_clip(rest);
        let mut y = rest.y - offset;
        let (mut changed, mut taken) = (false, None);
        for line in &all {
            let high = line.high(nodes);
            let place = Rect::new(rest.x + 8.0, y, rest.w - 16.0, high);
            y += high;
            if place.bottom() < rest.y || place.y > rest.bottom() {
                continue;
            }
            match line {
                Line::Head(group) => {
                    ui.draw
                        .label(place, title(language, *group), Theme::SMALL, Theme::soft(), 0.0)
                }
                Line::Add => {
                    let button = Rect::new(place.x, place.y + 2.0, place.w, 30.0);
                    let title = find(language, "blocks.variable").unwrap_or_default();
                    if ui.sign_button("var-add", button, Icon::Plus, title, Tone::Plain) {
                        program.variables.push(blank(program));
                        changed = true;
                    }
                }
                Line::Make => {
                    let button = Rect::new(place.x, place.y + 2.0, place.w, 30.0);
                    if ui.sign_button("block-new", button, Icon::Code, t("block.new"), Tone::Plain) {
                        self.wish = Some(Wish::Make);
                    }
                }
                Line::Variable(index) if *index < program.variables.len() => {
                    let place = Rect::new(place.x, place.y, place.w, high - 6.0);
                    changed |= variable(ui, program, *index, place, language);
                }
                Line::Variable(_) => {}
                Line::Block(block) => {
                    let own = id(("bench-shelf-block", block.is.id));
                    let held = ui.touch(own, place);
                    let corner = [place.x + if nodes { 6.0 } else { 0.0 }, place.y + 3.0];
                    if held.over {
                        let glow = with_alpha(Theme::text(), 16);
                        ui.draw.fill(place.inset(-4.0, 0.0), 6.0, glow);
                    }
                    let mut canvas = Canvas::new(ui, corner, SMALL, language).knowing(program);
                    canvas.ground = Theme::panel();
                    if nodes {
                        canvas.loose(block);
                    } else {
                        canvas.block(block, [0.0, 0.0], &Ref::new(0, 0));
                    }
                    let tip = format!(
                        "{}\n{}\n{}",
                        speech::title(language, block.is),
                        t(tips::of_form(block.is.form)),
                        t("bench.take")
                    );
                    ui.tooltip(held, place, &tip);
                    let [x, y] = ui.pressed_place();
                    let grip = [x - corner[0], y - corner[1]];
                    if held.down && ui.travelled() && self.drag.is_none() {
                        taken = Some((block.clone(), grip, true));
                    } else if held.clicked && !ui.travelled() {
                        taken = Some((block.clone(), grip, false));
                    }
                }
            }
        }
        ui.draw.pop_clip();
        ui.draw.fill(
            Rect::new(rect.right() - 1.0, rect.y, 1.0, rect.h),
            0.0,
            Theme::edge(),
        );
        (changed, taken)
    }
}
