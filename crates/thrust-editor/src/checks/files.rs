use crate::builder::goods;
use crate::project::{SCENE_END, scene_name};
use std::collections::HashSet;
use std::path::Path;

const ASSETS: &str = "assets/";
const ENDS: [&str; 14] = [
    "png", "jpg", "jpeg", "tga", "bmp", "hdr", "exr", "glb", "gltf", "obj", "fbx", "wav", "ogg", "mp3",
];
const SILENT: [&str; 6] = ["txt", "md", "license", "bin", "block", "ttf"];
const LONGEST: usize = 60;

#[derive(Default)]
pub struct Files {
    pub all: Vec<String>,
    pub scenes: Vec<String>,
    pub unused: Vec<String>,
    pub uses: Vec<(String, String)>,
    pub missing: Vec<(String, String)>,
    pub mentions: Vec<(String, String)>,
    known: HashSet<String>,
}

fn end_of(path: &str) -> String {
    let end = path.rsplit_once('.').map_or(path, |(_, end)| end);
    end.to_lowercase()
}

fn quoted(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for line in text.lines() {
        let mut pieces = line.split('"');
        pieces.next();
        while let (Some(inside), Some(_)) = (pieces.next(), pieces.next()) {
            let short = !inside.is_empty() && inside.len() <= LONGEST;
            if short && !inside.contains(['{', '\\']) {
                found.push(inside);
            }
        }
    }
    found
}

impl Files {
    pub fn read(root: &Path) -> Self {
        let mut own = Self::default();
        for folder in ["assets", "materials", "scenes", "prefabs", "scripts", "shaders"] {
            let mut found = Vec::new();
            let _ = goods::files(&root.join(folder), "", &mut found);
            own.all
                .extend(found.into_iter().map(|path| format!("{folder}/{path}")));
        }
        own.all.sort();
        own.known = own.all.iter().cloned().collect();
        let scenes = own.all.iter().filter(|path| path.ends_with(SCENE_END));
        own.scenes = scenes.map(|path| scene_name(&root.join(path))).collect();
        if let Ok(used) = goods::used(root) {
            let used: HashSet<_> = used.into_iter().collect();
            let bare = |path: &&String| {
                let short = path.strip_prefix(ASSETS);
                short.is_some_and(|short| !used.contains(short) && !SILENT.contains(&end_of(short).as_str()))
            };
            own.unused = own.all.iter().filter(bare).cloned().collect();
        }
        let texts = |path: &&String| {
            let stored = path.starts_with("materials/") || path.starts_with("prefabs/");
            path.starts_with("scripts/") || (stored && path.ends_with(".json"))
        };
        for path in own.all.iter().filter(texts) {
            let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
            for word in quoted(&text) {
                match own.asset(word) {
                    Some(Ok(file)) => own.uses.push((path.clone(), file)),
                    Some(Err(file)) => own.missing.push((path.clone(), file)),
                    None if path.starts_with("scripts/") => {
                        own.mentions.push((path.clone(), word.to_owned()));
                    }
                    None => {}
                }
            }
        }
        own
    }

    pub fn asset(&self, word: &str) -> Option<Result<String, String>> {
        let long = format!("{ASSETS}{word}");
        if self.known.contains(&long) {
            return Some(Ok(long));
        }
        let place = word.contains('/') && word.contains('.') && ENDS.contains(&end_of(word).as_str());
        (place && !word.contains("://")).then_some(Err(long))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_quotes_are_found_line_by_line() {
        let text = "say(\"one\", \"two\") \"\nlocal a = \"x/{n}.png\" .. \"three\"";
        assert_eq!(quoted(text), ["one", "two", "three"]);
        assert!(quoted("no words").is_empty());
    }
}
