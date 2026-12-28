use thrust_core::QuickSet;

const SCENE: [&str; 6] = ["heard", "near", "part_of", "scene", "thing", "touches"];
const MOST_WORDS: usize = 2048;
const MOST_HINTS: usize = 8;

#[derive(Default)]
pub struct Doubt {
    relations: QuickSet<String>,
    names: QuickSet<String>,
    asked: QuickSet<String>,
    given: usize,
    pub hints: Vec<String>,
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn slips(one: &str, other: &str) -> usize {
    let (one, other): (Vec<_>, Vec<_>) = (one.chars().collect(), other.chars().collect());
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=other.len()).collect();
    for (row, letter) in one.iter().enumerate() {
        let mut now = vec![row + 1];
        for (column, same) in other.iter().enumerate() {
            let change = last[column] + usize::from(letter != same);
            let mut best = change.min(last[column + 1] + 1).min(now[column] + 1);
            if row > 0 && column > 0 && *letter == other[column - 1] && one[row - 1] == *same {
                best = best.min(before[column - 1] + 1);
            }
            now.push(best);
        }
        before = std::mem::replace(&mut last, now);
    }
    last[other.len()]
}

fn is_slip(word: &str, known: &str, most: usize) -> bool {
    let bare = |text: &str| {
        text.trim_end_matches(|letter: char| letter.is_ascii_digit())
            .len()
    };
    word.len().abs_diff(known.len()) <= most
        && word != known
        && word[..bare(word)] != known[..bare(known)]
        && slips(word, known) <= most
}

fn alike<'a>(word: &str, known: impl Iterator<Item = &'a String>) -> Option<&'a str> {
    let long = word.chars().count();
    if long < 4 {
        return None;
    }
    let most = if long < 8 { 1 } else { 2 };
    let near = known.filter(|known| is_slip(word, known, most));
    near.min_by_key(|known| (slips(word, known), known.as_str()))
        .map(String::as_str)
}

pub fn words_of(text: &str) -> impl Iterator<Item = (&str, bool)> {
    text.lines().flat_map(|line| {
        let line = line.split('%').next().unwrap_or_default();
        let mut rest = line;
        std::iter::from_fn(move || {
            let start = rest.find(is_word)?;
            let own = &rest[start..];
            let end = own.find(|letter| !is_word(letter)).unwrap_or(own.len());
            rest = &own[end..];
            Some((&own[..end], rest.starts_with('(')))
        })
        .filter(|(word, _)| word.starts_with(char::is_lowercase) && *word != "not")
    })
}

impl Doubt {
    pub fn new(text: &str, missing: &[String]) -> Self {
        let mut own = Self::default();
        own.relations.extend(SCENE.map(str::to_owned));
        for (word, called) in words_of(text) {
            let place = if called {
                &mut own.relations
            } else {
                &mut own.names
            };
            if !place.contains(word) {
                place.insert(word.to_owned());
            }
        }
        for name in missing {
            let others = own.relations.iter().filter(|known| !missing.contains(known));
            let other = alike(name, others).map(str::to_owned);
            own.tell(name, other);
        }
        own
    }

    fn tell(&mut self, word: &str, other: Option<String>) {
        if let Some(other) = other {
            self.given += 1;
            self.hints.push(format!(
                "nobody has said `{word}` so far, maybe you mean `{other}`"
            ));
        }
    }

    fn is_done(&self) -> bool {
        self.given >= MOST_HINTS || self.asked.len() + self.names.len() >= MOST_WORDS
    }

    pub fn meet_relation(&mut self, name: &str) {
        if self.is_done() || self.relations.contains(name) {
            return;
        }
        let other = alike(name, self.relations.iter()).map(str::to_owned);
        self.tell(name, other);
        self.relations.insert(name.to_owned());
    }

    pub fn learn_name(&mut self, name: &str) {
        if !self.is_done() && !self.names.contains(name) {
            self.names.insert(name.to_owned());
        }
    }

    pub fn meet_name(&mut self, name: &str) {
        if self.is_done() || self.names.contains(name) || !self.asked.insert(name.to_owned()) {
            return;
        }
        let known = self.names.iter().filter(|known| known.len() < 32);
        let other = alike(name, known).map(str::to_owned);
        self.tell(name, other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slips_of_the_pen_are_noticed_and_other_words_are_not() {
        let text = "can_open(W, D) :- has_key(W, K), fits(K, D). % note(word)\nfits(red_key, red_door).";
        let mut doubt = Doubt::new(text, &["has_key".into()]);
        for word in ["has_key", "can_open", "is_open", "fits", "sits_on"] {
            doubt.meet_relation(word);
        }
        for name in ["red_door", "blue_door", "key", "red_door2"] {
            doubt.meet_name(name);
        }
        assert_eq!(doubt.hints, Vec::<String>::new());
        doubt.meet_relation("can_opne");
        doubt.meet_name("red_dor");
        doubt.meet_name("red_dor");
        assert_eq!(doubt.hints.len(), 2);
        assert!(doubt.hints[0].contains("`can_open`") && doubt.hints[1].contains("`red_door`"));
        let doubt = Doubt::new("wet(X) :- touchs(X, pond).", &["touchs".into()]);
        assert!(doubt.hints[0].contains("`touches`"));
    }
}
