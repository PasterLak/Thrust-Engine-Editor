use super::super::tree::Read;
use super::known::Kind;
use super::near::maybe;
use super::words::trouble;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const HIDDEN: [&str; 3] = ["Thing", "Name", "Place"];

pub type Fields = BTreeMap<String, Kind>;

fn all() -> &'static BTreeMap<String, Fields> {
    static ALL: OnceLock<BTreeMap<String, Fields>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = crate::engine_fields();
        all.retain(|name, _| !HIDDEN.contains(&name.as_str()));
        all
    })
}

pub fn parts() -> impl Iterator<Item = &'static str> {
    all().keys().map(String::as_str)
}

pub fn fields_of(part: &str) -> impl Iterator<Item = &'static str> {
    all()
        .get(part)
        .into_iter()
        .flatten()
        .map(|(name, _)| name.as_str())
}

pub(super) fn fields(name: &str, line: usize) -> Read<&'static Fields> {
    if let Some(found) = all().get(name) {
        return Ok(found);
    }
    let text = if HIDDEN.contains(&name) {
        format!("every thing has {name} already, use its values without extends")
    } else {
        let hint = maybe(name, all().keys().map(String::as_str));
        format!("`{name}` is not a component of the editor, only those can be extended{hint}")
    };
    trouble(line, text)
}
