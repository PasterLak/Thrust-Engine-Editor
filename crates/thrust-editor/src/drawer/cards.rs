use super::*;
use crate::tongue::Tongue;
use thrust_play_build::blocks::packs::is_pack;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Root,
    Assets,
    Prefabs,
    Scenes,
    Scripts,
    Materials,
}

pub fn top_of(folder: &str) -> &str {
    folder.split('/').next().unwrap_or(folder)
}

impl Room {
    pub fn of(folder: &str) -> Self {
        match top_of(folder) {
            "" => Self::Root,
            "scenes" => Self::Scenes,
            "materials" => Self::Materials,
            "prefabs" => Self::Prefabs,
            "scripts" | "shaders" | "rules" | "checks" | "minds" => Self::Scripts,
            _ => Self::Assets,
        }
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
    pub(super) tongue: Option<Tongue>,
    pub(super) act: Act,
}

impl Card {
    pub(super) fn path(&self, work: &Work) -> Option<PathBuf> {
        self.spot.as_ref().map(|spot| work.path_of(spot))
    }

    pub(super) fn end(&self, work: &Work) -> String {
        let folder = matches!(self.spot, None | Some(Spot::Folder(_)));
        if folder || !work.prefs.ends {
            return String::new();
        }
        let path = self.path(work).unwrap_or_default();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        file[bare(&file).len()..].to_owned()
    }

    pub(super) fn place(&self) -> String {
        match &self.spot {
            Some(Spot::Asset(path)) => path.to_lowercase(),
            Some(Spot::Script(path) | Spot::Prefab(path)) => path.to_string_lossy().to_lowercase(),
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
            tongue: None,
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

fn bare(file: &str) -> &str {
    let whole = file.strip_suffix(crate::project::SCENE_END);
    let short = file.rsplit_once('.').map_or(file, |(name, _)| name);
    let name = whole.unwrap_or(short);
    if name.is_empty() { file } else { name }
}

fn title(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = file.split('.').next().unwrap_or(file);
    let folder = path.rsplit('/').nth(1).unwrap_or(name);
    if name == "albedo" { folder } else { name }.replace('_', " ")
}

fn file(work: &Work, path: &str, name: String) -> Card {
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
            ..Card::new(bare(last(path)), Icon::List, Act::Disk(Deed::Outside, spot))
        };
    };
    Card {
        spot: Some(Spot::Asset(path.to_owned())),
        ..Card::carried(name, icon, picture, cargo)
    }
}

fn prefabs(work: &Work, fits: impl Fn(&std::path::Path) -> bool) -> impl Iterator<Item = Card> {
    work.prefabs.iter().filter(move |path| fits(path)).map(|path| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Card {
            spot: Some(Spot::Prefab(path.clone())),
            marked: work.scene == work.prefab_scene(path),
            picture: Some(path.clone()),
            cargo: Some(Cargo::Prefab(path.clone())),
            ..Card::new(
                name.replace('_', " "),
                Icon::Keep,
                Act::OpenScene(work.prefab_scene(path)),
            )
        }
    })
}

pub(super) fn files(work: &Work) -> Vec<Card> {
    let folder = work.folder.as_str();
    let folders = work.folders.iter().filter(|path| above(path) == folder);
    let folders = folders.map(|path| Card {
        cargo: (!folder.is_empty()).then(|| Cargo::Folder(path.clone())),
        spot: Some(Spot::Folder(path.clone())),
        ink: work.folder_color(path).map(crate::colors::ink),
        ..Card::new(last(path), Icon::Folder, Act::Enter(path.clone()))
    });
    let root = &work.project.root;
    let here = |path: &std::path::Path| path.parent().is_some_and(|own| own == root.join(folder));
    let inner = folder.split_once('/').map_or("", |(_, inner)| inner);
    let own: Vec<_> = match Room::of(folder) {
        Room::Root => Vec::new(),
        Room::Assets => {
            let own = work.assets.iter().filter(|path| above(path) == inner);
            own.map(|path| {
                let name = last(path);
                let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
                file(work, path, name.replace('_', " "))
            })
            .collect()
        }
        Room::Prefabs => prefabs(work, |path| here(path)).collect(),
        Room::Scenes => {
            let add = Card::new(work.t("make.scene"), Icon::Plus, Act::Ask(Mode::Scene));
            std::iter::once(add)
                .chain(scenes(work, |name| above(name) == inner))
                .collect()
        }
        Room::Materials => {
            let add = Card::new(work.t("make.material"), Icon::Plus, Act::Ask(Mode::Material));
            std::iter::once(add)
                .chain(materials(work, |name| work.material_place(name) == folder))
                .collect()
        }
        Room::Scripts => {
            let (key, mode) = match top_of(folder) {
                "shaders" => ("make.shader", Mode::Shader),
                "rules" => ("make.rules", Mode::Rules),
                "checks" => ("make.check", Mode::Check),
                "minds" => ("make.mind", Mode::Mind),
                _ => ("make.script", Mode::Script),
            };
            let add = Card::new(work.t(key), Icon::Plus, Act::Ask(mode));
            std::iter::once(add).chain(scripts(work, here)).collect()
        }
    };
    folders.chain(own).collect()
}

pub(super) fn every_file(work: &Work) -> Vec<Card> {
    let inner = |path: &str| path.starts_with("models/") && !is_model(path);
    let maps = |path: &str| ["/normal.jpg", "/arm.jpg"].iter().any(|end| path.ends_with(end));
    let own = work.assets.iter().filter(|path| !inner(path) && !maps(path));
    let own = own.map(|path| file(work, path, title(path)));
    scenes(work, |_| true)
        .chain(scripts(work, |_| true))
        .chain(materials(work, |_| true))
        .chain(prefabs(work, |_| true))
        .chain(own)
        .collect()
}

fn scenes(work: &Work, fits: impl Fn(&str) -> bool) -> impl Iterator<Item = Card> {
    let own = work.scenes.iter().filter(move |name| fits(name));
    own.map(|name| Card {
        marked: *name == work.scene,
        cargo: Some(Cargo::Scene(name.clone())),
        spot: Some(Spot::Scene(name.clone())),
        ..Card::new(last(name), Icon::Film, Act::OpenScene(name.clone()))
    })
}

fn materials(work: &Work, fits: impl Fn(&str) -> bool) -> impl Iterator<Item = Card> {
    let assets = work.project.root.join("assets");
    let own = work.document.state.materials.iter();
    own.filter(move |(name, _)| fits(name)).map(move |(name, value)| {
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
    })
}

fn scripts(work: &Work, fits: impl Fn(&std::path::Path) -> bool) -> impl Iterator<Item = Card> {
    let own = work.script_list().map(|(path, parts)| (path, parts.first()));
    let texts = work.rules.iter().chain(&work.minds);
    let shaders = work.shaders.values().map(|shader| &shader.path);
    let all = own.chain(texts.chain(shaders).map(|path| (path, None)));
    all.filter(move |(path, _)| fits(path)).map(|(path, part)| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Card {
            cargo: part.cloned().map(Cargo::Part),
            spot: Some(Spot::Script(path.clone())),
            tongue: Some(Tongue::of(path)),
            ..Card::new(
                name.into_owned(),
                crate::signs::of_tongue(Tongue::of(path)),
                Act::OpenFile(path.clone(), 1),
            )
        }
    })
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
