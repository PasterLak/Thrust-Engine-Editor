pub fn read(text: &str) -> (String, Vec<String>) {
    let (mut out, mut labels) = (String::with_capacity(text.len()), Vec::new());
    let (mut rest, mut quoted) = (text, false);
    while let Some(at) = rest.find(['"', '\'', '%', '\n']) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let end = match from.as_bytes()[0] {
            b'"' if !quoted => from[1..]
                .find(['"', '\n'])
                .filter(|end| from[1 + end..].starts_with('"')),
            b'%' if !quoted => {
                let end = from.find('\n').unwrap_or(from.len());
                out.push_str(&from[..end]);
                rest = &from[end..];
                continue;
            }
            b'\'' => {
                quoted = !quoted;
                None
            }
            b'\n' => {
                quoted = false;
                None
            }
            _ => None,
        };
        if let Some(end) = end {
            let label = &from[1..=end];
            out.push('\'');
            out.push_str(&super::plain(label));
            out.push('\'');
            if !labels.iter().any(|known| known == label) {
                labels.push(label.to_owned());
            }
            rest = &from[end + 2..];
        } else {
            out.push_str(&from[..1]);
            rest = &from[1..];
        }
    }
    out.push_str(rest);
    (out, labels)
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn labels_become_names_and_keep_their_lines() {
        let (text, labels) = read("a(\"North Gate\"). % \"no\"\nb('x \"y\"', \"portal\").\nc(\"open");
        assert_eq!(
            text,
            "a('north_gate'). % \"no\"\nb('x \"y\"', 'portal').\nc(\"open"
        );
        assert_eq!(labels, ["North Gate", "portal"]);
    }
}
