use super::{Desk, IDLE, Page, load};
use crate::home::write_through;
use crate::journal::Pages;
use std::path::{Path, PathBuf};
use thrust_core::{Error, Fnv, Result};

pub const CLASH: &str = "editor.clash";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Both,
    Theirs,
    Mine,
}

fn text_on_disk(path: &Path) -> Result<Option<String>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::wrap("editor.code", path.display())(error)),
    }
}

fn copy_of(path: &Path) -> Option<PathBuf> {
    let [stem, end] = [path.file_stem(), path.extension()].map(|part| {
        let part = part.unwrap_or_default();
        part.to_string_lossy().into_owned()
    });
    let mut names = (2..1000).map(|number| path.with_file_name(format!("{stem}_{number}.{end}.txt")));
    names.find(|path| !path.exists())
}

impl Page {
    fn write(&mut self) -> Result<()> {
        let bytes = if self.returns {
            self.text.text.replace('\n', "\r\n")
        } else {
            self.text.text.clone()
        };
        write_through(&self.path, bytes.as_bytes())?;
        self.saved.clone_from(&self.text.text);
        Ok(())
    }

    pub(super) fn save(&mut self) -> Result<()> {
        if !self.is_changed() {
            self.clash = false;
            return Ok(());
        }
        match text_on_disk(&self.path)? {
            Some(text) if text == self.text.text => {
                (self.saved, self.clash) = (text, false);
                Ok(())
            }
            Some(text) if text != self.saved => {
                self.clash = true;
                let text = format!("{} was changed outside the editor", self.path.display());
                Err(Error::new(CLASH, text))
            }
            _ => {
                self.clash = false;
                self.write()
            }
        }
    }

    pub(super) fn refresh(&mut self) {
        let Ok((text, returns)) = load(&self.path) else {
            return;
        };
        if text == self.saved {
            return;
        }
        if self.is_changed() {
            if text == self.text.text {
                (self.saved, self.returns) = (text, returns);
            }
            return;
        }
        let (line, column) = self.place();
        let mut next = super::Text::new(text.clone());
        next.place(next.at(line, column), false);
        next.edition = self.text.edition + 1;
        (self.text, self.saved, self.returns) = (next, text, returns);
    }

    fn place(&self) -> (usize, usize) {
        let caret = self.text.caret;
        (self.text.line_of(caret), self.text.column(caret))
    }

    fn take(&mut self, text: &str, now: f64) {
        let (line, column) = self.place();
        self.put_whole(text, now);
        self.text.place(self.text.at(line, column), false);
        self.follow = true;
    }

    fn settle(&mut self, pick: Pick, now: f64) -> Result<Option<PathBuf>> {
        if pick == Pick::Mine {
            self.saved = text_on_disk(&self.path)?.unwrap_or_default();
            self.clash = false;
            return self.write().map(|()| None);
        }
        let (text, returns) = load(&self.path)?;
        let copy = copy_of(&self.path).filter(|_| pick == Pick::Both);
        if let Some(copy) = &copy {
            write_through(copy, self.text.text.as_bytes())?;
        }
        self.take(&text, now);
        (self.saved, self.returns, self.clash) = (text, returns, false);
        Ok(copy)
    }
}

impl Desk {
    pub fn save(&mut self) -> Result<()> {
        self.save_those(|_| true)
    }

    fn save_those(&mut self, wanted: impl Fn(&Page) -> bool) -> Result<()> {
        let mut outcome = Ok(());
        for page in self.pages.iter_mut().filter(|page| wanted(page)) {
            if let Err(error) = page.save()
                && !outcome.as_ref().is_err_and(|known: &Error| known.code != CLASH)
            {
                outcome = Err(error);
            }
        }
        outcome
    }

    pub fn poll(&mut self, now: f64) -> Result<()> {
        if !self.live {
            return Ok(());
        }
        let idle = |page: &Page| !page.clash && page.is_changed() && now - page.touched > IDLE;
        let outcome = self.save_those(idle);
        let late = self.pages.iter_mut().filter(|page| idle(page));
        late.for_each(|page| page.touched = now);
        outcome
    }

    pub fn clashed(&self) -> Option<&Path> {
        let page = self.pages.iter().find(|page| page.clash);
        page.map(|page| page.path.as_path())
    }

    pub fn unsaved(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter().filter(|page| page.is_changed())
    }

    pub fn meet(&mut self, path: &Path, text: &str, now: f64) {
        if let Some(page) = self.pages.iter_mut().find(|page| page.path == path) {
            let text = text.replace("\r\n", "\n");
            page.take(&text, now);
            page.saved = text;
        }
    }

    pub fn mark(&self, other: u64) -> Option<u64> {
        let pages = self.unsaved();
        let marks = pages.map(|page| {
            let path = page.path.to_string_lossy();
            let hash = Fnv::default().write(path.as_bytes());
            hash.write(&page.text.edition.to_le_bytes()).finish()
        });
        let marks = marks.chain((other != 0).then_some(other));
        marks.reduce(|all, own| all.rotate_left(7) ^ own)
    }

    pub fn drafts(&self) -> Pages {
        let pages = self.unsaved();
        pages
            .map(|page| (page.path.clone(), page.text.text.clone()))
            .collect()
    }

    pub fn bring_back(&mut self, pages: Pages, now: f64) -> bool {
        let mut whole = true;
        for (path, text) in pages {
            if !path.exists() && write_through(&path, b"").is_err() {
                whole = false;
                continue;
            }
            match self.open(&path, 1) {
                Ok(()) => self.page().into_iter().for_each(|page| page.take(&text, now)),
                Err(_) => whole = false,
            }
        }
        whole
    }

    pub fn settle(&mut self, path: &Path, pick: Pick, now: f64) -> Result<Option<PathBuf>> {
        let page = self.pages.iter_mut().find(|page| page.path == path);
        page.map_or(Ok(None), |page| page.settle(pick, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(name: &str) -> (PathBuf, PathBuf, Desk) {
        let root = std::env::temp_dir().join(format!("thrust-pages-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("a.rs");
        std::fs::write(&path, "one\r\n").unwrap();
        let mut desk = Desk::new(&root, true, 13.0);
        desk.open(&path, 1).unwrap();
        (root, path, desk)
    }

    #[test]
    fn a_page_changed_on_both_sides_is_not_written_until_asked() {
        let (root, path, mut desk) = opened("clash");
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        for pick in [Pick::Theirs, Pick::Both, Pick::Mine] {
            desk.page().unwrap().put_whole("mine\n", 1.0);
            let theirs = format!("theirs {pick:?}\r\n");
            std::fs::write(&path, &theirs).unwrap();
            desk.refresh();
            assert_eq!(desk.poll(9.0).unwrap_err().code, CLASH);
            assert_eq!(desk.save().unwrap_err().code, CLASH);
            assert!(desk.poll(19.0).is_ok() && desk.close(0).is_err());
            assert_eq!((desk.clashed(), read(&path)), (Some(&*path), theirs));
            let copy = desk.settle(&path, pick, 9.0).unwrap();
            assert!(desk.clashed().is_none() && desk.unsaved().next().is_none());
            assert_eq!(copy.is_some(), pick == Pick::Both);
            if let Some(copy) = copy {
                assert_eq!(read(&copy), "mine\n");
            }
            if pick == Pick::Theirs {
                desk.page().unwrap().travel(true, 9.0);
                assert_eq!(desk.page().unwrap().text.text, "mine\n");
                desk.page().unwrap().travel(false, 9.0);
            }
        }
        assert_eq!(read(&path), "mine\r\n");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_page_that_cannot_be_written_does_not_stop_the_others() {
        let (root, first, mut desk) = opened("blocked");
        let second = root.join("b.rs");
        std::fs::write(&second, "two\n").unwrap();
        desk.open(&second, 1).unwrap();
        for page in &mut desk.pages {
            page.put_whole("new\n", 1.0);
        }
        std::fs::remove_file(&first).unwrap();
        std::fs::create_dir(&first).unwrap();
        assert!(desk.save().is_err());
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "new\n");
        assert_eq!(desk.unsaved().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
