fn clause(text: &str, line: usize) -> String {
    let mut out = String::new();
    for own in text.lines().skip(line.saturating_sub(1)) {
        let mut quoted = false;
        for letter in own.chars() {
            match letter {
                '\'' => quoted = !quoted,
                '%' if !quoted => break,
                '.' if !quoted => return out,
                _ => {}
            }
            out.push(letter);
        }
        out.push(' ');
    }
    out
}

fn split(text: &str) -> Vec<String> {
    let (mut found, mut own) = (Vec::new(), String::new());
    let (mut quoted, mut deep) = (false, 0);
    for letter in text.chars() {
        match letter {
            '\'' => quoted = !quoted,
            '(' if !quoted => deep += 1,
            ')' if !quoted => deep -= 1,
            ',' if !quoted && deep == 0 => {
                found.push(std::mem::take(&mut own).trim().to_owned());
                continue;
            }
            _ => {}
        }
        own.push(letter);
    }
    found.push(own.trim().to_owned());
    found
}

fn arguments(fact: &str) -> Option<(&str, Vec<String>)> {
    let (name, rest) = fact.trim().split_once('(')?;
    Some((name.trim(), split(rest.trim_end().strip_suffix(')')?)))
}

pub fn absent(text: &str, line: usize, row: &[String]) -> Vec<String> {
    let whole = clause(text, line);
    let Some((head, body)) = whole.split_once(":-") else {
        return Vec::new();
    };
    let Some((_, names)) = arguments(head) else {
        return Vec::new();
    };
    let known = |word: &String| {
        let place = names.iter().position(|name| name == word);
        let variable = word.starts_with(char::is_uppercase);
        let own = place.filter(|_| variable).and_then(|place| row.get(place));
        own.unwrap_or(word).clone()
    };
    let said = |part: &String| {
        let (name, words) = arguments(part.strip_prefix("not ")?)?;
        let words: Vec<_> = words.iter().map(known).collect();
        Some(format!("not {name}({})", words.join(", ")))
    };
    split(body).iter().filter_map(said).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_missing_is_said_with_the_names_of_the_row() {
        let text = "a(b). % x\nwrong(X, 'no, (way).') :- gate(X), % not this(X)\n    not open(X), not near(X, _), X != y.\n";
        let row = ["iron".to_owned(), "no, (way).".to_owned()];
        assert_eq!(absent(text, 2, &row), ["not open(iron)", "not near(iron, _)"]);
        assert!(absent(text, 1, &row).is_empty());
        assert!(absent(text, 40, &row).is_empty());
    }
}
