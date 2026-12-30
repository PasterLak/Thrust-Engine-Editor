use super::think::{FUNCTIONS, Offer, Word};
use std::collections::HashSet;

const MOST: usize = 60;
const SURE: u8 = 3;
const MEANT: u8 = 5;
const HABITS: usize = 40;

const OTHER_NAMES: [(&str, &[&str]); 31] = [
    ("audio", &["play_sound", "set_volume"]),
    ("clamp", &["limit"]),
    ("clone", &["copy"]),
    ("collide", &["touches"]),
    ("color", &["paint"]),
    ("colour", &["paint"]),
    ("create", &["make"]),
    ("delay", &["wait"]),
    ("delete", &["remove"]),
    ("destroy", &["remove"]),
    ("emit", &["send"]),
    ("exit", &["quit"]),
    ("force", &["push"]),
    ("input", &["holds", "pressed", "steer"]),
    ("instantiate", &["make"]),
    ("invisible", &["hide"]),
    ("kill", &["remove"]),
    ("lerp", &["mix", "closer"]),
    ("log", &["print"]),
    ("notify", &["send"]),
    ("opacity", &["see_through"]),
    ("particles", &["burst", "set_sparks"]),
    ("rand", &["random", "pick"]),
    ("raycast", &["thing_ahead", "body_ahead", "free_ahead"]),
    ("scale", &["grow"]),
    ("sleep", &["wait"]),
    ("spawn", &["make"]),
    ("speed", &["velocity", "set_velocity", "walk"]),
    ("teleport", &["put"]),
    ("transparent", &["see_through"]),
    ("visible", &["show", "hide"]),
];

struct Letters {
    small: Vec<char>,
    places: Vec<usize>,
    begins: Vec<usize>,
}

impl Letters {
    fn of(word: &str) -> Self {
        let mut own = Self {
            small: Vec::with_capacity(word.len()),
            places: Vec::with_capacity(word.len()),
            begins: Vec::new(),
        };
        let mut before = '_';
        for (place, letter) in word.chars().enumerate() {
            if letter != '_' {
                if !before.is_alphanumeric() || letter.is_uppercase() && !before.is_uppercase() {
                    own.begins.push(own.small.len());
                }
                own.small.push(letter.to_lowercase().next().unwrap_or(letter));
                own.places.push(place);
            }
            before = letter;
        }
        own
    }

    fn marks(&self, from: usize, count: usize) -> Vec<usize> {
        self.places[from..from + count].to_vec()
    }

    fn by_parts(&self, typed: &[char], part: usize, marks: &mut Vec<usize>) -> bool {
        if typed.is_empty() {
            return true;
        }
        for next in part..self.begins.len() {
            let from = self.begins[next];
            let own = &self.small[from..];
            let same = own.iter().zip(typed).take_while(|(own, typed)| own == typed);
            for count in (1..=same.count()).rev() {
                let kept = marks.len();
                marks.extend(&self.places[from..from + count]);
                if self.by_parts(&typed[count..], next + 1, marks) {
                    return true;
                }
                marks.truncate(kept);
            }
        }
        false
    }

    fn in_any_order(&self, start: &str) -> Option<Vec<usize>> {
        let pieces: Vec<_> = start.split('_').filter(|piece| !piece.is_empty()).collect();
        if pieces.len() < 2 {
            return None;
        }
        let mut free = self.begins.clone();
        let mut marks = Vec::new();
        for piece in pieces {
            let piece = Self::of(piece).small;
            let at = free
                .iter()
                .position(|from| self.small[*from..].starts_with(&piece))?;
            marks.extend(self.marks(free.remove(at), piece.len()));
        }
        marks.sort_unstable();
        Some(marks)
    }
}

fn is_slip(typed: &[char], word: &[char]) -> bool {
    if typed.len() < 4 || word.first() != typed.first() {
        return false;
    }
    let same = typed
        .iter()
        .zip(word)
        .take_while(|(typed, own)| typed == own)
        .count();
    let (typed, own) = (&typed[same..], &word[same..]);
    let turned = typed.len() > 1 && own.len() > 1 && typed[0] == own[1] && typed[1] == own[0];
    typed.is_empty()
        || own.starts_with(&typed[1..])
        || !own.is_empty() && (own[1..].starts_with(typed) || own[1..].starts_with(&typed[1..]))
        || turned && own[2..].starts_with(&typed[2..])
}

fn fit(word: &str, start: &str, typed: &[char]) -> Option<(u8, Vec<usize>)> {
    if typed.is_empty() {
        return word.starts_with(start).then(|| (0, Vec::new()));
    }
    let own = Letters::of(word);
    if own.small.starts_with(typed) {
        return Some((u8::from(!word.starts_with(start)), own.marks(0, typed.len())));
    }
    let begins = || own.begins.iter().copied();
    if let Some(from) = begins().find(|from| own.small[*from..].starts_with(typed)) {
        return Some((2, own.marks(from, typed.len())));
    }
    let mut marks = Vec::new();
    if own.by_parts(typed, 0, &mut marks) {
        return Some((SURE, marks));
    }
    if let Some(marks) = own.in_any_order(start) {
        return Some((SURE, marks));
    }
    let mut runs = own.small.windows(typed.len());
    if typed.len() > 2
        && let Some(from) = runs.position(|run| run == typed)
    {
        return Some((4, own.marks(from, typed.len())));
    }
    is_slip(typed, &own.small).then(|| (6, Vec::new()))
}

fn meant(start: &str) -> Vec<String> {
    let start = start.to_lowercase();
    let fits = |(name, _): &&(&str, &[&str])| start.len() > 2 && name.starts_with(&start);
    let found = OTHER_NAMES.iter().filter(fits);
    found
        .flat_map(|(_, names)| names.iter().map(|name| name.replace('_', "")))
        .collect()
}

pub fn remember(habits: &mut Vec<String>, word: &str) {
    habits.retain(|own| own != word);
    habits.insert(0, word.to_owned());
    habits.truncate(HABITS);
}

pub fn offer(pool: impl IntoIterator<Item = Word>, start: &str, habits: &[String]) -> Option<Offer> {
    let typed = Letters::of(start).small;
    let meant = meant(start);
    let (mut seen, mut whole) = (HashSet::new(), false);
    let mut words = Vec::new();
    for mut word in pool {
        if word.text == start {
            whole = true;
            continue;
        }
        let is_meant = || {
            let own = Letters::of(&word.text).small;
            FUNCTIONS.contains(&word.kind) && meant.iter().any(|name| name.chars().eq(own.iter().copied()))
        };
        let found = fit(&word.text, start, &typed).or_else(|| is_meant().then(|| (MEANT, Vec::new())));
        let Some((rank, marks)) = found else {
            continue;
        };
        if seen.insert(word.text.clone()) {
            word.marks = marks;
            let habit = habits.iter().position(|own| *own == word.text).unwrap_or(HABITS);
            words.push((rank, habit, word));
        }
    }
    words.sort_by(|(rank, habit, word), (other_rank, other_habit, other)| {
        (rank, habit, &word.order, word.text.len()).cmp(&(
            other_rank,
            other_habit,
            &other.order,
            other.text.len(),
        ))
    });
    let sure = !whole && words.first().is_some_and(|(rank, ..)| *rank <= SURE);
    words.truncate(MOST);
    (!words.is_empty()).then(|| Offer {
        words: words.into_iter().map(|(.., word)| word).collect(),
        sure,
        ..Offer::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: [&str; 12] = [
        "glide",
        "find_fact",
        "find_facts",
        "nearest_fact",
        "count_facts",
        "play_sound",
        "remove",
        "set_volume",
        "NextOnWay",
        "distance_to",
        "wait",
        "wait_until",
    ];

    fn asked(start: &str, habits: &[&str]) -> Option<Offer> {
        let pool = KNOWN.iter().map(|name| Word::made(name, "", FUNCTIONS[0]));
        let habits: Vec<_> = habits.iter().map(|word| (*word).to_owned()).collect();
        offer(pool, start, &habits)
    }

    fn names(start: &str) -> Vec<String> {
        let words = asked(start, &[]).map(|offer| offer.words).unwrap_or_default();
        words.into_iter().map(|word| word.text).collect()
    }

    #[test]
    fn a_word_is_found_by_any_of_its_parts() {
        assert_eq!(
            names("fact"),
            ["find_fact", "find_facts", "count_facts", "nearest_fact"]
        );
        assert_eq!(names("SOUND"), ["play_sound"]);
        assert_eq!(names("way")[0], "NextOnWay");
        assert_eq!(names("ff"), ["find_fact", "find_facts"]);
        assert_eq!(names("fifa"), ["find_fact", "find_facts"]);
        assert_eq!(names("findfact"), ["find_fact", "find_facts"]);
        assert_eq!(names("sound_play"), ["play_sound"]);
        assert_eq!(names("olum"), ["set_volume"]);
        assert!(names("lu").is_empty());
    }

    #[test]
    fn slips_and_other_names_are_understood() {
        assert_eq!(names("gldie"), ["glide"]);
        assert_eq!(names("distence"), ["distance_to"]);
        assert_eq!(names("remvo"), ["remove"]);
        assert_eq!(names("destr"), ["remove"]);
        assert_eq!(names("SLEEP"), ["wait"]);
        assert!(names("xyzw").is_empty());
    }

    #[test]
    fn enter_takes_only_what_is_clearly_meant() {
        let sure = |start: &str| asked(start, &[]).unwrap().sure;
        assert!(sure("gli") && sure("sound") && sure("ff"));
        assert!(!sure("wait") && !sure("gldie") && !sure("destroy") && !sure("olum"));
    }

    #[test]
    fn words_taken_before_come_first_and_letters_are_marked() {
        let offer = asked("fact", &["nearest_fact"]).unwrap();
        assert_eq!(offer.words[0].text, "nearest_fact");
        assert_eq!(offer.words[0].marks, [8, 9, 10, 11]);
        assert_eq!(asked("ff", &[]).unwrap().words[0].marks, [0, 5]);
        let mut habits = vec!["a".to_owned(), "b".to_owned()];
        remember(&mut habits, "b");
        assert_eq!(habits, ["b", "a"]);
    }
}
