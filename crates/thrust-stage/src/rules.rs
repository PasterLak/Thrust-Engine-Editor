#[cfg(feature = "live")]
use crate::walk::Walk;
use std::path::Path;
#[cfg(feature = "live")]
use std::path::PathBuf;
#[cfg(feature = "live")]
use std::sync::Arc;
#[cfg(feature = "live")]
use std::time::{Duration, Instant};
use thrust_core::{EventLog, Result};
use thrust_ecs::World;
use thrust_play::minds::Minds;
use thrust_play::places::{Found, Places};
use thrust_play::rules::{Wrong, refresh};
use thrust_play::{minds, rules};
use thrust_reflect::Registry;

#[cfg(feature = "live")]
const LOOK: Duration = Duration::from_millis(250);

fn read<'f>(root: &Path, found: impl Iterator<Item = &'f Found>) -> Vec<(String, String)> {
    let known = found.filter_map(|file| {
        let name = file.path.strip_prefix(root).ok()?;
        let name = name.to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&file.path).ok()?;
        Some((name, text.trim_start_matches('\u{feff}').to_owned()))
    });
    let mut all: Vec<_> = known.collect();
    all.sort();
    all
}

struct Texts {
    #[cfg(feature = "live")]
    root: PathBuf,
    #[cfg(feature = "live")]
    kind: &'static str,
    check: fn(&[&str]) -> Option<Wrong>,
    files: Vec<(String, String)>,
    #[cfg(feature = "live")]
    seen: Vec<Found>,
}

impl Texts {
    fn open(root: &Path, kind: &'static str, check: fn(&[&str]) -> Option<Wrong>) -> Self {
        let found = Places::of(root).census();
        Self {
            #[cfg(feature = "live")]
            root: root.to_owned(),
            #[cfg(feature = "live")]
            kind,
            check,
            files: read(root, found.of(kind)),
            #[cfg(feature = "live")]
            seen: found.of(kind).cloned().collect(),
        }
    }

    fn texts(files: &[(String, String)]) -> Vec<&str> {
        files.iter().map(|(_, text)| text.as_str()).collect()
    }

    #[cfg(feature = "live")]
    fn poll(&mut self, walk: &Walk) -> bool {
        let Some(found) = walk.files(self.kind).filter(|found| *found != self.seen) else {
            return false;
        };
        let files = read(&self.root, found.iter());
        self.seen = found;
        let news = files != self.files && (self.check)(&Self::texts(&files)).is_none();
        if news {
            self.files = files;
        }
        news
    }

    fn mistake(&self) -> Option<String> {
        let wrong = (self.check)(&Self::texts(&self.files))?;
        let name = &self.files.get(wrong.file)?.0;
        Some(format!("{name}:{}: {}", wrong.line, wrong.text))
    }
}

pub struct Library {
    rules: Texts,
    whole: String,
    edition: u64,
    minds: Texts,
    thoughts: Minds,
    told: String,
    #[cfg(not(feature = "live"))]
    troubles: Vec<String>,
    #[cfg(feature = "live")]
    looked: Instant,
    #[cfg(feature = "live")]
    walk: Arc<Walk>,
}

impl Library {
    pub fn open(root: &Path) -> Self {
        let mut library = Self {
            rules: Texts::open(root, "rules", rules::check),
            whole: String::new(),
            edition: 1,
            minds: Texts::open(root, "minds", minds::check),
            thoughts: Minds::default(),
            told: String::new(),
            #[cfg(not(feature = "live"))]
            troubles: Vec::new(),
            #[cfg(feature = "live")]
            looked: Instant::now(),
            #[cfg(feature = "live")]
            walk: Walk::of(root),
        };
        #[cfg(not(feature = "live"))]
        library.take_mods(root);
        library.take_rules();
        library.thoughts.take(&Texts::texts(&library.minds.files));
        library
    }

    #[cfg(not(feature = "live"))]
    fn take_mods(&mut self, data: &Path) {
        let (rules, minds) = (&mut self.rules, &mut self.minds);
        let kinds = [
            (&mut rules.files, "rules", rules.check),
            (&mut minds.files, "mind", minds.check),
        ];
        self.troubles = crate::mods::take(data, crate::mods::given(), kinds);
    }

    fn take_rules(&mut self) {
        self.whole = Texts::texts(&self.rules.files).join("\n");
        #[cfg(not(feature = "live"))]
        {
            self.whole = rules::laws::without(&self.whole);
        }
        self.edition += 1;
        self.told.clear();
    }

    #[cfg(feature = "live")]
    pub fn poll(&mut self) {
        if self.looked.elapsed() < LOOK {
            return;
        }
        self.looked = Instant::now();
        if self.rules.poll(&self.walk) {
            self.take_rules();
        }
        if self.minds.poll(&self.walk) {
            self.thoughts.take(&Texts::texts(&self.minds.files));
        }
    }

    #[cfg(feature = "live")]
    pub fn parts_changed(&mut self) {
        self.thoughts.names_changed();
    }

    pub fn start(&self, world: &mut World) {
        #[cfg(not(feature = "live"))]
        if let Some(mut log) = world.resource_mut::<EventLog>() {
            for text in &self.troubles {
                log.push("mods.error", text.clone());
            }
        }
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
        #[cfg(feature = "live")]
        self.watch_laws(world);
        self.thoughts.think(world, registry)
    }

    #[cfg(feature = "live")]
    fn watch_laws(&self, world: &mut World) {
        for (mut line, text) in rules::broken(world) {
            let mut files = self.rules.files.iter().peekable();
            while let Some((name, own)) = files.next() {
                let count = own.matches('\n').count() + 1;
                if line <= count || files.peek().is_none() {
                    if let Some(mut log) = world.resource_mut::<EventLog>() {
                        log.push(thrust_play::lua::BROKEN, format!("{name}:{line}: {text}"));
                    }
                    break;
                }
                line -= count;
            }
        }
    }

    pub fn link(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        self.thoughts.link(world, registry)
    }
}
