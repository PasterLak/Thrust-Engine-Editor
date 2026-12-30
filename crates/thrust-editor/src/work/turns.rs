use super::*;
use crate::home::write_through;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use thrust_core::Error;
use thrust_play_build::blocks::from_lua::from_lua;
use thrust_play_build::blocks::to_lua::to_lua;
use thrust_play_build::blocks::{Program, part_name};

fn other(path: &Path) -> Option<PathBuf> {
    match Tongue::of(path) {
        Tongue::Lua => Some(path.with_extension("blocks")),
        Tongue::Blocks => Some(path.with_extension("lua")),
        _ => None,
    }
}

fn said(path: &Path, text: &str) -> std::result::Result<String, String> {
    if Tongue::of(path) == Tongue::Lua {
        return from_lua(text).map(|turned| turned.program.show());
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    Program::read(text).map(|program| to_lua(&part_name(&name), &program).text)
}

impl Work {
    pub(super) fn bin(&self, path: &Path) -> Result<PathBuf> {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let bin = self
            .project
            .root
            .join(".thrust/bin")
            .join(time.as_millis().to_string());
        let kept = bin.join(path.file_name().unwrap_or_default());
        super::disk::rename(path, &kept)?;
        Ok(kept)
    }

    pub(super) fn close_page(&mut self, path: &Path) -> Result<bool> {
        let mut was = false;
        while let Some(index) = self.desk.pages.iter().position(|page| page.path == *path) {
            self.desk.close(index)?;
            was = true;
        }
        Ok(was)
    }

    pub fn show_turn(&mut self, path: &Path) {
        if let Err(error) = self.desk.open(path, 1) {
            return self.tell(error.message, Mood::Bad);
        }
        if Tongue::of(path) == Tongue::Blocks {
            self.bench.look = crate::blocks::Look::Code;
        } else {
            self.desk.turning = self.desk.page().map(|page| crate::convert::Preview::of(page));
        }
    }

    pub fn turn_script(&mut self, path: &Path) {
        match self.turned(path) {
            Ok(goal) => {
                if Tongue::of(&goal) == Tongue::Blocks {
                    self.bench.look = crate::blocks::Look::Blocks;
                }
                let opened = self.desk.open(&goal, 1);
                match opened {
                    Ok(()) => self.tell(self.t("turn.done").to_owned(), Mood::Good),
                    Err(error) => self.tell(error.message, Mood::Bad),
                }
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn turned(&mut self, path: &Path) -> Result<PathBuf> {
        let wrong = |text: &str| Error::new("editor.turn", text);
        let goal = other(path).ok_or_else(|| wrong(self.t("turn.wrong")))?;
        if goal.exists() {
            return Err(wrong(self.t("script.taken")));
        }
        self.stop();
        self.calm()?;
        let text = std::fs::read_to_string(path).map_err(Error::wrap("editor.turn", path.display()))?;
        let new = said(path, &text).map_err(|text| wrong(&text))?;
        self.close_page(path)?;
        let kept = self.bin(path)?;
        if let Err(error) = write_through(&goal, new.as_bytes()) {
            super::disk::rename(&kept, path)?;
            return Err(error);
        }
        self.binned.push((path.to_owned(), kept));
        Ok(goal)
    }

    pub(super) fn step_aside(&mut self, path: &Path) -> Result<Option<(PathBuf, PathBuf)>> {
        let Some(twin) = other(path).filter(|twin| twin.is_file()) else {
            return Ok(None);
        };
        self.stop();
        self.calm()?;
        self.close_page(&twin)?;
        let kept = self.bin(&twin)?;
        Ok(Some((twin, kept)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_has_one_other_form() {
        let path = Path::new("scripts/fox.lua");
        assert_eq!(other(path), Some("scripts/fox.blocks".into()));
        let text = "local Fox = part { n = 1 }\nfunction Fox:start()\n    self:jump_up(2)\nend\n";
        let blocks = said(path, text).unwrap();
        let back = said(Path::new("scripts/fox.blocks"), &blocks).unwrap();
        assert!(back.contains("Fox:when(\"start\"") && back.contains("self:jump_up(2)"));
        assert!(said(path, "return 1").is_err() && other(Path::new("a.rs")).is_none());
    }
}
