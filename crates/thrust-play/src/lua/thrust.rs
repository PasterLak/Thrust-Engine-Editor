pub mod base;
mod check;
mod common;
mod event;
mod friendly;
mod guards;
pub mod known;
mod names;
mod near;
mod parse;
mod speak;
pub mod syntax;
mod talks;
mod terms;
mod value;
pub mod words;

pub use common::{Asked, key};
pub use friendly::friendly;
pub use guards::{Need, Range, Sure, broken};
pub use near::{maybe, near};

use super::tree::Trouble;
use std::path::Path;

pub const END: &str = "thrust";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoken {
    pub lua: String,
    pub extends: Option<String>,
    pub wanted: Vec<(String, usize)>,
    pub changed: Vec<(String, usize)>,
    pub owned: Vec<(String, bool)>,
    pub private: Vec<String>,
    pub asked: Vec<Asked>,
    pub gives: Vec<(String, usize)>,
    pub needs: Vec<Need>,
    pub ranges: Vec<(String, Range, bool)>,
}

pub fn is_thrust(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == END)
}

pub fn speak(text: &str) -> Result<Spoken, Trouble> {
    speak::speak(&parse::read(text)?, false)
}

pub fn speak_watched(text: &str) -> Result<Spoken, Trouble> {
    speak::speak(&parse::read(text)?, true)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
