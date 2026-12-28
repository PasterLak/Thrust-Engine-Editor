use std::path::{Path, PathBuf};
#[cfg(feature = "live")]
use std::time::{Duration, Instant};
use thrust_core::{EventLog, Result};
use thrust_ecs::World;
use thrust_play::minds::Minds;
use thrust_play::rules::{Wrong, refresh};
use thrust_play::{minds, rules};
use thrust_reflect::Registry;

#[cfg(feature = "live")]
const LOOK: Duration = Duration::from_millis(250);

struct Texts {
    folder: PathBuf,
    ending: &'static str,
    check: fn(&[&str]) -> Option<Wrong>,
    files: Vec<(String, String)>,
}

impl Texts {
    fn open(root: &Path, name: &str, ending: &'static str, check: fn(&[&str]) -> Option<Wrong>) -> Self {
        let mut own = Self {
            folder: root.join(name),
            ending,
            check,
            files: Vec::new(),
        };
        own.files = own.read();
        own
    }

    fn read(&self) -> Vec<(String, String)> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let known = files.filter_map(|file| {
            let name = file.file_name().to_str()?.to_owned();
            let text = name
                .ends_with(self.ending)
                .then(|| std::fs::read_to_string(file.path()));
            Some((name, text?.ok()?.trim_start_matches('\u{feff}').to_owned()))
        });
        let mut all: Vec<_> = known.collect();
        all.sort();
        all
    }

    fn texts(files: &[(String, String)]) -> Vec<&str> {
        files.iter().map(|(_, text)| text.as_str()).collect()
    }

    #[cfg(feature = "live")]
    fn poll(&mut self) -> bool {
        let files = self.read();
        let news = files != self.files && (self.check)(&Self::texts(&files)).is_none();
        if news {
            self.files = files;
        }
        news
    }

    fn mistake(&self) -> Option<String> {
        let wrong = (self.check)(&Self::texts(&self.files))?;
        let folder = self.folder.file_name().unwrap_or_default().to_string_lossy();
        let name = &self.files.get(wrong.file)?.0;
        Some(format!("{folder}/{name}:{}: {}", wrong.line, wrong.text))
    }
}

pub struct Library {
    rules: Texts,
    whole: String,
    edition: u64,
    minds: Texts,
    thoughts: Minds,
    told: String,
    #[cfg(feature = "live")]
    looked: Instant,
}

impl Library {
    pub fn open(root: &Path) -> Self {
        let mut library = Self {
            rules: Texts::open(root, "rules", ".rules", rules::check),
            whole: String::new(),
            edition: 1,
            minds: Texts::open(root, "minds", ".mind", minds::check),
            thoughts: Minds::default(),
            told: String::new(),
            #[cfg(feature = "live")]
            looked: Instant::now(),
        };
        library.take_rules();
        library.thoughts.take(&Texts::texts(&library.minds.files));
        library
    }

    fn take_rules(&mut self) {
        self.whole = Texts::texts(&self.rules.files).join("\n");
        self.edition += 1;
        self.told.clear();
    }

    #[cfg(feature = "live")]
    pub fn poll(&mut self) {
        if self.looked.elapsed() < LOOK {
            return;
        }
        self.looked = Instant::now();
        if self.rules.poll() {
            self.take_rules();
        }
        if self.minds.poll() {
            self.thoughts.take(&Texts::texts(&self.minds.files));
        }
    }

    #[cfg(feature = "live")]
    pub fn parts_changed(&mut self) {
        self.thoughts.names_changed();
    }

    pub fn start(&self, world: &mut World) {
        if let Some(text) = self.minds.mistake()
            && let Some(mut log) = world.resource_mut::<EventLog>()
        {
            log.push("minds.error", text);
        }
    }

    pub fn step(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        if let Err(error) = refresh(world, registry, &self.whole, self.edition) {
            let text = error.message.to_string();
            if self.told != text {
                let shown = self.rules.mistake().unwrap_or_else(|| text.clone());
                if let Some(mut log) = world.resource_mut::<EventLog>() {
                    log.push("rules.error", shown);
                }
                self.told = text;
            }
        }
        self.thoughts.think(world, registry)
    }

    pub fn link(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        self.thoughts.link(world, registry)
    }
}
