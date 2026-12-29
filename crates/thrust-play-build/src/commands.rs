use std::collections::BTreeSet;
use std::sync::LazyLock;

const SHARP: &str = include_str!("csharp/Me.cs");
const RUST: [&str; 14] = [
    include_str!("../../thrust-play/src/blocks/deeds.rs"),
    include_str!("../../thrust-play/src/blocks/facts.rs"),
    include_str!("../../thrust-play/src/blocks/films.rs"),
    include_str!("../../thrust-play/src/blocks/hands.rs"),
    include_str!("../../thrust-play/src/blocks/me.rs"),
    include_str!("../../thrust-play/src/blocks/moment.rs"),
    include_str!("../../thrust-play/src/blocks/own.rs"),
    include_str!("../../thrust-play/src/blocks/sense.rs"),
    include_str!("../../thrust-play/src/blocks/sight.rs"),
    include_str!("../../thrust-play/src/blocks/talk.rs"),
    include_str!("../../thrust-play/src/blocks/turns.rs"),
    include_str!("../../thrust-play/src/blocks/ui.rs"),
    include_str!("../../thrust-play/src/blocks/values.rs"),
    include_str!("../../thrust-play/src/blocks/ways.rs"),
];

type Shown = Vec<(&'static str, &'static str)>;

static OF_SHARP: LazyLock<Shown> = LazyLock::new(|| {
    let body = SHARP.split_once("public sealed class Me");
    let body = body.map_or("", |(_, body)| body);
    let lines = body
        .lines()
        .filter_map(|line| line.trim().strip_prefix("public "));
    let mut found = Shown::new();
    for line in lines {
        let head = line.split(['(', '{', '=']).next().unwrap_or_default().trim_end();
        let name = head.rsplit(' ').next().unwrap_or_default();
        let from = head.len() - name.len();
        let end = if line[head.len()..].starts_with('(') {
            line.find(") =>").map_or(head.len(), |end| end + 1)
        } else {
            head.len()
        };
        if !found.iter().any(|(known, _)| *known == name) {
            found.push((name, &line[from..end]));
        }
    }
    found
});

pub fn of_sharp() -> &'static [(&'static str, &'static str)] {
    &OF_SHARP
}

pub fn of_rust() -> impl Iterator<Item = &'static str> {
    let mut found = BTreeSet::new();
    for text in RUST {
        let mut inside = false;
        for line in text.lines() {
            let starts = ["impl Me<", "impl<'w> Me<", "pub struct Me<"];
            inside |= starts.iter().any(|start| line.starts_with(start));
            inside &= line != "}";
            let own = line.strip_prefix("    pub ").filter(|_| inside);
            let own = own.map(|own| own.strip_prefix("fn ").unwrap_or(own));
            found.extend(own.and_then(|own| own.split(['(', '<', ':']).next()));
        }
    }
    found.into_iter()
}

pub fn pascal(name: &str) -> String {
    crate::shapes::pascal(name)
}
