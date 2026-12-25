use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tongue {
    Rust,
    Sharp,
    Blocks,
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

fn word(text: &str) -> String {
    let letters = text.trim_start().chars();
    letters
        .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
        .collect()
}

impl Tongue {
    pub const ALL: [Self; 3] = [Self::Blocks, Self::Rust, Self::Sharp];

    pub fn known(path: &Path) -> bool {
        let end = path.extension().and_then(|end| end.to_str());
        Self::ALL.iter().any(|tongue| end == Some(tongue.end()))
    }

    pub fn of(path: &Path) -> Self {
        let end = path.extension().and_then(|end| end.to_str());
        let found = Self::ALL.into_iter().find(|tongue| end == Some(tongue.end()));
        found.unwrap_or(Self::Rust)
    }

    pub fn end(self) -> &'static str {
        match self {
            Self::Rust => "rs",
            Self::Sharp => "cs",
            Self::Blocks => "blocks",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Sharp => "C#",
            Self::Blocks => "Blocks",
        }
    }

    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Rust => RUST,
            Self::Sharp => SHARP,
            Self::Blocks => &[],
        }
    }

    pub fn common(self) -> &'static [&'static str] {
        match self {
            Self::Rust => RUST_COMMON,
            Self::Sharp => SHARP_COMMON,
            Self::Blocks => &[],
        }
    }

    pub fn parts(self, text: &str) -> Vec<String> {
        match self {
            Self::Blocks => Vec::new(),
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
                assert_eq!(tongue.parts(&text), ["Door"], "{recipe}");
            }
        }
    }
}
