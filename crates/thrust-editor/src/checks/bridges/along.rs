use super::{Files, Remark, is_word};
use std::collections::BTreeSet;
use thrust_play_build::script::thrust::near;

const CALLS: [&str; 2] = ["load_scene(", "go_to_scene("];

struct Key<'t> {
    at: usize,
    name: &'t str,
}

fn keys(text: &str, from: usize) -> Vec<Key<'_>> {
    let (mut found, mut depth, mut round) = (Vec::new(), 0_usize, 1_usize);
    let (mut quote, mut skip, mut word) = (None, false, None);
    for (at, letter) in text[from..].char_indices() {
        let at = from + at;
        if let Some(sign) = quote {
            if skip {
                skip = false;
            } else if letter == '\\' {
                skip = true;
            } else if letter == sign {
                quote = None;
            }
            continue;
        }
        if is_word(letter) {
            word = match word {
                Some((start, end)) if end == at => Some((start, at + letter.len_utf8())),
                _ => Some((at, at + letter.len_utf8())),
            };
            continue;
        }
        match letter {
            '"' | '\'' => quote = Some(letter),
            '(' => round += 1,
            ')' if round == 1 => break,
            ')' => round -= 1,
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            ':' | '=' if depth == 1 && round == 1 => {
                if let Some((start, end)) = word.take() {
                    found.push(Key {
                        at: start,
                        name: &text[start..end],
                    });
                }
            }
            _ => {}
        }
        if !letter.is_whitespace() {
            word = None;
        }
    }
    found
}

fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split(|letter| !is_word(letter))
        .filter(|word| !word.is_empty())
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
}

pub fn unread(scripts: &Files) -> Vec<Remark> {
    let (mut sent, mut read, mut given) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    for (file, text) in scripts {
        let calls = [".thrust", ".lua"].iter().any(|end| file.ends_with(end));
        let calls = CALLS.iter().filter(|_| calls).flat_map(|call| {
            let all = text.match_indices(call);
            all.flat_map(|(at, call)| keys(text, at + call.len()))
        });
        let calls: Vec<_> = calls.collect();
        let own: BTreeSet<_> = calls.iter().map(|key| key.at).collect();
        read.extend(
            words(text)
                .filter(|(at, _)| !own.contains(at))
                .map(|(_, word)| super::bare(word)),
        );
        let heads = text.lines().filter_map(|line| line.strip_prefix("given "));
        given.extend(heads.filter_map(|line| line.split('=').next()).map(str::trim));
        sent.extend(calls.into_iter().map(|key| (file, text, key)));
    }
    let lost = sent
        .into_iter()
        .filter(|(.., key)| !read.contains(&super::bare(key.name)));
    lost.map(|(file, text, key)| Remark {
        severe: false,
        file: file.clone(),
        line: text[..key.at].matches('\n').count() as u32 + 1,
        text: "check.along",
        about: near(key.name, given.iter().copied())
            .map_or_else(|| key.name.to_owned(), |near| format!("{near}? {}", key.name)),
    })
    .collect()
}
