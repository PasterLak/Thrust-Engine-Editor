use super::*;
use crate::tongue::Tongue;
use std::path::Path;
use thrust_play_build::blocks::packs::is_pack;

impl Work {
    pub(super) fn hear(&mut self, message: Value) {
        match text(&message, "say") {
            "over" => self.act(Act::Stop),
            "catalogue" => {
                self.catalogue = message;
                self.learn_words();
                self.checks.stale();
                self.give_pending();
                if std::mem::take(&mut self.renamed) && !self.running {
                    self.send_scene();
                }
            }
            "alive" => self.hear_pulse(&message),
            "doing" => {
                let left = message.get("left").and_then(Value::as_u64).unwrap_or(0);
                self.doing = (text(&message, "what").to_owned(), left);
            }
            "light" => {
                text(&message, "state").clone_into(&mut self.light);
                text(&message, "trouble").clone_into(&mut self.light_trouble);
            }
            "baked" => self.hear_baked(&message),
            "still" => self.hear_still(&message),
            "moves" => {
                let names = message.get("names").and_then(Value::as_array);
                let names = names.into_iter().flatten().filter_map(Value::as_str);
                let names = names.map(str::to_owned).collect();
                let model = text(&message, "model").to_owned();
                let joints = message.get("joints").and_then(Value::as_array);
                let joints = joints.into_iter().flatten().filter_map(Value::as_str);
                let joints = joints.map(str::to_owned).collect();
                self.joints.insert(model.clone(), joints);
                self.moves.insert(model, names);
            }
            "level" => {
                let name = text(&message, "name").to_owned();
                self.away = name != self.scene || self.away;
                self.live = Value::Null;
                self.watch();
                let words = format!("{}: {name}", self.t("scene.game"));
                self.tell(words, Mood::Good);
            }
            "shader" => self.hear_flaws(&message),
            "speed" => self.speeds.learn(&message),
            "status" => {
                let playing = message.get("playing").and_then(Value::as_bool) == Some(true);
                if self.playing && !playing && number(&message, "step") > 0.0 && self.halted(&message) {
                    self.playing = false;
                    self.captured = false;
                }
                self.status = message;
            }
            "watched" => {
                if number(&message, "id") as u32 == self.selection {
                    self.live = message;
                    if self.focusing {
                        self.focus();
                    }
                }
            }
            "picked" => {
                let id = self.outer(number(&message, "id") as u32);
                match text(&message, "why") {
                    "add" | "select" if self.take_pointed(id) => {}
                    "add" => self.select_more(id),
                    "menu" => {
                        if !self.is_chosen(id) || id == 0 {
                            self.select(id);
                        }
                        self.menu = Some(for_selection(self, self.menu_at));
                    }
                    "drop" => self.land(id, numbers::<3>(message.get("point"))),
                    _ => self.select(id),
                }
            }
            "replayed" => {
                self.playing = false;
                self.captured = false;
                self.tell(self.t("try.shown"), Mood::Good);
            }
            "samples" => self.hear_samples(&message),
            "dropped" => self.dropped_down(&message),
            "reloaded" => {
                self.reloads += 1;
                let text = self.t("state.reloaded");
                self.tell(text, Mood::Good);
            }
            "event" => {
                let bad = text(&message, "level") == "error";
                let (code, words) = (text(&message, "code"), text(&message, "text"));
                if bad {
                    self.tell(words, Mood::Bad);
                }
                let line = if matches!(code, "script.log" | "check.broken") {
                    words.to_owned()
                } else {
                    format!("{code}  {words}")
                };
                let count = message.get("count").and_then(Value::as_u64).unwrap_or(1);
                self.hear_line(Voice::Game, bad, &line, count as u32);
                if bad && matches!(code, "reload.panic" | "script.error" | "script.runtime") {
                    self.playing = false;
                    self.captured = false;
                }
            }
            _ => {}
        }
    }

    pub fn drop_at(&mut self, cargo: Cargo, (from, way): (Vec3, Vec3)) {
        let skip = match cargo {
            Cargo::Thing(id) => self.document.state.family(id),
            _ => Vec::new(),
        };
        self.dropping = Some(cargo);
        self.say(json!({ "do": "pick", "why": "drop", "skip": skip, "from": from.to_array(), "way": way.to_array() }));
    }

    pub(super) fn land(&mut self, id: u32, point: Option<[f32; 3]>) {
        let Some(cargo) = self.dropping.take() else { return };
        let paints = match &cargo {
            Cargo::Texture(_) if self.flat => false,
            Cargo::Texture(_) | Cargo::Material(_) | Cargo::Set(_) | Cargo::Part(_) | Cargo::Color(_) => true,
            Cargo::Library(index) => self.library.items.get(*index).is_some_and(|item| item.texture),
            _ => false,
        };
        if let Cargo::Wire(from, index) = cargo {
            if id != 0 {
                self.wire(from, Some(index), id);
            }
            return;
        }
        if let Cargo::Files(_) = cargo {
            return self.fetch(cargo, Aim::Drop(id, point));
        }
        if paints {
            self.select(id);
        }
        self.put_cargo(cargo, point.map(Vec3::from));
    }

    pub(super) fn poll_library(&mut self) -> bool {
        let brought = self.library.poll();
        let news = !brought.is_empty();
        for outcome in brought {
            match outcome {
                Ok((cargo, aim)) => self.arrive(cargo, aim),
                Err(error) => self.tell(error.message, Mood::Bad),
            }
        }
        self.thumbs.poll() | news
    }

    pub(super) fn halted(&self, message: &Value) -> bool {
        number(message, "step") == number(&self.status, "step")
    }

    pub(super) fn poll_build(&mut self) {
        while let Ok(news) = self.builder.news.try_recv() {
            match news {
                News::Began(job) => {
                    self.building = Building {
                        job: Some(job),
                        since: self.now,
                        failed: self.building.failed,
                        ..Building::default()
                    };
                }
                News::Compiled(name) => {
                    self.building.name = name;
                    self.building.count += 1;
                }
                News::Ended(job, good, problems, seconds) => {
                    let packs = good && matches!(job, Job::Export(_));
                    self.building.job = packs.then_some(job);
                    self.building.name = if packs { self.t("state.packing") } else { "" }.to_owned();
                    self.building.failed = !good;
                    self.hear_line(Voice::Build, !good, &format!("build  {job} {seconds:.1} s"), 1);
                    for problem in problems.iter().filter(|problem| problem.file.is_none()) {
                        self.hear_line(Voice::Build, problem.severe, &problem.text, 1);
                    }
                    let mut flaws = self.keep_flaws();
                    self.problems = problems;
                    self.problems.append(&mut flaws);
                    if !good && !self.desk.visible {
                        self.reveals.push((Pane::Drawer(Tab::Problems), false));
                    } else if good && job == Job::Live {
                        self.fresh = true;
                        let loose = crate::sdk::is_loose(&self.project.root);
                        if self.stage.as_ref().is_some_and(|stage| stage.loose != loose) {
                            self.start_stage();
                        }
                        self.revive();
                    }
                    let last = crate::sdk::library(&self.project.slug);
                    if !good && self.stage.is_none() && self.starting.is_none() && last.is_file() {
                        self.start_stage();
                    }
                }
                News::Line(bad, line) => self.hear_line(Voice::Build, bad, &line, 1),
                News::Stopped => {
                    self.building.job = None;
                    self.event(false, self.t("state.stopped").to_owned());
                }
                News::Swapped => {
                    let text = self.t("state.reloaded");
                    self.tell(text, Mood::Good);
                }
                News::Exported(Ok(path)) => {
                    self.building.job = None;
                    let text = format!("{} {}", self.t("state.exported"), path.display());
                    self.event(false, text.clone());
                    self.tell(text, Mood::Good);
                    self.exported = Some(path);
                }
                News::Exported(Err(error)) => {
                    self.building.job = None;
                    self.tell(error.message, Mood::Bad);
                }
            }
        }
    }

    pub(super) fn poll_files(&mut self) {
        while let Ok(changes) = self.changes.try_recv() {
            self.hunt.stale();
            self.checks.stale();
            if let Some((scripts, remarks, ranges)) = changes.scripts {
                self.desk.refresh();
                if self.watching {
                    self.order(Job::Live);
                }
                self.scripts = scripts;
                self.remarks = remarks;
                self.ranges = ranges;
                self.watching = true;
            }
            if let Some(shaders) = changes.shaders {
                self.meet_shaders(shaders);
            }
            let learns = changes.rules.is_some() || changes.minds.is_some();
            if let Some(rules) = changes.rules {
                self.meet_texts(Tongue::Rules, rules);
            }
            if let Some(tests) = changes.checks {
                self.tests = tests;
            }
            if let Some(minds) = changes.minds {
                self.meet_texts(Tongue::Minds, minds);
            }
            if learns {
                self.learn_words();
                self.desk.refresh();
            }
            if let Some(files) = &changes.materials {
                self.shelve_materials(files);
            }
            if let Some(materials) = changes.known {
                self.versions.look();
                self.poll_saver();
                self.meet_outside(materials);
            }
            if changes.settings {
                self.meet_settings();
            }
            self.facts.clear();
            if let Some(folders) = changes.folders {
                self.folders = folders;
                self.enter(&self.folder.clone());
            }
            if let Some(scenes) = changes.scenes {
                self.scenes = scenes;
            }
            if let Some(prefabs) = changes.prefabs {
                self.prefabs = prefabs;
                for path in &self.prefabs {
                    self.thumbs.renew(path);
                }
                self.forget_sources();
                self.counted.1 = None;
            }
            if let Some(assets) = changes.assets {
                let own = |list: &[String]| -> Vec<String> {
                    let packs = list.iter().filter(|path| is_pack(Path::new(path)));
                    packs.cloned().collect()
                };
                if own(&assets) != own(&self.assets) || !own(&changes.touched).is_empty() {
                    self.meet_blocks();
                    if self.watching {
                        self.order(Job::Live);
                    }
                }
                self.assets = assets;
                self.thumbs.forget(&self.project.root);
                for file in &changes.touched {
                    self.thumbs.renew(&self.project.places.path("assets", file));
                }
                self.say(json!({ "do": "assets", "touched": changes.touched }));
            }
        }
        self.poll_saver();
    }

    fn show_next(&mut self) -> bool {
        let stage = &self.stage;
        let give_back = |old: thrust_wire::Picture| {
            if let Some(stage) = stage {
                stage.give_back(old.rgba);
            }
        };
        let Some(picture) = self.queue.next(self.playing, give_back) else {
            return false;
        };
        self.pictures += 1;
        self.pace.beat(self.now);
        self.shown = Some(picture.view);
        if self.now > self.covered {
            self.bare = false;
            self.covered = self.now + super::COVER_PAUSE;
            crate::start::keep_cover(&self.project.root, picture.size, picture.rgba.clone());
        }
        self.picture.replace(picture).into_iter().for_each(give_back);
        true
    }

    pub(super) fn poll_stage(&mut self) -> bool {
        let Some(stage) = &mut self.stage else {
            return false;
        };
        let messages = stage.poll();
        let complaints: Vec<_> = stage.complaints.try_iter().collect();
        let (ended, age) = (stage.ended(), stage.started.elapsed().as_secs_f32());
        let busy = !messages.is_empty();
        for message in messages {
            match message {
                Message::Picture(picture) => {
                    self.queue.add(picture);
                    self.say(json!({ "do": "seen" }));
                }
                Message::Text(value) => self.hear(value),
            }
        }
        let busy = self.show_next() || busy;
        for (bad, line) in complaints {
            self.hear_line(Voice::Game, bad, &line, 1);
        }
        if ended {
            self.stage = None;
            self.rendering.state.clear();
            self.baked.clear();
            let text = self.t("state.crashed");
            self.event(true, text.to_owned());
            self.tell(text, Mood::Bad);
            self.playing = false;
            self.running = false;
            self.captured = false;
            if age > YOUNG || self.fresh {
                self.start_stage();
            }
        }
        busy || ended
    }
}
