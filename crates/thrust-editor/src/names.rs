use crate::palette::Mode;
use crate::project::{file_name, slug_of};
use crate::work::Work;

const MOST: u32 = 10_000;

fn free(stem: &str, end: &str, taken: impl Fn(&str) -> bool) -> String {
    let named = |number: u32| format!("{stem} {number}{end}");
    let found = (1..MOST).map(named).find(|name| !taken(name));
    found.unwrap_or_else(|| named(MOST))
}

fn base(name: &str) -> &str {
    let plain = name.trim_end_matches(|letter: char| letter.is_ascii_digit());
    let plain = plain.trim_end_matches(['_', ' ']);
    if plain.is_empty() { name } else { plain }
}

fn is_among<'a>(mut known: impl Iterator<Item = &'a String>, name: &str) -> bool {
    known.any(|own| own.to_lowercase() == name.to_lowercase())
}

pub fn suggested(work: &Work, mode: &Mode) -> String {
    let place = work.folder_for("scenes");
    let place = place.strip_prefix("scenes/").unwrap_or_default();
    let scene = |name: &str| is_among(work.scenes.iter(), &crate::work::inside(place, &file_name(name)));
    let on_disk = |folder: &str, name: &str| work.project.root.join(folder).join(name).exists();
    match mode {
        Mode::Scene => free("Scene", "", scene),
        Mode::SceneCopy => free(&base(crate::work::last(&work.scene)).replace('_', " "), "", scene),
        Mode::Material => {
            let known = &work.document.state.materials;
            free("Material", "", |name| is_among(known.keys(), &file_name(name)))
        }
        Mode::Shader => free("Shader", "", |name| work.shaders.contains_key(&slug_of(name))),
        Mode::Script => free("Script", "", |name| work.has_script(&slug_of(name))),
        Mode::Folder(folder) => free("Folder", "", |name| on_disk(folder, name)),
        Mode::Fresh(folder) => free("File", ".txt", |name| on_disk(folder, name)),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_free_number_is_offered() {
        let taken = ["Scene 1", "Scene 2", "Scene 4"];
        assert_eq!(free("Scene", "", |name| taken.contains(&name)), "Scene 3");
        assert_eq!(free("File", ".txt", |_| false), "File 1.txt");
    }

    #[test]
    fn a_copy_counts_on_from_its_scene() {
        assert_eq!(base("Level_12"), "Level");
        assert_eq!((base("main"), base("2")), ("main", "2"));
    }
}
