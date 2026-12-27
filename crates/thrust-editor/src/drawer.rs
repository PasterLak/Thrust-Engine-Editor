use crate::library::Cargo;
use crate::palette::{Mode, is_model, is_picture, is_sound, score};
use crate::work::{Act, Aim, Deed, Spot, Work, above, last};
use crate::{carry, motion, offers, top};
use std::path::PathBuf;
use thrust_ui::{Color, Icon, Rect, Theme, Ui, id};
use thrust_wire::{numbers, text};

const CARD: [f32; 2] = [100.0, 118.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Files,
    Scenes,
    Materials,
    Scripts,
    Library,
    Motion,
    History,
    Versions,
    Speed,
    Problems,
}

struct Card {
    name: String,
    icon: Icon,
    picture: Option<PathBuf>,
    ink: Option<Color>,
    marked: bool,
    cargo: Option<Cargo>,
    spot: Option<Spot>,
    act: Act,
}

impl Card {
    fn new(name: impl Into<String>, icon: Icon, act: Act) -> Self {
        Self {
            name: name.into(),
            icon,
            picture: None,
            ink: None,
            marked: false,
            cargo: None,
            spot: None,
            act,
        }
    }

    fn carried(name: impl Into<String>, icon: Icon, picture: Option<PathBuf>, cargo: Cargo) -> Self {
        Self {
            picture,
            cargo: Some(cargo.clone()),
            ..Self::new(name, icon, Act::Put(cargo))
        }
    }
}

fn title(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = file.split('.').next().unwrap_or(file);
    let folder = path.rsplit('/').nth(1).unwrap_or(name);
    if name == "albedo" { folder } else { name }.replace('_', " ")
}

fn file(work: &Work, path: &str, name: String) -> Option<Card> {
    let own = path.to_owned();
    let (icon, picture, cargo) = if is_model(path) {
        (Icon::Box, work.library.preview_of(path), Cargo::Model(own))
    } else if is_picture(path) {
        let picture = work.project.root.join("assets").join(path);
        (Icon::Picture, Some(picture), Cargo::Texture(own))
    } else if is_sound(path) {
        (Icon::Sound, None, Cargo::Sound(own))
    } else {
        return None;
    };
    Some(Card {
        spot: Some(Spot::Asset(path.to_owned())),
        ..Card::carried(name, icon, picture, cargo)
    })
}

fn prefabs(work: &Work) -> impl Iterator<Item = Card> {
    work.prefabs.iter().map(|path| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Card {
            spot: Some(Spot::Prefab(path.clone())),
            ..Card::carried(
                name.replace('_', " "),
                Icon::Keep,
                None,
                Cargo::Prefab(path.clone()),
            )
        }
    })
}

fn files(work: &Work) -> Vec<Card> {
    let here = |path: &&String| above(path) == work.folder;
    let folders = work.folders.iter().filter(here).map(|path| Card {
        cargo: Some(Cargo::Folder(path.clone())),
        spot: Some(Spot::Asset(path.clone())),
        ..Card::new(last(path), Icon::Folder, Act::Enter(path.clone()))
    });
    let own = work.assets.iter().filter(here);
    let own = own.filter_map(|path| {
        let name = last(path);
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
        file(work, path, name.replace('_', " "))
    });
    let prefabs = prefabs(work).filter(|_| work.folder.is_empty());
    folders.chain(prefabs).chain(own).collect()
}

fn every_file(work: &Work) -> Vec<Card> {
    let inner = |path: &str| path.starts_with("models/") && !is_model(path);
    let maps = |path: &str| ["/normal.jpg", "/arm.jpg"].iter().any(|end| path.ends_with(end));
    let own = work.assets.iter().filter(|path| !inner(path) && !maps(path));
    let own = own.filter_map(|path| file(work, path, title(path)));
    prefabs(work).chain(own).collect()
}

fn scenes(work: &Work) -> Vec<Card> {
    let add = Card::new(work.t("make.scene"), Icon::Plus, Act::Ask(Mode::Scene));
    let own = work.scenes.iter().map(|name| Card {
        marked: *name == work.scene,
        cargo: Some(Cargo::Scene(name.clone())),
        spot: Some(Spot::Scene(name.clone())),
        ..Card::new(name.clone(), Icon::Film, Act::OpenScene(name.clone()))
    });
    std::iter::once(add).chain(own).collect()
}

fn materials(work: &Work) -> Vec<Card> {
    let add = Card::new(work.t("make.material"), Icon::Plus, Act::Ask(Mode::Material));
    let assets = work.project.root.join("assets");
    let own = work.document.state.materials.iter().map(|(name, value)| {
        let texture = text(value, "texture");
        let color = work.shader_color(value);
        let color = color.unwrap_or_else(|| numbers::<3>(value.get("color")).unwrap_or([1.0; 3]));
        let [red, green, blue] = color.map(|side| (side.clamp(0.0, 1.0) * 255.0) as u8);
        Card {
            picture: (!texture.is_empty()).then(|| assets.join(texture)),
            ink: Some([red, green, blue, 255]),
            marked: work.material.as_ref() == Some(name),
            cargo: Some(Cargo::Material(name.clone())),
            spot: Some(Spot::Material(name.clone())),
            ..Card::new(
                name.replace('_', " "),
                Icon::Ball,
                Act::EditMaterial(name.clone()),
            )
        }
    });
    std::iter::once(add).chain(own).collect()
}

fn scripts(work: &Work) -> Vec<Card> {
    let add = Card::new(work.t("make.script"), Icon::Plus, Act::Ask(Mode::Script));
    let shaders = work.shaders.iter().map(|(name, shader)| Card {
        spot: Some(Spot::Script(shader.path.clone())),
        ..Card::new(
            name.clone(),
            crate::signs::of_script(&shader.path),
            Act::OpenFile(shader.path.clone(), 1),
        )
    });
    let own = work.script_list().map(|(path, parts)| {
        let name = path.file_stem().map(|name| name.to_string_lossy().into_owned());
        Card {
            cargo: parts.first().cloned().map(Cargo::Part),
            spot: Some(Spot::Script(path.clone())),
            ..Card::new(
                name.unwrap_or_default(),
                crate::signs::of_script(path),
                Act::OpenFile(path.clone(), 1),
            )
        }
    });
    std::iter::once(add).chain(own).chain(shaders).collect()
}

fn library(work: &Work) -> Vec<Card> {
    let items = work.library.items.iter().enumerate();
    items
        .map(|(index, item)| {
            let icon = if item.texture { Icon::Picture } else { Icon::Box };
            let name = item.name.replace('_', " ");
            Card::carried(name, icon, Some(item.preview.clone()), Cargo::Library(index))
        })
        .collect()
}

fn face(ui: &mut Ui, work: &mut Work, card: &Card, place: Rect) {
    let cell = card.picture.as_ref().and_then(|path| work.thumbs.get(path));
    match (cell, card.ink) {
        (Some(cell), _) => ui.draw.thumb(place, cell),
        (None, Some(ink)) => ui.draw.dot(place.center(), place.w * 0.4, ink),
        (None, None) => ui.icon(card.icon, place.center(), 26.0, Theme::soft()),
    }
}

fn receive(ui: &mut Ui, work: &mut Work, tab: Tab, rect: Rect) {
    let fits = |cargo: &Cargo| match tab {
        Tab::Files => matches!(cargo, Cargo::Files(_) | Cargo::Thing(_) | Cargo::Library(_)),
        Tab::Materials => matches!(cargo, Cargo::Texture(_) | Cargo::Thing(_) | Cargo::Files(_)),
        Tab::Scenes | Tab::Scripts => matches!(cargo, Cargo::Files(_)),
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
            if tab == Tab::Files {
                work.act(Act::SavePrefab);
            } else {
                work.act(Act::Ask(Mode::Material));
            }
        }
        Cargo::Texture(path) => work.material_from(&path),
        cargo => work.fetch(cargo, Aim::Nowhere),
    }
}

fn asset_of(cargo: &Cargo) -> Option<&String> {
    match cargo {
        Cargo::Model(path) | Cargo::Texture(path) | Cargo::Sound(path) | Cargo::Folder(path) => Some(path),
        _ => None,
    }
}

fn take_in(ui: &mut Ui, work: &mut Work, place: Rect, folder: &str) {
    let fits = |cargo: &Cargo| asset_of(cargo).is_some_and(|path| path != folder && above(path) != folder);
    if let Some(cargo) = carry::accept(ui, work, place, fits)
        && let Some(path) = asset_of(&cargo)
    {
        let spot = Spot::Asset(path.clone());
        work.act(Act::Disk(Deed::Move(folder.to_owned()), spot));
    }
}

fn trail(ui: &mut Ui, work: &mut Work, head: &mut Rect) {
    let folder = work.folder.clone();
    let mut steps = vec![(String::new(), "assets".to_owned())];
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

fn grid(ui: &mut Ui, work: &mut Work, tab: Tab, cards: &[Card], rect: Rect) {
    let columns = (((rect.w - 10.0) / CARD[0]) as usize).max(1);
    let wide = (rect.w - 10.0) / columns as f32;
    let height = cards.len().div_ceil(columns) as f32 * CARD[1];
    let offset = ui.scroll(("cards", tab as u8), rect, height);
    let first = (offset / CARD[1]) as usize * columns;
    let seen = ((rect.h / CARD[1]) as usize + 2) * columns;
    ui.draw.push_clip(rect);
    for (index, card) in cards.iter().enumerate().skip(first).take(seen) {
        let place = Rect::new(
            rect.x + (index % columns) as f32 * wide,
            rect.y + (index / columns) as f32 * CARD[1] - offset,
            wide - 8.0,
            CARD[1] - 8.0,
        );
        let held = ui.touch(id(("card", tab as u8, index)), place);
        let ground = if held.over || held.down {
            Theme::hover()
        } else {
            Theme::raised()
        };
        ui.draw.fill(place, Theme::RADIUS, ground);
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
        ui.draw.label(name, &card.name, 11.0, Theme::soft(), 0.5);
        if card.marked {
            ui.draw.frame(place, Theme::RADIUS, 1.5, Theme::accent());
        }
        ui.tooltip(held, place, &card.name);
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
        if held.clicked && !ui.travelled() {
            work.act(card.act.clone());
        }
    }
    ui.draw.pop_clip();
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
        top::log(ui, work, inner);
        ask_menu(ui, work, tab, rect);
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
    let field = head.take_left(200f32.min(head.w));
    let (hint, clear) = (work.t("drawer.find"), work.t("find.clear"));
    let wanted = ui.search_field("drawer-find", field, filter, hint, clear);
    head.take_left(12.0);
    if tab == Tab::Files {
        trail(ui, work, &mut head);
    }
    let hint = match tab {
        _ if work.library.is_busy() => work.t("drawer.busy"),
        Tab::Scenes => work.t("drawer.scenes.hint"),
        Tab::Materials => work.t("drawer.materials.hint"),
        Tab::Scripts => work.t("drawer.scripts.hint"),
        _ => work.t("drawer.hint"),
    };
    if ui.draw.width(hint, Theme::SMALL) <= head.w {
        ui.draw.label(head, hint, Theme::SMALL, Theme::faint(), 0.0);
    }
    let mut cards = match tab {
        Tab::Scenes => scenes(work),
        Tab::Materials => materials(work),
        Tab::Scripts => scripts(work),
        Tab::Library => library(work),
        _ if wanted.is_empty() => files(work),
        _ => every_file(work),
    };
    if !wanted.is_empty() {
        cards.retain(|card| score(&card.name, &wanted).is_some_and(|points| points > 8));
    }
    if cards.is_empty() {
        let text = if tab == Tab::Files && work.folder.is_empty() {
            work.t("drawer.empty").to_owned()
        } else if tab == Tab::Files {
            work.t("folder.empty").to_owned()
        } else {
            format!("{} {}", work.t("drawer.missing"), work.library.folder.display())
        };
        ui.draw
            .label(inner.take_top(30.0), &text, Theme::SIZE, Theme::faint(), 0.0);
    }
    grid(ui, work, tab, &cards, inner);
    receive(ui, work, tab, rect);
    ask_menu(ui, work, tab, rect);
}
