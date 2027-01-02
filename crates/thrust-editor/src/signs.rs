use crate::arrange::Order;
use crate::board::Craft;
use crate::dock::Pane;
use crate::document::{Kind, Thing};
use crate::drawer::Tab;
use crate::library::Cargo;
use crate::limbs::Limb;
use crate::palette::Mode;
use crate::settings::Page;
use crate::tongue::Tongue;
use crate::versions::Deed as Past;
use crate::work::{Act, Bond, Deed};
use serde_json::Value;
use thrust_ui::{Color, Icon, Theme};

pub fn of_kind(kind: &str) -> Icon {
    match kind {
        "Ball" | "Circle" => Icon::Ball,
        "Triangle" => Icon::Cone,
        "polygon" => Icon::Plane,
        "text" => Icon::Pen,
        "tiles" => Icon::Grid,
        "button" | "slider" => Icon::Button,
        "bar" => Icon::Bar,
        "list" | "roll" | "data" | "radio" => Icon::Rows,
        "switch" | "checkbox" => Icon::Check,
        "choice" | "dropdown" => Icon::Down,
        "tabs" => Icon::Folder,
        "ring" => Icon::Ball,
        "hearts" => Icon::Bar,
        "typing" | "notes" => Icon::Pen,
        "notice" | "hinted" => Icon::Tag,
        "bag" => Icon::Grid,
        "grid" => Icon::Grid,
        "corner" => Icon::Pin,
        "field" | "number" => Icon::Tag,
        "label" => Icon::Pen,
        "image" => Icon::Picture,
        "panel" | "window" => Icon::Plane,
        "menu" => Icon::Stack,
        "sparks" | "fire" | "smoke" | "fountain" | "column" | "campfire" => Icon::Spark,
        "Cylinder" | "Capsule" => Icon::Cylinder,
        "Cone" => Icon::Cone,
        "Plane" => Icon::Plane,
        "Model" => Icon::Stack,
        "person" => Icon::Person,
        "car" => Icon::Wheel,
        "lamp" => Icon::Lamp,
        "camera" => Icon::Camera,
        "sound" => Icon::Sound,
        "empty" => Icon::Dot,
        _ => Icon::Box,
    }
}

pub const RULES: Color = [112, 164, 255, 255];
pub const MINDS: Color = [240, 130, 206, 255];
pub const SHARED: Color = [92, 226, 170, 255];

pub fn ink_of_tongue(tongue: Tongue) -> Color {
    match tongue {
        Tongue::Rust => [232, 130, 78, 255],
        Tongue::Sharp => [176, 130, 236, 255],
        Tongue::Blocks => [236, 176, 66, 255],
        Tongue::Lua => [104, 122, 240, 255],
        Tongue::Thrust => [242, 96, 76, 255],
        Tongue::Shader => [72, 190, 178, 255],
        Tongue::Rules => RULES,
        Tongue::Minds => MINDS,
    }
}

pub fn of_tongue(tongue: Tongue) -> Icon {
    match tongue {
        Tongue::Rust => Icon::Rust,
        Tongue::Sharp => Icon::Sharp,
        Tongue::Blocks => Icon::Blocks,
        Tongue::Lua => Icon::Lua,
        Tongue::Thrust => Icon::Thrust,
        Tongue::Shader => Icon::Shade,
        Tongue::Rules => Icon::Rule,
        Tongue::Minds => Icon::Spark,
    }
}

fn of_file(path: &std::path::Path) -> Icon {
    if Tongue::known(path) {
        of_tongue(Tongue::of(path))
    } else {
        Icon::Code
    }
}

pub fn of_part(part: &str) -> Icon {
    match part {
        "Place" => Icon::Move,
        "Sprite" => Icon::Picture,
        "Text" => Icon::Pen,
        "Tiles" => Icon::Grid,
        "CharacterController" => Icon::Person,
        "CameraArm" => Icon::Camera,
        "Press" => Icon::Button,
        "Bar" => Icon::Bar,
        "Field" => Icon::Tag,
        "Menu" => Icon::Stack,
        "Rows" | "Each" => Icon::Rows,
        "Toggle" => Icon::Check,
        "Choice" => Icon::Down,
        "Feel" => Icon::Paint,
        "Tip" => Icon::Tag,
        "Lasting" => Icon::Globe,
        "Drag" => Icon::Move,
        "Holder" => Icon::Grid,
        "Thumb" => Icon::Button,
        "Appear" => Icon::Eye,
        "Dock" => Icon::Pin,
        "Style" => Icon::Paint,
        "Sparks" => Icon::Spark,
        "Track" => Icon::Key,
        "Actor" | "Bones" | "MoveRules" => Icon::Person,
        "Land" => Icon::Floor,
        "Walker" => Icon::Pin,
        "Effect" | "Plume" | "Stir" | "Cloth" | "Pinch" => Icon::Spark,
        "Space" => Icon::Plane,
        "Backdrop" => Icon::Picture,
        "Polygon" => Icon::Plane,
        "Shader" => Icon::Ball,
        "Outline" => Icon::Paint,
        "Look" => Icon::Paint,
        "Camera" => Icon::Camera,
        "Lamp" => Icon::Lamp,
        "Baked" | "bakery" => Icon::Sun,
        "Scan" => Icon::Eye,
        "Screen" | "screen" => Icon::Picture,
        "WorldPanel" | "board" => Icon::Button,
        "Scatter" => Icon::Grid,
        "Decals" => Icon::Picture,
        "Rooms" => Icon::Grid,
        "Profile" | "Lens" => Icon::Lamp,
        "Traits" => Icon::Ball,
        "Tracked" | "Fingers" | "Grasp" | "Handheld" | "hands" | "vr" => Icon::Goggles,
        "Formulas" => Icon::Bar,
        "Weather" | "Air" | "Indoors" => Icon::Sun,
        "Picture" | "Graphics" | "Studio" => Icon::Paint,
        "Acoustics" | "Soundtrack" => Icon::Sound,
        "Name" => Icon::Tag,
        "Body" | "Collider" => Icon::Weight,
        "Car" | "Wheel" | "car" => Icon::Wheel,
        "Chase" => Icon::Camera,
        "Shatters" | "brittle" => Icon::Grid,
        "Signals" | "Mind" => Icon::Spark,
        "Joint" | "door" | "swing" | "spring" | "chain" | "line" => Icon::Link,
        "Sound" => Icon::Sound,
        "Gravity" => Icon::Floor,
        "Everyone" | "Language" | "Synced" | "Multiplayer" => Icon::Globe,
        "Material" => Icon::Ball,
        _ => Icon::Code,
    }
}

pub fn ink_of(icon: Icon) -> Color {
    match icon {
        Icon::Folder => Theme::tint([201, 170, 122, 255]),
        Icon::Camera => Theme::tint([112, 164, 245, 255]),
        Icon::Lamp => Theme::warn(),
        Icon::Person => Theme::live(),
        Icon::Sound => Theme::tint([184, 146, 244, 255]),
        Icon::Grid | Icon::Picture | Icon::Pen => Theme::tint([92, 194, 200, 255]),
        _ => Theme::soft(),
    }
}

fn of_stroke(stroke: thrust_ui::Stroke) -> Option<Icon> {
    use thrust_ui::Typed;
    let act = match stroke.typed {
        Typed::Function(_) if stroke.modifiers.alt => return Some(Icon::Eye),
        Typed::Function(_) if stroke.modifiers.shift => return None,
        Typed::Function(_) => return Some(Icon::Code),
        Typed::Shortcut('c') => Act::Copy,
        Typed::Shortcut('v') => Act::Paste,
        Typed::Shortcut('z') => Act::Undo,
        Typed::Shortcut('y') => Act::Redo,
        Typed::Shortcut('d') => Act::Duplicate,
        Typed::Shortcut('f') => Act::Search,
        _ => return None,
    };
    of_act(&act)
}

pub fn of_folder(path: &str) -> (Option<Icon>, Color) {
    let usual = ink_of(Icon::Folder);
    let (icon, ink) = match path {
        "assets" => (Icon::Picture, [92, 194, 200, 255]),
        "materials" => (Icon::Ball, [236, 128, 150, 255]),
        "prefabs" => (Icon::Keep, [112, 164, 245, 255]),
        "scenes" => (Icon::Film, [240, 150, 84, 255]),
        "scripts" => (Icon::Code, [122, 200, 130, 255]),
        "shaders" => (Icon::Paint, [184, 146, 244, 255]),
        "rules" | "checks" => (Icon::Check, [226, 190, 96, 255]),
        "minds" => (Icon::Spark, [214, 140, 226, 255]),
        _ => return (None, usual),
    };
    (Some(icon), Theme::tint(ink))
}

pub fn of_thing(thing: &Thing) -> Icon {
    let has = |name: &str| thing.parts.contains_key(name);
    if has("Camera") {
        Icon::Camera
    } else if has("Lamp") && !has("Sprite") {
        Icon::Lamp
    } else if has("WorldPanel") {
        Icon::Button
    } else if has("Screen") {
        Icon::Picture
    } else if has("Scan") {
        Icon::Eye
    } else if has("Baked") {
        Icon::Sun
    } else if has("CharacterController") {
        Icon::Person
    } else if has("Sound") && !has("Look") {
        Icon::Sound
    } else if (has("Effect") || has("Plume") || has("Sparks")) && !has("Look") {
        Icon::Spark
    } else if has("Land") {
        Icon::Floor
    } else if has("Tiles") {
        Icon::Grid
    } else if has("Sprite") {
        Icon::Picture
    } else if has("Text") {
        Icon::Pen
    } else if let Some(look) = thing.parts.get("Look") {
        of_kind(look.get("shape").and_then(Value::as_str).unwrap_or_default())
    } else {
        Icon::Dot
    }
}

pub fn of_note(kind: Kind) -> Icon {
    match kind {
        Kind::Added => Icon::Plus,
        Kind::Removed => Icon::Trash,
        Kind::Changed => Icon::Pen,
        Kind::World => Icon::Globe,
        Kind::Material => Icon::Ball,
        Kind::Order => Icon::Sliders,
    }
}

pub fn of_tab(tab: Tab) -> Icon {
    match tab {
        Tab::Files => Icon::Folder,
        Tab::Library => Icon::Book,
        Tab::Motion => Icon::Key,
        Tab::History => Icon::Clock,
        Tab::Speed => Icon::Chart,
        Tab::Versions => Icon::Link,
        Tab::Problems => Icon::Warning,
        Tab::Shell => Icon::Command,
        Tab::Search => Icon::Search,
    }
}

pub fn word_of_tab(tab: Tab) -> &'static str {
    match tab {
        Tab::Files => "drawer.files",
        Tab::Library => "drawer.library",
        Tab::Motion => "drawer.motion",
        Tab::History => "drawer.history",
        Tab::Speed => "drawer.speed",
        Tab::Versions => "drawer.versions",
        Tab::Problems => "act.log",
        Tab::Shell => "drawer.shell",
        Tab::Search => "drawer.search",
    }
}

pub fn of_pane(pane: Pane) -> Icon {
    match pane {
        Pane::View => Icon::Film,
        Pane::Things => Icon::Stack,
        Pane::Inspector => Icon::Sliders,
        Pane::Code => Icon::Code,
        Pane::Drawer(tab) => of_tab(tab),
    }
}

pub fn of_template(template: &str) -> Icon {
    match template {
        "empty" | "flat" | "bare" => Icon::Plus,
        "vr" => Icon::Goggles,
        "hero" | "walk" => Icon::Person,
        "isle" => Icon::Lamp,
        "castle" => Icon::Check,
        "detective" => Icon::Person,
        "valley" => Icon::Globe,
        "jumper" | "side" => Icon::Ball,
        _ => Icon::Spark,
    }
}

fn of_mode(mode: &Mode) -> Icon {
    match mode {
        Mode::All => Icon::Command,
        Mode::Add | Mode::Part => Icon::Plus,
        Mode::Script => Icon::Code,
        Mode::Scene | Mode::SceneCopy => Icon::Film,
        Mode::Material | Mode::Shader => Icon::Ball,
        Mode::Language => Icon::Globe,
        Mode::Rules | Mode::Check => Icon::Check,
        Mode::Mind => Icon::Spark,
        Mode::Parent => Icon::Child,
        Mode::Thing(..) => Icon::Target,
        Mode::Folder(_) => Icon::Folder,
        Mode::Fresh(_) => Icon::List,
        Mode::Name(_) => Icon::Pen,
        Mode::File(..) => Icon::Folder,
    }
}

fn of_cargo(cargo: &Cargo) -> Icon {
    match cargo {
        Cargo::Model(_) => Icon::Stack,
        Cargo::Texture(_) | Cargo::Set(_) => Icon::Picture,
        Cargo::Sound(_) => Icon::Sound,
        Cargo::Sky(_) => Icon::Sun,
        Cargo::Scan(_) => Icon::Eye,
        Cargo::Film(_) => Icon::Play,
        Cargo::Mind(_) => Icon::Spark,
        Cargo::Chart(..) => Icon::Grid,
        Cargo::Prefab(_) => Icon::Keep,
        Cargo::Library(_) => Icon::Book,
        Cargo::Material(_) => Icon::Ball,
        Cargo::Part(_) | Cargo::Limb(..) => Icon::Code,
        Cargo::Scene(_) => Icon::Film,
        Cargo::Thing(_) => Icon::Box,
        Cargo::Wire(..) => Icon::Spark,
        Cargo::Color(_) => Icon::Paint,
        Cargo::Files(_) | Cargo::Folder(_) => Icon::Folder,
    }
}

pub fn of_system(system: &str) -> Icon {
    match system {
        "windows" => Icon::Windows,
        "linux" => Icon::Linux,
        "macos" => Icon::Apple,
        "android" => Icon::Android,
        _ => Icon::Goggles,
    }
}

pub fn of_act(act: &Act) -> Option<Icon> {
    Some(match act {
        Act::Play => Icon::Play,
        Act::PlayHere => Icon::Flag,
        Act::Stop => Icon::Stop,
        Act::Step => Icon::Step,
        Act::Rewind(_) | Act::Speed(_) => Icon::Clock,
        Act::Board(craft) => match craft {
            Craft::Toggle => Icon::Button,
            Craft::Screen(_) => return None,
            Craft::Line(edge) => crate::board::sign(*edge),
            Craft::Front => Icon::Front,
            Craft::Back => Icon::Behind,
            Craft::Words => Icon::Pen,
            Craft::Stick | Craft::Free => Icon::Pin,
        },
        Act::Answer(_) => return None,
        Act::Versions(deed) => match deed {
            Past::Restore(_) | Past::Discard(_) | Past::Ask(_) => Icon::Undo,
            Past::Show(_) => Icon::Eye,
            Past::Branch(_) | Past::AskBranch => Icon::Plus,
            Past::Look => Icon::Redo,
            _ => Icon::Link,
        },
        Act::Restart => Icon::Redo,
        Act::StopBuild => Icon::Stop,
        Act::Undo => Icon::Undo,
        Act::Redo => Icon::Redo,
        Act::Delete | Act::DeleteMaterial(_) | Act::ForgetViews => Icon::Trash,
        Act::RemovePart(_) => Icon::Cross,
        Act::Duplicate => Icon::Twin,
        Act::Rows => Icon::Rows,
        Act::Drop => Icon::Floor,
        Act::Bake => Icon::Sun,
        Act::Try => Icon::Spark,
        Act::Replay(_) => Icon::Redo,
        Act::Render | Act::Settings(Page::Render) => Icon::Camera,
        Act::Wear | Act::Peek(_) | Act::Settings(Page::Headset) => Icon::Goggles,
        Act::Settings(Page::Keys) => Icon::Button,
        Act::TakeOff => Icon::Stop,
        Act::Together => Icon::Person,
        Act::RenderEnough => Icon::Check,
        Act::Unbake => Icon::Trash,
        Act::StopBake => Icon::Stop,
        Act::Shape => Icon::Weight,
        Act::Focus | Act::Select(_) | Act::Show(_) => Icon::Target,
        Act::Rename | Act::RenameHere => Icon::Pen,
        Act::Game | Act::Camera => Icon::Camera,
        Act::Ask(mode) => of_mode(mode),
        Act::MakeScript(_, _, Tongue::Blocks) => Icon::Blocks,
        Act::MakeShader(..) => Icon::Ball,
        Act::MakeText(tongue, _) => of_tongue(*tongue),
        Act::MakeCheck(_) => Icon::Rule,
        Act::Agents => Icon::Spark,
        Act::Shelf(_) => return None,
        Act::PointAt(..) => Icon::Target,
        Act::Limb(Limb::Copy(_)) => Icon::Copy,
        Act::Limb(Limb::Paste) => Icon::Paste,
        Act::Limb(Limb::Shift(_, up)) if *up => Icon::Up,
        Act::Limb(Limb::Shift(..)) => Icon::Down,
        Act::Limb(Limb::Fold(_) | Limb::FoldAll(_)) => Icon::Rows,
        Act::Buffers | Act::Buffer(_) => Icon::Stack,
        Act::ExportTo(system) => of_system(system),
        Act::NewBlock => Icon::Blocks,
        Act::MakeScript(_, _, tongue) => of_tongue(*tongue),
        Act::OpenFile(path, _) => of_file(path),
        Act::OpenCode => Icon::Code,
        Act::OpenOutside => Icon::Leave,
        Act::NewScene(..) | Act::OpenScene(_) => Icon::Film,
        Act::StartWith(_) => Icon::Flag,
        Act::Translate(_) => Icon::Globe,
        Act::NewMaterial(_) | Act::EditMaterial(_) => Icon::Ball,
        Act::Settings(Page::Project) => Icon::Sliders,
        Act::Settings(Page::Export) => Icon::Export,
        Act::Settings(Page::Import) | Act::Import(_) => Icon::Sliders,
        Act::Settings(Page::Editor) => Icon::Gear,
        Act::Save => Icon::Save,
        Act::Snap => Icon::Magnet,
        Act::Grid => Icon::Grid,
        Act::LookFrom(..) => Icon::Eye,
        Act::KeepView | Act::GoView(_) => Icon::Pin,
        Act::NewFile(..) => Icon::List,
        Act::OpenAssets | Act::Enter(_) | Act::NewFolder(..) | Act::Reveal(_) => Icon::Folder,
        Act::Disk(Deed::Name(_), _) => Icon::Pen,
        Act::Disk(Deed::Move(_), _) => Icon::Move,
        Act::Disk(Deed::Twin, _) => Icon::Twin,
        Act::Disk(Deed::Delete, _) => Icon::Trash,
        Act::Disk(Deed::Show, _) => Icon::Folder,
        Act::Disk(Deed::Outside, _) => Icon::Leave,
        Act::Disk(Deed::Palette | Deed::Paint(_) | Deed::Mix, _) => Icon::Paint,
        Act::Disk(Deed::CopyPath, _) | Act::CopyLog | Act::CopyText(_) => Icon::Copy,
        Act::Restore => Icon::Undo,
        Act::Turn(_) => Icon::Blocks,
        Act::FoldAll(false) => Icon::Down,
        Act::FoldAll(true) => Icon::Right,
        Act::Join => Icon::Link,
        Act::Wire | Act::MoreWire(_) => Icon::Spark,
        Act::Unwire(..) => Icon::Trash,
        Act::Arranging | Act::Arrange(Order::Group | Order::Ungroup) => Icon::Stack,
        Act::Arrange(Order::Line(_) | Order::Even(_)) => Icon::Sliders,
        Act::Arrange(Order::Mixed) => Icon::Redo,
        Act::Arrange(Order::Alike | Order::Children) => Icon::Target,
        Act::Key | Act::KeyField(..) | Act::Curve(_) => Icon::Key,
        Act::Unkey => Icon::Trash,
        Act::Bond(Bond::Push) => Icon::Up,
        Act::Bond(Bond::Pull) => Icon::Undo,
        Act::Bond(Bond::Free) => Icon::Cross,
        Act::Bond(Bond::Open) => Icon::Film,
        Act::Bond(Bond::Bare) => Icon::Eye,
        Act::Back => Icon::Undo,
        Act::Bond(Bond::All) => Icon::Target,
        Act::Keys => Icon::Command,
        Act::MaterialFrom(_) => Icon::Ball,
        Act::Fetch(..) => Icon::Plus,
        Act::ClearLog | Act::Shut(_) => Icon::Cross,
        Act::Widen(_) => Icon::Wide,
        Act::Build => Icon::Hammer,
        Act::Close => Icon::Leave,
        Act::Language => Icon::Globe,
        Act::Log => Icon::Warning,
        Act::OpenShell | Act::Shell(_) => Icon::Command,
        Act::Search | Act::Hunt(_) => Icon::Search,
        Act::Desk(stroke) => return of_stroke(*stroke),
        Act::Full => Icon::Wide,
        Act::Open(tab) => of_tab(*tab),
        Act::Pane(pane) => of_pane(*pane),
        Act::UsualLayout => Icon::Undo,
        Act::SetParent(0) => Icon::Leave,
        Act::SetParent(_) => Icon::Child,
        Act::Export(_) => Icon::Export,
        Act::AddInside(kind) => return self::of_act(&Act::Add(kind)),
        Act::Nested(icon) => *icon,
        Act::Hide(_) => Icon::Eye,
        Act::Add(kind) => of_kind(kind),
        Act::Put(cargo) => of_cargo(cargo),
        Act::Copy => Icon::Copy,
        Act::Paste => Icon::Paste,
        Act::SavePrefab => Icon::Keep,
        Act::SelectAll => Icon::Check,
        Act::AddPart(part) => of_part(part),
        Act::Graph(..) => Icon::Chart,
        Act::Reset(..) => Icon::Undo,
        Act::Jump(_) => Icon::Clock,
        Act::SetField(_, field, value) if field == "shape" => of_kind(value.as_str()?),
        Act::SetField(..) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{Language, find};

    #[test]
    fn every_part_of_the_engine_has_a_sign_and_a_description() {
        let mut registry = thrust_play::reflect::Registry::default();
        thrust_play::engine_types(&mut registry);
        let own = registry.components().iter().map(|kind| kind.name);
        let world = registry.resources().iter().map(|kind| kind.name);
        let shown = own.chain(world).filter(|name| !thrust_play::INNER.contains(name));
        let bare: Vec<_> = shown
            .filter(|name| {
                let about = find(Language::English, &format!("about.part.{name}"));
                of_part(name) == Icon::Code || about.is_none()
            })
            .collect();
        assert_eq!(bare, Vec::<&str>::new());
    }
}
