use std::path::{Path, PathBuf};
#[cfg(feature = "live")]
use std::time::{Duration, Instant};
use thrust_core::EventLog;
use thrust_ecs::World;
use thrust_play::rules::{check, refresh};
use thrust_reflect::Registry;

#[cfg(feature = "live")]
const LOOK: Duration = Duration::from_millis(250);

pub struct Library {
    folder: PathBuf,
    files: Vec<(String, String)>,
    whole: String,
    edition: u64,
    #[cfg(feature = "live")]
    looked: Instant,
}

fn read(folder: &Path) -> Vec<(String, String)> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let known = files.filter_map(|file| {
        let name = file.file_name().to_str()?.to_owned();
        let text = std::fs::read_to_string(file.path().as_path());
        let text = name.ends_with(".rules").then_some(text)?.ok()?;
        Some((name, text.trim_start_matches('\u{feff}').to_owned()))
    });
    let mut all: Vec<_> = known.collect();
    all.sort();
    all
}

impl Library {
    pub fn open(root: &Path) -> Self {
        let mut library = Self {
            folder: root.join("rules"),
            files: Vec::new(),
            whole: String::new(),
            edition: 1,
            #[cfg(feature = "live")]
            looked: Instant::now(),
        };
        library.take(read(&library.folder));
        library
    }

    fn take(&mut self, files: Vec<(String, String)>) {
        let texts: Vec<_> = files.iter().map(|(_, text)| text.as_str()).collect();
        self.whole = texts.join("\n");
        self.files = files;
        self.edition += 1;
    }

    #[cfg(feature = "live")]
    pub fn poll(&mut self) {
        if self.looked.elapsed() < LOOK {
            return;
        }
        self.looked = Instant::now();
        let files = read(&self.folder);
        let texts: Vec<_> = files.iter().map(|(_, text)| text.as_str()).collect();
        if files != self.files && check(&texts).is_none() {
            self.take(files);
        }
    }

    fn placed(&self, text: String) -> String {
        let texts: Vec<_> = self.files.iter().map(|(_, text)| text.as_str()).collect();
        match check(&texts) {
            Some(wrong) => {
                let name = &self.files[wrong.file].0;
                format!("rules/{name}:{}: {}", wrong.line, wrong.text)
            }
            None => text,
        }
    }

    pub fn step(&self, world: &mut World, registry: &Registry) {
        if let Err(error) = refresh(world, registry, &self.whole, self.edition) {
            let text = self.placed(error.message.to_string());
            if let Some(mut log) = world.resource_mut::<EventLog>() {
                log.push("rules.error", text);
            }
        }
    }
}
