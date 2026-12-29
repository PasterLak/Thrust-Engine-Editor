use super::plan::{FIELD, Link, Maker, NOTE, Plus, ROW, Row, SMALL};
use super::read::{Is, Item, Trail};
use super::{New, Target};
use thrust_ui::Rect;

const ROOM: f32 = 340.0;
const LABEL: f32 = 54.0;
const BARE: f32 = 26.0;
const PAD: [f32; 2] = [12.0, 7.0];
const ACROSS: f32 = 56.0;
const TRUNK: f32 = 30.0;
const HEAD: f32 = 16.0;
const BETWEEN: f32 = 14.0;
const TIGHT: f32 = 9.0;
const NARROWEST: f32 = 74.0;

pub fn label(is: Is) -> &'static str {
    match is {
        Is::Mind => "mind",
        Is::When => "when",
        Is::If => "if",
        Is::ElseIf => "else if",
        Is::Else => "else",
        Is::Repeat => "repeat",
        Is::Choose => "choose",
        Is::Want => "want",
        Is::Use => "use",
        _ => "",
    }
}

pub fn has_block(is: Is) -> bool {
    !matches!(
        is,
        Is::Deed
            | Is::Wait
            | Is::Use
            | Is::Broken
            | Is::Fork
            | Is::Rule
            | Is::Holds
            | Is::Fails
            | Is::Compares
    )
}

fn left_of(is: Is) -> f32 {
    if label(is).is_empty() { BARE } else { LABEL }
}

impl Maker<'_> {
    pub fn tree(&mut self) {
        let mut y = 0.0;
        for index in 0..self.sheet.items.len() {
            y = self.branch(vec![index], [0.0, y], 0.0) + 40.0;
        }
        let count = self.sheet.items.len();
        if self.adds_at(&[], count) {
            self.plan.field = Some(Rect::new(0.0, y, FIELD[0], FIELD[1]));
        } else {
            self.plan.pluses.push(Plus {
                above: Vec::new(),
                index: count,
                place: Rect::new(0.0, y, 150.0, 28.0),
                words: Some("visual.add.mind"),
            });
        }
        let ends = self.plan.nodes.iter().map(|node| node.place.right());
        self.plan.size = [ends.fold(0.0, f32::max), y + 28.0];
    }

    fn rows(&mut self, item: &Item, trail: &[usize]) -> Vec<Row> {
        let names = [label(item.is), "until"];
        let mut rows: Vec<Row> = (0..item.words.len())
            .map(|slot| self.row(item, trail, slot, names[slot.min(1)], ROOM))
            .collect();
        if rows.is_empty() {
            rows.push(Row {
                slot: usize::MAX,
                label: names[0],
                place: Rect::new(0.0, 0.0, 0.0, ROW),
                lines: Vec::new(),
                open: false,
            });
        }
        if matches!(self.open, Some(Target::Add { above, new: New::Until, .. }) if above == trail) {
            rows.push(Row {
                slot: usize::MAX,
                label: "until",
                place: Rect::new(0.0, 0.0, FIELD[0], FIELD[1]),
                lines: Vec::new(),
                open: true,
            });
        }
        rows
    }

    fn natural(&mut self, item: &Item, trail: &[usize]) -> f32 {
        let rows = self.rows(item, trail);
        let wide = rows.iter().map(|row| row.place.w).fold(0.0, f32::max);
        (wide + left_of(item.is) + PAD[0]).max(NARROWEST)
    }

    fn branch(&mut self, trail: Trail, [x, mut y]: [f32; 2], least: f32) -> f32 {
        let sheet = self.sheet;
        let Some(item) = sheet.at(&trail) else {
            return y;
        };
        if item.is == Is::Fork {
            return self.fork(item, &trail, [x, y], least);
        }
        let note = self.note(item);
        if !note.is_empty() && !matches!(item.is, Is::Else | Is::ElseIf) {
            let lines = self.folded(&note, ROOM + LABEL, SMALL);
            for (index, line) in lines.into_iter().take(3).enumerate() {
                let place = Rect::new(x + 2.0, y, ROOM + LABEL, NOTE);
                let more = if index == 2 { " …" } else { "" };
                self.plan.notes.push((place, format!("{line}{more}")));
                y += NOTE;
            }
            y += 3.0;
        }
        let wide = self.natural(item, &trail).max(least);
        let mut rows = self.rows(item, &trail);
        let mut below = y + PAD[1];
        for row in &mut rows {
            (row.place.x, row.place.y) = (x + left_of(item.is), below);
            below += row.place.h + 2.0;
            if row.open {
                self.plan.field = Some(row.place);
            }
        }
        let place = Rect::new(x, y, wide, below - 2.0 + PAD[1] - y);
        let mut node = self.node(item, trail.clone(), place, rows);
        let mut bottom = place.bottom();
        if let Some((lines, severe)) = self.fault(item, &trail, wide.max(200.0)) {
            let own = Rect::new(x + 2.0, bottom + 2.0, wide.max(200.0), lines.len() as f32 * NOTE);
            bottom = own.bottom();
            node.wrong = Some((own, lines, severe));
        }
        self.plan.nodes.push(node);
        if !has_block(item.is) || item.inside.is_none() {
            return bottom;
        }
        bottom.max(self.block(item, &trail, [x + wide, y]))
    }

    fn fork(&mut self, item: &Item, trail: &[usize], [x, mut y]: [f32; 2], least: f32) -> f32 {
        let arms: Vec<Trail> = (0..item.kids.len()).map(|arm| [trail, &[arm]].concat()).collect();
        let widths = item.kids.iter().zip(&arms);
        let widths: Vec<f32> = widths.map(|(arm, trail)| self.natural(arm, trail)).collect();
        let wide = widths.into_iter().fold(least, f32::max);
        for (index, arm) in arms.into_iter().enumerate() {
            if index > 0 {
                y += 6.0;
            }
            y = self.branch(arm, [x, y], wide);
            if self.adds_at(trail, index + 1) {
                self.plan.field = Some(Rect::new(x + LABEL, y + 6.0, FIELD[0], FIELD[1]));
                y += 6.0 + FIELD[1];
            }
        }
        y
    }

    fn block(&mut self, item: &Item, trail: &[usize], [right, top]: [f32; 2]) -> f32 {
        let (x, mut y) = (right + ACROSS, top);
        let is_branch = |kid: &Item| matches!(kid.is, Is::When | Is::Want);
        let least = item.kids.iter().enumerate().filter(|(_, kid)| is_branch(kid));
        let least: Vec<Trail> = least.map(|(index, _)| [trail, &[index]].concat()).collect();
        let sheet = self.sheet;
        let least = least.into_iter().filter_map(|own| {
            let kid = sheet.at(&own)?;
            Some(self.natural(kid, &own))
        });
        let least = least.fold(0.0, f32::max);
        let many = item.kids.iter().filter(|kid| kid.is == Is::When).count();
        let (mut number, mut before) = (0, None::<(bool, f32)>);
        let mut told = many == 0;
        for index in 0..=item.kids.len() {
            if self.adds_at(trail, index) {
                self.plan.field = Some(Rect::new(x, y, FIELD[0], FIELD[1]));
                y += FIELD[1] + BETWEEN;
            }
            let Some(kid) = item.kids.get(index) else {
                break;
            };
            let branch = is_branch(kid);
            if !branch && !told {
                told = true;
                y += 2.0;
                let place = Rect::new(x + 2.0, y, ROOM, NOTE);
                self.plan.captions.push((place, "visual.otherwise"));
                y += NOTE + 3.0;
            }
            let first = self.plan.nodes.len();
            let bottom = self.branch(
                [trail, &[index]].concat(),
                [x, y],
                if branch { least } else { 0.0 },
            );
            let Some(node) = self.plan.nodes.get_mut(first) else {
                continue;
            };
            let head = node.place.y + HEAD;
            if kid.is == Is::When && many > 1 {
                number += 1;
                node.number = Some(number);
            }
            let path = match before {
                Some((false, above)) if !branch => vec![[x + 14.0, above], [x + 14.0, node.place.y]],
                _ => {
                    let trunk = right + TRUNK;
                    vec![[right, top + HEAD], [trunk, top + HEAD], [trunk, head], [x, head]]
                }
            };
            self.plan.links.push(Link { to: first, path });
            let own = self.plan.nodes[first].place.bottom();
            before = Some((branch, own.max(if kid.is == Is::Fork { bottom } else { own })));
            let next = item.kids.get(index + 1).is_some_and(is_branch);
            y = bottom + if branch || next { BETWEEN } else { TIGHT };
        }
        let wide = matches!(item.is, Is::Mind | Is::Choose);
        if item.kids.is_empty() || wide {
            let words = match item.is {
                Is::Choose => Some("visual.add.want"),
                Is::Mind => Some("visual.add.branch"),
                _ => None,
            };
            let place = Rect::new(x, y + 2.0, if words.is_some() { 150.0 } else { 34.0 }, 26.0);
            if !self.adds_at(trail, item.kids.len()) {
                self.plan.pluses.push(Plus {
                    above: trail.to_vec(),
                    index: item.kids.len(),
                    place,
                    words,
                });
                y = place.bottom();
            }
        }
        y
    }
}
