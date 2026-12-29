mod cards;

use crate::library::Cargo;
use crate::palette::{Mode, is_film, is_model, is_picture, is_scan, is_sky, is_sound, score};
use crate::shelves::{self, Kind, Mark, Sort};
use crate::work::{Act, Aim, Deed, Spot, Work, above, last};
use crate::{carry, motion, offers, top};
use std::path::PathBuf;
use thrust_play::places::is_within;
use thrust_ui::{Color, Icon, Rect, Theme, Ui, id};
use thrust_wire::{numbers, text};

pub use cards::Room;
use cards::{Card, every_file, files, library};

const CARD: [f32; 2] = [100.0, 118.0];
const LINE: f32 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Files,
    Library,
    Motion,
    History,
    Versions,
    Search,
    Speed,
    Problems,
    Shell,
}

fn face(ui: &mut Ui, work: &mut Work, card: &Card, place: Rect) {
    let cell = card.picture.as_ref().and_then(|path| work.thumbs.get(path));
    if let Some(tongue) = card.tongue {
        return crate::badge::draw(ui, tongue, place);
    }
    if let (Icon::Folder, Act::Enter(path)) = (card.icon, &card.act) {
        let kind = work.project.places.kind_of_home(path).unwrap_or_default();
        return crate::badge::folder(ui, kind, card.ink, place);
    }
    match (cell, card.ink) {
        (Some(cell), _) => ui.draw.thumb(place, cell),
        (None, Some(ink)) if matches!(card.act, Act::Enter(_)) => {
            ui.icon(card.icon, place.center(), 28.0, ink)
        }
        (None, Some(ink)) => ui.draw.dot(place.center(), place.w * 0.4, ink),
        (None, None) => ui.icon(card.icon, place.center(), 26.0, Theme::soft()),
    }
}

fn receive(ui: &mut Ui, work: &mut Work, tab: Tab, rect: Rect) {
    let room = Room::of(work, &work.folder);
    let fits = |cargo: &Cargo| match (tab, room) {
        (Tab::Files, Room::Root | Room::Assets | Room::Prefabs) => {
            matches!(cargo, Cargo::Files(_) | Cargo::Thing(_) | Cargo::Library(_))
        }
        (Tab::Files, Room::Materials) => {
            matches!(cargo, Cargo::Texture(_) | Cargo::Thing(_) | Cargo::Files(_))
        }
        (Tab::Files, _) => matches!(cargo, Cargo::Files(_)),
        _ => false,
    };
    let Some(cargo) = carry::accept(ui, work, rect, fits) else {
        return;
    };
    match cargo {
        Cargo::Thing(id) => {
            if !work.is_chosen(id) {
                work.select(id);
            }
            if room != Room::Materials {
                work.act(Act::SavePrefab);
            } else {
                work.act(Act::Ask(Mode::Material));
            }
        }
        Cargo::Texture(path) => work.material_from(&path),
        cargo => work.fetch(cargo, Aim::Nowhere),
    }
}

fn spot_of(work: &Work, cargo: &Cargo) -> Option<Spot> {
    Some(match cargo {
        Cargo::Model(path)
        | Cargo::Texture(path)
        | Cargo::Sound(path)
        | Cargo::Sky(path)
        | Cargo::Scan(path)
        | Cargo::Film(path) => Spot::Asset(path.clone()),
        Cargo::Folder(path) => Spot::Folder(path.clone()),
        Cargo::Material(name) => Spot::Material(name.clone()),
        Cargo::Scene(name) => Spot::Scene(name.clone()),
        Cargo::Prefab(path) => Spot::Prefab(path.clone()),
        Cargo::Mind(path) => Spot::Script(path.clone()),
        Cargo::Part(name) => Spot::Script(work.script_of(name)?),
        _ => return None,
    })
}

fn take_in(ui: &mut Ui, work: &mut Work, place: Rect, folder: &str) {
    if work.cargo.is_none() {
        return;
    }
    let spot = work.cargo.as_ref().and_then(|(cargo, _)| spot_of(work, cargo));
    let Some(spot) = spot else { return };
    let path = work.path_of(&spot);
    let own = path.strip_prefix(&work.project.root).unwrap_or(&path);
    let own = own.to_string_lossy().replace('\\', "/");
    let fits = own != folder && above(&own) != folder && !is_within(folder, &own);
    if carry::accept(ui, work, place, |_| fits).is_some() {
        work.act(Act::Disk(Deed::Move(folder.to_owned()), spot));
    }
}

fn trail(ui: &mut Ui, work: &mut Work, head: &mut Rect) {
    let folder = work.folder.clone();
    let mut steps = vec![(String::new(), work.t("drawer.root").to_owned())];
    for (at, _) in folder
        .match_indices('/')
        .chain(std::iter::once((folder.len(), "")))
    {
        if !folder.is_empty() {
            steps.push((folder[..at].to_owned(), last(&folder[..at]).to_owned()));
        }
    }
    let count = steps.len();
    for (index, (path, name)) in steps.into_iter().enumerate() {
        let wide = ui.draw.width(&name, 13.0) + 14.0;
        let place = head.take_left(wide.min(head.w));
        let held = ui.touch(id(("trail", index)), place);
        if held.over {
            ui.draw.fill(place, Theme::RADIUS, Theme::hover());
        }
        let ink = if index + 1 == count {
            Theme::text()
        } else {
            Theme::soft()
        };
        ui.draw.label(place, &name, 13.0, ink, 0.5);
        take_in(ui, work, place, &path);
        if held.clicked {
            work.enter(&path);
        }
        if index + 1 < count {
            ui.icon(Icon::Right, head.take_left(12.0).center(), 8.0, Theme::faint());
        }
    }
    head.take_left(14.0);
}

fn line(ui: &mut Ui, work: &mut Work, card: &Card, place: Rect) {
    let mut inner = place.inset(6.0, 0.0);
    let mark = inner.take_left(24.0);
    let [x, y] = mark.center();
    face(ui, work, card, Rect::new(x - 11.0, y - 11.0, 22.0, 22.0));
    inner.take_left(8.0);
    let path = card.path(work);
    if let Some(fact) = shelves::fact(work, path.as_deref()).filter(|_| !matches!(card.icon, Icon::Folder)) {
        if inner.w > 420.0 {
            let age = shelves::age(work, fact.time);
            ui.draw
                .label(inner.take_right(110.0), &age, 12.0, Theme::faint(), 1.0);
        }
        if inner.w > 260.0 {
            let size = shelves::weight(fact.size);
            ui.draw
                .label(inner.take_right(80.0), &size, 12.0, Theme::faint(), 1.0);
        }
    }
    let end = card.end(work);
    named(ui, inner, [&card.name, &end], Theme::SIZE, Theme::text(), 0.0);
}

fn named(ui: &mut Ui, place: Rect, [name, end]: [&str; 2], size: f32, ink: Color, share: f32) {
    let wide = ui.draw.width(name, size) + 0.5;
    let after = ui.draw.width(end, size).min(place.w - wide);
    if end.is_empty() || after < size * 1.5 {
        return ui.draw.label(place, name, size, ink, share);
    }
    let left = place.x + (place.w - wide - after).max(0.0) * share;
    ui.draw
        .label(Rect::new(left, place.y, wide, place.h), name, size, ink, 1.0);
    let rest = Rect::new(left + wide, place.y, after + 0.5, place.h);
    ui.draw.label(rest, end, size, Theme::faint(), 0.0);
}

fn grid(ui: &mut Ui, work: &mut Work, tab: Tab, cards: &[Card], rect: Rect) {
    let list = work.prefs.list;
    let size = if list {
        [rect.w, LINE]
    } else {
        [
            CARD[0] * work.prefs.card,
            (CARD[1] - 28.0) * work.prefs.card + 28.0,
        ]
    };
    let columns = (((rect.w - 10.0) / size[0]) as usize).max(1);
    let wide = (rect.w - 10.0) / columns as f32;
    let height = cards.len().div_ceil(columns) as f32 * size[1];
    let offset = ui.scroll(("cards", tab as u8), rect, height);
    let first = (offset / size[1]) as usize * columns;
    let seen = ((rect.h / size[1]) as usize + 2) * columns;
    ui.draw.push_clip(rect);
    for (index, card) in cards.iter().enumerate().skip(first).take(seen) {
        let place = Rect::new(
            rect.x + (index % columns) as f32 * wide,
            rect.y + (index / columns) as f32 * size[1] - offset,
            wide - if list { 2.0 } else { 8.0 },
            size[1] - if list { 2.0 } else { 8.0 },
        );
        let own = id(("card", tab as u8, index));
        let held = ui.touch(own, place);
        let glow = ui.glow(own, held.over || held.down);
        let usual = if list { Theme::panel() } else { Theme::raised() };
        let ground = thrust_ui::mix(usual, Theme::hover(), glow);
        ui.draw.fill(place, Theme::RADIUS, ground);
        let end = card.end(work);
        if list {
            line(ui, work, card, place);
        } else {
            let mut inner = place.inset(5.0, 5.0);
            let name = inner.take_bottom(20.0);
            let [x, y] = inner.center();
            let side = inner.w.min(inner.h);
            face(
                ui,
                work,
                card,
                Rect::new(x - side * 0.5, y - side * 0.5, side, side),
            );
            named(ui, name, [&card.name, &end], 12.0, Theme::text(), 0.5);
        }
        if card.marked {
            ui.draw.frame(place, Theme::RADIUS, 1.5, Theme::accent());
        }
        ui.tooltip(held, place, &format!("{}{end}", card.name));
        if let Some(cargo) = &card.cargo {
            carry::start(ui, work, held, || (cargo.clone(), card.name.clone()));
        }
        if let Act::EditMaterial(name) = &card.act
            && let Some(Cargo::Texture(path)) =
                carry::accept(ui, work, place, |cargo| matches!(cargo, Cargo::Texture(_)))
        {
            work.edit_material(Some(name.clone()));
            work.change("Material", "texture", path.into(), false);
        }
        if let Act::Enter(folder) = &card.act {
            take_in(ui, work, place, folder);
        }
        if ui.over(place) && ui.right_clicked() && (card.cargo.is_some() || card.spot.is_some()) {
            let at = ui.pointer.at;
            work.menu = Some(offers::card(
                work,
                at,
                &card.act,
                card.cargo.as_ref(),
                card.spot.as_ref(),
            ));
        }
        let opens = matches!(card.cargo, Some(Cargo::Prefab(_)));
        if held.clicked && !ui.travelled() && !opens {
            work.act(card.act.clone());
        }
        if held.doubled && opens {
            work.act(card.act.clone());
        }
    }
    ui.draw.pop_clip();
}

fn arranged(work: &mut Work, cards: Vec<Card>, wanted: &str) -> Vec<Card> {
    let sort = Sort::of(&work.prefs.sort);
    if work.prefs.list || matches!(sort, Sort::Newest | Sort::Size) {
        let paths: Vec<_> = cards.iter().filter_map(|card| card.path(work)).collect();
        shelves::gather(work, paths.into_iter());
    }
    let marks: Vec<_> = cards
        .iter()
        .map(|card| Mark {
            name: card.name.clone(),
            kind: if card.spot.is_none() {
                Kind::Folder
            } else {
                card.kind()
            },
            fact: shelves::fact(work, card.path(work).as_deref()),
            points: score(&card.name, wanted).unwrap_or(0),
        })
        .collect();
    let places = shelves::order(&marks, sort, work.prefs.turned, !wanted.is_empty());
    let mut cards: Vec<_> = cards.into_iter().map(Some).collect();
    let cards = places
        .into_iter()
        .filter_map(|place| cards.get_mut(place)?.take());
    let (makers, rest): (Vec<_>, Vec<_>) = cards.partition(|card| card.icon == Icon::Plus);
    makers.into_iter().chain(rest).collect()
}

fn ask_menu(ui: &Ui, work: &mut Work, tab: Tab, rect: Rect) {
    if ui.over(rect) && ui.right_clicked() && work.menu.is_none() {
        work.menu = Some(offers::ground(work, ui.pointer.at, tab));
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect, tab: Tab, filter: &mut String) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    let mut inner = rect.inset(12.0, 8.0);
    if tab == Tab::Problems {
        crate::terminal::show(ui, work, inner);
        ask_menu(ui, work, tab, rect);
        return;
    }
    if tab == Tab::Search {
        crate::hunt::show(ui, work, inner);
        return;
    }
    if tab == Tab::Shell {
        crate::shell::show(ui, work, inner);
        return;
    }
    if tab == Tab::Motion {
        motion::show(ui, work, inner);
        return;
    }
    if tab == Tab::Speed {
        crate::speed::show(ui, work, inner);
        return;
    }
    if tab == Tab::Versions {
        crate::versions::show(ui, work, inner);
        return;
    }
    if tab == Tab::History {
        top::history(ui, work, inner);
        ask_menu(ui, work, tab, rect);
        return;
    }
    let mut head = inner.take_top(28.0);
    inner.take_top(8.0);
    let field = head.take_left((head.w * 0.36).clamp(90.0, 200.0).min(head.w));
    let (hint, clear) = (work.t("drawer.find"), work.t("find.clear"));
    let wanted = ui.search_field("drawer-find", field, filter, hint, clear);
    head.take_left(12.0);
    if tab == Tab::Files {
        trail(ui, work, &mut head);
    }
    let hint = match Room::of(work, &work.folder) {
        _ if work.library.is_busy() => work.t("drawer.busy"),
        Room::Scenes if tab == Tab::Files => work.t("drawer.scenes.hint"),
        Room::Materials if tab == Tab::Files => work.t("drawer.materials.hint"),
        Room::Scripts if tab == Tab::Files => work.t("drawer.scripts.hint"),
        Room::Prefabs if tab == Tab::Files => work.t("drawer.prefabs.hint"),
        _ => work.t("drawer.hint"),
    };
    let sorted = !matches!(tab, Tab::Library);
    if sorted {
        shelves::tools(ui, work, &mut head, tab);
    }
    if ui.draw.width(hint, Theme::SMALL) <= head.w {
        ui.draw.label(head, hint, Theme::SMALL, Theme::faint(), 0.0);
    }
    let mut cards = match tab {
        Tab::Library => library(work),
        _ if !wanted.is_empty() || work.only.is_some() => every_file(work),
        _ => files(work),
    };
    if !wanted.is_empty() {
        let plain = wanted.to_lowercase();
        cards.retain(|card| {
            let near = score(&card.name, &wanted).is_some_and(|points| points > 8);
            near || card.name.to_lowercase().contains(&plain) || card.place().contains(&plain)
        });
    }
    if tab == Tab::Files
        && let Some(only) = work.only
    {
        cards.retain(|card| card.kind() == only);
    }
    if sorted {
        cards = arranged(work, cards, &wanted);
    }
    if cards.is_empty() {
        let text = if !wanted.is_empty() || (tab == Tab::Files && work.only.is_some()) {
            work.t("shelf.nothing").to_owned()
        } else if tab == Tab::Files && work.project.places.kind_of_home(&work.folder) == Some("assets") {
            work.t("drawer.empty").to_owned()
        } else if tab == Tab::Files {
            work.t("folder.empty").to_owned()
        } else {
            format!("{} {}", work.t("drawer.missing"), work.library.folder.display())
        };
        let icon = if tab == Tab::Files {
            Icon::Folder
        } else {
            Icon::Book
        };
        crate::hollow::show(ui, inner, icon, &text);
    }
    grid(ui, work, tab, &cards, inner);
    receive(ui, work, tab, rect);
    ask_menu(ui, work, tab, rect);
}
