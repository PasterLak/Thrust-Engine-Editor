use super::OFFERS;
use super::text::is_word;

pub fn near<'a>(
    start: &str,
    around: impl IntoIterator<Item = &'a str>,
    known: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    if start.chars().count() < 2 || start.starts_with(|letter: char| letter.is_ascii_digit()) {
        return Vec::new();
    }
    let low = start.to_lowercase();
    let near = around
        .into_iter()
        .flat_map(|part| part.split(|letter| !is_word(letter)));
    let mut words: Vec<String> = Vec::new();
    for word in near.chain(known) {
        let fits = word.len() > start.len() && word.to_lowercase().starts_with(&low);
        if fits && !words.iter().any(|known| known == word) {
            words.push(word.to_owned());
        }
    }
    words.sort_by_key(|word| (!word.starts_with(start), word.len()));
    words.truncate(OFFERS);
    words
}
