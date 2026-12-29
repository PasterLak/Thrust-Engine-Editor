use super::{News, Problem, Shop, has_sharp};
use crate::sdk;
use crate::tongue::Tongue;
use std::path::{Path, PathBuf};
use thrust_core::Result as Done;
use thrust_play_build::blocks::packs;
use thrust_play_build::{loose, lua};

type Files = Vec<(PathBuf, String)>;

pub struct Known {
    lua: Files,
    others: Files,
    code: Result<String, Problem>,
    pub problems: Vec<Problem>,
}

pub fn loose(root: &Path) -> Vec<Problem> {
    let wrongs = packs::load(root);
    if !wrongs.is_empty() {
        return wrongs.into_iter().map(problem).collect();
    }
    let known = Known::read(root, true);
    known.and_then(|known| known.code.err()).into_iter().collect()
}

pub fn mistakes(root: &Path) -> Vec<Problem> {
    if sdk::is_loose(root) {
        return loose(root);
    }
    let known = Known::read(root, false);
    known.and_then(|known| known.code.err()).into_iter().collect()
}

fn problem(wrong: packs::Wrong) -> Problem {
    Problem {
        severe: true,
        text: wrong.text,
        detail: String::new(),
        file: Some(wrong.path),
        line: wrong.line as u32,
    }
}

pub enum Swap {
    Build,
    Done(Vec<Problem>),
    Mistake(Problem),
}

fn code(files: &Files, others: &Files, whole: bool) -> Result<String, Problem> {
    let [texts, others] = [files, others].map(|files| {
        let files = files.iter();
        let files = files.map(|(path, text)| (path.as_path(), text.as_str()));
        files.collect::<Vec<_>>()
    });
    let outline = || {
        if whole {
            loose::read(&texts).map(|_| String::new())
        } else {
            loose::scan(&texts, &others)?;
            lua::outline(&texts)
        }
    };
    outline().map_err(|(index, line, text)| Problem {
        severe: true,
        text,
        detail: String::new(),
        file: files.get(index).map(|(path, _)| path.clone()),
        line,
    })
}

impl Known {
    pub fn read(root: &Path, whole: bool) -> Option<Self> {
        let (mut lua, mut others) = (Vec::new(), Vec::new());
        for path in thrust_play_build::folder::all(root) {
            let text = std::fs::read_to_string(&path).ok()?;
            let list = if whole || matches!(Tongue::of(&path), Tongue::Lua | Tongue::Thrust) {
                &mut lua
            } else {
                &mut others
            };
            list.push((path, text.trim_start_matches('\u{feff}').to_owned()));
        }
        if lua.is_empty() {
            return None;
        }
        lua.sort();
        others.sort();
        Some(Self {
            code: match packs::load(root).into_iter().next() {
                Some(wrong) => Err(problem(wrong)),
                None => code(&lua, &others, whole),
            },
            lua,
            others,
            problems: Vec::new(),
        })
    }

    pub fn swap(&self, before: Option<&Self>) -> Swap {
        match (&self.code, before) {
            (Err(problem), _) => Swap::Mistake(problem.clone()),
            (Ok(code), Some(before))
                if before.code.as_ref().is_ok_and(|known| known == code)
                    && before.others == self.others
                    && before.lua != self.lua =>
            {
                Swap::Done(before.problems.clone())
            }
            _ => Swap::Build,
        }
    }
}

impl Shop {
    pub(super) fn stage_for_loose(&self) -> Done<()> {
        let mut tell = |name| {
            let _ = self.news.send(News::Compiled(name));
        };
        crate::outfit::prepare(&mut tell)?;
        sdk::make_ready(&mut tell, self.news.clone())
    }

    pub(super) fn outfit(&self, tell: &mut dyn FnMut(String)) -> Done<()> {
        crate::outfit::prepare(tell)?;
        if has_sharp(&self.root) {
            crate::outfit::prepare_sharp(tell)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_inside_lua_goes_without_a_build() {
        let root = std::env::temp_dir().join(format!("thrust-quick-{}", std::process::id()));
        let scripts = root.join("scripts");
        std::fs::create_dir_all(&scripts).unwrap();
        let write = |name: &str, text: &str| std::fs::write(scripts.join(name), text).unwrap();
        write("a.rs", "one");
        assert!(Known::read(&root, false).is_none());
        write(
            "spin.lua",
            "local A = part { speed = 1 }\nfunction A:update() end",
        );
        let first = Known::read(&root, false).unwrap();
        assert!(matches!(first.swap(None), Swap::Build));
        assert!(matches!(first.swap(Some(&first)), Swap::Build));
        write(
            "spin.lua",
            "local A = part { speed = 1 }\nfunction A:update() self:turn(1) end",
        );
        let second = Known::read(&root, false).unwrap();
        assert!(matches!(second.swap(Some(&first)), Swap::Done(_)));
        write(
            "spin.lua",
            "local A = part { speed = 2 }\nfunction A:update() self:turn(1) end",
        );
        assert!(matches!(
            Known::read(&root, false).unwrap().swap(Some(&second)),
            Swap::Build
        ));
        write("spin.lua", "local A = part { speed = 1 }\nfunction A:update( end");
        let Swap::Mistake(problem) = Known::read(&root, false).unwrap().swap(Some(&second)) else {
            panic!("a mistake was not seen");
        };
        assert_eq!((problem.line, problem.file), (2, Some(scripts.join("spin.lua"))));
        write("spin.lua", "local A = part { speed = 1 }");
        write("a.rs", "two");
        assert!(matches!(
            Known::read(&root, false).unwrap().swap(Some(&second)),
            Swap::Build
        ));
        std::fs::remove_dir_all(root).unwrap();
    }
}
