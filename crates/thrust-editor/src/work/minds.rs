use super::*;
use crate::plans::{Plan, line_of};
use thrust_play::minds::Lines;

impl Work {
    pub(super) fn meet_lines(&mut self) {
        let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
        let texts: Vec<_> = self.minds.iter().map(read).collect();
        let bare = texts.iter().map(|text| text.trim_start_matches('\u{feff}'));
        self.lines = Lines::read(&bare.collect::<Vec<_>>());
        let plans = self.lines.plans().filter_map(|(file, name)| {
            Some(Plan {
                name: name.to_owned(),
                path: self.minds.get(file)?.clone(),
                line: line_of(texts.get(file)?, name),
            })
        });
        self.plans = plans.collect();
    }

    pub(super) fn follow_mind(&mut self) {
        let running = self.playing.then(|| self.running_line()).flatten();
        self.desk.thoughts.running = running;
    }

    fn running_line(&self) -> Option<(PathBuf, u32)> {
        let own = self.live_part(self.selection, "Mind")?;
        let memory = own.get("memory")?.as_array()?;
        let memory = memory
            .iter()
            .map(|value| value.as_u64().unwrap_or_default() as u32);
        let (file, line) = self.lines.running(text(own, "plan"), memory.collect())?;
        Some((self.minds.get(file)?.clone(), line as u32))
    }

    pub(super) fn meet_deeds(&mut self) {
        if let Some(deeds) = self.checks.deeds.take() {
            self.desk.thoughts.deeds = deeds;
            self.desk.thoughts.round += 1;
            self.show_doubts();
        }
    }

    pub(super) fn show_doubts(&mut self) {
        let deeds = &self.desk.thoughts.deeds;
        let words = self.t("check.deed");
        let made = deeds.doubts.iter().map(|doubt| Problem {
            severe: true,
            text: match &doubt.near {
                Some(near) => format!("{near}? {words}: {}", doubt.deed),
                None => format!("{words}: {}", doubt.deed),
            },
            detail: String::new(),
            file: Some(self.project.root.join(&doubt.file)),
            line: doubt.line,
        });
        let remarks = deeds.bridges.remarks.iter().map(|remark| {
            let words = self.t(remark.text);
            Problem {
                severe: remark.severe,
                text: match remark.about.split_once("? ") {
                    Some((near, own)) => format!("{near}? {words}: {own}"),
                    None => format!("{words}: {}", remark.about),
                },
                detail: String::new(),
                file: Some(self.project.root.join(&remark.file)),
                line: remark.line,
            }
        });
        let made: Vec<_> = made.chain(remarks).collect();
        let told = crate::checks::bridges::TOLD.map(|key| self.t(key));
        let old = |problem: &Problem| {
            told.iter()
                .chain([&words])
                .any(|words| problem.text.contains(words))
        };
        self.problems.retain(|problem| !old(problem));
        self.problems.extend(made);
    }
}
