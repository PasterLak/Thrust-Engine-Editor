use super::text::is_word;
use super::think::Word;
use std::collections::HashSet;

pub fn near<'a>(
    around: impl IntoIterator<Item = &'a str>,
    known: impl IntoIterator<Item = &'a str>,
) -> Vec<Word> {
    let near = around
        .into_iter()
        .flat_map(|part| part.split(|letter| !is_word(letter)))
        .map(|word| (word, "0"));
    let mut seen = HashSet::new();
    near.chain(known.into_iter().map(|word| (word, "1")))
        .filter(|(word, _)| word.chars().count() > 1 && seen.insert(*word))
        .map(|(word, order)| Word {
            order: order.to_owned(),
            ..Word::made(word, "", 0)
        })
        .collect()
}
