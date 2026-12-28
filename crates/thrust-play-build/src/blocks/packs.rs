mod read;
mod save;
mod tests;

pub use save::{renamed, replaced, saved};

use super::to_lua::{STAND_IN, exchanged, plain, pretty};
use super::{Fill, Kind, Program};
use crate::script::lexer::{Sort, tokens};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

pub const END: &str = "block";
pub const MARK: &str = "own:";
const CALL: &str = "block_";

#[derive(Debug)]
pub struct Pack {
    pub id: String,
    pub kind: Kind,
    body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
}

type Made = Mutex<HashMap<(String, String), &'static Pack>>;

static MADE: LazyLock<Made> = LazyLock::new(Mutex::default);

thread_local! {
    static KNOWN: RefCell<Vec<&'static Pack>> = const { RefCell::new(Vec::new()) };
}

pub fn folder(root: &Path) -> PathBuf {
    root.join("assets").join("blocks")
}

pub fn is_pack(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == END)
}

pub fn id_of(path: &Path) -> String {
    plain(&path.file_stem().unwrap_or_default().to_string_lossy())
}

fn look(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() && depth < 8 {
            look(&path, depth + 1, found);
        } else if is_pack(&path) {
            found.push(path);
        }
    }
}

pub fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    look(&folder(root), 0, &mut found);
    found.sort();
    found
}

fn pack(id: &str, text: &str) -> Result<&'static Pack, (usize, String)> {
    let key = (id.to_owned(), text.to_owned());
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = made.get(&key) {
        return Ok(known);
    }
    let pack: &'static Pack = Box::leak(Box::new(read::read(id, text)?));
    made.insert(key, pack);
    Ok(pack)
}

pub fn load(root: &Path) -> Vec<Wrong> {
    let (mut known, mut wrongs) = (Vec::<&'static Pack>::new(), Vec::new());
    for path in files(root) {
        let id = id_of(&path);
        let text = std::fs::read_to_string(&path).map_err(|error| (1, error.to_string()));
        let found = text.and_then(|text| {
            if known.iter().any(|pack| pack.id == id) {
                return Err((1, format!("another block file is named `{id}`")));
            }
            pack(&id, text.trim_start_matches('\u{feff}'))
        });
        match found {
            Ok(pack) => known.push(pack),
            Err((line, text)) => wrongs.push(Wrong { path, line, text }),
        }
    }
    KNOWN.with(|own| *own.borrow_mut() = known);
    wrongs
}

pub fn known() -> Vec<&'static Pack> {
    KNOWN.with(|own| own.borrow().clone())
}

pub fn find(id: &str) -> Option<&'static Kind> {
    let id = id.strip_prefix(MARK)?;
    let known = known();
    known
        .into_iter()
        .find(|pack| pack.id == id)
        .map(|pack| &pack.kind)
}

pub fn called(id: &str) -> Option<String> {
    Some(format!("{CALL}{}", id.strip_prefix(MARK)?))
}

pub fn is_call(name: &str) -> bool {
    name.starts_with(CALL)
}

fn named_in(text: &str, found: &mut Vec<String>) {
    let Ok((list, _)) = tokens(text) else { return };
    for token in list.iter().filter(|token| token.sort == Sort::Name) {
        if let Some(id) = text[token.from..token.to].strip_prefix(CALL)
            && !found.iter().any(|known| known == id)
        {
            found.push(id.to_owned());
        }
    }
}

impl Pack {
    pub fn name(&self) -> String {
        format!("{CALL}{}", self.id)
    }

    pub fn lua(&self, part: &str) -> String {
        pretty(&exchanged(&self.body, STAND_IN, part))
    }
}

pub fn used(program: &Program) -> Vec<&'static Pack> {
    let mut names = Vec::new();
    program.blocks(|block| {
        if let Some(id) = block.is.id.strip_prefix(MARK) {
            if !names.iter().any(|known| known == id) {
                names.push(id.to_owned());
            }
        } else if block.is.id.starts_with("lua")
            && let Some(Fill::Plain(text)) = block.slots.first()
        {
            named_in(text, &mut names);
        }
    });
    let known = known();
    let mut found = Vec::new();
    let mut at = 0;
    while at < names.len() {
        if let Some(pack) = known.iter().find(|pack| pack.id == names[at]) {
            named_in(&pack.body, &mut names);
            found.push(*pack);
        }
        at += 1;
    }
    found
}
