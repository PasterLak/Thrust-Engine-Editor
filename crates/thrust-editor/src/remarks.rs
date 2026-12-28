use crate::tongue::Tongue;
use std::collections::HashMap;
use std::path::Path;

pub type Remarks = HashMap<String, String>;

struct Reader<'a> {
    part: Option<String>,
    said: Vec<String>,
    note: &'a str,
}

fn cleaned(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for letter in text.trim_start_matches(['/', '-', '!']).chars() {
        match letter {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(letter),
            _ => {}
        }
    }
    out.trim().to_owned()
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(letter.to_lowercase());
    }
    out
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '_')
}

fn field(tongue: Tongue, line: &str) -> Option<String> {
    let name = match tongue {
        Tongue::Rust => line.trim_start().strip_prefix("pub ")?.split_once(':')?.0,
        Tongue::Sharp => {
            let line = line.trim_start().strip_prefix("public ")?;
            let head = line.split(['=', ';', '(', '{']).next()?;
            return head
                .split_whitespace()
                .last()
                .filter(|name| is_name(name))
                .map(snake);
        }
        Tongue::Lua => line.split_once('=')?.0,
        Tongue::Thrust if !line.starts_with(char::is_whitespace) => {
            line.trim_start_matches("shared ").split_once('=')?.0
        }
        _ => return None,
    };
    let name = name.trim();
    is_name(name).then(|| name.to_owned())
}

impl Reader<'_> {
    fn enter(&mut self, tongue: Tongue, line: &str, parts: &[String]) {
        let struct_name = || {
            let rest = line.split_once("struct ")?.1;
            let name = rest
                .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
                .next()?;
            parts.iter().find(|part| *part == name).cloned()
        };
        let next = match tongue {
            Tongue::Rust | Tongue::Sharp => struct_name(),
            Tongue::Lua => line.split_once('=').and_then(|(_, made)| {
                let rest = made.trim_start().strip_prefix("part")?.trim_start();
                rest.starts_with(['{', '(']).then(|| parts.first().cloned())?
            }),
            _ => None,
        };
        if next.is_some() {
            self.part = next;
            self.said.clear();
        }
    }

    fn line(&mut self, tongue: Tongue, line: &str, out: &mut Remarks) {
        let bare = line.trim();
        if let Some(text) = bare.strip_prefix(self.note) {
            self.said.push(cleaned(text));
            return;
        }
        if bare.starts_with("#[") || bare.starts_with('[') {
            return;
        }
        let said = std::mem::take(&mut self.said);
        if tongue != Tongue::Thrust && line.starts_with('}') {
            self.part = None;
        }
        let (code, tail) = line
            .rsplit_once(self.note)
            .map_or((line, ""), |(code, tail)| (code, tail));
        let Some((part, field)) = self.part.as_ref().zip(field(tongue, code)) else {
            return;
        };
        let said = said.join(" ");
        let text = if said.trim().is_empty() {
            cleaned(tail)
        } else {
            said.trim().to_owned()
        };
        let shared = tongue == Tongue::Thrust && line.starts_with("shared ");
        let part = if shared { "Everyone" } else { part };
        if !text.is_empty() {
            out.insert(format!("{part}.{field}"), text);
        }
    }
}

pub fn gather(path: &Path, text: &str, parts: &[String], out: &mut Remarks) {
    let tongue = Tongue::of(path);
    let mut reader = Reader {
        part: parts.first().filter(|_| tongue == Tongue::Thrust).cloned(),
        said: Vec::new(),
        note: tongue.note(),
    };
    for line in text.lines() {
        reader.enter(tongue, line, parts);
        reader.line(tongue, line, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str, text: &str) -> Remarks {
        let path = Path::new(file);
        let parts = Tongue::of(path).parts(path, text);
        let mut out = Remarks::new();
        gather(path, text, &parts, &mut out);
        out
    }

    #[test]
    fn comments_above_and_behind_fields_are_kept_in_every_language() {
        let rust = "pub struct Other {\n    /// No\n    pub quiet: f32,\n}\n\npub struct Knock {\n    /// Softer knocks\n    /// are not heard\n    #[allow(dead_code)]\n    pub quiet: f32,\n    pub loud: f32,\n}\npart!(Knock { quiet: 1.0, loud: 2.0 });\n";
        let own = read("scripts/knock.rs", rust);
        assert_eq!(own["Knock.quiet"], "Softer knocks are not heard");
        assert_eq!(own.len(), 1);
        let sharp = "[Part]\npublic partial struct Knock\n{\n    /// <summary>How far it goes</summary>\n    public float WayOut = 1f;\n    public float Loud = 2f; // Volume\n}\n";
        let own = read("scripts/Knock.cs", sharp);
        assert_eq!(own["Knock.way_out"], "How far it goes");
        assert_eq!(own["Knock.loud"], "Volume");
        let lua = "local Player = part {\n    -- Metres a second\n    walk_speed = 1.8,\n    sense = 0.12, -- Mouse\n    yaw = 0,\n}\n\n-- Not a field\nlocal other = 1\n";
        let own = read("scripts/player.lua", lua);
        assert_eq!(own["Player.walk_speed"], "Metres a second");
        assert_eq!(own["Player.sense"], "Mouse");
        assert_eq!(own.len(), 2);
        let thrust = "// All coins\nshared coins = 0\n// Degrees a second\nturn_speed = 90\n\nevery step {\n    // Hidden\n    way = 1\n}\n";
        let own = read("scripts/coin.thrust", thrust);
        assert_eq!(own["Everyone.coins"], "All coins");
        assert_eq!(own["Coin.turn_speed"], "Degrees a second");
        assert_eq!(own.len(), 2);
    }

    #[test]
    fn the_recipes_of_new_scripts_can_be_read() {
        for recipe in crate::project::RECIPES {
            for tongue in Tongue::ALL {
                let file = format!("scripts/{recipe}.{}", tongue.end());
                let text = std::fs::read_to_string(crate::project::templates().join(&file)).unwrap();
                read(&file, &text.replace("@KIND@", "Door"));
            }
        }
    }
}
