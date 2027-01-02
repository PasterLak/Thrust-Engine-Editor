use crate::words::{Language, find, tips};
use crate::work::{Work, blank_material, usual_of};
use crate::{cars, joints, signals};
use serde_json::Value;
use thrust_ui::{Held, Rect, Ui};

const ACTOR_SHOWN: [&str; 15] = [
    "playing",
    "clip",
    "repeat",
    "pace",
    "fade",
    "standing",
    "walking",
    "running",
    "walk_speed",
    "run_speed",
    "smooth",
    "falling",
    "in_place",
    "gesture",
    "gesture_from",
];

pub fn is_inner(part: &str, field: &str) -> bool {
    match part {
        "CharacterController" => matches!(field, "floor" | "wall" | "roof" | "landed"),
        "CameraArm" => matches!(field, "made" | "reach"),
        "Bar" => field == "changed",
        "Toggle" => matches!(field, "changed" | "flip"),
        "Choice" => matches!(field, "changed" | "word"),
        "Feel" => field == "was_over",
        "Tip" => matches!(field, "over" | "time"),
        "Drag" => matches!(field, "held" | "from" | "shift" | "dropped"),
        "Holder" => matches!(field, "over" | "got"),
        "Thumb" => matches!(field, "down" | "way"),
        "Each" => field == "known",
        "Mind" => matches!(field, "given" | "answer" | "memory"),
        "Walker" => matches!(field, "going" | "wish" | "rest" | "walks" | "home"),
        "Actor" => !ACTOR_SHOWN.contains(&field),
        "Field" => matches!(field, "done" | "behind"),
        "Joint" => !joints::is_known(field),
        "Car" | "Wheel" | "Chase" => cars::HIDDEN.contains(&field),
        "Cloth" => field == "renew",
        "Shatters" => field == "done",
        "ShatterPiece" => true,
        "Synced" => matches!(field, "owner" | "away"),
        "Multiplayer" => !matches!(field, "port" | "seats" | "messages" | "values"),
        "Fingers" => field == "seen",
        "Language" => field == "offers",
        "Grasp" => matches!(field, "near" | "away" | "holds"),
        "Handheld" => matches!(field, "hand" | "trigger" | "primary"),
        "Pinch" => matches!(field, "near" | "holds" | "load"),
        "WorldPanel" => field == "over",
        "Tracked" => field != "follows",
        "Track" => matches!(field, "frames" | "lines" | "cues" | "home" | "at"),
        "Land" => matches!(field, "heights" | "paint" | "cells"),
        "Tiles" => matches!(field, "map" | "kinds" | "moving"),
        _ => field == "memory",
    }
}

pub fn is_built_in(language: Language, part: &str) -> bool {
    part != "Shader" && find(language, &format!("about.part.{part}")).is_some()
}

pub fn of(language: Language, part: &str, field: &str) -> Option<&'static str> {
    let field = match part {
        signals::PART | crate::moving::PART => field.rsplit('.').next().unwrap_or(field),
        _ => field,
    };
    tips::find(language, &format!("{part}.{field}"))
}

fn shown(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) if text.is_empty() => "\"\"".to_owned(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().map_or_else(String::new, |own| {
            let own = (own * 10_000.0).round() / 10_000.0;
            own.to_string()
        }),
        Value::Array(list) => list.iter().map(shown).collect::<Vec<_>>().join(" "),
        _ => value.to_string(),
    }
}

fn usual(work: &Work, part: &str, field: &str) -> Value {
    if part == "Shader" {
        let worn = work.shader_worn();
        let dials = worn
            .iter()
            .flat_map(|(shader, _)| shader.shade.iter())
            .flat_map(|shade| &shade.dials);
        let mut found = dials.filter(|dial| dial.name == field);
        return found.next().map(usual_of).unwrap_or_default();
    }
    let blank = if part == "Material" {
        blank_material()
    } else {
        work.blank(part)
    };
    blank.get(field).cloned().unwrap_or_default()
}

pub fn about(work: &Work, part: &str, field: &str, kind: &'static str) -> String {
    if let Some(tip) = of(work.language, part, field) {
        return tip.to_owned();
    }
    if let Some(remark) = work.remarks.get(&format!("{part}.{field}")) {
        return remark.clone();
    }
    let usual = shown(&usual(work, part, field));
    let kind = work.t(kind);
    if usual.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind}\n{}", work.t("holds.first").replace('#', &usual))
    }
}

pub fn rests(ui: &Ui, rect: Rect) -> bool {
    !ui.pointer.down && !ui.is_typing() && ui.over(rect)
}

pub fn show(ui: &mut Ui, rect: Rect, title: &str, about: &str) {
    let held = Held {
        over: true,
        ..Held::default()
    };
    ui.tooltip(held, rect, &format!("{title}\n{about}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const LANGUAGES: [Language; 3] = [Language::English, Language::Russian, Language::German];

    fn fields() -> Vec<(String, String)> {
        let mut registry = thrust_play::reflect::Registry::default();
        thrust_play::engine_types(&mut registry);
        let parts = registry
            .components()
            .iter()
            .map(|kind| (kind.name, (kind.kind)()));
        let world = registry.resources().iter().map(|kind| (kind.name, (kind.kind)()));
        let mut out = Vec::new();
        for (name, kind) in parts.chain(world) {
            if !thrust_play::INNER.contains(&name) {
                let own = crate::inspector::split(&kind);
                out.extend(own.into_iter().map(|(field, _)| (name.to_owned(), field)));
            }
        }
        let material = crate::inspector::split(crate::work::MATERIAL);
        out.extend(
            material
                .into_iter()
                .map(|(field, _)| ("Material".to_owned(), field)),
        );
        let blank = blank_material();
        let traits = crate::traits::rows(&blank);
        let traits = traits.map(|(field, _)| (crate::traits::PART.to_owned(), field));
        out.extend(traits);
        out.retain(|(part, field)| !is_inner(part, field) && !matches!(part.as_str(), "Name" | "Everyone"));
        out
    }

    #[test]
    fn every_field_of_the_engine_has_a_name_and_a_tip_in_every_language() {
        let mut missing = Vec::new();
        let mut known = HashSet::new();
        for (part, field) in fields() {
            if signals::listed(&part).is_some() {
                continue;
            }
            for language in LANGUAGES {
                if of(language, &part, &field).is_none_or(str::is_empty) {
                    missing.push(format!("tip of {part}.{field}"));
                }
                let own = find(language, &format!("field.{part}.{field}"));
                if own
                    .or_else(|| find(language, &format!("field.{field}")))
                    .is_none()
                {
                    missing.push(format!("name of {part}.{field}"));
                }
            }
            known.insert(format!("{part}.{field}"));
        }
        for field in ["when", "of", "does", "to", "what", "only", "wait", "once"] {
            assert!(
                LANGUAGES
                    .iter()
                    .all(|language| of(*language, signals::PART, &format!("0.{field}")).is_some())
            );
            known.insert(format!("{}.{field}", signals::PART));
        }
        for field in crate::moving::FIELDS {
            let tip = |language| of(language, crate::moving::PART, &format!("0.{field}"));
            let name = |language| find(language, &format!("moving.{field}"));
            assert!(
                LANGUAGES
                    .iter()
                    .all(|own| tip(*own).is_some() && name(*own).is_some())
            );
            known.insert(format!("{}.{field}", crate::moving::PART));
        }
        missing.dedup();
        assert!(missing.is_empty(), "{missing:#?}");
        let pages = ["set.", "render.", "vr.", "start.", "rooms."];
        let old: Vec<_> = tips::keys()
            .filter(|key| !known.contains(*key) && !pages.iter().any(|page| key.starts_with(page)))
            .collect();
        assert!(old.is_empty(), "{old:?}");
    }

    #[test]
    fn every_setting_has_a_name_and_a_tip_in_every_language() {
        let sources = [
            include_str!("settings.rs"),
            include_str!("parcel.rs"),
            include_str!("rendering.rs"),
            include_str!("goggles.rs"),
            include_str!("rooms.rs"),
            include_str!("start/fresh.rs"),
        ];
        let calls = ["row", "number", "toggle", "text", "choice", "pick"];
        let mut keys: Vec<&str> = vec![
            "set.width",
            "set.height",
            "set.snap.move",
            "set.snap.turn",
            "set.snap.size",
            "set.mipmaps",
            "set.atlas",
            "render.width",
            "render.height",
            "rooms.exports",
            "rooms.assets",
            "rooms.compiler",
        ];
        for source in sources {
            for piece in source.split("form.").skip(1) {
                let Some((call, rest)) = piece.split_once('(') else {
                    continue;
                };
                let key = rest
                    .trim_start()
                    .strip_prefix('"')
                    .filter(|_| calls.contains(&call));
                keys.extend(key.and_then(|key| key.split('"').next()));
            }
        }
        assert!(keys.len() > 40, "{}", keys.len());
        for key in &keys {
            for language in LANGUAGES {
                assert!(find(language, key).is_some(), "name of {key}");
                assert!(tips::find(language, key).is_some(), "tip of {key}");
            }
        }
        let all: HashSet<_> = tips::keys().collect();
        assert_eq!(all.len(), tips::keys().count());
    }
}
