use super::{Job, News, Shop, bundle, face, goods, has_sharp, light, place};
use crate::kit::Kit;
use crate::sdk;
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::thread;
use thrust_core::{Error, Result};
use thrust_play::places::{HOMES, Places};

impl Shop {
    pub(super) fn player(&self, system: &'static str) -> Option<PathBuf> {
        if self.wears(system) || !sdk::is_loose(&self.root) {
            return None;
        }
        let ending = Kit::of(system)?.ending();
        sdk::has_ready_game(ending).then(|| sdk::ready_game(ending))
    }

    fn kit(system: &'static str) -> Result<Kit> {
        Kit::of(system).ok_or_else(|| Error::new("editor.export", system))
    }

    pub(super) fn export_command(
        &self,
        system: &'static str,
        tell: &mut dyn FnMut(String),
    ) -> Result<Command> {
        let kit = Self::kit(system)?;
        kit.install(&self.root, has_sharp(&self.root), tell)?;
        let wish = goods::Wish::read(&self.settings());
        let failed = Error::wrap::<std::io::Error>("editor.icon", &wish.icon);
        let place = place::work(&self.root).join("icon.res");
        let icon = if system == "windows" && kit.is_own() {
            goods::icon(&self.root, &wish, &place).map_err(failed)?
        } else {
            None
        };
        sdk::renew()?;
        sdk::claim(&kit.builds(), &self.root, &self.slug)?;
        let mut features = String::from("shipping");
        if self.wears(system) {
            features += ",thrust-stage/vr";
        }
        if self.is_traced(system) {
            features += if sdk::has_upscalers() {
                ",thrust-stage/upscaled"
            } else {
                ",thrust-stage/rays"
            };
        }
        Ok(kit.command(
            &self.root,
            &format!("{}_stage", self.slug),
            icon.as_deref(),
            &features,
        ))
    }

    fn wears(&self, system: &str) -> bool {
        system == "windows" && self.settings().get("vr").and_then(Value::as_bool) == Some(true)
    }

    fn is_traced(&self, system: &str) -> bool {
        system == "windows" && light::is_traced(&self.settings())
    }

    pub(super) fn settings(&self) -> Value {
        crate::home::read(&self.root.join("thrust.json")).unwrap_or_default()
    }

    pub(super) fn gather(&self, data: &Path, loose: bool) -> Result<()> {
        let wrap = || Error::wrap::<std::io::Error>("editor.export", data.display());
        std::fs::copy(self.root.join("thrust.json"), data.join("thrust.json")).map_err(wrap())?;
        let places = Places::of(&self.root);
        let census = places.census();
        let tops = census.folders.iter().filter(|folder| !folder.contains('/'));
        for folder in tops.map(String::as_str).chain(HOMES) {
            let old = data.join(folder);
            if old.is_dir() {
                std::fs::remove_dir_all(&old).map_err(wrap())?;
            }
        }
        let left = goods::deliver(&self.root, data, &self.settings()).map_err(wrap())?;
        if !left.is_empty() {
            let list = place::base(&self.root, &self.name).join("left-out.txt");
            std::fs::create_dir_all(list.parent().unwrap_or(&list)).map_err(wrap())?;
            std::fs::write(&list, left.join("\n")).map_err(wrap())?;
            let size =
                |path: &String| std::fs::metadata(places.path("assets", path)).map_or(0, |file| file.len());
            let whole = left.iter().map(size).sum::<u64>() as f64 / 1048576.0;
            let line = format!(
                "{} unused files ({whole:.1} MB) stay out of the game, listed in {}",
                left.len(),
                list.display()
            );
            let _ = self.news.send(News::Line(false, line));
        }
        for file in &census.files {
            let fits = match file.kind {
                "assets" | "checks" => false,
                "scripts" => loose,
                _ => true,
            };
            if let Some(short) = places.within(&file.path).filter(|_| fits) {
                let to = data.join(short);
                std::fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(wrap())?;
                std::fs::copy(&file.path, &to).map_err(wrap())?;
            }
        }
        Ok(())
    }

    fn wear_icon(&self, program: &Path) {
        let wish = goods::Wish::read(&self.settings());
        if wish.icon.is_empty() {
            return;
        }
        let worn = goods::signs(&self.root, &wish).and_then(|signs| {
            let odd = || std::io::Error::other("the program has no room for it");
            let new = face::wear(&std::fs::read(program)?, &signs).ok_or_else(odd)?;
            std::fs::write(program, new)
        });
        if let Err(error) = worn {
            let line = format!("warning: {}: {error}", wish.icon);
            let _ = self.news.send(News::Line(false, line));
        }
    }

    pub(super) fn package(&self, system: &'static str) -> Result<PathBuf> {
        if system == "android" {
            return self.phone();
        }
        let kit = Self::kit(system)?;
        let name = crate::project::game_file(&self.name);
        let place = place::base(&self.root, &self.name).join(system);
        let stage = place::work(&self.root).join(system);
        let wrap = || Error::wrap::<std::io::Error>("editor.export", stage.display());
        if stage.is_dir() {
            std::fs::remove_dir_all(&stage).map_err(wrap())?;
        }
        let end = kit.ending();
        let data = stage.join("data");
        std::fs::create_dir_all(&data).map_err(wrap())?;
        let player = self.player(system);
        let built = || kit.program(&format!("{}_stage", self.slug));
        let program = player.clone().unwrap_or_else(built);
        let own = stage.join(format!("{name}{end}"));
        std::fs::copy(&program, &own).map_err(wrap())?;
        if system == "windows" && (player.is_some() || !cfg!(windows)) {
            self.wear_icon(&own);
        }
        self.gather(&data, player.is_some())?;
        if has_sharp(&self.root) {
            crate::sharp::pack(&stage.join("dotnet"), kit.runtime().as_deref()).map_err(wrap())?;
        }
        let care = goods::Wish::read(&self.settings()).care;
        if kit.is_own() && care != goods::Care::Plain {
            let _ = self
                .news
                .send(News::Line(false, String::from("preparing the files of the game")));
            let done = if care == goods::Care::Packed {
                goods::pack(&own, &self.root, &data, &[])
            } else {
                goods::prepare(&own)
            };
            let lines = match done {
                Ok(told) => told.lines().map(|line| format!("warning: {line}")).collect(),
                Err(error) => vec![format!(
                    "warning: the first start will take longer: {}",
                    error.message
                )],
            };
            for line in lines {
                let _ = self.news.send(News::Line(false, line));
            }
        }
        if self.is_traced(system) {
            let packed = if kit.is_own() {
                light::pack(&own, &self.settings())
            } else {
                Err(Error::new("editor.light", "it can only be packed on Windows"))
            };
            if let Err(error) = packed {
                let line = format!("warning: the game will use ordinary light: {}", error.message);
                let _ = self.news.send(News::Line(false, line));
            }
        }
        let census = Places::of(&self.root).census();
        let mut known = census.folders.to_vec();
        known.extend(HOMES.map(str::to_owned));
        let busy = |error: std::io::Error| {
            let text = format!("{}: {error}. Is the game still running?", place.display());
            Error::new("editor.export", text)
        };
        place::settle(&stage, &place, &known).map_err(busy)?;
        let own = place.join(format!("{name}{end}"));
        let wrap = || Error::wrap::<std::io::Error>("editor.export", place.display());
        if cfg!(windows) && !kit.is_own() {
            let bundle = place.with_file_name(format!("{name} {system}.tar"));
            bundle::pack(&place, &name, &own, &bundle).map_err(wrap())?;
        }
        Ok(place)
    }
}

pub fn export(root: &Path, system: &'static str) -> Result<PathBuf> {
    let project = crate::project::Project::open(root)?;
    let (news, told) = channel();
    let shop = Shop {
        brake: super::Brake::default(),
        root: project.root.clone(),
        slug: project.slug.clone(),
        name: project.name.clone(),
        news,
        known: RefCell::new(None),
    };
    let teller = thread::spawn(move || {
        let mut troubles = Vec::new();
        for news in told {
            match news {
                News::Compiled(name) | News::Line(_, name) => println!("{}", name.trim_end()),
                News::Ended(_, _, problems, _) => troubles = problems,
                _ => {}
            }
        }
        troubles
    });
    let good = shop.build(Job::Export(system));
    let place = good.then(|| shop.package(system));
    drop(shop);
    let troubles = teller.join().unwrap_or_default();
    for problem in &troubles {
        let file = problem.file.as_ref().map(|file| file.display().to_string());
        println!("{}:{}: {}", file.unwrap_or_default(), problem.line, problem.text);
    }
    place.unwrap_or_else(|| Err(Error::new("editor.export", "the game does not build")))
}
