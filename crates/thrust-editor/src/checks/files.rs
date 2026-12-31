use crate::builder::goods;
use std::collections::HashSet;
use std::path::Path;
use thrust_play::places::Places;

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
    pub prefabs: Vec<String>,
    pub made: Vec<(String, String)>,
    pub scripts: Vec<String>,
    places: Option<Places>,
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

fn prefab_name(places: &Places, path: &Path) -> String {
    let id = places.id_at("prefabs", &places.within(path).unwrap_or_default());
    id.strip_suffix(".json").unwrap_or(&id).to_owned()
}

fn made(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    if text.contains("function make(") {
        return found;
    }
    for line in text.lines() {
        if ["//", "--"]
            .iter()
            .any(|sign| line.trim_start().starts_with(sign))
        {
            continue;
        }
        for call in ["make(\"", "Make(\""] {
            for (at, _) in line.match_indices(call) {
                let whole = !line[..at].ends_with(|sign: char| sign.is_alphanumeric() || sign == '_');
                let name = line[at + call.len()..].split_once('"').map(|(name, _)| name);
                found.extend(name.filter(|name| whole && !name.is_empty() && !name.contains('{')));
            }
        }
    }
    found
}

impl Files {
    pub fn read(root: &Path) -> Self {
        let places = Places::of(root);
        let census = places.census();
        let kinds = ["assets", "materials", "scenes", "prefabs", "scripts", "shaders"];
        let list = |fits: &dyn Fn(&str) -> bool| -> Vec<String> {
            let files = census.files.iter().filter(|file| fits(file.kind));
            files.filter_map(|file| places.within(&file.path)).collect()
        };
        let mut own = Self {
            all: list(&|kind| kinds.contains(&kind)),
            scenes: census
                .of("scenes")
                .map(|file| places.scene_name(&file.path))
                .collect(),
            scripts: list(&|kind| kind == "scripts"),
            prefabs: census
                .of("prefabs")
                .map(|file| prefab_name(&places, &file.path))
                .collect(),
            places: Some(places.clone()),
            ..Self::default()
        };
        own.known = own.all.iter().cloned().collect();
        let goods = list(&|kind| kind == "assets");
        let stored = list(&|kind| matches!(kind, "materials" | "prefabs"));
        if let Ok(used) = goods::used(root) {
            let settings = crate::home::read(&root.join("thrust.json")).unwrap_or_default();
            let icon = goods::Wish::read(&settings).icon;
            let used: HashSet<_> = used.into_iter().chain([icon]).collect();
            let bare = |path: &&String| {
                let id = places.id_at("assets", path);
                !id.starts_with("..") && !used.contains(&id) && !SILENT.contains(&end_of(&id).as_str())
            };
            own.unused = goods.iter().filter(bare).cloned().collect();
        }
        let texts = own.scripts.iter().map(|path| (path, true));
        for (path, script) in texts.chain(stored.iter().map(|path| (path, false))) {
            let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
            if script {
                own.made.extend(
                    made(&text)
                        .into_iter()
                        .map(|name| (path.clone(), name.to_owned())),
                );
            }
            for word in quoted(&text) {
                match own.asset(word) {
                    Some(Ok(file)) => own.uses.push((path.clone(), file)),
                    Some(Err(file)) => own.missing.push((path.clone(), file)),
                    None if script => {
                        own.mentions.push((path.clone(), word.to_owned()));
                    }
                    None => {}
                }
            }
        }
        own
    }

    pub fn asset(&self, word: &str) -> Option<Result<String, String>> {
        let places = self.places.as_ref()?;
        let long = places.within(&places.path("assets", word))?;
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

    #[test]
    fn made_prefabs_are_found_but_not_in_notes_or_own_functions() {
        let text = "make(\"Fox\", 1, 2)\n// make(\"Old\")\nme.Make(\"Owl\"); remake(\"No\") make(\"{kind}\")";
        assert_eq!(made(text), ["Fox", "Owl"]);
        assert!(made("function make(what) { }\nmake(\"Fox\")").is_empty());
    }
}
