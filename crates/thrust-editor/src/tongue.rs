use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tongue {
    Rust,
    Sharp,
    Blocks,
    Lua,
    Thrust,
    Shader,
    Rules,
    Minds,
}

const RUST: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while",
];

const SHARP: &[&str] = &[
    "abstract",
    "as",
    "base",
    "bool",
    "break",
    "byte",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delegate",
    "do",
    "double",
    "else",
    "enum",
    "false",
    "finally",
    "float",
    "for",
    "foreach",
    "get",
    "if",
    "in",
    "int",
    "interface",
    "internal",
    "is",
    "long",
    "namespace",
    "new",
    "null",
    "object",
    "out",
    "override",
    "partial",
    "private",
    "protected",
    "public",
    "readonly",
    "record",
    "ref",
    "return",
    "sealed",
    "set",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unsafe",
    "using",
    "var",
    "virtual",
    "void",
    "when",
    "where",
    "while",
];

const SHARP_COMMON: &[&str] = &[
    "All",
    "Clock",
    "Controls",
    "Delta",
    "Entity",
    "Forward",
    "Game",
    "Grounded",
    "Held",
    "MathF",
    "Position",
    "Pressed",
    "Quaternion",
    "Random",
    "Rotation",
    "Shared",
    "Spawn",
    "Touches",
    "Vector3",
    "Velocity",
    "Without",
    "foreach",
    "partial",
    "public",
    "readonly",
    "return",
    "static",
    "struct",
];

const RUST_COMMON: &[&str] = &[
    "Commands",
    "Controls",
    "Default",
    "Entity",
    "Quat",
    "Query",
    "ResMut",
    "String",
    "Touches",
    "Vec3",
    "Without",
    "clamp",
    "commands",
    "continue",
    "delta",
    "despawn",
    "each",
    "filter",
    "forward",
    "grounded",
    "held",
    "length",
    "normalize_or_zero",
    "part",
    "position",
    "prelude",
    "pressed",
    "resource",
    "return",
    "rotation",
    "spawn",
    "start",
    "struct",
    "thrust_play",
    "velocity",
    "while",
];

const LUA: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local",
    "nil", "not", "or", "part", "repeat", "return", "self", "shared", "then", "true", "until", "while",
];

const THRUST: &[&str] = &[
    "and", "break", "choose", "down", "else", "every", "extends", "false", "for", "forever", "function",
    "given", "gives", "if", "in", "me", "needs", "not", "nothing", "once", "or", "other", "per", "private",
    "repeat", "return", "second", "shared", "step", "stop", "talk", "to", "true", "when", "where", "while",
];

const SHADER: &[&str] = &[
    "bool", "break", "const", "continue", "else", "false", "float", "for", "if", "in", "inout", "int",
    "mat2", "mat3", "mat4", "out", "return", "true", "uniform", "vec2", "vec3", "vec4", "void", "while",
];

const SHADER_COMMON: &[&str] = &[
    "abs",
    "away",
    "clamp",
    "color",
    "cos",
    "cross",
    "distance",
    "dress",
    "dressSurface",
    "exp",
    "fbm",
    "float",
    "floor",
    "fract",
    "glow",
    "inout",
    "length",
    "max",
    "metal",
    "min",
    "mix",
    "mod",
    "normal",
    "normalize",
    "place",
    "ramp",
    "return",
    "roughness",
    "shade",
    "sin",
    "smoothstep",
    "sqrt",
    "step",
    "time",
    "uniform",
    "valueNoise",
    "vec2",
    "vec3",
    "vec4",
    "view",
];

const RULES: &[&str] = &["always", "never", "not"];

const MINDS: &[&str] = &[
    "and", "choose", "else", "false", "if", "mind", "not", "or", "repeat", "true", "until", "use", "wait",
    "want", "when",
];

const MINDS_COMMON: &[&str] = &[
    "act",
    "act_once",
    "change_fact",
    "count",
    "distance",
    "follow",
    "forget",
    "grounded",
    "heard",
    "know",
    "near",
    "play_sound",
    "random",
    "remove",
    "say",
    "send",
    "sees",
    "set",
    "touches",
    "walk_to",
];

const RULES_COMMON: &[&str] = &["heard", "near", "part_of", "scene", "shared_", "thing", "touches"];

fn lua_common() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let own = [
            "all",
            "click",
            "common",
            "copied",
            "delta",
            "direction",
            "function",
            "ipairs",
            "length",
            "local",
            "math",
            "message",
            "nearest",
            "require",
            "return",
            "shared",
            "start",
            "string",
            "table",
            "thing",
            "tostring",
            "touch",
            "update",
        ];
        own.into_iter().chain(thrust_play_build::lua::actions()).collect()
    })
}

fn sharp_common() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let commands = thrust_play_build::commands::of_sharp().iter();
        let own = SHARP_COMMON.iter().copied();
        own.chain(commands.map(|(name, _)| *name)).collect()
    })
}

fn rust_common() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let commands = thrust_play_build::commands::of_rust();
        RUST_COMMON.iter().copied().chain(commands).collect()
    })
}

fn word(text: &str) -> String {
    let letters = text.trim_start().chars();
    letters
        .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
        .collect()
}

impl Tongue {
    pub const ALL: [Self; 5] = [Self::Blocks, Self::Thrust, Self::Lua, Self::Rust, Self::Sharp];

    pub fn known(path: &Path) -> bool {
        let end = path.extension().and_then(|end| end.to_str());
        Self::ALL.iter().any(|tongue| end == Some(tongue.end()))
    }

    pub fn of(path: &Path) -> Self {
        let end = path.extension().and_then(|end| end.to_str());
        let found = Self::ALL.into_iter().find(|tongue| end == Some(tongue.end()));
        match found {
            None if end == Some("glsl") => Self::Shader,
            None if end == Some("rules") => Self::Rules,
            None if end == Some("mind") => Self::Minds,
            None if end == Some(thrust_play_build::blocks::packs::END) => Self::Lua,
            found => found.unwrap_or(Self::Rust),
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Self::Shader => "shaders",
            Self::Rules => "rules",
            Self::Minds => "minds",
            _ => "scripts",
        }
    }

    pub fn is_text(self) -> bool {
        matches!(self, Self::Rules | Self::Minds)
    }

    pub fn end(self) -> &'static str {
        match self {
            Self::Rust => "rs",
            Self::Sharp => "cs",
            Self::Blocks => "blocks",
            Self::Lua => "lua",
            Self::Thrust => "thrust",
            Self::Shader => "glsl",
            Self::Rules => "rules",
            Self::Minds => "mind",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Sharp => "C#",
            Self::Blocks => "Blocks",
            Self::Lua => "Lua",
            Self::Thrust => "ThrustScript",
            Self::Shader => "GLSL",
            Self::Rules => "Rules",
            Self::Minds => "Mind",
        }
    }

    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Rust => RUST,
            Self::Sharp => SHARP,
            Self::Lua => LUA,
            Self::Thrust => THRUST,
            Self::Shader => SHADER,
            Self::Rules => RULES,
            Self::Minds => MINDS,
            Self::Blocks => &[],
        }
    }

    pub fn common(self) -> &'static [&'static str] {
        match self {
            Self::Rust => rust_common(),
            Self::Sharp => sharp_common(),
            Self::Lua => lua_common(),
            Self::Shader => SHADER_COMMON,
            Self::Rules => RULES_COMMON,
            Self::Minds => MINDS_COMMON,
            Self::Blocks | Self::Thrust => &[],
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Self::Lua => "--",
            Self::Rules => "%",
            _ => "//",
        }
    }

    pub fn is_named_by_file(self) -> bool {
        matches!(self, Self::Blocks | Self::Lua | Self::Thrust)
    }

    pub fn parts(self, path: &Path, text: &str) -> Vec<String> {
        let own = || {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            vec![thrust_play_build::blocks::part_name(&stem)]
        };
        match self {
            Self::Shader | Self::Rules | Self::Minds => Vec::new(),
            Self::Blocks | Self::Thrust => own(),
            Self::Lua => {
                let mut lines = text
                    .lines()
                    .map(|line| line.split("--").next().unwrap_or_default());
                let makes = lines.any(|line| {
                    let call = line
                        .rsplit('=')
                        .find_map(|piece| piece.trim_start().strip_prefix("part"));
                    call.is_some_and(|rest| rest.trim_start().starts_with(['{', '(']))
                });
                if makes { own() } else { Vec::new() }
            }
            Self::Rust => {
                let lines = text.lines().filter_map(|line| line.strip_prefix("part!("));
                lines.map(word).collect()
            }
            Self::Sharp => {
                let pieces = text.split("[Part]").skip(1);
                let names = pieces.filter_map(|piece| Some(word(piece.split_once("partial struct ")?.1)));
                names.collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recipe_exists_in_every_language_and_makes_its_part() {
        for tongue in Tongue::ALL {
            for recipe in crate::project::RECIPES {
                let file = format!("scripts/{recipe}.{}", tongue.end());
                let text = std::fs::read_to_string(crate::project::templates().join(file)).unwrap();
                let text = text.replace("@KIND@", "Door");
                if tongue == Tongue::Blocks {
                    thrust_play_build::blocks::Program::read(&text).unwrap();
                    continue;
                }
                if tongue == Tongue::Thrust {
                    let path = Path::new("scripts/door.thrust");
                    thrust_play_build::loose::read(&[(path, &text)]).unwrap();
                    assert_eq!(tongue.parts(path, &text), ["Door"]);
                    continue;
                }
                if tongue == Tongue::Lua {
                    let sheets = thrust_play_build::lua::read(&[("door", &text)]).unwrap();
                    assert!(sheets[0].is_part);
                }
                assert_eq!(
                    tongue.parts(Path::new("scripts/door.lua"), &text),
                    ["Door"],
                    "{recipe}"
                );
            }
        }
    }

    #[test]
    fn the_editor_knows_every_language_of_the_game() {
        let mut own = Tongue::ALL.map(Tongue::end);
        let mut played: Vec<_> = thrust_play_build::tongues::ALL
            .iter()
            .map(|row| row.end)
            .collect();
        own.sort_unstable();
        played.sort_unstable();
        assert_eq!(played, own);
    }

    #[test]
    fn every_shader_that_comes_along_can_be_read() {
        for recipe in crate::project::SHADERS {
            let file = format!("shaders/{recipe}.glsl");
            let text = std::fs::read_to_string(crate::project::templates().join(file)).unwrap();
            let shade = thrust_play::shade::Shade::read(&text).unwrap();
            assert!(!shade.dials.is_empty(), "{recipe}");
        }
    }
}
