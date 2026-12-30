use crate::commands::{of_rust, of_sharp};
use crate::script::thrust::known;
use std::collections::BTreeSet;

const PRELUDE: &str = include_str!("../../thrust-play/src/lua/prelude.lua");
const LIBRARY: &str = include_str!("csharp/Me.cs");
const ORDERS: &str = include_str!("../../thrust-play/src/blocks/orders.rs");
const MANUAL: &str = include_str!("../../../docs/manual.md");

const WAITS: &str = "a method runs to its end in each step, so it counts the seconds in a value of its part";
const MATH: &str = "the language has its own";

const NOT_IN_LUA: [(&str, &str); 6] = [
    ("wait_until", "while not ... do wait() end"),
    ("length", "#list, and vectors have length()"),
    ("sin", "math.sin takes radians"),
    ("cos", "math.cos takes radians"),
    ("asin", "math.asin gives radians"),
    ("atan2", "math.atan2 gives radians"),
];

const NOT_IN_OTHERS: [(&str, &str); 26] = [
    ("changes", "compare with a value of the part"),
    ("wait", WAITS),
    ("wait_until", WAITS),
    ("start", "a yes or no in the part, false at first"),
    ("thing", "nearest gives the same, or nothing"),
    ("vec", MATH),
    ("length", MATH),
    ("text", MATH),
    ("number", MATH),
    ("round", MATH),
    ("floor", MATH),
    ("ceil", MATH),
    ("abs", MATH),
    ("asin", MATH),
    ("atan2", MATH),
    ("sqrt", MATH),
    ("min", MATH),
    ("max", MATH),
    ("limit", MATH),
    ("mix", MATH),
    ("closer", MATH),
    ("pick", "random gives the place in the list"),
    ("to_json", "JsonSerializer of .NET, serde_json"),
    ("from_json", "JsonDocument of .NET, serde_json"),
    ("sin", MATH),
    ("cos", MATH),
];

const LUA_NAMES: [(&str, &str); 15] = [
    ("floor", "math.floor"),
    ("ceil", "math.ceil"),
    ("abs", "math.abs"),
    ("sqrt", "math.sqrt"),
    ("min", "math.min"),
    ("max", "math.max"),
    ("round", "blocks.round"),
    ("limit", "blocks.limit"),
    ("mix", "blocks.mix"),
    ("closer", "blocks.closer"),
    ("pick", "blocks.pick"),
    ("to_json", "blocks.to_json"),
    ("from_json", "blocks.from_json"),
    ("text", "tostring"),
    ("number", "tonumber"),
];

const RUST_NAMES: [(&str, &str); 29] = [
    ("move", "shift"),
    ("velocity", "speed"),
    ("jump_up", "jump"),
    ("paint", "color"),
    ("show", "hide"),
    ("set_picture", "picture"),
    ("set_figure", "figure"),
    ("set_frame", "frame"),
    ("set_layer", "layer"),
    ("set_sparks", "sparks"),
    ("play_sound", "sound"),
    ("stop_sounds", "quiet"),
    ("set_volume", "volume"),
    ("go_to_scene", "scene"),
    ("distance_to", "distance"),
    ("count_of", "count"),
    ("mouse_at", "mouse"),
    ("set_turn", "set_rotation"),
    ("turn_all", "rotate_to"),
    ("rotation_of", "rotation"),
    ("turn_slowly", "swing"),
    ("close_menu", "open_menu"),
    ("deed_done", "end_deed"),
    ("deed_failed", "end_deed"),
    ("get", "value_at"),
    ("set", "put_value"),
    ("known", "is_true"),
    ("print", "log"),
    ("hear", "messages"),
];

const RUST_VALUES: [(&str, &str); 6] = [
    ("x", "set_x"),
    ("y", "set_y"),
    ("z", "set_z"),
    ("touch", "touches"),
    ("apart", "touches"),
    ("click", "clicked"),
];

const SHARP_NAMES: [(&str, &str); 6] = [
    ("touch", "Touches"),
    ("apart", "Touches"),
    ("key", "Pressed"),
    ("click", "Clicked"),
    ("mouse", "MouseOn"),
    ("hear", "Messages"),
];

type Names = [(&'static str, &'static str)];

fn renamed(name: &str, list: &Names) -> Option<&'static str> {
    let found = list.iter().find(|(own, _)| *own == name);
    found.map(|(_, other)| *other)
}

fn wanted() -> BTreeSet<&'static str> {
    let commands = known::commands().map(|command| command.name);
    let values = known::PROPERTIES.iter().map(|(name, ..)| *name);
    let events = known::EVENTS.into_iter().filter(|name| *name != "step");
    commands.chain(values).chain(events).collect()
}

fn compare(allowed: &Names, has: impl Fn(&str) -> bool) {
    let wanted = wanted();
    for (name, why) in allowed {
        assert!(wanted.contains(name) && !why.is_empty(), "{name}");
        assert!(!has(name), "{name} is there, it needs no exception");
    }
    let missing = wanted.into_iter().filter(|name| !has(name));
    let missing: Vec<_> = missing.filter(|name| renamed(name, allowed).is_none()).collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn lua_has_every_command() {
    let actions: BTreeSet<_> = crate::lua::actions().collect();
    let (_, heads) = PRELUDE.split_once("local heads = {").unwrap();
    let heads: BTreeSet<_> = heads
        .split('}')
        .next()
        .unwrap()
        .split([',', '='])
        .map(str::trim)
        .collect();
    let has = |name: &str| {
        let lua = known::find(name).map_or(name, |command| command.lua);
        let global = renamed(name, &LUA_NAMES).unwrap_or(name);
        let there = || crate::lua::read(&[("own", &format!("assert({global})"))]).is_ok();
        actions.contains(lua)
            || heads.contains(name)
            || known::property(name).is_some()
            || matches!(name, "glide" | "turn_slowly" | "click")
            || there()
    };
    compare(&NOT_IN_LUA, has);
    let known: BTreeSet<_> = known::commands().map(|command| command.lua).collect();
    let more: Vec<_> = actions.difference(&known).collect();
    assert!(more.is_empty(), "ThrustScript lacks {more:?}");
}

#[test]
fn sharp_has_every_command() {
    let names: BTreeSet<_> = of_sharp().iter().map(|(name, _)| *name).collect();
    compare(&NOT_IN_OTHERS, |name| {
        let own = renamed(name, &SHARP_NAMES).map(str::to_owned);
        names.contains(own.unwrap_or_else(|| crate::commands::pascal(name)).as_str())
    });
}

#[test]
fn rust_has_every_command() {
    let names: BTreeSet<_> = of_rust().collect();
    compare(&NOT_IN_OTHERS, |name| {
        let own = renamed(name, &RUST_NAMES).or(renamed(name, &RUST_VALUES));
        names.contains(own.unwrap_or(name))
    });
    for (name, own) in RUST_NAMES {
        let row = format!("| `{name}` | `{own}(");
        assert!(MANUAL.contains(&row), "docs/manual.md needs a row {row}");
    }
}

#[test]
fn every_order_of_sharp_is_understood() {
    let mut count = 0;
    for call in [
        "Do(\"",
        "Text(\"",
        "Flag(\"",
        "Number(\"",
        "List(\"",
        "Spot(\"",
        "All(\"",
    ] {
        for (at, _) in LIBRARY.match_indices(call) {
            let name = LIBRARY[at + call.len()..].split('"').next().unwrap();
            assert!(ORDERS.contains(&format!("\"{name}\"")), "{name}");
            count += 1;
        }
    }
    assert!(count > 120, "{count}");
}
