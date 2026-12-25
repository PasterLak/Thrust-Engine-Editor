use crate::edits::merged;
use crate::library::Cargo;
use crate::palette::{Mode, is_model, is_picture, is_sound, score};
use crate::work::{Act, Work};
use crate::work::{Aim, blank_material};
use crate::{carry, top};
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
    History,
    Problems,
}

struct Card {
    name: String,
    icon: Icon,
    picture: Option<PathBuf>,
    ink: Option<Color>,
    marked: bool,
    cargo: Option<Cargo>,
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

fn files(work: &Work) -> Vec<Card> {
    let assets = work.project.root.join("assets");
    let prefabs = work.prefabs.iter().map(|path| {
        let name = path
            .file_stem()
            .map(|name| name.to_string_lossy().replace('_', " "));
        Card::carried(
            name.unwrap_or_default(),
            Icon::Keep,
            None,
            Cargo::Prefab(path.clone()),
        )
    });
    let inner = |path: &str| path.starts_with("models/") && !is_model(path);
    let maps = |path: &str| ["/normal.jpg", "/arm.jpg"].iter().any(|end| path.ends_with(end));
    let own = work.assets.iter().filter(|path| !inner(path) && !maps(path));
    let assets = own.filter_map(|path| {
        let (icon, picture, cargo) = if is_model(path) {
            (
                Icon::Box,
                work.library.preview_of(path),
                Cargo::Model(path.clone()),
            )
        } else if is_picture(path) {
            (
                Icon::Picture,
                Some(assets.join(path)),
                Cargo::Texture(path.clone()),
            )
        } else if is_sound(path) {
            (Icon::Sound, None, Cargo::Sound(path.clone()))
        } else {
            return None;
        };
        Some(Card::carried(title(path), icon, picture, cargo))
    });
    prefabs.chain(assets).collect()
}

fn scenes(work: &Work) -> Vec<Card> {
    let add = Card::new(work.t("make.scene"), Icon::Plus, Act::Ask(Mode::Scene));
    let own = work.scenes.iter().map(|name| Card {
        marked: *name == work.scene,
        cargo: Some(Cargo::Scene(name.clone())),
        ..Card::new(name.clone(), Icon::Film, Act::OpenScene(name.clone()))
    });
    std::iter::once(add).chain(own).collect()
}

fn materials(work: &Work) -> Vec<Card> {
    let add = Card::new(work.t("make.material"), Icon::Plus, Act::Ask(Mode::Material));
    let assets = work.project.root.join("assets");
    let own = work.document.state.materials.iter().map(|(name, value)| {
        let texture = text(value, "texture");
        let color = numbers::<3>(value.get("color")).unwrap_or([1.0; 3]);
        let [red, green, blue] = color.map(|side| (side.clamp(0.0, 1.0) * 255.0) as u8);
        Card {
            picture: (!texture.is_empty()).then(|| assets.join(texture)),
            ink: Some([red, green, blue, 255]),
            marked: work.material.as_ref() == Some(name),
            cargo: Some(Cargo::Material(name.clone())),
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
    let own = work.script_list().map(|(path, parts)| {
        let name = path.file_stem().map(|name| name.to_string_lossy().into_owned());
        Card {
            cargo: parts.first().cloned().map(Cargo::Part),
            ..Card::new(
                name.unwrap_or_default(),
                crate::signs::of_script(path),
                Act::OpenFile(path.clone(), 1),
            )
        }
    });
    std::iter::once(add).chain(own).collect()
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
        (None, None) => ui.icon(card.icon, place.center(), 26.0, Theme::SOFT),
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
        Cargo::Texture(path) => {
            let name = title(&path).replace(' ', "_");
            let maps = serde_json::json!({ "texture": path, "color": [1.0, 1.0, 1.0] });
            work.put_material(&name, merged(blank_material(), &maps), false);
            work.edit_material(Some(name));
        }
        cargo => work.fetch(cargo, Aim::Nowhere),
    }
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
            Theme::HOVER
        } else {
            Theme::RAISED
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
        ui.draw.label(name, &card.name, 11.0, Theme::SOFT, 0.5);
        if card.marked {
            ui.draw.frame(place, Theme::RADIUS, 1.5, Theme::ACCENT);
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
        if held.clicked && !ui.travelled() {
            work.act(card.act.clone());
        }
    }
    ui.draw.pop_clip();
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect, tab: Tab, filter: &mut String) {
    ui.draw.fill(rect, 0.0, Theme::PANEL);
    let mut inner = rect.inset(12.0, 8.0);
    if tab == Tab::Problems {
        top::log(ui, work, inner);
        return;
    }
    if tab == Tab::History {
        top::history(ui, work, inner);
        return;
    }
    let mut head = inner.take_top(28.0);
    inner.take_top(8.0);
    let field = head.take_left(200f32.min(head.w));
    if let Some(text) = ui.text_field("drawer-find", field, filter, work.t("drawer.find")) {
        *filter = text;
    }
    let wanted = ui.typed_in("drawer-find").unwrap_or(filter).to_owned();
    head.take_left(12.0);
    let hint = match tab {
        _ if work.library.is_busy() => work.t("drawer.busy"),
        Tab::Scenes => work.t("drawer.scenes.hint"),
        Tab::Materials => work.t("drawer.materials.hint"),
        Tab::Scripts => work.t("drawer.scripts.hint"),
        _ => work.t("drawer.hint"),
    };
    if ui.draw.width(hint, Theme::SMALL) <= head.w {
        ui.draw.label(head, hint, Theme::SMALL, Theme::FAINT, 0.0);
    }
    let mut cards = match tab {
        Tab::Scenes => scenes(work),
        Tab::Materials => materials(work),
        Tab::Scripts => scripts(work),
        Tab::Library => library(work),
        _ => files(work),
    };
    if !wanted.is_empty() {
        cards.retain(|card| score(&card.name, &wanted).is_some_and(|points| points > 8));
    }
    if cards.is_empty() {
        let text = if tab == Tab::Files {
            work.t("drawer.empty").to_owned()
        } else {
            format!("{} {}", work.t("drawer.missing"), work.library.folder.display())
        };
        ui.draw
            .label(inner.take_top(30.0), &text, Theme::SIZE, Theme::FAINT, 0.0);
    }
    grid(ui, work, tab, &cards, inner);
    receive(ui, work, tab, rect);
}
