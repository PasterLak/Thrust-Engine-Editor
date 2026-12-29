use crate::offers::{self, Offers};
use crate::script::thrust;
use crate::sharp::Trouble;
use std::borrow::Cow;
use std::path::Path;

#[derive(Debug)]
pub struct Told<'t> {
    pub text: Cow<'t, str>,
    pub wanted: Vec<(String, usize)>,
    pub asked: Vec<thrust::Asked>,
    pub gives: Vec<(String, usize)>,
}

pub fn is_table(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "lua") || thrust::is_thrust(path)
}

pub fn tell<'t>(path: &Path, text: &'t str) -> Result<Told<'t>, Trouble> {
    if !thrust::is_thrust(path) {
        let is_lua = path.extension().is_some_and(|end| end == "lua");
        let Offers { asked, gives } = if is_lua {
            offers::read(text)?
        } else {
            Offers::default()
        };
        return Ok(Told {
            text: Cow::Borrowed(text),
            wanted: Vec::new(),
            asked,
            gives,
        });
    }
    let spoken = thrust::speak(text).map_err(|wrong| Trouble {
        line: wrong.line,
        text: wrong.text,
    })?;
    Ok(Told {
        text: Cow::Owned(spoken.lua),
        wanted: spoken.wanted,
        asked: spoken.asked,
        gives: spoken.gives,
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

pub fn lost_call(all: &[(&Path, &Told)]) -> Option<(usize, Trouble)> {
    let of = |path: &Path| thrust::key(&path.file_stem().unwrap_or_default().to_string_lossy());
    let calls = all.iter().enumerate();
    let mut calls = calls.flat_map(|(index, (_, own))| own.asked.iter().map(move |call| (index, call)));
    calls.find_map(|(index, call)| {
        let (part, name) = (&call.part, &call.name);
        let wrong = |text| {
            Some((
                index,
                Trouble {
                    line: call.line,
                    text,
                },
            ))
        };
        let Some((_, own)) = all.iter().find(|(path, _)| of(path) == thrust::key(part)) else {
            return wrong(format!("there is no script `{part}`"));
        };
        match own.gives.iter().find(|(known, _)| known == name) {
            Some((_, count)) if *count == call.count => None,
            Some((_, count)) => wrong(format!(
                "`{part}.{name}` needs {count} values, not {}",
                call.count
            )),
            None => {
                let hint = thrust::maybe(name, own.gives.iter().map(|(known, _)| known.as_str()));
                wrong(format!("`{part}` has no shared function `{name}`{hint}"))
            }
        }
    })
}
