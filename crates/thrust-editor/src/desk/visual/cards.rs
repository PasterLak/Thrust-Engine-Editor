use super::plan::{FIELD, Group, Maker, NOTE, Plus, SIZE, SMALL};
use super::read::Item;
use thrust_ui::Rect;

const LEAST: f32 = 330.0;
const MOST: f32 = 470.0;
const GAP: f32 = 14.0;
const TITLE: f32 = 34.0;
const PAD: f32 = 10.0;
const LEFT: f32 = 30.0;

struct Kin {
    name: String,
    own: Vec<usize>,
}

impl Maker<'_> {
    fn kin(&self) -> Vec<Kin> {
        let mut found: Vec<Kin> = Vec::new();
        let mut known = std::collections::HashMap::new();
        for (index, item) in self.sheet.items.iter().enumerate() {
            let name = self.sheet.relation(item).unwrap_or("?");
            let place = *known.entry(name).or_insert_with(|| {
                found.push(Kin {
                    name: name.to_owned(),
                    own: Vec::new(),
                });
                found.len() - 1
            });
            found[place].own.push(index);
        }
        found
    }

    fn heading(&self, item: &Item) -> String {
        let bare = |note: [usize; 2]| {
            let own = self.sheet.said(note).trim_start_matches('%');
            own.trim().to_owned()
        };
        let before = self.sheet.first_token(item.whole[0]);
        let from = before
            .checked_sub(1)
            .map_or(0, |last| self.sheet.tokens[last].at[1]);
        let notes = self.sheet.notes.iter();
        let notes = notes.filter(|note| note[0] >= from && note[1] <= item.whole[0]);
        let mine = notes.filter(|note| {
            let start = super::tokens::line_start(&self.sheet.text, note[0]);
            self.sheet.text[start..note[0]].trim().is_empty()
        });
        let (mut whole, mut end) = (String::new(), None);
        for note in mine {
            let far = end.is_some_and(|end| self.sheet.said([end, note[0]]).matches('\n').count() > 1);
            whole.push_str(if far { "\n" } else { " " });
            whole.push_str(&bare(*note));
            end = Some(note[1]);
        }
        whole.trim().to_owned()
    }

    pub fn cards(&mut self, wide: f32) {
        let count = (((wide + GAP) / (LEAST + GAP)) as usize).max(1);
        let own = ((wide - GAP * (count - 1) as f32) / count as f32).min(MOST);
        let mut ends = vec![0.0_f32; count];
        for kin in self.kin() {
            let heading = self.heading(&self.sheet.items[kin.own[0]]);
            if !heading.is_empty() {
                let top = ends.iter().copied().fold(0.0, f32::max);
                let mut y = if top > 0.0 { top + 12.0 } else { 0.0 };
                for (index, part) in heading.split('\n').enumerate() {
                    y += if index > 0 { 8.0 } else { 0.0 };
                    for line in self.folded(part, wide - 8.0, SIZE) {
                        let place = Rect::new(2.0, y, wide - 4.0, NOTE + 3.0);
                        self.plan.bands.push((place, line));
                        y += NOTE + 3.0;
                    }
                }
                ends.fill(y + 8.0);
            }
            let least = ends.iter().copied().fold(f32::MAX, f32::min);
            let column = ends.iter().position(|end| *end <= least + 1.0).unwrap_or(0);
            let x = column as f32 * (own + GAP);
            ends[column] = self.group(kin, [x, ends[column]], own) + GAP;
        }
        let y = ends.iter().copied().fold(0.0, f32::max) + 6.0;
        let count = self.sheet.items.len();
        if self.open_group().is_some_and(str::is_empty) {
            self.plan.field = Some(Rect::new(0.0, y, own, FIELD[1]));
        } else {
            self.plan.pluses.push(Plus {
                above: Vec::new(),
                index: count,
                place: Rect::new(0.0, y, 190.0, 28.0),
                words: Some("visual.add.rule"),
            });
        }
        self.plan.size = [wide, y + 60.0];
    }

    fn open_group(&self) -> Option<&str> {
        match self.open {
            Some(super::Target::Add { above, kin, .. }) if above.is_empty() => Some(kin),
            _ => None,
        }
    }

    fn group(&mut self, kin: Kin, [x, top]: [f32; 2], wide: f32) -> f32 {
        let mut y = top + TITLE;
        let facts = |index: &usize| self.sheet.items[*index].inside.is_none();
        let bare = kin.own.iter().all(facts);
        for index in &kin.own {
            let item = &self.sheet.items[*index];
            if *index != kin.own[0] {
                let heading = self.heading(item);
                for line in self
                    .folded(&heading, wide - 24.0, SMALL)
                    .into_iter()
                    .filter(|line| !line.is_empty())
                {
                    let place = Rect::new(x + PAD, y, wide - PAD * 2.0, NOTE);
                    self.plan.notes.push((place, line));
                    y += NOTE + 2.0;
                }
            }
            y = self.card(*index, [x + 6.0, y], wide - 12.0) + if bare { 3.0 } else { 7.0 };
        }
        let last = kin.own.last().copied().unwrap_or(0);
        if self
            .open_group()
            .is_some_and(|own| own == kin.name && !own.is_empty())
        {
            self.plan.field = Some(Rect::new(x + 6.0, y, wide - 12.0, FIELD[1]));
            y += FIELD[1] + 7.0;
        }
        self.plan.groups.push(Group {
            name: kin.name,
            place: Rect::new(x, top, wide, y - top),
            last,
        });
        y
    }

    fn line(&mut self, item: &Item, trail: Vec<usize>, [x, y]: [f32; 2], wide: f32) -> f32 {
        let head = trail.len() == 1;
        let left = if head { PAD } else { LEFT };
        let mut row = self.row(item, &trail, 0, "", wide - left - PAD);
        let pad = if head { 6.0 } else { 3.0 };
        (row.place.x, row.place.y) = (x + left, y + pad);
        row.place.w = row.place.w.min(wide - left - PAD);
        if row.open {
            row.place.w = wide - left - 6.0;
            self.plan.field = Some(row.place);
        }
        let place = Rect::new(x, y, wide, row.place.h + pad * 2.0);
        let mut node = self.node(item, trail.clone(), place, vec![row]);
        let mut bottom = place.bottom();
        if let Some((lines, severe)) = self.fault(item, &trail, wide - left - PAD) {
            let own = Rect::new(x + left, bottom, wide - left - PAD, lines.len() as f32 * NOTE);
            bottom = own.bottom() + 3.0;
            node.wrong = Some((own, lines, severe));
        }
        self.plan.nodes.push(node);
        bottom
    }

    fn card(&mut self, index: usize, [x, top]: [f32; 2], wide: f32) -> f32 {
        let sheet = self.sheet;
        let item = &sheet.items[index];
        let mut y = self.line(item, vec![index], [x, top], wide);
        if item.inside.is_some() {
            y += 3.0;
        }
        for kid in 0..=item.kids.len() {
            if self.adds_at(&[index], kid) {
                self.plan.field = Some(Rect::new(x + LEFT, y + 2.0, wide - LEFT - 6.0, FIELD[1]));
                y += FIELD[1] + 4.0;
            }
            let Some(own) = item.kids.get(kid) else { break };
            y = self.line(own, vec![index, kid], [x, y], wide);
            if let Some(note) = sheet.note_after(self.after_comma(own.whole[1])) {
                let text = sheet.said(note).trim_start_matches('%').trim().to_owned();
                self.plan
                    .notes
                    .push((Rect::new(x + LEFT, y - 2.0, wide - LEFT - PAD, NOTE), text));
                y += NOTE;
            }
        }
        if let Some(note) = sheet.note_after(item.whole[1]) {
            let text = sheet.said(note).trim_start_matches('%').trim().to_owned();
            self.plan
                .notes
                .push((Rect::new(x + PAD, y - 2.0, wide - PAD * 2.0, NOTE), text));
            y += NOTE;
        }
        if item.inside.is_some() {
            y += 4.0;
        }
        self.plan.cards.push((Rect::new(x, top, wide, y - top), index));
        y
    }

    fn after_comma(&self, at: usize) -> usize {
        let next = self.sheet.tokens.get(self.sheet.first_token(at));
        let comma = next.filter(|token| self.sheet.said(token.at) == ",");
        comma.map_or(at, |token| token.at[1])
    }
}
