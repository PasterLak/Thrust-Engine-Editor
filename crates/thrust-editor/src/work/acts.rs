use super::*;
use crate::builder::has_sharp;
use crate::kit::Kit;

impl Work {
    pub(super) fn time(&mut self, mode: &str) {
        self.say(json!({ "do": "time", "mode": mode }));
    }

    pub(crate) fn stop(&mut self) {
        self.playing = false;
        self.captured = false;
        self.through_game = false;
        if std::mem::take(&mut self.running) {
            self.live = Value::Null;
            self.send_scene();
        }
    }

    pub fn act(&mut self, act: Act) {
        let chosen = self.selected().is_some();
        if matches!(act, Act::Play | Act::Step | Act::PlayHere) {
            self.rest_reel();
        }
        match act {
            Act::Play | Act::Step if self.stage.is_none() => self.revive(),
            Act::Play => {
                self.playing = !self.playing;
                if self.playing && !self.running {
                    self.through_game = true;
                }
                self.running = true;
                self.captured &= self.playing;
                self.time(if self.playing { "play" } else { "pause" });
            }
            Act::Stop => self.stop(),
            Act::Step => {
                self.playing = false;
                self.running = true;
                self.time("step");
            }
            Act::Rewind(step) => {
                self.playing = false;
                self.captured = false;
                self.say(json!({ "do": "time", "mode": "rewind", "to": step }));
            }
            Act::Undo => self.travel(true),
            Act::Redo => self.travel(false),
            Act::Delete if chosen => self.delete(),
            Act::Duplicate => self.duplicate(),
            Act::Copy => self.copy(),
            Act::Paste => self.paste(),
            Act::SavePrefab => self.save_prefab(),
            Act::SelectAll => {
                let ids = self.document.state.things.iter().map(|thing| thing.id).collect();
                self.choose(ids);
            }
            Act::Put(cargo) => self.put_cargo(cargo, None),
            Act::Speed(speed) => {
                self.speed = speed;
                self.say(json!({ "do": "time", "mode": "speed", "speed": speed }));
            }
            Act::Focus if chosen => self.focus(),
            Act::Rename if chosen => {
                self.unfold(self.selection);
                self.listed.shown = 0;
                self.rename = Some(self.selection);
            }
            Act::RenameHere => self.rename_here(),
            Act::Board(craft) => self.craft(craft),
            Act::Game => {
                self.board = None;
                self.through_game = !self.through_game;
                self.captured = false;
            }
            Act::Ask(mode) => self.palette = Some(Palette::new(mode)),
            Act::MakeScript(name, recipe, tongue) => self.make_script(&name, recipe, tongue),
            Act::NewScene(name, copied) => self.new_scene(&name, copied),
            Act::OpenScene(name) => self.open_scene(&name),
            Act::StartWith(name) => self.start_with(&name),
            Act::NewMaterial(name) => self.new_material(&name),
            Act::Translate(language) => self.translate(language.trim()),
            Act::EditMaterial(name) => self.edit_material(Some(name)),
            Act::DeleteMaterial(name) => self.delete_material(&name),
            Act::Settings(page) => self.settings = Some(page),
            Act::MakeText(tongue, name) => self.make_text(tongue, &name),
            Act::MakeCheck(name) => self.make_check(&name),
            Act::Agents => match crate::agents::setup::prepare(&self.project.root) {
                Ok(()) => self.tell(self.t("agents.made"), Mood::Good),
                Err(error) => self.tell(error.message, Mood::Bad),
            },
            Act::Show(place) => self.show_place(place),
            Act::MakeShader(name, recipe) => self.make_shader(&name, recipe),
            Act::Import(path) => {
                self.imported = path;
                self.settings = Some(crate::settings::Page::Import);
            }
            Act::Save => {
                self.save_code();
                self.save_now();
            }
            Act::Snap => self.prefs.snap = !self.prefs.snap,
            Act::Grid => self.prefs.grid = !self.prefs.grid,
            Act::LookFrom(yaw, pitch) => self.look_from(yaw, pitch),
            Act::OpenAssets => launch::folder(&self.project.places.home("assets")),
            Act::NewFolder(folder, name) => self.new_folder(&folder, &name),
            Act::NewFile(folder, name) => self.new_file(&folder, name.trim()),
            Act::Enter(folder) => self.enter(&folder),
            Act::Back => self.go_back(),
            Act::Disk(deed, spot) => self.deed(deed, spot),
            Act::Restore => self.restore(),
            Act::FoldAll(folded) => self.fold_all(folded),
            Act::Arranging if chosen => self.menu = Some(crate::arrange::menu(self, self.menu_at)),
            Act::Arrange(order) if chosen => self.arrange(order),
            Act::Key if chosen => self.add_key(),
            Act::Unkey if chosen => self.drop_key(),
            Act::KeyField(part, field) => self.key_field(&part, &field),
            Act::Curve(curve) => {
                let before = self.bent().filter(|bent| bent.curve != curve);
                let drawn = before.filter(|_| curve == thrust_play::Curve::Hand);
                let hand = drawn.map(|bent| bent.curve.handles(bent.smooth));
                self.bend(curve, hand, "");
            }
            Act::Bond(bond) if chosen => self.bond(bond),
            Act::Keys => self.helping = true,
            Act::Reveal(path) => launch::show(&path),
            Act::MaterialFrom(path) => self.material_from(&path),
            Act::Fetch(cargo, aim) => self.fetch(cargo, aim),
            Act::CopyLog => {
                let problems = self.problems.iter().map(|problem| {
                    let file = problem.file.as_ref().map(|file| file.display().to_string());
                    let place = file.map(|file| format!("{file}:{}: ", problem.line));
                    format!("{}{} {}", place.unwrap_or_default(), problem.text, problem.detail)
                });
                let events = self.terminal.lines.iter().map(|line| line.text.clone());
                self.clip = Some(problems.chain(events).collect::<Vec<_>>().join("\n"));
            }
            Act::CopyText(text) => {
                self.clip = Some(text);
                self.tell(self.t("log.copied"), Mood::Good);
            }
            Act::ClearLog => {
                self.problems.clear();
                self.terminal.lines.clear();
            }
            act @ (Act::Widen(_) | Act::Shut(_)) => self.tab_acts.push(act),
            Act::OpenCode => self.open_scripts(),
            Act::OpenOutside => {
                self.save_code();
                launch::code(&self.project.root, &self.project.root, 0, &self.prefs.code);
            }
            Act::NewBlock => self.new_block("blocks", None),
            Act::OpenFile(path, line) => self.open_code(&path, line),
            Act::Turn(path) => self.show_turn(&path),
            Act::PlayHere => self.play_here(),
            Act::Bake => self.bake(),
            Act::Try => self.try_out(),
            Act::Replay(index) => self.replay(index),
            Act::Unbake => self.unbake(),
            Act::Shape => {
                let shaped = self.has_part(self.selection, "Collider") && self.shaping.is_none();
                self.shaping = shaped.then_some(self.selection);
            }
            Act::StopBake => self.stop_baking(),
            Act::Together => self.play_together(),
            Act::Wear => self.wear(None),
            Act::TakeOff => self.take_off(),
            Act::Peek(model) => self.wear(Some(model)),
            Act::Render => self.render(),
            Act::RenderEnough => self.say(json!({ "do": "enough" })),
            Act::Drop if chosen => self.ask_drop(),
            Act::Rows if chosen => self.ask_rows(),
            Act::Join => self.join(),
            Act::Wire => self.wire_chosen(),
            Act::Unwire(part, index) => self.change_listed(part, &format!("{index}."), Value::Null, ""),
            Act::MoreWire(part) => {
                let blank = if part == crate::moving::PART {
                    crate::moving::blank()
                } else {
                    self.blank_signal()
                };
                self.change_listed(part, crate::signals::MORE, blank, "");
            }
            Act::KeepView => self.keep_view(),
            Act::GoView(index) => self.go_view(index),
            Act::ForgetViews => {
                self.views.remove(&self.scene);
            }
            Act::Graph(part, field) => self.toggle_graph(part, field),
            Act::Reset(part, field) => {
                let usual = self.usual(&part, &field);
                self.change(&part, &field, usual, false);
            }
            Act::Jump(place) => {
                let messages = self.document.jump(place);
                self.commit(messages);
            }
            Act::Build => {
                self.save_code();
                self.order(Job::Live);
            }
            Act::Close => self.closing = true,
            Act::Answer(answer) => self.answered(answer),
            Act::Restart => {
                self.through_game = false;
                self.start_stage();
            }
            Act::StopBuild => self.builder.stop(),
            Act::Versions(deed) => self.version(deed),
            Act::Language => self.speak = Some(self.language.other()),
            Act::Pane(Pane::Code) if !self.desk.visible => self.open_scripts(),
            Act::Pane(pane) => self.reveals.push((pane, true)),
            Act::UsualLayout => self.usual_layout = true,
            Act::Log => self.act(Act::Open(Tab::Problems)),
            Act::Open(tab) => {
                self.reveals.push((Pane::Drawer(tab), true));
            }
            Act::SetParent(parent) if chosen => self.set_parent(parent),
            Act::Camera => self.camera_here(),
            Act::Buffers => self.menu = Some(crate::menu::buffers(self, self.menu_at)),
            Act::Shelf(shelf) => self.shelf(shelf),
            Act::PointAt(part, field, id) => self.point_at(&part, &field, id),
            Act::Shell(deed) => self.shell_deed = Some(deed),
            Act::Search => self.open_hunt(),
            Act::Desk(stroke) => self.desk.strike(stroke),
            Act::Hunt(word) => self.hunt_for(&word),
            Act::Full => self.flips = true,
            Act::OpenShell => {
                self.act(Act::Open(Tab::Shell));
                self.shells.focused = true;
                self.desk.focused = false;
            }
            Act::Limb(limb) => self.limb(limb),
            Act::Buffer(name) => self.show_buffer(name),
            Act::ExportTo(system) => {
                self.target = system;
                self.settings = Some(crate::settings::Page::Export);
            }
            Act::Export(system) => {
                if let Some(kit) = Kit::of(system) {
                    if let Some(size) = kit.download(has_sharp(&self.project.root)) {
                        let text = format!("{}: {size} MB", self.t("target.download"));
                        self.tell(text, Mood::Good);
                    }
                    self.save_code();
                    self.save_now();
                    self.order(Job::Export(system));
                } else {
                    let reason = self.word("target", system);
                    self.tell(reason, Mood::Bad);
                }
            }
            Act::Add(kind) => self.add_kind(kind),
            Act::AddInside(kind) if chosen => {
                self.nest = Some(self.selection);
                self.add_kind(kind);
                self.nest = None;
            }
            Act::Hide(hidden) if chosen => {
                let ids = self.chosen();
                self.hide(&ids, hidden);
            }
            Act::AddPart(name) if chosen => {
                let (ids, blank) = (self.chosen(), self.blank(&name));
                self.added = Some(name.clone());
                let base = self.ranges.bases.get(&name).cloned();
                let base = base.map(|base| (self.blank(&base), base));
                let fitted = (name == "Collider").then(|| crate::colliders::fitted(self, &blank));
                let main = self.selection;
                self.edit("", |state| {
                    for id in ids {
                        let blank = fitted.as_ref().filter(|_| id == main).unwrap_or(&blank);
                        state.change(id, |thing| {
                            if let Some((blank, base)) = &base {
                                thing.parts.entry(base.clone()).or_insert_with(|| blank.clone());
                            }
                            thing.parts.entry(name.clone()).or_insert_with(|| blank.clone());
                        });
                    }
                });
            }
            Act::RemovePart(name) if chosen => {
                let ids = self.chosen();
                self.edit("", |state| {
                    for id in ids {
                        state.change(id, |thing| {
                            thing.parts.remove(&name);
                        });
                    }
                });
            }
            Act::SetField(part, field, value) => self.change(&part, &field, value, false),
            Act::Select(id) => {
                self.select(id);
                self.focus();
            }
            _ => {}
        }
    }
}
