#[cfg(test)]
mod tiny;

use super::thrust::{self, Spoken};
use super::tree::Trouble;
use std::path::Path;

pub struct Tale {
    pub speak: fn(&str, bool) -> Result<Spoken, Trouble>,
    pub friendly: fn(&str, &str) -> String,
}

pub enum Way {
    Rust,
    Sharp,
    Blocks,
    Lua,
    Told(Tale),
}

pub struct Tongue {
    pub end: &'static str,
    pub way: Way,
}

const fn row(end: &'static str, way: Way) -> Tongue {
    Tongue { end, way }
}

pub static ALL: &[Tongue] = &[
    row("rs", Way::Rust),
    row("cs", Way::Sharp),
    row("blocks", Way::Blocks),
    row("lua", Way::Lua),
    row(thrust::END, Way::Told(thrust::TALE)),
    #[cfg(test)]
    row("tiny", Way::Told(tiny::TALE)),
];

pub fn by_end(end: &str) -> Option<&'static Tongue> {
    ALL.iter().find(|tongue| tongue.end == end)
}

pub fn of(path: &Path) -> Option<&'static Tongue> {
    by_end(path.extension()?.to_str()?)
}

pub fn tale(path: &Path) -> Option<&'static Tale> {
    match &of(path)?.way {
        Way::Told(tale) => Some(tale),
        _ => None,
    }
}

pub fn is_table(path: &Path) -> bool {
    of(path).is_some_and(|tongue| matches!(tongue.way, Way::Lua | Way::Told(_)))
}

pub fn is_blocks(path: &Path) -> bool {
    of(path).is_some_and(|tongue| matches!(tongue.way, Way::Blocks))
}
