use super::*;
use crate::project::slug_of;

fn is_rules(path: &std::path::Path) -> bool {
    Tongue::of(path) == Tongue::Rules
}

pub fn wrong(files: &[PathBuf]) -> Option<Problem> {
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let texts: Vec<_> = files.iter().map(read).collect();
    let texts: Vec<_> = texts
        .iter()
        .map(|text| text.trim_start_matches('\u{feff}'))
        .collect();
    let wrong = thrust_play::rules::check(&texts)?;
    Some(Problem {
        severe: true,
        text: wrong.text,
        detail: String::new(),
        file: files.get(wrong.file).cloned(),
        line: wrong.line,
    })
}

impl Work {
    pub(super) fn meet_rules(&mut self, mut paths: Vec<PathBuf>) {
        paths.retain(|path| is_rules(path));
        paths.sort();
        let old = |problem: &Problem| !problem.file.as_deref().is_some_and(is_rules);
        self.problems.retain(old);
        self.problems.extend(wrong(&paths));
        self.rules = paths;
        self.desk.refresh();
    }

    pub(super) fn make_rules(&mut self, name: &str) {
        let name = slug_of(name);
        match self.project.add_rules(&name) {
            Ok(path) => {
                self.open_code(&path, 1);
                let text = format!("{}: {name}", self.t("rules.made"));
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
        assert!(wrong(std::slice::from_ref(&first)).is_none());
        let bad = std::env::temp_dir().join(format!("thrust-bad-{}.rules", std::process::id()));
        std::fs::write(&bad, "good(a).\nbad(X) :- .\n").unwrap();
        let found = wrong(&[first, bad.clone()]).unwrap();
        std::fs::remove_file(&bad).unwrap();
        assert_eq!((found.file, found.line), (Some(bad), 2));
    }
}
