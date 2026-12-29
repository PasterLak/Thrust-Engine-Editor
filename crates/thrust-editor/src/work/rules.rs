use super::*;
use crate::project::slug_of;
use std::path::Path;

pub fn wrong(tongue: Tongue, files: &[PathBuf]) -> Option<Problem> {
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let texts: Vec<_> = files.iter().map(read).collect();
    let texts: Vec<_> = texts
        .iter()
        .map(|text| text.trim_start_matches('\u{feff}'))
        .collect();
    let check = match tongue {
        Tongue::Minds => thrust_play::minds::check,
        _ => thrust_play::rules::check,
    };
    let wrong = check(&texts)?;
    Some(Problem {
        severe: true,
        text: wrong.text,
        detail: String::new(),
        file: files.get(wrong.file).cloned(),
        line: wrong.line,
    })
}

impl Work {
    pub(super) fn poll_checks(&mut self) -> bool {
        let edition = self.document.edition;
        let fresh = self.checks.poll(
            &self.scene,
            &self.document.state,
            edition,
            &self.catalogue,
            self.now,
        );
        self.meet_deeds();
        self.follow_mind();
        fresh
    }

    pub(super) fn make_check(&mut self, name: &str) {
        let name = slug_of(name);
        let folder = self.folder_for(crate::checks::FOLDER);
        match self.project.add_check(&folder, &name) {
            Ok(path) => {
                self.open_code(&path, 1);
                let text = format!("{}: {name}", self.t("check.made"));
                self.tell(text, Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    pub(super) fn show_place(&mut self, place: crate::checks::Place) {
        use crate::checks::Place;
        match place {
            Place::Nowhere => {}
            Place::Thing(scene, id) => {
                self.open_scene(&scene);
                if self.scene == scene && self.document.state.find(id).is_some() {
                    self.act(Act::Select(id));
                }
            }
            Place::File(path) => {
                let file = self.project.root.join(&path);
                if Tongue::known(&file) {
                    return self.act(Act::OpenFile(file, 1));
                }
                self.enter(above(&path));
                self.act(Act::Open(Tab::Files));
            }
        }
    }

    pub(super) fn needed_by(&self, path: &Path) -> Option<String> {
        const SHOWN: usize = 3;
        let short = path.strip_prefix(&self.project.root).ok()?;
        let short = short.to_string_lossy().replace('\\', "/");
        let who = self.checks.users(&short);
        let more = who.len().saturating_sub(SHOWN);
        let mut text = who.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
        if more > 0 {
            text = format!("{text} +{more}");
        }
        (!text.is_empty()).then_some(text)
    }

    pub(super) fn meet_texts(&mut self, tongue: Tongue, mut paths: Vec<PathBuf>) {
        paths.retain(|path| Tongue::of(path) == tongue);
        paths.sort();
        let old = |problem: &Problem| {
            problem
                .file
                .as_deref()
                .is_none_or(|path| Tongue::of(path) != tongue)
        };
        self.problems.retain(old);
        self.problems.extend(wrong(tongue, &paths));
        match tongue {
            Tongue::Minds => {
                self.minds = paths;
                self.meet_lines();
                self.show_doubts();
            }
            _ => self.rules = paths,
        }
    }

    pub(super) fn make_text(&mut self, tongue: Tongue, name: &str) {
        let name = slug_of(name);
        match self
            .project
            .add_text(&self.folder_for(tongue.folder()), tongue, &name)
        {
            Ok(path) => {
                self.open_code(&path, 1);
                let key = if tongue == Tongue::Minds {
                    "mind.made"
                } else {
                    "rules.made"
                };
                let text = format!("{}: {name}", self.t(key));
                self.tell(text, Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_rules_are_right_and_a_mistake_has_its_line() {
        let first = crate::project::templates().join("rules/first.rules");
        assert!(wrong(Tongue::Rules, std::slice::from_ref(&first)).is_none());
        let mind = crate::project::templates().join("minds/first.mind");
        assert!(wrong(Tongue::Minds, std::slice::from_ref(&mind)).is_none());
        let twice = wrong(Tongue::Minds, &[mind.clone(), mind]).unwrap();
        assert!(twice.text.contains("guard"));
        let bad = std::env::temp_dir().join(format!("thrust-bad-{}.rules", std::process::id()));
        std::fs::write(&bad, "good(a).\nbad(X) :- .\n").unwrap();
        let found = wrong(Tongue::Rules, &[first, bad.clone()]).unwrap();
        std::fs::remove_file(&bad).unwrap();
        assert_eq!((found.file, found.line), (Some(bad), 2));
    }
}
