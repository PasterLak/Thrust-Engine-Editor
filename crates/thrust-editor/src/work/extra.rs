use super::*;
use crate::edits::{box_of, place_in};
use crate::project::{RECIPES, SCENE_END, SHADERS, valid_name};
use crate::rows::Rows;
use std::path::Path;
use thrust_core::Error;

const PLAYERS: [&str; 5] = ["Player", "Walker", "Hero", "Character", "Controller"];
const MOST_VIEWS: usize = 9;

impl Work {
    pub(super) fn hear_baked(&mut self, message: &Value) {
        if self.bakery.is_busy() {
            return;
        }
        text(message, "state").clone_into(&mut self.baked);
    }

    pub fn open_code(&mut self, path: &Path, line: u32) {
        if !self.prefs.code.is_empty() {
            launch::code(&self.project.root, path, line, &self.prefs.code);
        } else if let Err(error) = self.desk.open(path, line) {
            self.tell(error.message, Mood::Bad);
        }
    }

    pub(super) fn new_file(&mut self, folder: &str, name: &str) {
        let known = |tongue: Tongue| name.strip_suffix(&format!(".{}", tongue.end()));
        let plain = |own: &&str| valid_name(own);
        if let Some(scene) = name.strip_suffix(SCENE_END).filter(plain) {
            return self.act(Act::NewScene(scene.to_owned(), false));
        }
        if let Some(shader) = known(Tongue::Shader).filter(plain) {
            return self.act(Act::MakeShader(shader.to_owned(), SHADERS[0]));
        }
        for tongue in [Tongue::Rules, Tongue::Minds] {
            if let Some(name) = known(tongue).filter(plain) {
                return self.act(Act::MakeText(tongue, name.to_owned()));
            }
        }
        if let Some(block) = name.strip_suffix(".block").filter(plain) {
            return self.new_block(folder, Some(block));
        }
        for tongue in Tongue::ALL {
            if let Some(script) = known(tongue).filter(plain) {
                return self.act(Act::MakeScript(script.to_owned(), RECIPES[0], tongue));
            }
        }
        let path = super::disk::inside(folder, name);
        match self.put_file(&path, name) {
            Ok(()) => {
                let own = self.project.places.id_at("assets", &path);
                if !self.assets.contains(&own) {
                    self.assets.push(own);
                    self.assets.sort();
                }
                self.enter(folder);
                self.reveals.push((Pane::Drawer(Tab::Files), false));
                self.tell(format!("{}: {name}", self.t("file.made")), Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn put_file(&self, path: &str, name: &str) -> Result<()> {
        if !valid_name(name) {
            return Err(Error::new(
                "editor.name",
                format!("{name:?} cannot be a file name"),
            ));
        }
        let place = self.project.root.join(path);
        if place.exists() {
            return Err(Error::new("editor.exists", format!("{name} exists")));
        }
        std::fs::create_dir_all(place.parent().unwrap_or(&place))
            .and_then(|()| std::fs::File::create_new(&place))
            .map(|_| ())
            .map_err(Error::wrap("editor.write", place.display()))
    }

    pub(super) fn open_scripts(&mut self) {
        let first = self.scripts.first().map(|(path, _)| path.clone());
        if self.desk.pages.is_empty() {
            match first {
                Some(path) => self.open_code(&path, 1),
                None => self.palette = Some(Palette::new(Mode::Script)),
            }
        } else {
            (self.desk.visible, self.desk.focused) = (true, true);
        }
    }

    pub(super) fn learn_words(&mut self) {
        let mut words = Vec::new();
        for group in ["parts", "world"] {
            let kinds = self.catalogue.get(group).and_then(Value::as_array);
            for kind in kinds.into_iter().flatten() {
                let all = [text(kind, "name"), text(kind, "kind")];
                let pieces = all
                    .iter()
                    .flat_map(|all| all.split(|letter: char| !(letter.is_alphanumeric() || letter == '_')));
                words.extend(pieces.filter(|word| word.len() > 2).map(str::to_owned));
            }
        }
        for path in &self.rules {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            words.extend(thrust_play::rules::words_of(&text).map(|(word, _)| word.to_owned()));
        }
        let things = self.document.state.things.iter();
        words.extend(things.map(|thing| thrust_play::rules::plain(thing.name())));
        words.sort();
        words.dedup();
        self.desk.words = words;
    }

    pub(crate) fn save_code(&mut self) {
        if let Err(error) = self.desk.save() {
            self.tell_code(error);
        }
    }

    pub(crate) fn tell_trouble(&mut self, error: thrust_core::Error) {
        if error.code == DAMAGED {
            self.tell(self.t(DAMAGED), Mood::Bad);
        } else {
            self.tell(error.message, Mood::Bad);
        }
    }

    pub(crate) fn tell_code(&mut self, error: thrust_core::Error) {
        if error.code != CLASH {
            self.tell(error.message, Mood::Bad);
        }
    }

    pub fn doing_now(&self) -> String {
        match (self.doing.0.as_str(), self.doing.1) {
            ("files", left @ 1..) => format!("{}: {left}", self.t("doing.files")),
            ("shaders", _) => self.t("doing.shaders").to_owned(),
            ("scene" | "files", _) => self.t("doing.scene").to_owned(),
            _ => self.t("state.starting").to_owned(),
        }
    }

    fn player(&self) -> Option<Arc<Thing>> {
        let things = &self.document.state.things;
        let has = |thing: &&Arc<Thing>| PLAYERS.iter().any(|part| thing.parts.contains_key(*part));
        let named = |thing: &&Arc<Thing>| ["Player", "Игрок"].contains(&thing.name());
        let seeing = |thing: &&Arc<Thing>| thing.parts.contains_key("Camera");
        let found = things.iter().find(has).or_else(|| things.iter().find(named));
        found.or_else(|| things.iter().find(seeing)).cloned()
    }

    pub(super) fn play_here(&mut self) {
        let Some(player) = self.player() else {
            let text = self.t("here.none");
            return self.tell(text, Mood::Bad);
        };
        if self.stage.is_none() {
            return self.revive();
        }
        self.stop();
        self.running = true;
        self.through_game = true;
        let own = self.still(player.id);
        let (scale, turn, _) = own.to_scale_rotation_translation();
        let seeing = player.parts.contains_key("Camera");
        let yaw = self.flight.yaw;
        let turn = if seeing {
            crate::view::turn_of(Vec3::new(self.flight.pitch, yaw, 0.0).map(f32::to_degrees))
        } else {
            turn
        };
        let mut things = self.document.state.things.iter();
        let eyes = things.find(|thing| thing.parts.contains_key("Camera"));
        let height = eyes.map_or(0.0, |eyes| self.still(eyes.id).translation.y - own.translation.y);
        let height = if (0.0..3.0).contains(&height) { height } else { 0.0 };
        let goal =
            Affine3A::from_scale_rotation_translation(scale, turn, self.flight.from - Vec3::Y * height);
        let mut parts = json!({ "Place": place_in(&self.still(player.parent), &goal) });
        for name in PLAYERS {
            if !player.parts.contains_key(name) {
                continue;
            }
            let blank = self.blank(name);
            for (field, angle) in [("yaw", yaw), ("pitch", self.flight.pitch)] {
                if blank.get(field).is_some_and(Value::is_number) {
                    parts[name][field] = json!(angle.to_degrees());
                }
            }
        }
        self.say(json!({ "do": "set", "id": player.id, "parts": parts }));
        self.playing = true;
        self.time("play");
    }

    pub(super) fn ask_drop(&mut self) {
        let groups = self.tops().into_iter().map(|id| {
            let at = Vec3::from(self.global(id).translation);
            json!({ "id": id, "at": at.to_array(), "family": self.document.state.family(id) })
        });
        let groups: Vec<_> = groups.collect();
        self.say(json!({ "do": "drop", "groups": groups }));
    }

    pub(super) fn dropped_down(&mut self, message: &Value) {
        let list = message.get("list").and_then(Value::as_array);
        let mut moves = Vec::new();
        for row in list.into_iter().flatten() {
            let (id, by) = (number(row, "id") as u32, number(row, "by") as f32);
            let Some(thing) = self.document.state.find(id) else {
                continue;
            };
            let mut goal = self.global(id);
            goal.translation.y += by;
            let place = place_in(&self.global(thing.parent), &goal);
            moves.push((id, place["position"].clone()));
        }
        if moves.is_empty() {
            let text = self.t("drop.none");
            return self.tell(text, Mood::Bad);
        }
        if self.running && !self.away {
            for (id, position) in &moves {
                self.say(json!({ "do": "set", "id": id, "parts": { "Place": { "position": position } } }));
            }
        }
        self.edit("", |state| {
            for (id, position) in moves {
                state.change(id, |thing| {
                    if let Some(place) = thing.parts.get_mut("Place") {
                        place["position"] = position;
                    }
                });
            }
        });
    }

    pub fn move_thing(&mut self, id: u32, at: Vec3) {
        let Some(thing) = self.document.state.find(id).cloned() else {
            return;
        };
        self.select(id);
        let mut goal = self.still(id);
        let (matrix, [low, high]) = (goal, self.bounds());
        let corners = (0..8).map(|corner| {
            let side = Vec3::from_array([1, 2, 4].map(|bit| f32::from(u8::from(corner & bit != 0))));
            matrix.transform_point3(low + (high - low) * side).y
        });
        let lowest = corners.fold(f32::INFINITY, f32::min);
        goal.translation = if self.flat {
            at.with_z(goal.translation.z).into()
        } else {
            (at + Vec3::Y * (goal.translation.y - lowest)).into()
        };
        let place = place_in(&self.still(thing.parent), &goal);
        self.set_field(id, "Place", "position", place["position"].clone(), "");
    }

    pub fn close_code(&mut self) {
        self.save_code();
        (self.desk.visible, self.desk.focused) = (false, false);
    }

    pub(super) fn ask_rows(&mut self) {
        let mut span = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        let others = self.live.get("others").and_then(Value::as_array);
        let mut boxes = vec![(self.global(self.selection), self.bounds())];
        boxes.extend(others.into_iter().flatten().filter_map(box_of));
        for (matrix, [low, high]) in boxes {
            for corner in 0..8 {
                let side = Vec3::from_array([1, 2, 4].map(|bit| f32::from(u8::from(corner & bit != 0))));
                let point = matrix.transform_point3(low + (high - low) * side);
                span = [span[0].min(point), span[1].max(point)];
            }
        }
        self.rows = Some(Rows::new(span[1] - span[0]));
    }

    fn view_list(&self) -> Vec<Value> {
        let own = self.views.get(&self.scene).and_then(Value::as_array);
        own.cloned().unwrap_or_default()
    }

    pub fn count_views(&self) -> usize {
        self.view_list().len()
    }

    pub(super) fn keep_view(&mut self) {
        let mut list = self.view_list();
        if list.len() >= MOST_VIEWS {
            list.remove(0);
        }
        let ([x, y, z], flight) = (self.flight.from.to_array(), &self.flight);
        list.push(json!([x, y, z, flight.yaw, flight.pitch]));
        let text = format!("{} {}", self.t("view.kept"), list.len());
        self.views.insert(self.scene.clone(), list.into());
        self.tell(text, Mood::Good);
    }

    pub(super) fn go_view(&mut self, index: usize) {
        let list = self.view_list();
        let Some([x, y, z, yaw, pitch]) = numbers::<5>(list.get(index)) else {
            return;
        };
        self.flight = Flight {
            from: Vec3::new(x, y, z),
            yaw,
            pitch,
            ..self.flight
        };
        self.through_game = false;
    }
}
