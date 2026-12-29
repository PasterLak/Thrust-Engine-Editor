use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};
use thrust_play::places::{Census, Found, Places};

const PAUSE: Duration = Duration::from_millis(120);
const LONGEST: Duration = Duration::from_secs(2);
const CALM: u32 = 15;

#[derive(Default)]
pub struct Walk {
    found: Mutex<Option<Arc<Census>>>,
    #[cfg(test)]
    root: PathBuf,
}

type Known = Mutex<HashMap<PathBuf, Weak<Walk>>>;

static KNOWN: LazyLock<Known> = LazyLock::new(Mutex::default);

fn go(root: &Path, walk: &Weak<Walk>) {
    loop {
        let began = Instant::now();
        let census = Places::of(root).census();
        let Some(own) = walk.upgrade() else { return };
        own.keep(census);
        drop(own);
        std::thread::sleep((began.elapsed() * CALM).clamp(PAUSE, LONGEST));
    }
}

impl Walk {
    pub fn of(root: &Path) -> Arc<Self> {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = known.get(root).and_then(Weak::upgrade) {
            return own;
        }
        let own = Arc::new(Self {
            #[cfg(test)]
            root: root.to_owned(),
            ..Self::default()
        });
        let (root, weak) = (root.to_owned(), Arc::downgrade(&own));
        known.insert(root.clone(), weak.clone());
        let work = move || go(&root, &weak);
        if let Err(error) = std::thread::Builder::new().name("walk".into()).spawn(work) {
            eprintln!("walk: {error}");
        }
        own
    }

    fn keep(&self, census: Census) {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(census));
    }

    pub fn files(&self, kind: &str) -> Option<Vec<Found>> {
        #[cfg(test)]
        self.keep(Places::of(&self.root).census());
        let census = self
            .found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        Some(census.of(kind).cloned().collect())
    }
}
