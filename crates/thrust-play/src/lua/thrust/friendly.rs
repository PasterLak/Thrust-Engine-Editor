fn name_in(text: &str) -> Option<String> {
    let (_, rest) = text.split_once(" '")?;
    let name = rest.split('\'').next()?;
    let name = name.strip_prefix('_').unwrap_or(name);
    let own = !name.is_empty() && !matches!(name, "?" | "integer index");
    own.then(|| format!("`{name}`"))
}

fn simple(text: &str) -> String {
    let who = || name_in(text).unwrap_or_else(|| "this value".into());
    if let Some(rest) = text.strip_prefix("attempt to ") {
        let nothing = rest.contains("nil");
        if rest.starts_with("index") {
            return format!("{} is nothing here. Ask first: if robot != nothing {{ }}", who());
        }
        if rest.starts_with("perform arithmetic") && nothing {
            return format!("{} has no value yet, it cannot be counted with", who());
        }
        if rest.starts_with("perform arithmetic") {
            return format!("{} is not a number, it cannot be counted with", who());
        }
        if rest.starts_with("compare") && nothing {
            return "one of the compared values is nothing".into();
        }
        if rest.starts_with("compare") {
            return "only numbers can be compared with < and >".into();
        }
        if rest.starts_with("concatenate") {
            return format!("{} cannot be put into a text", who());
        }
    }
    text.replace("a wait() is missing", "a wait(1) is missing")
        .replace("'for' limit must be a number", "a loop needs numbers")
        .replace("'for' initial value must be a number", "a loop needs numbers")
}

pub fn friendly(show: &str, text: &str) -> String {
    let placed = text.split_once(':').and_then(|(file, rest)| {
        let (line, text) = rest.split_once(": ")?;
        line.parse::<usize>().ok()?;
        Some((file, line, text))
    });
    match placed {
        Some((file, line, text)) => format!("{file}:{line}: {}", simple(text)),
        None => format!("{show}:1: {}", simple(text)),
    }
}
