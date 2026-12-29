use super::{Finding, Place};
use crate::builder::{Problem, mistakes};
use crate::tongue::Tongue;
use crate::work::wrong;
use std::path::{Path, PathBuf};
use thrust_play_build::{folder, loose};

fn texts(root: &Path, tongue: Tongue) -> Vec<PathBuf> {
    let place = root.join(tongue.folder());
    let mut names = Vec::new();
    let _ = crate::builder::goods::files(&place, "", &mut names);
    names.sort();
    let paths = names.iter().map(|name| place.join(name));
    paths.filter(|path| Tongue::of(path) == tongue).collect()
}

fn finding(root: &Path, problem: Problem) -> Finding {
    let file = problem.file.as_deref().map(|path| {
        let short = path.strip_prefix(root).unwrap_or(path);
        short.to_string_lossy().replace('\\', "/")
    });
    Finding {
        severe: true,
        who: file
            .as_ref()
            .map(|file| format!("{file}:{}", problem.line))
            .unwrap_or_default(),
        text: problem.text,
        about: String::new(),
        why: String::new(),
        rule: file.clone().map(|file| (file, problem.line)),
        place: file.map_or(Place::Nowhere, Place::File),
    }
}

pub fn findings(root: &Path) -> Vec<Finding> {
    let others = [Tongue::Minds, Tongue::Rules];
    let others = others
        .into_iter()
        .filter_map(|tongue| wrong(tongue, &texts(root, tongue)));
    let all = mistakes(root).into_iter().chain(others);
    all.map(|problem| finding(root, problem)).collect()
}

pub fn note(root: &Path) -> Option<String> {
    let all = folder::scripts(&root.join("scripts")).into_iter();
    let count = all.filter(|path| !loose::runs(path)).count();
    (count > 0).then(|| format!("note   not checked here, only by a build: scripts in C# or Rust: {count}"))
}
