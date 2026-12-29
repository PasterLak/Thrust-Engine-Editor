use super::Mind;
use thrust_minds::{Mind as Plan, read};

pub const DEEDS: [(&str, &[usize]); 13] = [
    ("walk_to", &[1]),
    ("follow", &[1, 2]),
    ("say", &[1, 2]),
    ("send", &[1]),
    ("play_sound", &[1]),
    ("act", &[1]),
    ("act_once", &[1]),
    ("set", &[2]),
    ("know", &[1]),
    ("forget", &[1]),
    ("change_fact", &[1]),
    ("remove", &[0]),
    ("wait", &[1]),
];

pub const QUESTIONS: [&str; 9] = [
    "distance", "near", "touches", "sees", "count", "heard", "grounded", "random", "way_cost",
];

#[derive(Clone, Debug)]
pub struct Wanted {
    pub mind: String,
    pub deed: String,
    pub given: Vec<String>,
    pub line: usize,
}

pub fn own_deeds(texts: &[&str]) -> Vec<Option<Vec<Wanted>>> {
    let woven = super::uses::woven(texts);
    let woven = woven.unwrap_or_else(|_| texts.iter().map(|text| (*text).into()).collect());
    woven.iter().map(|text| deeds_of(text)).collect()
}

fn deeds_of(text: &str) -> Option<Vec<Wanted>> {
    let minds = read(text).ok()?;
    let mut found = Vec::new();
    for mind in &minds {
        for deed in mind.deeds() {
            let same =
                |(name, counts): &(&str, &[usize])| *name == deed.name && counts.contains(&deed.args.len());
            if !DEEDS.iter().any(same) {
                found.push(Wanted {
                    mind: mind.name.clone(),
                    deed: deed.name.clone(),
                    given: deed.args.iter().map(|arg| arg.text.clone()).collect(),
                    line: deed.line,
                });
            }
        }
    }
    Some(found)
}

#[derive(Default)]
pub struct Lines {
    plans: Vec<(usize, Plan)>,
}

impl Lines {
    pub fn read(texts: &[&str]) -> Self {
        let mut plans = Vec::new();
        let texts = super::uses::woven(texts).unwrap_or_default();
        for (file, text) in texts.iter().enumerate() {
            plans.extend(
                read(text)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|plan| (file, plan)),
            );
        }
        Self { plans }
    }

    pub fn plans(&self) -> impl Iterator<Item = (usize, &str)> {
        self.plans.iter().map(|(file, plan)| (*file, plan.name.as_str()))
    }

    pub fn running(&self, plan: &str, memory: Vec<u32>) -> Option<(usize, usize)> {
        let (file, own) = self.plans.iter().find(|(_, own)| own.name == plan)?;
        let state = Mind {
            memory,
            ..Mind::default()
        }
        .state();
        Some((*file, own.line(&state)?))
    }
}
