use crate::signs;
use crate::work::{Act, Deed, Work};
use thrust_ui::{Icon, Rect, Theme, Typed, Ui, id, with_alpha};

const ROW: f32 = 28.0;
const GAP: f32 = 9.0;
const PAD: f32 = 5.0;
const LEAST: f32 = 150.0;
const EDGE: f32 = 6.0;
const LAP: f32 = 3.0;

#[derive(Clone)]
pub struct Item {
    pub title: String,
    pub keys: &'static str,
    pub act: Act,
    pub marked: bool,
    pub inner: Vec<Vec<Item>>,
}

pub struct Menu {
    pub at: [f32; 2],
    pub width: f32,
    pub groups: Vec<Vec<Item>>,
    chosen: Option<usize>,
    inner: Option<Box<Menu>>,
}

struct Look {
    pressed: Option<Act>,
    enter: bool,
}

pub fn item(title: impl Into<String>, keys: &'static str, act: Act) -> Item {
    Item {
        title: title.into(),
        keys,
        act,
        marked: false,
        inner: Vec::new(),
    }
}

pub fn nested(title: impl Into<String>, icon: Icon, inner: Vec<Vec<Item>>) -> Item {
    Item {
        inner,
        ..item(title, "", Act::Nested(icon))
    }
}

fn beside(row: Rect, [width, height]: [f32; 2], [wide, high]: [f32; 2]) -> [f32; 2] {
    let right = row.right() + PAD - LAP;
    let left = row.x - PAD + LAP - width;
    let x = if right + width + EDGE <= wide || left < EDGE {
        right.min(wide - width - EDGE).max(EDGE)
    } else {
        left
    };
    [x, (row.y - PAD).min(high - height - EDGE).max(EDGE)]
}

fn heads_for(from: [f32; 2], step: [f32; 2], goal: Rect) -> bool {
    let near = if goal.center()[0] > from[0] {
        goal.x
    } else {
        goal.right()
    };
    let across = near - from[0];
    if step[0] == 0.0 || step[0].signum() != across.signum() {
        return false;
    }
    let high = from[1] + step[1] / step[0] * across;
    (goal.y - ROW..=goal.bottom() + ROW).contains(&high)
}

impl Menu {
    pub fn new(at: [f32; 2], width: f32, groups: Vec<Vec<Item>>) -> Self {
        let groups = groups.into_iter().filter(|group| !group.is_empty()).collect();
        Self {
            at,
            width,
            groups,
            chosen: None,
            inner: None,
        }
    }

    pub fn choices(rect: Rect, choices: Vec<(String, Act, bool)>) -> Self {
        let items = choices.into_iter().map(|(title, act, marked)| Item {
            marked,
            ..item(title, "", act)
        });
        Self::new([rect.x, rect.bottom() + 3.0], rect.w, vec![items.collect()])
    }

    pub fn picked(mut self) -> Self {
        self.chosen = Some(0);
        self
    }

    fn items(&self) -> impl Iterator<Item = &Item> {
        self.groups.iter().flatten()
    }

    fn size(&self) -> [f32; 2] {
        let gaps = self.groups.len().saturating_sub(1) as f32 * GAP;
        let high = self.items().count() as f32 * ROW + gaps + PAD * 2.0;
        [self.width.max(LEAST), high]
    }

    fn place(&self, screen: Rect) -> Rect {
        let [width, height] = self.size();
        let x = self.at[0].min(screen.w - width - EDGE).max(EDGE);
        let y = self.at[1].min(screen.h - height - EDGE).max(EDGE);
        Rect::new(x, y, width, height)
    }

    fn row(&self, place: Rect, wanted: usize) -> Rect {
        let mut rest = place.inset(PAD, PAD);
        let mut index = 0;
        for group in &self.groups {
            if wanted < index + group.len() {
                rest.take_top((wanted - index) as f32 * ROW);
                return rest.take_top(ROW);
            }
            rest.take_top(group.len() as f32 * ROW + GAP);
            index += group.len();
        }
        rest.take_top(ROW)
    }

    fn open(&mut self, screen: Rect) -> bool {
        let Some(index) = self.chosen else { return false };
        let Some(groups) = self.items().nth(index).map(|item| item.inner.clone()) else {
            return false;
        };
        if groups.is_empty() {
            self.inner = None;
            return false;
        }
        let row = self.row(self.place(screen), index);
        let mut inner = Self::new([0.0; 2], self.width.min(250.0), groups);
        inner.at = beside(row, inner.size(), [screen.w, screen.h]);
        self.inner = Some(Box::new(inner));
        true
    }

    fn choose(&mut self, index: usize, screen: Rect) {
        if self.chosen != Some(index) || self.inner.is_none() {
            self.chosen = Some(index);
            self.open(screen);
        }
    }

    fn leads(&self) -> bool {
        self.inner.as_ref().is_none_or(|inner| inner.chosen.is_none())
    }

    fn led(&mut self) -> &mut Self {
        if self.leads() {
            return self;
        }
        match self.inner {
            Some(ref mut inner) => inner.led(),
            None => self,
        }
    }

    fn walk(&mut self, by: usize) {
        let own = self.led();
        let count = own.items().count().max(1);
        let usual = if by == 1 { 0 } else { count - 1 };
        own.chosen = Some(own.chosen.map_or(usual, |chosen| (chosen + by) % count));
        own.inner = None;
    }

    fn back(&mut self) {
        let Some(inner) = &mut self.inner else { return };
        if inner.leads() {
            self.inner = None;
        } else {
            inner.back();
        }
    }

    fn enter(&mut self, screen: Rect) -> bool {
        let own = self.led();
        let opened = own.open(screen);
        if let Some(inner) = own.inner.as_mut().filter(|_| opened) {
            inner.chosen = Some(0);
        }
        opened
    }

    fn holds(&self, at: [f32; 2], screen: Rect) -> bool {
        self.place(screen).contains(at) || self.inner.as_ref().is_some_and(|inner| inner.holds(at, screen))
    }

    fn keys(&mut self, ui: &mut Ui) -> bool {
        let screen = ui.screen;
        let count = self.led().items().count().max(1);
        if ui.take(Typed::Down) {
            self.walk(1);
        }
        if ui.take(Typed::Up) {
            self.walk(count - 1);
        }
        if ui.take(Typed::Left) {
            self.back();
        }
        if ui.take(Typed::Right) {
            self.enter(screen);
        }
        ui.take(Typed::Enter) && !self.enter(screen)
    }

    fn draw(&mut self, ui: &mut Ui, look: &mut Look, depth: usize) {
        let (place, screen) = (self.place(ui.screen), ui.screen);
        let leads = self.leads();
        let goal = self.inner.as_ref().map(|inner| inner.place(screen));
        let covered = goal.is_some_and(|goal| goal.contains(ui.pointer.at));
        ui.draw.shadow(place, 8.0, 14.0);
        ui.draw.fill(place, 8.0, Theme::panel());
        ui.draw.frame(place, 8.0, 1.0, Theme::edge());
        let signed = self.items().any(|item| {
            signs::of_act(&item.act).is_some_and(|icon| icon != Icon::Clock)
                || matches!(item.act, Act::Disk(Deed::Paint(_), _))
        });
        for number in 1..self.groups.len() {
            let before: usize = self.groups[..number].iter().map(Vec::len).sum();
            let row = self.row(place, before);
            let line = Rect::new(row.x + 6.0, row.y - GAP * 0.5, row.w - 12.0, 1.0);
            ui.draw.fill(line, 0.0, Theme::edge());
        }
        let mut over = None;
        for (index, item) in self.items().enumerate() {
            let row = self.row(place, index);
            let mut held = ui.touch(id(("menu", depth, index)), row);
            if covered {
                (held.over, held.clicked) = (false, false);
            }
            if held.over && (ui.movement() != [0.0; 2] || held.clicked) {
                over = Some(index);
            }
            if self.chosen == Some(index) {
                let strong = if leads { 60 } else { 34 };
                ui.draw.fill(row, 5.0, with_alpha(Theme::accent(), strong));
            }
            let entered = leads && look.enter && self.chosen == Some(index);
            if (held.clicked || entered) && item.inner.is_empty() {
                look.pressed = Some(item.act.clone());
            }
            line(ui, item, row, signed);
        }
        let from = ui.pointer.at;
        let passes = |goal: Rect| heads_for(from, ui.movement(), goal);
        if let Some(index) = over.filter(|_| !goal.is_some_and(passes) || ui.released()) {
            self.choose(index, screen);
            if let Some(inner) = &mut self.inner {
                inner.chosen = None;
            }
        }
        if let Some(inner) = &mut self.inner {
            inner.draw(ui, look, depth + 1);
        }
    }
}

fn line(ui: &mut Ui, item: &Item, row: Rect, signed: bool) {
    let mut line = row.inset(9.0, 0.0);
    if !item.inner.is_empty() {
        let mark = line.take_right(12.0);
        ui.icon(Icon::Right, mark.center(), 9.0, Theme::soft());
    }
    if item.marked {
        let mark = line.take_right(12.0);
        ui.draw.dot(mark.center(), 3.0, Theme::accent());
    }
    if signed {
        let mark = line.take_left(16.0);
        if let Act::Disk(Deed::Paint(Some(color)), _) = &item.act {
            ui.draw.dot(mark.center(), 6.0, crate::colors::ink(*color));
        } else if let Some(icon) = signs::of_act(&item.act) {
            ui.icon(icon, mark.center(), 13.0, Theme::soft());
        }
        line.take_left(9.0);
    }
    let wide = ui.draw.width(item.keys, Theme::SMALL);
    let keys = line.take_right(wide + 1.0);
    ui.draw.label(keys, item.keys, Theme::SMALL, Theme::faint(), 1.0);
    ui.draw.label(line, &item.title, Theme::SIZE, Theme::text(), 0.0);
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(mut menu) = work.menu.take() else {
        return;
    };
    let place = menu.place(ui.screen);
    let away = (ui.pressed() || ui.right_pressed()) && !menu.holds(ui.pointer.at, ui.screen);
    if ui.take(Typed::Escape) || away {
        ui.open_modal(place);
        ui.close_modal();
        return;
    }
    let mut look = Look {
        pressed: None,
        enter: menu.keys(ui),
    };
    ui.open_modal(place);
    menu.draw(ui, &mut look, 0);
    ui.close_modal();
    match look.pressed {
        Some(act) => {
            work.menu_at = menu.at;
            work.act(act);
        }
        None => work.menu = Some(menu),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 800.0,
        h: 600.0,
    };

    fn deep() -> Menu {
        let leaf = || item("Leaf", "", Act::Undo);
        let last = nested("Last", Icon::Box, vec![vec![leaf()]]);
        let shapes = nested("Shapes", Icon::Box, vec![vec![leaf(), leaf()], vec![last]]);
        Menu::new([20.0, 20.0], 200.0, vec![vec![leaf()], vec![shapes, leaf()]])
    }

    #[test]
    fn keys_go_into_a_group_and_back() {
        let mut menu = deep();
        menu.walk(1);
        assert_eq!(menu.chosen, Some(0));
        assert!(!menu.enter(SCREEN) && menu.inner.is_none());
        menu.walk(1);
        assert!(menu.enter(SCREEN));
        assert_eq!(menu.led().chosen, Some(0));
        menu.walk(2);
        assert_eq!(menu.chosen, Some(1));
        assert_eq!(menu.led().chosen, Some(2));
        assert!(menu.enter(SCREEN));
        assert_eq!(menu.led().items().count(), 1);
        menu.back();
        assert_eq!(menu.led().items().count(), 3);
        menu.back();
        assert!(menu.inner.is_none() && menu.chosen == Some(1));
        menu.back();
        assert_eq!(menu.chosen, Some(1));
    }

    #[test]
    fn an_inner_menu_stays_on_the_screen() {
        let size = [200.0, 300.0];
        let row = |x: f32, y: f32| Rect::new(x, y, 190.0, ROW);
        let wide = [SCREEN.w, SCREEN.h];
        assert!(beside(row(20.0, 40.0), size, wide)[0] > 200.0);
        let [x, y] = beside(row(600.0, 560.0), size, wide);
        assert!(x + size[0] <= 610.0 && y + size[1] <= SCREEN.h);
        let [x, _] = beside(row(100.0, 40.0), size, [400.0, 600.0]);
        assert!((EDGE..=400.0 - size[0]).contains(&x));
    }

    #[test]
    fn the_way_to_an_open_group_may_cross_other_rows() {
        let goal = Rect::new(200.0, 100.0, 200.0, 300.0);
        assert!(heads_for([100.0, 110.0], [10.0, 6.0], goal));
        assert!(!heads_for([100.0, 110.0], [0.0, 6.0], goal));
        assert!(!heads_for([100.0, 110.0], [-4.0, 1.0], goal));
        assert!(!heads_for([100.0, 110.0], [1.0, 9.0], goal));
    }
}
