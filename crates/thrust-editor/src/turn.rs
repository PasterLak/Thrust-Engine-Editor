use std::fs::File;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

static OWN: Mutex<()> = Mutex::new(());

pub struct Turn {
    _file: Option<File>,
    _own: MutexGuard<'static, ()>,
}

fn open(folder: &Path) -> std::io::Result<File> {
    std::fs::create_dir_all(folder)?;
    let mut options = File::options();
    options.create(true).truncate(false).write(true);
    options.open(folder.join("turn.lock"))
}

pub fn take(folder: &Path) -> Turn {
    let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    let file = open(folder).and_then(|file| file.lock().map(|()| file));
    Turn {
        _file: file.ok(),
        _own: own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_editor_waits_until_the_turn_ends() {
        let folder = std::env::temp_dir().join(format!("thrust-turn-{}", std::process::id()));
        let turn = take(&folder);
        let other = open(&folder).unwrap();
        assert!(other.try_lock().is_err());
        drop(turn);
        assert!(other.try_lock().is_ok());
        drop(other);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
