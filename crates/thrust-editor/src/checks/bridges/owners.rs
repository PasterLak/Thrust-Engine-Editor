use super::{Bridges, Kind, Remark, Spot, is_word, plain, snake};
use std::collections::BTreeMap;

const OWNED: [&str; 6] = ["heard", "near", "part_of", "scene", "thing", "touches"];

fn changes(line: &str, name: &str) -> bool {
    let mut from = 0;
    while let Some(found) = line[from..].find(name) {
        let (start, end) = (from + found, from + found + name.len());
        from = end;
        let before = line[..start].trim_end_matches("shared.").trim_end();
        let rest = line[end..].trim_start();
        let sign = rest.trim_start_matches(['+', '-', '*', '/']);
        let sets = sign.starts_with('=') && !sign.starts_with("==") && rest.len() - sign.len() < 2;
        let whole = !line[..start].ends_with(is_word) && !line[end..].starts_with(is_word);
        if whole && sets && (before.is_empty() || before.ends_with(['{', ';'])) {
            return true;
        }
    }
    false
}

fn of_another_part(line: &str, name: &str) -> bool {
    let Some((part, field)) = name.split_once('.') else {
        return false;
    };
    let mut places = line
        .match_indices(field)
        .filter(|(at, _)| !line[..*at].ends_with(is_word) && !line[at + field.len()..].starts_with(is_word))
        .filter_map(|(at, _)| line[..at].strip_suffix('.'))
        .peekable();
    places.peek().is_some()
        && places.all(|before| {
            let word = before.rsplit(|sign| !is_word(sign)).next().unwrap_or_default();
            word.starts_with(char::is_uppercase) && word != part
        })
}

fn home(spot: &Spot) -> String {
    format!("{}:{}", spot.file, spot.line)
}

impl Bridges {
    pub(super) fn strangers(&mut self) {
        let mut found: Vec<Remark> = Vec::new();
        for ((_, name), word) in self.words.iter().filter(|(key, _)| key.0 == Kind::Shared) {
            let Some(owner) = word.born.first() else { continue };
            if word.born.iter().any(|own| own.text.starts_with("shared open ")) {
                continue;
            }
            let by_build = owner.file.ends_with(".thrust");
            let mine = |spot: &Spot| word.born.iter().any(|own| own.file == spot.file);
            let told = |spot: &Spot| spot.file.ends_with(".thrust") || spot.file.ends_with(".lua");
            for spot in word
                .used
                .iter()
                .filter(|spot| told(spot) && !mine(spot) && !(by_build && spot.file.ends_with(".thrust")))
            {
                let about = format!("{name}, {}", home(owner));
                let known = found
                    .iter()
                    .any(|own| own.file == spot.file && own.about == about);
                if !known && changes(&spot.text, name) {
                    found.push(Remark {
                        severe: true,
                        ..remark(spot, "check.shared.stranger", about)
                    });
                }
            }
        }
        self.remarks.extend(found);
    }

    pub(super) fn secrets(&mut self) {
        let values = || self.words.iter().filter(|(key, _)| key.0 == Kind::Value);
        let field = |name: &str| name.rsplit('.').next().unwrap_or_default().to_owned();
        let mut found = Vec::new();
        for ((_, name), word) in values() {
            let own = word.born.iter().find(|spot| spot.text.starts_with("private "));
            let Some(own) = own else { continue };
            let is_other = |spot: &&Spot| {
                let mut others =
                    values().filter(|((_, other), _)| other != name && field(other) == field(name));
                spot.file != own.file
                    && !of_another_part(&spot.text, name)
                    && !others.any(|(_, word)| word.used.contains(spot))
            };
            for spot in word.used.iter().filter(is_other) {
                let about = format!("{name}, {}", home(own));
                found.push(Remark {
                    severe: true,
                    ..remark(spot, "check.value.private", about)
                });
            }
        }
        self.remarks.extend(found);
    }

    pub(super) fn clashes(&mut self) {
        let mut facts: BTreeMap<String, Vec<(String, Option<Spot>)>> = BTreeMap::new();
        let mut found = Vec::new();
        for part in &self.scripts {
            facts.entry(snake(part)).or_default().push((part.clone(), None));
        }
        for ((kind, name), word) in &self.words {
            let spot = word.born.first().cloned();
            match kind {
                Kind::Value => {
                    let Some((part, field)) = name.split_once('.') else {
                        continue;
                    };
                    let fact = format!("{}_{}", snake(part), plain(field));
                    facts.entry(fact).or_default().push((name.clone(), spot.clone()));
                    if let Some(spot) = spot.filter(|_| self.scripts.contains(field)) {
                        found.push(remark(&spot, "check.value.script", field.to_owned()));
                    }
                }
                Kind::Shared => {
                    let fact = format!("shared_{}", plain(name));
                    facts.entry(fact).or_default().push((name.clone(), spot));
                }
                _ => {}
            }
        }
        for (fact, owners) in &facts {
            let [(first, _), .., (last, Some(spot))] = owners.as_slice() else {
                continue;
            };
            let asked = self.words.iter().any(|((_, name), word)| {
                let spots = || word.used.iter().chain(&word.born);
                (name == fact || name == first || name == last)
                    && spots().any(|spot| spot.file.ends_with(".rules") && spot.text.contains(fact))
            });
            if asked {
                let about = format!("{fact}: {first}, {last}");
                found.push(remark(spot, "check.fact.twice", about));
            }
        }
        for ((_, name), word) in self.words.iter().filter(|(key, _)| key.0 == Kind::Fact) {
            let owner = facts
                .get(name)
                .and_then(|own| own.first())
                .map(|own| own.0.clone());
            let owner = owner.or_else(|| OWNED.contains(&name.as_str()).then(|| name.clone()));
            let Some(owner) = owner else {
                continue;
            };
            let head = word.born.iter().find(|spot| spot.file.ends_with(".rules"));
            if let Some(spot) = head {
                found.push(remark(spot, "check.fact.taken", format!("{name} ({owner})")));
            }
        }
        self.remarks.extend(found);
    }
}

pub(super) fn remark(spot: &Spot, text: &'static str, about: String) -> Remark {
    Remark {
        severe: false,
        file: spot.file.clone(),
        line: spot.line,
        text,
        about,
    }
}

#[cfg(test)]
mod tests {
    use super::changes;

    #[test]
    fn only_a_new_value_is_a_change() {
        for line in ["won = true", "won += 1", "if x { won = 2 }", "shared.won = 3"] {
            assert!(changes(line, "won"), "{line}");
        }
        for line in [
            "if won = true {",
            "won == 2",
            "x = won",
            "wont = 1",
            "say(\"won = 1\")",
        ] {
            assert!(!changes(line, "won"), "{line}");
        }
    }
}
