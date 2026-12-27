use crate::dock::{Dock, Pane, STRIP, Side, Tabs, Target};
use crate::signs;
use crate::work::{Act, Work};
use thrust_ui::{Held, Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};

const GUIDE: f32 = 34.0;
const LEAST: [f32; 2] = [200.0, 110.0];

enum Wish {
    Show(Pane),
    Fold(Pane),
    Wide(Pane),
    Close(Pane),
    Drag(Pane),
    Menu(Pane),
}

#[derive(Default)]
pub struct Shell {
    dragged: Option<Pane>,
}

pub fn title(work: &Work, pane: Pane) -> &'static str {
    match pane {
        Pane::View => work.t("scene"),
        Pane::Things => work.t("pane.things"),
        Pane::Inspector => work.t("pane.inspector"),
        Pane::Code => work.t("pane.code"),
        Pane::Drawer(tab) => work.t(signs::word_of_tab(tab)),
    }
}

fn strip(ui: &mut Ui, work: &Work, bar: Rect, tabs: &Tabs, dock: &Dock, wishes: &mut Vec<Wish>) -> Vec<Rect> {
    ui.draw.fill(bar, 0.0, Theme::ground());
    let mut rest = bar;
    if let Some(pane) = tabs.pane() {
        let wide = dock.wide.is_some();
        let tone = if wide { Tone::Plain } else { Tone::Quiet };
        let place = rest.take_right(26.0).inset(1.0, 3.0);
        if ui.icon_button(
            ("pane-wide", pane_id(pane)),
            place,
            Icon::Wide,
            tone,
            work.t("desk.wide"),
        ) {
            wishes.push(Wish::Wide(pane));
        }
    }
    let widths: Vec<_> = tabs
        .panes
        .iter()
        .map(|pane| ui.draw.width(title(work, *pane), 13.0) + 54.0)
        .collect();
    let brief = widths.iter().sum::<f32>() > rest.w;
    let others = tabs.panes.len().saturating_sub(1).max(1) as f32;
    let own = widths.get(tabs.shown).copied().unwrap_or(0.0);
    let named = !brief || rest.w - own > others * 16.0;
    let thin = if named {
        (rest.w - own) / others
    } else {
        rest.w / (others + 1.0)
    };
    let thin = thin.min(32.0);
    let mut places = Vec::new();
    for (index, pane) in tabs.panes.iter().enumerate() {
        let own = index == tabs.shown && !tabs.folded;
        let wide = if brief && (index != tabs.shown || !named) {
            thin
        } else {
            widths[index]
        };
        let place = rest.take_left(wide.min(rest.w));
        places.push(place);
        let mut inner = place.inset(9.0, 0.0);
        let shut = *pane != Pane::View && !(brief && index != tabs.shown) && named;
        let cross = inner.take_right(if shut { 12.0 } else { 0.0 });
        let over = ui.over(place);
        if shut && ui.touch(id(("pane-close", pane_id(*pane))), cross).clicked {
            wishes.push(Wish::Close(*pane));
        }
        let held = ui.touch(id(("pane", pane_id(*pane))), place);
        if held.doubled {
            wishes.push(Wish::Wide(*pane));
        } else if held.clicked && !ui.travelled() {
            wishes.push(if own { Wish::Fold(*pane) } else { Wish::Show(*pane) });
        }
        if held.down && ui.travelled() {
            wishes.push(Wish::Drag(*pane));
        }
        if over && ui.right_clicked() {
            wishes.push(Wish::Menu(*pane));
        }
        if own {
            let mut plate = place;
            plate.h += 4.0;
            ui.draw.push_clip(place);
            ui.draw.fill(plate, 6.0, Theme::panel());
            ui.draw
                .fill(Rect::new(place.x, place.y, place.w, 2.0), 0.0, Theme::accent());
            ui.draw.pop_clip();
        } else if over {
            ui.draw.fill(place.inset(1.0, 3.0), 5.0, Theme::raised());
        }
        let mark = inner.take_left(13.0);
        let ink = if own { Theme::accent() } else { Theme::soft() };
        ui.icon(signs::of_pane(*pane), mark.center(), 12.0, ink);
        if brief && (index != tabs.shown || !named) {
            hint(ui, work, held, place, *pane);
            continue;
        }
        hint(ui, work, held, place, *pane);
        inner.take_left(7.0);
        let ink = if own { Theme::text() } else { Theme::soft() };
        ui.draw.label(inner, title(work, *pane), 13.0, ink, 0.0);
        if over && shut {
            ui.icon(Icon::Cross, cross.center(), 8.0, Theme::soft());
        }
    }
    places
}

fn hint(ui: &mut Ui, work: &Work, held: Held, place: Rect, pane: Pane) {
    let about = work.word("about", pane_id(pane));
    ui.tooltip(held, place, &format!("{}\n{about}", title(work, pane)));
}

fn pane_id(pane: Pane) -> &'static str {
    crate::dock::name(pane)
}

fn half(rect: Rect, side: Side, share: f32) -> Rect {
    let mut rest = rect;
    match side {
        Side::Left => rest.take_left(rect.w * share),
        Side::Right => rest.take_right(rect.w * share),
        Side::Up => rest.take_top(rect.h * share),
        Side::Down => rest.take_bottom(rect.h * share),
    }
}

const SIDES: [(Side, [f32; 2]); 4] = [
    (Side::Left, [-1.0, 0.0]),
    (Side::Right, [1.0, 0.0]),
    (Side::Up, [0.0, -1.0]),
    (Side::Down, [0.0, 1.0]),
];

struct Spot {
    rect: Rect,
    tabs: Tabs,
    places: Vec<Rect>,
    floating: bool,
}

fn guide(ui: &mut Ui, place: Rect) -> bool {
    let over = place.contains(ui.pointer.at);
    let ground = if over { Theme::accent() } else { Theme::raised() };
    ui.draw.fill(place, 6.0, ground);
    ui.draw.frame(place, 6.0, 1.0, Theme::edge());
    over
}

fn aim(ui: &mut Ui, area: Rect, spots: &[Spot]) -> (Target, Rect) {
    let at = ui.pointer.at;
    let float = Rect::new(at[0] - 60.0, at[1] - 12.0, 380.0, 320.0);
    let mut found = (Target::Float(float), float);
    let square = |x: f32, y: f32| Rect::new(x - GUIDE * 0.5, y - GUIDE * 0.5, GUIDE, GUIDE);
    let near = |x: f32, y: f32| {
        let [middle_x, middle_y] = area.center();
        let x = middle_x + x * (area.w * 0.5 - GUIDE);
        square(x, middle_y + y * (area.h * 0.5 - GUIDE))
    };
    for (side, [x, y]) in SIDES {
        if guide(ui, near(x, y)) {
            found = (Target::Edge(side), half(area, side, 0.25));
        }
    }
    let spot = spots.iter().rev().find(|spot| spot.rect.contains(at));
    let Some(spot) = spot else { return found };
    let Some(anchor) = spot.tabs.pane() else {
        return found;
    };
    if at[1] < spot.rect.y + STRIP {
        let index = spot
            .places
            .iter()
            .filter(|place| place.center()[0] < at[0])
            .count();
        let x = spot.places.get(index).map_or_else(
            || spot.places.last().map_or(spot.rect.x, Rect::right),
            |place| place.x,
        );
        let mark = Rect::new(x - 1.5, spot.rect.y, 3.0, STRIP);
        return (Target::Tab(anchor, index), mark);
    }
    let [x, y] = spot.rect.center();
    if guide(ui, square(x, y)) {
        found = (Target::Tab(anchor, usize::MAX), spot.rect);
    }
    if !spot.floating {
        for (side, [across, along]) in SIDES {
            let step = GUIDE + 5.0;
            if guide(ui, square(x + across * step, y + along * step)) {
                found = (Target::Side(anchor, side), half(spot.rect, side, 0.5));
            }
        }
    }
    found
}

impl Shell {
    pub fn is_dragging(&self) -> bool {
        self.dragged.is_some()
    }

    fn drag(&mut self, ui: &mut Ui, work: &Work, dock: &mut Dock, area: Rect, spots: &[Spot]) {
        let Some(pane) = self.dragged else { return };
        if ui.take(Typed::Escape) {
            self.dragged = None;
            return;
        }
        let was = ui.draw.lift(true);
        ui.draw.push_clip(ui.screen);
        let (target, mark) = aim(ui, area, spots);
        ui.draw.fill(mark, 6.0, with_alpha(Theme::accent(), 60));
        ui.draw.frame(mark, 6.0, 1.5, Theme::accent());
        let [x, y] = ui.pointer.at;
        let text = title(work, pane);
        let chip = Rect::new(x + 12.0, y + 10.0, ui.draw.width(text, 13.0) + 40.0, 26.0);
        ui.draw.fill(chip, 6.0, Theme::panel());
        ui.icon(
            signs::of_pane(pane),
            [chip.x + 15.0, chip.center()[1]],
            12.0,
            Theme::accent(),
        );
        ui.draw.label(
            Rect::new(chip.x + 28.0, chip.y, chip.w, chip.h),
            text,
            13.0,
            Theme::text(),
            0.0,
        );
        ui.draw.pop_clip();
        ui.draw.lift(was);
        if !ui.pointer.down {
            dock.send(pane, target);
            self.dragged = None;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        dock: &mut Dock,
        area: Rect,
        mut draw: impl FnMut(&mut Ui, &mut Work, Pane, Rect),
    ) {
        let mut wishes = Vec::new();
        let mut spots = Vec::new();
        let mut layout = dock.layout(area);
        let mut floats = dock.floats.clone();
        if let Some(pane) = dock.wide {
            let tabs = dock.tabs(pane).cloned();
            layout.edges.clear();
            layout.groups = tabs.map(|tabs| (area, tabs, false)).into_iter().collect();
            floats.clear();
        }
        for float in &mut floats {
            float.rect = crate::dock::within(area, float.rect);
            if float.tabs.folded {
                float.rect.h = STRIP;
            }
        }
        let covers: Vec<_> = floats.iter().map(|float| float.rect).collect();
        ui.covers.clone_from(&covers);
        let mut moved = None;
        for edge in &layout.edges {
            let way = ui.splitter(("dock-edge", &edge.path), edge.rect);
            let step = way[usize::from(edge.down)] / edge.room.max(1.0);
            if step != 0.0 {
                moved = Some((edge.path.clone(), edge.share + step));
            }
        }
        for (rect, tabs, foldable) in layout.groups {
            let mut rest = rect;
            let bar = rest.take_top(STRIP);
            let from = wishes.len();
            let places = strip(ui, work, bar, &tabs, dock, &mut wishes);
            if !foldable {
                let folds = wishes[from..].iter().any(|wish| matches!(wish, Wish::Fold(_)));
                wishes.truncate(if folds { from } else { wishes.len() });
            }
            if let Some(pane) = tabs.pane().filter(|_| !tabs.folded && rest.h > 1.0) {
                ui.draw.push_clip(rest);
                draw(ui, work, pane, rest);
                ui.draw.pop_clip();
            }
            spots.push(Spot {
                rect,
                tabs,
                places,
                floating: false,
            });
        }
        let mut raised = None;
        for (index, float) in floats.iter().enumerate() {
            ui.covers = covers[index + 1..].to_vec();
            if (ui.pressed() || ui.right_pressed()) && ui.over(float.rect) {
                raised = Some(index);
            }
            let mut rect = float.rect;
            ui.draw.shadow(rect, 8.0, 18.0);
            ui.draw.fill(rect, 8.0, Theme::panel());
            let name = ("float", float.tabs.panes.first().map(|pane| pane_id(*pane)));
            if !float.tabs.folded {
                ui.stretch(name, &mut rect, LEAST);
            }
            let mut rest = float.rect;
            let bar = rest.take_top(STRIP);
            let places = strip(ui, work, bar, &float.tabs, dock, &mut wishes);
            ui.carry((name, "head"), bar, &mut rect);
            if let Some(pane) = float.tabs.pane().filter(|_| !float.tabs.folded) {
                ui.draw.push_clip(rest);
                draw(ui, work, pane, rest);
                ui.draw.pop_clip();
            }
            ui.draw.frame(float.rect, 8.0, 1.0, Theme::edge());
            if rect != float.rect {
                let own = &mut dock.floats[index].rect;
                let high = if float.tabs.folded { own.h } else { rect.h };
                *own = Rect::new(rect.x, rect.y, rect.w, high);
            }
            spots.push(Spot {
                rect: float.rect,
                tabs: float.tabs.clone(),
                places,
                floating: true,
            });
        }
        ui.covers.clear();
        if let Some((path, step)) = moved {
            dock.resize(&path, step);
        }
        if let Some(index) = raised.filter(|index| index + 1 < dock.floats.len()) {
            dock.raise(index);
        }
        for act in std::mem::take(&mut work.tab_acts) {
            match act {
                Act::Widen(pane) => wishes.push(Wish::Wide(pane)),
                Act::Shut(pane) => wishes.push(Wish::Close(pane)),
                _ => {}
            }
        }
        for wish in wishes {
            match wish {
                Wish::Menu(pane) => {
                    work.menu = Some(crate::offers::head(
                        work,
                        ui.pointer.at,
                        pane,
                        dock.wide.is_some(),
                    ));
                }
                Wish::Show(pane) => dock.reveal(pane),
                Wish::Fold(pane) => {
                    if let Some(tabs) = dock.tabs(pane) {
                        tabs.folded = !tabs.folded;
                    }
                }
                Wish::Wide(pane) => dock.wide = if dock.wide.is_some() { None } else { Some(pane) },
                Wish::Close(Pane::Code) => work.close_code(),
                Wish::Close(pane) => dock.remove(pane),
                Wish::Drag(pane) if dock.wide.is_none() => self.dragged = Some(pane),
                Wish::Drag(_) => {}
            }
        }
        self.drag(ui, work, dock, area, &spots);
    }
}
