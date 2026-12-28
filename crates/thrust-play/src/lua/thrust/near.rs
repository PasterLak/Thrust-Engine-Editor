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

pub fn near<'a>(word: &str, known: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let small = word.to_lowercase();
    let most = match word.chars().count() {
        0..=2 => 0,
        3..=5 => 1,
        _ => 2,
    };
    let turned = |known: &str| known.len() == 2 && known.chars().rev().eq(small.chars());
    let found = known
        .filter(|known| *known != word)
        .map(|known| (slips(&small, &known.to_lowercase()), known))
        .filter(|(slips, known)| *slips <= most || turned(known));
    found.min().map(|(_, known)| known)
}

pub fn maybe<'a>(word: &str, known: impl Iterator<Item = &'a str>) -> String {
    near(word, known).map_or_else(String::new, |known| format!(", maybe you mean `{known}`"))
}
