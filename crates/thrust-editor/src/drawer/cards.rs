use super::*;
use thrust_play_build::blocks::packs::is_pack;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Scenes,
    Scripts,
    Materials,
}

impl Room {
    pub const ALL: [(Self, &'static str, &'static str, Icon); 3] = [
        (Self::Scenes, ":scenes", "drawer.scenes", Icon::Film),
        (Self::Scripts, ":scripts", "drawer.scripts", Icon::Code),
        (Self::Materials, ":materials", "drawer.materials", Icon::Ball),
    ];

    pub fn of(folder: &str) -> Option<Self> {
        let found = Self::ALL.iter().find(|(_, own, ..)| *own == folder);
        found.map(|(room, ..)| *room)
    }
}

pub(super) struct Card {
    pub(super) name: String,
    pub(super) icon: Icon,
    pub(super) picture: Option<PathBuf>,
    pub(super) ink: Option<Color>,
    pub(super) marked: bool,
    pub(super) cargo: Option<Cargo>,
    pub(super) spot: Option<Spot>,
    pub(super) act: Act,
}

impl Card {
    pub(super) fn path(&self, work: &Work) -> Option<PathBuf> {
        self.spot.as_ref().map(|spot| work.path_of(spot))
    }

    pub(super) fn place(&self) -> String {
        match &self.spot {
            Some(Spot::Asset(path)) => path.to_lowercase(),
            _ => String::new(),
        }
    }

    pub(super) fn kind(&self) -> Kind {
        match &self.cargo {
            Some(Cargo::Folder(_)) => Kind::Folder,
            Some(Cargo::Prefab(_)) => Kind::Prefab,
            Some(Cargo::Model(_) | Cargo::Scan(_)) => Kind::Model,
            Some(Cargo::Texture(_) | Cargo::Sky(_) | Cargo::Film(_)) => Kind::Picture,
            Some(Cargo::Sound(_)) => Kind::Sound,
            _ => Kind::Other,
        }
    }

    pub(super) fn new(name: impl Into<String>, icon: Icon, act: Act) -> Self {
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

    pub(super) fn carried(
        name: impl Into<String>,
        icon: Icon,
        picture: Option<PathBuf>,
        cargo: Cargo,
    ) -> Self {
        Self {
            picture,
            cargo: Some(cargo.clone()),
            ..Self::new(name, icon, Act::Put(cargo))
        }
    }
}

pub(super) fn title(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = file.split('.').next().unwrap_or(file);
    let folder = path.rsplit('/').nth(1).unwrap_or(name);
    if name == "albedo" { folder } else { name }.replace('_', " ")
}

pub(super) fn file(work: &Work, path: &str, name: String) -> Card {
    let own = path.to_owned();
    let (icon, picture, cargo) = if is_model(path) {
        let picture = work.library.preview_of(path);
        let picture = picture.or_else(|| Some(work.project.root.join("assets").join(path)));
        (Icon::Box, picture, Cargo::Model(own))
    } else if is_picture(path) {
        let picture = work.project.root.join("assets").join(path);
        (Icon::Picture, Some(picture), Cargo::Texture(own))
    } else if is_sound(path) {
        (Icon::Sound, None, Cargo::Sound(own))
    } else if is_film(path) {
        (Icon::Play, None, Cargo::Film(own))
    } else if is_scan(path) {
        (Icon::Eye, None, Cargo::Scan(own))
    } else if is_sky(path) {
        (Icon::Sun, None, Cargo::Sky(own))
    } else if is_pack(std::path::Path::new(path)) {
        let place = work.project.root.join("assets").join(path);
        return Card {
            spot: Some(Spot::Asset(own)),
            ..Card::new(name, Icon::Blocks, Act::OpenFile(place, 1))
        };
    } else {
        let spot = Spot::Asset(own);
        return Card {
            spot: Some(spot.clone()),
            ..Card::new(last(path), Icon::List, Act::Disk(Deed::Outside, spot))
        };
    };
    Card {
        spot: Some(Spot::Asset(path.to_owned())),
        ..Card::carried(name, icon, picture, cargo)
    }
}

pub(super) fn prefabs(work: &Work) -> impl Iterator<Item = Card> {
    work.prefabs.iter().map(|path| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Card {
            spot: Some(Spot::Prefab(path.clone())),
            ..Card::carried(
                name.replace('_', " "),
                Icon::Keep,
                Some(path.clone()),
                Cargo::Prefab(path.clone()),
            )
        }
    })
}

pub(super) fn files(work: &Work) -> Vec<Card> {
    let here = |path: &&String| above(path) == work.folder;
    let folders = work.folders.iter().filter(here).map(|path| Card {
        cargo: Some(Cargo::Folder(path.clone())),
        spot: Some(Spot::Asset(path.clone())),
        ink: work.folder_color(path).map(crate::colors::ink),
        ..Card::new(last(path), Icon::Folder, Act::Enter(path.clone()))
    });
    let own = work.assets.iter().filter(here);
    let own = own.map(|path| {
        let name = last(path);
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
        file(work, path, name.replace('_', " "))
    });
    let prefabs = prefabs(work).filter(|_| work.folder.is_empty());
    let rooms = Room::ALL.iter().filter(|_| work.folder.is_empty());
    let rooms = rooms.map(|(_, folder, name, icon)| Card {
        ink: Some(Theme::accent()),
        ..Card::new(work.t(name), *icon, Act::Enter((*folder).to_owned()))
    });
    rooms.chain(folders).chain(prefabs).chain(own).collect()
}

pub(super) fn every_file(work: &Work) -> Vec<Card> {
    let inner = |path: &str| path.starts_with("models/") && !is_model(path);
    let maps = |path: &str| ["/normal.jpg", "/arm.jpg"].iter().any(|end| path.ends_with(end));
    let own = work.assets.iter().filter(|path| !inner(path) && !maps(path));
    let own = own.map(|path| file(work, path, title(path)));
    let rooms = [scenes(work), scripts(work), materials(work)];
    let rooms = rooms.into_iter().flat_map(|cards| cards.into_iter().skip(1));
    rooms.chain(prefabs(work)).chain(own).collect()
}

pub(super) fn scenes(work: &Work) -> Vec<Card> {
    let add = Card::new(work.t("make.scene"), Icon::Plus, Act::Ask(Mode::Scene));
    let own = work.scenes.iter().map(|name| Card {
        marked: *name == work.scene,
        cargo: Some(Cargo::Scene(name.clone())),
        spot: Some(Spot::Scene(name.clone())),
        ..Card::new(name.clone(), Icon::Film, Act::OpenScene(name.clone()))
    });
    std::iter::once(add).chain(own).collect()
}

pub(super) fn materials(work: &Work) -> Vec<Card> {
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

pub(super) fn scripts(work: &Work) -> Vec<Card> {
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
    let rules = work.rules.iter().chain(&work.minds).map(|path| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Card {
            spot: Some(Spot::Script(path.clone())),
            ..Card::new(
                name.into_owned(),
                crate::signs::of_script(path),
                Act::OpenFile(path.clone(), 1),
            )
        }
    });
    let own = own.chain(rules).chain(shaders);
    std::iter::once(add).chain(own).collect()
}

pub(super) fn library(work: &Work) -> Vec<Card> {
    let items = work.library.items.iter().enumerate();
    items
        .map(|(index, item)| {
            let icon = if item.texture { Icon::Picture } else { Icon::Box };
            let name = item.name.replace('_', " ");
            Card::carried(name, icon, Some(item.preview.clone()), Cargo::Library(index))
        })
        .collect()
}
