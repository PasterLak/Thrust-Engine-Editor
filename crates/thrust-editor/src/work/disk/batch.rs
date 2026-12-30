use crate::home::write_through;
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};

enum Step {
    Moved(PathBuf, PathBuf),
    Written(PathBuf, Option<Vec<u8>>),
}

#[derive(Default)]
pub struct Batch {
    done: Vec<Step>,
}

impl Batch {
    pub fn all(work: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let mut batch = Self::default();
        work(&mut batch).map_err(|error| {
            let left = batch.undo();
            if left.is_empty() {
                error
            } else {
                Error::new(error.code, format!("{} ({})", error.message, left.join(", ")))
            }
        })
    }

    pub fn rename(&mut self, from: &Path, to: &Path) -> Result<()> {
        super::rename(from, to)?;
        self.done.push(Step::Moved(from.to_owned(), to.to_owned()));
        Ok(())
    }

    pub fn write(&mut self, path: &Path, text: &str) -> Result<()> {
        let old = match std::fs::read(path) {
            Ok(old) => Some(old),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(Error::wrap("editor.write", path.display())(error)),
        };
        write_through(path, text.as_bytes())?;
        self.done.push(Step::Written(path.to_owned(), old));
        Ok(())
    }

    fn undo(self) -> Vec<String> {
        let back = |step: Step| {
            let done = match &step {
                Step::Moved(from, to) => super::rename(to, from),
                Step::Written(path, Some(old)) => write_through(path, old),
                Step::Written(path, None) => {
                    std::fs::remove_file(path).map_err(Error::wrap("editor.write", path.display()))
                }
            };
            done.err().map(|error| error.message)
        };
        self.done.into_iter().rev().filter_map(back).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_brings_every_file_back() {
        let root = std::env::temp_dir().join(format!("thrust-batch-{}", std::process::id()));
        std::fs::create_dir_all(root.join("wall")).unwrap();
        let [one, two, new, wall] = ["one", "two", "new", "wall"].map(|name| root.join(name));
        std::fs::write(&one, "1").unwrap();
        let outcome = Batch::all(|batch| {
            batch.rename(&one, &two)?;
            batch.write(&two, "changed")?;
            batch.write(&new, "new")?;
            batch.write(&wall, "a folder")
        });
        assert!(outcome.is_err());
        assert_eq!(std::fs::read_to_string(&one).unwrap(), "1");
        assert!(!two.exists() && !new.exists() && wall.is_dir());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }
}
