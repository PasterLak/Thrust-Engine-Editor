use super::*;
use crate::project::slug_of;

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
            Tongue::Minds => self.minds = paths,
            _ => self.rules = paths,
        }
        self.learn_words();
        self.desk.refresh();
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
