use crate::script::thrust;
use crate::sharp::Trouble;
use std::borrow::Cow;
use std::path::Path;

#[derive(Debug)]
pub struct Told<'t> {
    pub text: Cow<'t, str>,
    pub wanted: Vec<(String, usize)>,
}

pub fn is_table(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "lua") || thrust::is_thrust(path)
}

pub fn tell<'t>(path: &Path, text: &'t str) -> Result<Told<'t>, Trouble> {
    if !thrust::is_thrust(path) {
        return Ok(Told {
            text: Cow::Borrowed(text),
            wanted: Vec::new(),
        });
    }
    let spoken = thrust::speak(text).map_err(|wrong| Trouble {
        line: wrong.line,
        text: wrong.text,
    })?;
    Ok(Told {
        text: Cow::Owned(spoken.lua),
        wanted: spoken.wanted,
    })
}

pub fn missing(wanted: &[(String, usize)], known: &[String]) -> Option<Trouble> {
    let (name, line) = wanted.iter().find(|(name, _)| !known.contains(name))?;
    let hint = thrust::maybe(name, known.iter().map(String::as_str));
    let text = if hint.is_empty() {
        format!("no script gives `{name}` its first value, write shared {name} = 0 in one of them")
    } else {
        format!("no script has a shared `{name}`{hint}")
    };
    Some(Trouble { line: *line, text })
}
