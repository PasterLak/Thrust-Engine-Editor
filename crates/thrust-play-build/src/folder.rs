use crate::lua::module_of;
use crate::places::{Places, root_of};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DEEPEST: u32 = 8;
const ENDS: [&str; 5] = ["rs", "cs", "blocks", "lua", "thrust"];

fn look(folder: &Path, deep: u32, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if deep > 0 && !entry.file_name().to_string_lossy().starts_with('.') {
                look(&path, deep - 1, found);
            }
        } else if path
            .extension()
            .is_some_and(|end| ENDS.iter().any(|known| end == *known))
        {
            found.push(path);
        }
    }
}

pub fn scripts(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    look(folder, DEEPEST, &mut found);
    found.sort_by(|one, other| (one.file_name(), one).cmp(&(other.file_name(), other)));
    found
}

pub fn all(root: &Path) -> Vec<PathBuf> {
    let mut found = Places::of(root).files("scripts");
    found.sort_by(|one, other| (one.file_name(), one).cmp(&(other.file_name(), other)));
    found
}

pub fn watched(root: &Path) -> Vec<PathBuf> {
    let places = Places::of(root);
    let census = places.census();
    let near = census
        .of("scripts")
        .filter_map(|file| Some(file.path.parent()?.to_owned()));
    let own = census.folders.iter().filter(|folder| {
        let kind = places.room(folder);
        kind == Some("scripts") || (kind.is_none() && !folder.contains('/'))
    });
    let mut found: Vec<_> = own.map(|folder| root.join(folder)).chain(near).collect();
    found.retain(|folder| folder != root);
    found.sort();
    found.dedup();
    found
}

pub fn shown(path: &Path) -> String {
    let own = root_of(path).and_then(|root| path.strip_prefix(root).ok());
    if let Some(own) = own {
        return own.to_string_lossy().replace('\\', "/");
    }
    let text = path.to_string_lossy().replace('\\', "/");
    match text.rfind("/scripts/") {
        Some(start) => text[start + 1..].to_owned(),
        None if text.starts_with("scripts/") => text,
        None => format!(
            "scripts/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        ),
    }
}

pub fn repeated<'a>(files: impl Iterator<Item = &'a Path>) -> Option<(usize, String)> {
    let mut known: HashMap<String, &Path> = HashMap::new();
    for (index, path) in files.enumerate() {
        let module = module_of(path);
        if let Some(other) = known.get(&module)
            && other.parent() != path.parent()
        {
            let text = format!(
                "{} has the same name. Names of scripts must differ, also in different folders",
                shown(other)
            );
            return Some((index, text));
        }
        known.insert(module, path);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_found_in_folders_and_names_are_unique() {
        let root = std::env::temp_dir().join(format!("thrust-folder-{}", std::process::id()));
        let scripts_root = root.join("scripts");
        std::fs::create_dir_all(scripts_root.join("life/birds")).unwrap();
        std::fs::create_dir_all(scripts_root.join("ui")).unwrap();
        for file in [
            "menu.rs",
            "life/birds/gull.lua",
            "life/ground.map",
            "ui/air.blocks",
        ] {
            std::fs::write(scripts_root.join(file), "").unwrap();
        }
        let list = |files: &[PathBuf]| files.iter().map(|path| shown(path)).collect::<Vec<_>>();
        let files = scripts(&scripts_root);
        assert_eq!(
            list(&files),
            [
                "scripts/ui/air.blocks",
                "scripts/life/birds/gull.lua",
                "scripts/menu.rs"
            ]
        );
        assert!(repeated(files.iter().map(PathBuf::as_path)).is_none());
        std::fs::write(scripts_root.join("ui/gull.rs"), "").unwrap();
        let files = scripts(&scripts_root);
        let (index, text) = repeated(files.iter().map(PathBuf::as_path)).unwrap();
        assert_eq!(shown(&files[index]), "scripts/ui/gull.rs");
        assert!(text.contains("scripts/life/birds/gull.lua"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
