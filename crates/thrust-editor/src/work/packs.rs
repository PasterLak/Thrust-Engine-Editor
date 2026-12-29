use super::{Mood, Work};
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
use thrust_play_build::blocks::{Program, find, packs};

fn template(name: &str) -> String {
    let words = name.replace('_', " ").replace(['{', '}', '%', '"', '\\'], "");
    format!(
        "local Block = block {{
    words = \"{words} {{times}} times, {{height}} high\",
    times = 3,
    height = 5,
}}

function Block:run(times, height)
    for _ = 1, times do
        self:jump_up(height)
        wait(1)
    end
end
"
    )
}

impl Work {
    fn free_block(&self, name: &str) -> PathBuf {
        let folder = packs::folder(&self.project.root);
        let own = |name: &str| folder.join(format!("{name}.{}", packs::END));
        let known = packs::files(&self.project.root);
        let taken = |path: &Path| known.iter().any(|own| packs::id_of(own) == packs::id_of(path));
        let mut path = own(name);
        let mut number = 2;
        while taken(&path) {
            path = own(&format!("{name}_{number}"));
            number += 1;
        }
        path
    }

    pub(super) fn meet_blocks(&mut self) {
        packs::load(&self.project.root);
        self.desk.forget_programs();
        self.bench.told = None;
    }

    pub(super) fn new_block(&mut self, folder: &str, name: Option<&str>) {
        let root = self.project.root.clone();
        let path = name.map_or_else(
            || self.free_block("my_block"),
            |name| {
                let name = format!("{name}.{}", packs::END);
                let mixed = self.project.places.room(folder).is_none() && !folder.is_empty();
                if mixed || self.is_goods(folder) {
                    root.join(folder).join(name)
                } else {
                    packs::folder(&root).join(name)
                }
            },
        );
        let id = packs::id_of(&path);
        let made = if packs::files(&root).iter().any(|own| packs::id_of(own) == id) {
            Err(Error::new("editor.exists", format!("{id}.{} exists", packs::END)))
        } else {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            crate::home::write(&path, template(&stem).as_bytes())
        };
        match made {
            Ok(()) => {
                self.meet_blocks();
                self.open_code(&path, 1);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    pub fn open_block(&mut self, id: &str) {
        let id = id.trim_start_matches(packs::MARK);
        let files = packs::files(&self.project.root);
        if let Some(path) = files.iter().find(|path| packs::id_of(path) == id) {
            self.open_code(path, 1);
        }
    }

    pub fn save_block(&mut self, program: &mut Program, stack: usize) -> bool {
        let (name, text) = match packs::saved(program, stack) {
            Ok(found) => found,
            Err(tied) if tied.is_empty() => {
                self.tell(self.t("block.stuck").to_owned(), Mood::Bad);
                return false;
            }
            Err(tied) => {
                let text = format!("{}: {}", self.t("block.tied"), tied.join(", "));
                self.tell(text, Mood::Bad);
                return false;
            }
        };
        let path = self.free_block(&thrust_play_build::blocks::to_lua::plain(&name));
        if let Err(error) = crate::home::write(&path, text.as_bytes()) {
            self.tell(error.message, Mood::Bad);
            return false;
        }
        let wrongs = packs::load(&self.project.root);
        let id = format!("{}{}", packs::MARK, packs::id_of(&path));
        let Some(kind) = find(&id) else {
            let wrong = wrongs.into_iter().find(|wrong| wrong.path == path);
            let text = wrong.map_or_else(|| self.t("block.stuck").to_owned(), |wrong| wrong.text);
            self.tell(text, Mood::Bad);
            return false;
        };
        packs::replaced(program, stack, &name, kind);
        let shown = path.file_name().unwrap_or_default().to_string_lossy();
        self.tell(format!("{}: {shown}", self.t("block.saved")), Mood::Good);
        true
    }

    pub(super) fn move_block(&mut self, old: &Path, new: &Path) -> Result<()> {
        let [from, to] = [old, new].map(packs::id_of);
        if !packs::is_pack(old) || !packs::is_pack(new) || from == to {
            return Ok(());
        }
        let scripts = self.scripts.iter().map(|(path, _)| path.clone());
        let scripts = scripts.filter(|path| path.extension().is_some_and(|end| end == "blocks"));
        for path in scripts.chain(packs::files(&self.project.root)) {
            let read = std::fs::read_to_string(&path);
            let text = read.map_err(Error::wrap("editor.read", path.display()))?;
            let next = packs::renamed(&text, &from, &to);
            if next != text {
                crate::home::write(&path, next.as_bytes())?;
            }
        }
        self.meet_blocks();
        Ok(())
    }
}
