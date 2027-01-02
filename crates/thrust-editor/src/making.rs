use crate::menu::{Item, item, nested};
use crate::palette::Mode;
use crate::work::{Act, Work};
use thrust_ui::Icon;

pub struct Group {
    pub name: &'static str,
    icon: Icon,
    rows: &'static [&'static [&'static str]],
    flat: &'static [&'static [&'static str]],
    parts: &'static [&'static str],
}

const SOLID_INTERFACE: &[&[&str]] = &[
    &["button", "switch", "checkbox", "radio", "choice", "dropdown"],
    &["slider", "field", "number", "notes", "hinted"],
    &["label", "typing", "image", "panel", "notice"],
    &["bar", "ring", "hearts", "corner"],
    &["menu", "window", "tabs", "list", "roll", "grid", "bag", "data"],
    &["board"],
];
const INTERFACE: &[&[&str]] = &[
    &["button", "switch", "checkbox", "radio", "choice", "dropdown"],
    &["slider", "field", "number", "notes", "hinted"],
    &["label", "typing", "image", "panel", "notice"],
    &["bar", "ring", "hearts", "corner"],
    &["menu", "window", "tabs", "list", "roll", "grid", "bag", "data"],
];
const JOINTS: &[&[&str]] = &[&["door", "swing", "spring", "chain"]];

pub const GROUPS: [Group; 8] = [
    Group {
        name: "shapes",
        icon: Icon::Box,
        rows: &[
            &["Box", "Ball", "Cylinder", "Cone", "Plane"],
            &["text"],
            &["land"],
        ],
        flat: &[
            &["Square", "Circle", "Triangle", "polygon"],
            &["text"],
            &["tiles"],
        ],
        parts: &[
            "Look", "Cloth", "Land", "Scatter", "Decals", "Rooms", "Scan", "Sprite", "Polygon", "Tiles",
            "Backdrop",
        ],
    },
    Group {
        name: "interface",
        icon: Icon::Button,
        rows: SOLID_INTERFACE,
        flat: INTERFACE,
        parts: &[
            "Text",
            "Press",
            "Toggle",
            "Choice",
            "Bar",
            "Field",
            "Menu",
            "Rows",
            "Each",
            "Dock",
            "Style",
            "Feel",
            "Tip",
            "Drag",
            "Holder",
            "Thumb",
            "Appear",
            "WorldPanel",
        ],
    },
    Group {
        name: "effects",
        icon: Icon::Spark,
        rows: &[&["fire", "smoke", "fountain", "sparks"], &["campfire", "column"]],
        flat: &[&["sparks"]],
        parts: &["Outline", "Effect", "Plume", "Sparks", "Stir"],
    },
    Group {
        name: "light",
        icon: Icon::Lamp,
        rows: &[&["lamp", "camera"], &["bakery"]],
        flat: &[&["lamp", "camera"]],
        parts: &["Lamp", "Lens", "Profile", "Baked", "Camera", "CameraArm", "Chase"],
    },
    Group {
        name: "physics",
        icon: Icon::Link,
        rows: &[JOINTS[0], &["line", "brittle"]],
        flat: JOINTS,
        parts: &["Body", "Collider", "Joint", "Shatters"],
    },
    Group {
        name: "characters",
        icon: Icon::Person,
        rows: &[&["person", "car"], &["hands"]],
        flat: &[&["person", "car"]],
        parts: &[
            "CharacterController",
            "Actor",
            "MoveRules",
            "Bones",
            "Fingers",
            "Walker",
            "Car",
            "Wheel",
            "Tracked",
            "Pinch",
            "Grasp",
            "Handheld",
        ],
    },
    Group {
        name: "sound",
        icon: Icon::Sound,
        rows: &[&["sound", "screen"]],
        flat: &[&["sound"]],
        parts: &["Sound", "Screen"],
    },
    Group {
        name: "behaviour",
        icon: Icon::Spark,
        rows: &[],
        flat: &[],
        parts: &["Signals", "Track", "Mind", "Formulas", "Lasting", "Synced"],
    },
];

const ALONE: [&str; 5] = ["empty", "lamp", "camera", "sound", "sparks"];

impl Group {
    pub fn rows(&self, flat: bool) -> &'static [&'static [&'static str]] {
        if flat { self.flat } else { self.rows }
    }
}

pub fn kinds(flat: bool) -> impl Iterator<Item = (Option<&'static Group>, &'static str)> {
    let known = GROUPS.iter().flat_map(move |group| {
        let kinds = group.rows(flat).iter().flat_map(|row| row.iter().copied());
        kinds.map(move |kind| (Some(group), kind))
    });
    [(None, "empty")].into_iter().chain(known)
}

pub fn group_of(part: &str) -> Option<usize> {
    GROUPS.iter().position(|group| group.parts.contains(&part))
}

fn fits(work: &Work, kind: &str, inside: bool) -> bool {
    let solid = if work.flat {
        crate::plane::KINDS.contains(&kind) && kind != "text"
    } else {
        crate::palette::SHAPES.contains(&kind) || crate::effects::KINDS.contains(&kind)
    };
    !inside || solid || ALONE.contains(&kind)
}

pub fn add(work: &Work, kind: &'static str, inside: bool) -> Item {
    let act = if inside {
        Act::AddInside(kind)
    } else {
        Act::Add(kind)
    };
    item(work.word("add", kind), "", act)
}

pub fn things(work: &Work, inside: bool) -> Vec<Vec<Item>> {
    let mut groups = Vec::new();
    for group in &GROUPS {
        let rows = group.rows(work.flat).iter().map(|row| {
            let kinds = row.iter().filter(|kind| fits(work, kind, inside));
            kinds.map(|kind| add(work, kind, inside)).collect::<Vec<_>>()
        });
        let mut rows: Vec<_> = rows.filter(|row| !row.is_empty()).collect();
        match rows.iter().map(Vec::len).sum() {
            0 => {}
            1 => groups.extend(rows.remove(0)),
            _ => groups.push(nested(work.word("group", group.name), group.icon, rows)),
        }
    }
    let mut out = vec![vec![add(work, "empty", inside)], groups];
    if !inside {
        out[0].push(item(work.t("things.more"), "", Act::Ask(Mode::Add)));
    }
    out
}

pub fn files(work: &Work) -> Item {
    let own = |key: &'static str, mode: Mode| item(work.t(key), "", Act::Ask(mode));
    let rows = vec![
        vec![
            own("make.scene", Mode::Scene),
            item(work.t("act.prefab"), "", Act::SavePrefab),
        ],
        vec![
            own("make.material", Mode::Material),
            own("make.shader", Mode::Shader),
        ],
        vec![
            own("make.script", Mode::Script),
            own("make.rules", Mode::Rules),
            own("make.check", Mode::Check),
            own("make.mind", Mode::Mind),
        ],
    ];
    nested(work.t("group.files"), Icon::Folder, rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everything_that_can_be_added_lies_in_one_group() {
        for flat in [false, true] {
            let listed: Vec<_> = kinds(flat).map(|(_, kind)| kind).collect();
            let own: HashSet<_> = listed.iter().copied().collect();
            assert_eq!(own.len(), listed.len());
            let solid: &[&str] = if flat {
                &crate::plane::KINDS
            } else {
                &crate::palette::SHAPES
            };
            let mut wanted: Vec<_> = solid.to_vec();
            wanted.extend(crate::gui::KINDS);
            wanted.extend(crate::lists::KINDS);
            wanted.extend(crate::gadgets::KINDS);
            wanted.extend(["door", "swing", "spring", "chain"]);
            wanted.extend(["person", "car", "lamp", "camera", "sound", "empty", "text"]);
            if !flat {
                wanted.extend(crate::effects::KINDS);
                wanted.extend(["line", "brittle", "land", "screen", "board", "bakery", "hands"]);
            }
            let missing: Vec<_> = wanted.iter().filter(|kind| !own.contains(*kind)).collect();
            assert!(missing.is_empty(), "{missing:?}");
        }
    }

    #[test]
    fn every_part_of_the_engine_lies_in_one_group() {
        let mut registry = thrust_play::reflect::Registry::default();
        thrust_play::engine_types(&mut registry);
        for kind in registry.components() {
            let count = GROUPS.iter().filter(|group| group.parts.contains(&kind.name));
            let wanted = !matches!(
                kind.name,
                "Thing" | "Name" | "Place" | "Speech" | "ShatterPiece" | "Elsewhere"
            );
            assert_eq!(count.count(), usize::from(wanted), "{}", kind.name);
        }
    }
}
