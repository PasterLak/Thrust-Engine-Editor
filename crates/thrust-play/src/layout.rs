use crate::{Figure, anchored, part};
use thrust_core::math::{Affine3A, Quat, Vec2, Vec3};
use thrust_reflect::reflect;

const LETTER: f32 = 0.52;
const LINE: f32 = 1.2;
const MARGIN: f32 = 0.2;
const DEEPEST: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}
reflect!(
    enum Side {
        TopLeft,
        Top,
        TopRight,
        Left,
        Center,
        Right,
        BottomLeft,
        Bottom,
        BottomRight,
    }
);

impl Side {
    fn way(self) -> Vec2 {
        let place = self as u32;
        Vec2::new((place % 3) as f32 - 1.0, 1.0 - (place / 3) as f32)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dock {
    pub side: Side,
    pub aside: f32,
    pub rise: f32,
    pub wide: bool,
    pub tall: bool,
}
part!(Dock {
    side: Side::TopLeft,
    aside: 0.4,
    rise: 0.4,
    wide: false,
    tall: false,
});

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Flow {
    Column,
    Row,
    Grid,
}
reflect!(
    enum Flow {
        Column,
        Row,
        Grid,
    }
);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rows {
    pub flow: Flow,
    pub cells: u32,
    pub space: f32,
    pub pad: f32,
    pub fits: bool,
    pub stretch: bool,
    pub shown: u32,
    pub first: u32,
    pub pulls: bool,
}
part!(Rows {
    flow: Flow::Column,
    cells: 3,
    space: 0.2,
    pad: 0.3,
    fits: true,
    stretch: false,
    shown: 0,
    first: 0,
    pulls: false,
});

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub panel: Vec3,
    pub button: Vec3,
    pub words: Vec3,
    pub letters: f32,
    pub square: bool,
}
part!(Style {
    panel: Vec3::new(0.13, 0.14, 0.18),
    button: Vec3::new(1.0, 0.55, 0.25),
    words: Vec3::ONE,
    letters: 1.0,
    square: false,
});

impl Style {
    pub fn dress(&self, figure: Figure, button: bool) -> (Vec3, Figure) {
        let color = if button { self.button } else { self.panel };
        let plain = self.square && figure == Figure::Rounded;
        (color, if plain { Figure::Square } else { figure })
    }
}

pub struct Slot {
    pub id: u32,
    pub parent: Option<usize>,
    pub place: Affine3A,
    pub drawn: bool,
    pub words: Vec2,
    pub align: f32,
    pub fixed: Option<bool>,
    pub hidden: bool,
    pub dock: Option<Dock>,
    pub rows: Option<Rows>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Laid {
    Free,
    Out,
    At(Affine3A, f32),
}

pub fn size_of_words(words: &str, size: f32) -> Vec2 {
    let longest = words.lines().map(|line| line.chars().count()).max().unwrap_or(0);
    let lines = words.lines().count().max(1);
    Vec2::new(longest as f32 * LETTER, lines as f32 * LINE) * size
}

pub fn wrapped(words: &str, wide: f32, width: impl Fn(&str) -> f32) -> String {
    if wide <= 0.0 {
        return words.to_owned();
    }
    let mut out = String::with_capacity(words.len() + 8);
    for (index, line) in words.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let mut own = String::new();
        for word in line.split(' ') {
            let longer = if own.is_empty() {
                word.to_owned()
            } else {
                format!("{own} {word}")
            };
            if own.is_empty() || width(&longer) <= wide {
                own = longer;
            } else {
                out.push_str(&own);
                out.push('\n');
                word.clone_into(&mut own);
            }
        }
        out.push_str(&own);
    }
    out
}

pub fn size_of_text(words: &str, size: f32, wide: f32) -> Vec2 {
    if wide <= 0.0 {
        return size_of_words(words, size);
    }
    let width = |line: &str| line.chars().count() as f32 * LETTER * size;
    let own = size_of_words(&wrapped(words, wide, width), size);
    Vec2::new(wide, own.y)
}

struct Plan<'a> {
    slots: &'a [Slot],
    inner: Vec<Vec<usize>>,
    half: Vec2,
    laid: Vec<Laid>,
}

fn scale_of(place: &Affine3A) -> Vec2 {
    let long = |axis: usize| place.matrix3.col(axis).length();
    Vec2::new(long(0), long(1))
}

impl Rows {
    fn across(&self, count: usize) -> usize {
        match self.flow {
            Flow::Column => 1,
            Flow::Row => count.max(1),
            Flow::Grid => self.cells.max(1) as usize,
        }
    }

    pub fn last(&self, count: usize) -> u32 {
        let lines = count.div_ceil(self.across(count)) as u32;
        if self.shown == 0 {
            0
        } else {
            lines.saturating_sub(self.shown)
        }
    }
}

impl Slot {
    fn is_words(&self) -> bool {
        !self.drawn && self.rows.is_none()
    }
}

struct Lines {
    seen: Vec<(usize, usize, usize)>,
    wide: Vec<f32>,
    high: Vec<f32>,
}

impl Lines {
    fn size(&self, space: f32) -> Vec2 {
        let all = |list: &[f32]| list.iter().sum::<f32>() + space * list.len().saturating_sub(1) as f32;
        Vec2::new(all(&self.wide), all(&self.high))
    }
}

impl Plan<'_> {
    fn order(&self, of: usize) -> Vec<usize> {
        let mut list: Vec<_> = self.inner[of].clone();
        list.retain(|own| !self.slots[*own].hidden);
        let key = |own: usize| {
            let at = self.slots[own].place.translation;
            at.x - at.y * 1000.0
        };
        list.sort_by(|one, two| {
            let ids = (self.slots[*one].id, *one).cmp(&(self.slots[*two].id, *two));
            key(*one).total_cmp(&key(*two)).then(ids)
        });
        list
    }

    fn lines(&self, of: usize, rows: &Rows, depth: usize) -> Lines {
        let list = self.order(of);
        let columns = rows.across(list.len());
        let first = rows.first.min(rows.last(list.len())) as usize;
        let most = if rows.shown == 0 {
            usize::MAX
        } else {
            rows.shown as usize
        };
        let mut lines = Lines {
            seen: Vec::new(),
            wide: Vec::new(),
            high: Vec::new(),
        };
        for (index, own) in list.into_iter().enumerate() {
            let (column, line) = (index % columns, index / columns);
            if line < first || line - first >= most {
                continue;
            }
            let line = line - first;
            let size = self.size(own, depth + 1);
            lines.wide.resize(lines.wide.len().max(column + 1), 0.0);
            lines.high.resize(lines.high.len().max(line + 1), 0.0);
            lines.wide[column] = lines.wide[column].max(size.x);
            lines.high[line] = lines.high[line].max(size.y);
            lines.seen.push((own, column, line));
        }
        lines
    }

    fn size(&self, of: usize, depth: usize) -> Vec2 {
        let slot = &self.slots[of];
        let scale = scale_of(&slot.place);
        match &slot.rows {
            Some(rows) if (rows.fits || !slot.drawn) && depth < DEEPEST => {
                self.lines(of, rows, depth).size(rows.space) + Vec2::splat(rows.pad * 2.0)
            }
            _ if slot.drawn => scale,
            _ => slot.words * scale,
        }
    }

    fn is_fixed(&self, of: usize, depth: usize) -> bool {
        self.slots[of].fixed.unwrap_or_else(|| {
            let first = self.inner[of].first().filter(|_| depth < DEEPEST);
            first.is_none_or(|own| self.is_fixed(*own, depth + 1))
        })
    }

    fn shut(&mut self, of: usize, depth: usize) {
        self.laid[of] = Laid::Out;
        if depth < DEEPEST {
            for own in self.inner[of].clone() {
                self.shut(own, depth + 1);
            }
        }
    }

    fn put(&mut self, of: usize, (middle, size, shrink): (Vec3, Vec2, f32), depth: usize) {
        let slots = self.slots;
        let slot = &slots[of];
        let (scale, turn, _) = slot.place.to_scale_rotation_translation();
        let scale = if slot.drawn { size.extend(scale.z) } else { scale };
        let own = Affine3A::from_scale_rotation_translation(scale * shrink, turn, middle);
        let mut seen = own;
        if slot.is_words() {
            seen.translation.x += slot.align * size.x * 0.5 * shrink;
        }
        self.laid[of] = Laid::At(seen, shrink);
        if depth >= DEEPEST {
            return;
        }
        let Some(rows) = &slot.rows else {
            for child in self.inner[of].clone() {
                self.visit(child, own, Some(shrink), depth + 1);
            }
            return;
        };
        let mut lines = self.lines(of, rows, depth);
        let room = size - Vec2::splat(rows.pad * 2.0);
        if rows.stretch {
            let gaps = rows.space * lines.wide.len().saturating_sub(1) as f32;
            let each = (room.x - gaps) / lines.wide.len().max(1) as f32;
            lines.wide.fill(each.max(0.0));
        }
        let content = lines.size(rows.space);
        let begin = if rows.fits || !slot.drawn {
            Vec2::new(-content.x, content.y) * 0.5
        } else {
            Vec2::new(-room.x, room.y) * 0.5
        };
        for child in self.inner[of].clone() {
            self.shut(child, depth + 1);
        }
        for (child, column, line) in &lines.seen {
            let before = |list: &[f32], place: usize| {
                list[..place].iter().sum::<f32>() + rows.space * place as f32 + list[place] * 0.5
            };
            let away = begin + Vec2::new(before(&lines.wide, *column), -before(&lines.high, *line));
            let mut own = self.size(*child, depth + 1);
            if rows.stretch || slots[*child].is_words() {
                own.x = lines.wide[*column];
            }
            let at = middle + (away * shrink).extend(0.0);
            self.put(*child, (at, own, shrink), depth + 1);
        }
    }

    fn visit(&mut self, of: usize, above: Affine3A, within: Option<f32>, depth: usize) {
        let slots = self.slots;
        let slot = &slots[of];
        let own = above * slot.place;
        let fixed = self.is_fixed(of, 0);
        let dock = slot.dock.as_ref().filter(|_| fixed);
        if dock.is_none() && slot.rows.is_none() {
            if let Some(shrink) = within {
                self.laid[of] = Laid::At(own, shrink);
            }
            if depth < DEEPEST {
                for child in self.inner[of].clone() {
                    self.visit(child, own, within, depth + 1);
                }
            }
            return;
        }
        let mut size = self.size(of, depth);
        let mut middle = Vec3::from(own.translation);
        let mut shrink = within.unwrap_or(1.0);
        if let Some(dock) = dock {
            if dock.wide {
                size.x = (self.half.x - dock.aside).max(0.1) * 2.0;
            }
            if dock.tall {
                size.y = (self.half.y - dock.rise).max(0.1) * 2.0;
            }
        }
        if fixed && within.is_none() {
            let most = (self.half * 2.0 - Vec2::splat(MARGIN)).max(Vec2::splat(0.1));
            let part = most / size.max(Vec2::splat(1e-3));
            if dock.is_none_or(|dock| !dock.wide && !dock.tall) {
                shrink = part.min_element().min(1.0);
            }
            middle.x = anchored(middle.x, self.half.x);
        }
        if let Some(dock) = dock {
            let way = dock.side.way();
            let room = self.half - size * shrink * 0.5 - Vec2::new(dock.aside, dock.rise);
            let pick = |way: f32, room: f32, gap: f32| if way == 0.0 { gap } else { way * room.max(0.0) };
            middle.x = if dock.wide {
                0.0
            } else {
                let gap = if way.x == 0.0 && way.y != 0.0 {
                    0.0
                } else {
                    dock.aside
                };
                pick(way.x, room.x, gap)
            };
            middle.y = if dock.tall {
                0.0
            } else {
                let gap = if way.y == 0.0 && way.x != 0.0 {
                    0.0
                } else {
                    dock.rise
                };
                pick(way.y, room.y, gap)
            };
            if dock.side == Side::Center {
                middle = Vec3::new(0.0, 0.0, middle.z);
            }
        }
        self.put(of, (middle, size, shrink), depth);
    }
}

pub fn lay(slots: &[Slot], half: Vec2) -> Vec<Laid> {
    let mut inner = vec![Vec::new(); slots.len()];
    for (index, slot) in slots.iter().enumerate() {
        if let Some(parent) = slot.parent.filter(|parent| *parent < slots.len()) {
            inner[parent].push(index);
        }
    }
    let mut plan = Plan {
        slots,
        inner,
        half,
        laid: vec![Laid::Free; slots.len()],
    };
    for (index, slot) in slots.iter().enumerate() {
        if slot.parent.is_none() {
            plan.visit(index, Affine3A::IDENTITY, None, 0);
        }
    }
    plan.laid
}

pub fn flat_place(at: Vec2, size: Vec2) -> Affine3A {
    Affine3A::from_scale_rotation_translation(size.extend(1.0), Quat::IDENTITY, at.extend(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: u32, parent: Option<usize>, size: Vec2) -> Slot {
        Slot {
            id,
            parent,
            place: flat_place(Vec2::ZERO, size),
            drawn: true,
            words: Vec2::ZERO,
            align: 0.0,
            fixed: Some(true),
            hidden: false,
            dock: None,
            rows: None,
        }
    }

    fn at(laid: Laid) -> (Vec2, Vec2) {
        match laid {
            Laid::At(own, _) => (own.translation.truncate(), scale_of(&own)),
            other => panic!("{other:?}"),
        }
    }

    const WIDE: Vec2 = Vec2::new(8.888_889, 5.0);

    #[test]
    fn a_panel_grows_around_its_list() {
        let mut slots = vec![slot(1, None, Vec2::ONE)];
        slots[0].rows = Some(Rows::default());
        slots.push(slot(2, Some(0), Vec2::new(4.0, 1.0)));
        slots.push(slot(3, Some(0), Vec2::new(2.0, 1.0)));
        let laid = lay(&slots, WIDE);
        assert!(at(laid[0]).1.distance(Vec2::new(4.6, 2.8)) < 1e-4);
        assert!(at(laid[1]).0.distance(Vec2::new(0.0, 0.6)) < 1e-4);
        assert!(at(laid[2]).0.distance(Vec2::new(0.0, -0.6)) < 1e-4);
        slots[2].place = flat_place(Vec2::new(-1.0, 0.0), Vec2::new(2.0, 1.0));
        assert!(at(lay(&slots, WIDE)[2]).0.y > 0.0);
    }

    #[test]
    fn words_begin_or_end_at_the_edge_of_their_box() {
        let mut slots = vec![slot(1, None, Vec2::ONE)];
        slots[0].rows = Some(Rows::default());
        slots.push(slot(2, Some(0), Vec2::new(6.0, 1.0)));
        slots.push(slot(3, Some(0), Vec2::ONE));
        (slots[2].drawn, slots[2].words) = (false, Vec2::new(2.0, 1.0));
        for (align, x) in [(-1.0, -3.0), (0.0, 0.0), (1.0, 3.0)] {
            slots[2].align = align;
            assert!((at(lay(&slots, WIDE)[2]).0.x - x).abs() < 1e-4);
        }
        let mut alone = slot(1, None, Vec2::ONE);
        (alone.drawn, alone.words, alone.align) = (false, Vec2::new(2.0, 1.0), -1.0);
        alone.dock = Some(Dock::default());
        let own = lay(&[alone], WIDE)[0];
        assert!((at(own).0.x - (0.4 - WIDE.x)).abs() < 1e-4);
    }

    #[test]
    fn a_docked_thing_keeps_its_distance_on_every_screen() {
        let mut slots = vec![slot(1, None, Vec2::new(2.0, 1.0))];
        slots[0].dock = Some(Dock {
            side: Side::BottomRight,
            ..Dock::default()
        });
        for half in [WIDE, Vec2::new(3.0, 5.0), Vec2::new(12.0, 5.0)] {
            let (middle, _) = at(lay(&slots, half)[0]);
            assert!(middle.distance(Vec2::new(half.x - 1.4, -4.1)) < 1e-4);
        }
    }

    #[test]
    fn a_grid_shrinks_on_a_narrow_screen_and_scrolls() {
        let mut slots = vec![slot(1, None, Vec2::ONE)];
        slots[0].rows = Some(Rows {
            flow: Flow::Grid,
            cells: 2,
            shown: 2,
            first: 9,
            ..Rows::default()
        });
        for id in 2..9 {
            slots.push(slot(id, Some(0), Vec2::splat(3.0)));
        }
        let laid = lay(&slots, Vec2::new(2.5, 5.0));
        assert_eq!(laid[1], Laid::Out);
        assert_eq!(laid[4], Laid::Out);
        let (middle, size) = at(laid[7]);
        assert!(size.x < 3.0 && middle.x < 0.0 && middle.y < 0.0);
        let (_, panel) = at(laid[0]);
        assert!(panel.x <= 4.81 && slots[0].rows.as_ref().unwrap().last(7) == 2);
    }

    #[test]
    fn things_without_a_layout_stay_free() {
        let slots = [slot(1, None, Vec2::ONE), slot(2, Some(0), Vec2::ONE)];
        assert_eq!(lay(&slots, WIDE), [Laid::Free, Laid::Free]);
    }
}
