use crate::code::{Code, is_code};
use crate::dock::{Dock, Pane};
use crate::drawer::Tab;
use crate::home::{Home, Prefs};
use crate::library::Cargo;
use crate::palette::{self, Mode};
use crate::panes::Shell;
use crate::project::Project;
use crate::sdk::{self, Step};
use crate::settings::{self, Page};
use crate::stage::{Spare, Stage};
use crate::start::{Preparing, Start, Wish};
use crate::viewport::{self, Flying};
use crate::work::{Act, Opened, Work};
use crate::{carry, code_view, colors, desk, drawer, inspector, keys, menu, question, things, top};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;
use thrust_core::{Error, Result};
use thrust_platform::{Input, Key};
use thrust_ui::{Cursor, Finger, Gpu, Pointer, Stroke, Theme, Typed, Ui};

const STILL: f64 = 0.5;
const LAST_WAIT: Duration = Duration::from_secs(3);
const BUTTONS: [(Key, u32); 13] = [
    (Key::Forward, 0),
    (Key::Back, 1),
    (Key::Left, 2),
    (Key::Right, 3),
    (Key::Up, 4),
    (Key::Down, 5),
    (Key::Crouch, 5),
    (Key::Sprint, 6),
    (Key::Interact, 7),
    (Key::Click, 8),
    (Key::SecondClick, 9),
    (Key::Accept, 10),
    (Key::Escape, 11),
];

#[derive(Clone, Default)]
pub struct Moment {
    pub pointer: Pointer,
    pub held: u32,
    pub down: Vec<&'static str>,
    pub look: [f32; 2],
    pub stick: [f32; 4],
    pub size: [u32; 2],
    pub scale: f32,
    pub now: f64,
}

pub struct App {
    pub ui: Ui,
    pub(crate) home: Home,
    start: Start,
    pub work: Option<Work>,
    pub full: bool,
    pub code: Option<Code>,
    filter: String,
    sought: String,
    shell: Shell,
    spare: Option<Spare>,
    last: Option<Moment>,
    quiet: u32,
    sdk: Option<Receiver<Step>>,
    coming: Option<Coming>,
    settings: bool,
}

struct Coming {
    opened: Receiver<Result<Opened>>,
    asked: f64,
}

fn printed(mut stroke: Stroke) -> Stroke {
    if let Typed::Shortcut(letter) = &mut stroke.typed {
        *letter = thrust_ui::drops::letter(*letter);
    }
    stroke
}

impl Moment {
    pub fn read(input: &Input, size: [u32; 2], scale: f32, now: f64) -> Self {
        let place = |axis: usize| input.cursor[axis] * size[axis] as f32 / scale;
        let held = BUTTONS.iter().filter(|(key, _)| input.held(*key));
        Self {
            pointer: Pointer {
                at: [place(0), place(1)],
                down: input.held(Key::Click),
                right: input.held(Key::SecondClick),
                middle: input.held(Key::MiddleClick),
                scroll: input.scroll,
                modifiers: input.modifiers,
                fingers: input
                    .touches
                    .iter()
                    .filter(|touch| touch.began || !touch.ended)
                    .map(|touch| Finger {
                        id: touch.id,
                        at: [0, 1].map(|axis| touch.place[axis] * size[axis] as f32 / scale),
                    })
                    .collect(),
                typed: input.typed.iter().copied().map(printed).collect(),
            },
            held: held.fold(0, |held, (_, bit)| held | 1 << bit),
            down: Vec::new(),
            look: input.look,
            stick: [0.0; 4],
            size,
            scale,
            now,
        }
    }

    fn same(&self, other: &Self) -> bool {
        let (a, b) = (&self.pointer, &other.pointer);
        a.at == b.at
            && a.down == b.down
            && a.right == b.right
            && a.middle == b.middle
            && self.held == other.held
            && self.down == other.down
            && self.size == other.size
            && self.scale == other.scale
            && self.pointer.scroll == 0.0
            && self.pointer.typed.is_empty()
            && self.pointer.fingers.is_empty()
            && self.look == [0.0; 2]
    }

    fn bit(&self, bit: u32) -> f32 {
        f32::from(u8::from(self.held & (1 << bit) != 0))
    }
}

impl App {
    pub fn new(font: &[u8], mono: Option<&[u8]>) -> Result<Self> {
        Ok(Self {
            ui: Ui::new(font, mono)?,
            home: Home::load(),
            start: Start::default(),
            work: None,
            full: false,
            code: None,
            filter: String::new(),
            sought: String::new(),
            shell: Shell::default(),
            spare: None,
            last: None,
            quiet: 0,
            sdk: Some(sdk::prepare_aside()),
            coming: None,
            settings: false,
        })
    }

    fn prefs(&mut self) -> &mut Prefs {
        match &mut self.work {
            Some(work) => &mut work.prefs,
            None => &mut self.home.prefs,
        }
    }

    fn dress(&mut self, moment: &Moment) {
        let last = self.last.as_ref().map_or(&[][..], |last| &last.down[..]);
        let fresh = |names: [&str; 2]| {
            let mut down = moment.down.iter().filter(|key| !last.contains(key));
            down.any(|key| names.contains(key))
        };
        let way = [fresh(["=", "Num +"]), fresh(["-", "Num -"]), fresh(["0", "0"])];
        let alone = self.home.prefs.clone();
        let started = self.work.is_none();
        let captured = self.is_in_game();
        let prefs = self.prefs();
        if moment.pointer.modifiers.control && !captured {
            prefs.scale = match way {
                [true, ..] => settings::next_scale(prefs.scale, true),
                [_, true, _] => settings::next_scale(prefs.scale, false),
                [_, _, true] => 1.0,
                _ => prefs.scale,
            };
        }
        Theme::choose(&prefs.theme, &prefs.accent);
        if started
            && self.home.prefs != alone
            && let Err(error) = self.home.save()
        {
            eprintln!("{error}");
        }
    }

    pub fn zoom(&self) -> f32 {
        self.work.as_ref().map_or(self.home.prefs.scale, |work| {
            if work.settings.is_some() {
                self.home.prefs.scale
            } else {
                work.prefs.scale
            }
        })
    }

    fn warm_stage(&mut self) {
        if self.code.is_some() {
            self.spare = None;
        } else if self.work.is_none() && self.spare.is_none() && self.sdk.is_none() {
            self.spare = Some(Stage::warm_aside());
        }
    }

    fn poll_sdk(&mut self) -> bool {
        self.warm_stage();
        let aside = sdk::aside();
        let warmed = self.spare.as_mut().is_some_and(Spare::poll);
        let told = warmed | (aside != self.start.aside);
        self.start.aside = aside;
        self.start.warming = self.spare.as_ref().is_some_and(|spare| !spare.is_warm());
        self.poll_steps() | told
    }

    fn poll_steps(&mut self) -> bool {
        let Some(steps) = &self.sdk else { return false };
        let steps: Vec<_> = steps.try_iter().collect();
        let news = !steps.is_empty();
        if matches!(self.start.sdk, Preparing::Ready) {
            self.start.sdk = Preparing::Busy(String::new(), 0);
        }
        for step in steps {
            self.start.sdk = match (step, &self.start.sdk) {
                (Step::Compiled(name), Preparing::Busy(_, count)) => Preparing::Busy(name, count + 1),
                (Step::Compiled(name), _) => Preparing::Busy(name, 1),
                (Step::Done(Ok(_)), _) => Preparing::Ready,
                (Step::Done(Err(error)), _) => Preparing::Failed(error.message),
            };
        }
        if news && !matches!(self.start.sdk, Preparing::Busy(..)) {
            self.sdk = None;
        }
        news
    }

    pub fn open(&mut self, project: Result<Project>, now: f64) {
        match project {
            Ok(project) => {
                self.start.trouble = None;
                self.coming = Some(Coming {
                    opened: Opened::aside(project),
                    asked: now,
                });
            }
            Err(error) => self.start.trouble = Some(error.message),
        }
    }

    pub fn is_opening(&self) -> bool {
        self.coming.is_some()
    }

    fn poll_opening(&mut self, now: f64) -> bool {
        let told = self.coming.as_ref().map(|coming| coming.opened.try_recv());
        let opened = match told {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(Ok(opened)) => opened,
            Some(Err(TryRecvError::Disconnected)) => {
                Err(Error::new("editor.project", "the project could not be read"))
            }
        };
        self.coming = None;
        self.enter(opened, now);
        true
    }

    fn enter(&mut self, opened: Result<Opened>, now: f64) {
        let opened = opened.and_then(|opened| {
            let trusted = self.home.trusted.contains(&opened.project.root);
            Work::open(
                opened,
                self.home.language,
                self.home.library.clone(),
                self.home.prefs.clone(),
                now,
                self.spare.take(),
                trusted,
            )
        });
        match opened {
            Ok(mut work) => {
                work.fold_crowds();
                let root = work.project.root.clone();
                let views = self.home.views.get(&*root.to_string_lossy());
                let views = views.and_then(|views| views.as_object().cloned());
                work.views = views.unwrap_or_default();
                self.work = Some(work);
                self.start.again();
                self.start.trouble = None;
                self.filter.clear();
                self.remember(&root);
            }
            Err(error) => self.start.trouble = Some(error.message),
        }
    }

    fn remember(&mut self, root: &Path) {
        if let Err(error) = self.home.remember(root) {
            eprintln!("{error}");
        }
    }

    pub fn open_folder(&mut self, root: &Path, now: f64) {
        if Project::is_here(root) {
            return self.open(Project::open(root), now);
        }
        let saved = self.home.code.get(&*root.to_string_lossy());
        let opened = if is_code(root) {
            Code::open(root, self.home.language, saved, now)
        } else {
            let text = format!("{}: no thrust.json, no Cargo.toml", root.display());
            Err(Error::new("editor.project", text))
        };
        match opened {
            Ok(mut code) => {
                code.wear(&self.home.prefs, self.home.language);
                self.code = Some(code);
                self.start.trouble = None;
                self.remember(root);
            }
            Err(error) => self.start.trouble = Some(error.message),
        }
    }

    pub fn cursor(&self) -> Option<Cursor> {
        (!self.captured()).then_some(self.ui.cursor)
    }

    pub fn captured(&self) -> bool {
        self.work.as_ref().is_some_and(|work| work.captured)
    }

    pub fn title(&self) -> String {
        let code = self.code.as_ref().map(|code| code.name.as_str());
        let name = self.work.as_ref().map(|work| work.project.name.as_str()).or(code);
        name.map_or_else(
            || "Thrust Editor".to_owned(),
            |name| format!("{name} - Thrust Editor"),
        )
    }

    pub fn takes_flip(&mut self) -> bool {
        self.work
            .as_mut()
            .is_some_and(|work| std::mem::take(&mut work.flips))
    }

    pub fn is_active(&self) -> bool {
        self.is_opening()
            || self.work.as_ref().is_some_and(|work| {
                work.playing
                    || work.reel.going
                    || work.rendering.is_busy()
                    || work.library.is_busy()
                    || work.is_fetching()
                    || work.building.job.is_some()
                    || !work.has_stage()
                    || self.ui.is_dragging()
            })
            || self.ui.follows_fingers()
    }

    pub fn is_in_game(&self) -> bool {
        let work = self.work.as_ref();
        work.is_some_and(|work| work.playing && work.through_game)
    }

    fn shortcuts(&mut self) {
        let inside = self.is_in_game();
        let ui = &mut self.ui;
        let Some(work) = &mut self.work else { return };
        if inside && !ui.is_typing() && work.status.get("typing").and_then(Value::as_bool) == Some(true) {
            ui.pointer.typed.retain(|stroke| {
                let letter = match stroke.typed {
                    Typed::Text(letter) => letter,
                    Typed::Backspace => thrust_play::BACK,
                    Typed::Delete => thrust_play::DELETE,
                    Typed::Left => thrust_play::LEFT,
                    Typed::Right => thrust_play::RIGHT,
                    Typed::Home => thrust_play::FIRST,
                    Typed::End => thrust_play::LAST,
                    Typed::Enter => '\n',
                    _ => return true,
                };
                work.typed.push(letter);
                false
            });
        }
        if work.captured {
            if ui.take(Typed::Escape) {
                work.captured = false;
            }
            ui.pointer
                .typed
                .retain(|stroke| matches!(stroke.typed, Typed::Function(_)));
        }
        if work.is_grasp_lost() {
            work.let_go();
        }
        if work.grasp.is_some() {
            return;
        }
        if !work.helping && ui.take(Typed::Function(1)) {
            work.helping = true;
        }
        if let Some(deed) = work.shell_deed.take() {
            work.act(Act::OpenShell);
            work.do_shell(deed, &mut ui.clipboard);
        }
        crate::shell::keys(ui, work);
        let shift = ui.pointer.modifiers.shift;
        work.copying = ui.pointer.modifiers.control;
        for (key, act) in [
            (5, if shift { Act::Stop } else { Act::Play }),
            (6, if shift { Act::PlayHere } else { Act::Game }),
            (4, Act::OpenCode),
            (7, Act::Build),
            (8, Act::Log),
            (9, Act::Open(Tab::Files)),
            (10, Act::Step),
            (
                2,
                if work.desk.focused {
                    Act::RenameHere
                } else {
                    Act::Rename
                },
            ),
        ] {
            if ui.take(Typed::Function(key)) {
                work.act(act);
            }
        }
        let parenting = work.prefs.blender && work.chosen().len() > 1;
        if ui.take_shortcut('`', false) {
            work.act(Act::OpenShell);
        }
        if ui.take_shortcut('f', true) {
            ui.stop_typing();
            work.act(Act::Search);
        }
        if ui.take_shortcut('k', false) || (!parenting && ui.take_shortcut('p', false)) {
            ui.stop_typing();
            work.act(Act::Ask(Mode::All));
        }
        if ui.is_typing()
            || work.palette.is_some()
            || work.menu.is_some()
            || work.picker.is_some()
            || work.bow.is_some()
            || work.settings.is_some()
            || work.rows.is_some()
            || work.desk.focused
            || work.shells.focused
            || work.helping
            || work.question.is_some()
        {
            return;
        }
        for (letter, shift, act) in [
            ('z', false, Act::Undo),
            ('z', true, Act::Redo),
            ('y', false, Act::Redo),
            ('d', false, Act::Duplicate),
            ('c', false, Act::Copy),
            ('v', false, Act::Paste),
            ('a', false, Act::SelectAll),
            ('s', false, Act::Save),
            ('g', false, Act::Snap),
            (',', false, Act::Settings(Page::Editor)),
        ] {
            if ui.take_shortcut(letter, shift) {
                work.act(act);
            }
        }
        if work.prefs.blender {
            keys::blender(ui, work);
            if work.grasp.is_some() || work.menu.is_some() {
                return;
            }
        }
        if ui.take(Typed::End) {
            work.act(Act::Drop);
        }
        if ui.take(Typed::Delete) || cfg!(target_os = "macos") && ui.take(Typed::Backspace) {
            work.act(Act::Delete);
        }
        if !ui.pointer.right
            && ['f', 'F', 'а', 'А']
                .into_iter()
                .any(|letter| ui.take(Typed::Text(letter)))
        {
            work.act(Act::Focus);
        }
        if work.pointing.is_some() && ui.take(Typed::Escape) {
            work.pointing = None;
        }
        if work.framing && ui.take(Typed::Escape) {
            work.framing = false;
        }
        if !self.shell.is_dragging() && ui.take(Typed::Escape) {
            work.select(0);
        }
    }

    fn show_settings(&mut self) {
        self.settings |= self.ui.take_shortcut(',', false);
        if !self.settings {
            return;
        }
        let known = (self.home.language, self.home.prefs.clone());
        let (shut, next) = settings::own::window(&mut self.ui, self.home.language, &mut self.home.prefs);
        self.settings = !shut;
        self.home.language = next.unwrap_or(self.home.language);
        if let Some(code) = &mut self.code {
            code.wear(&self.home.prefs, self.home.language);
        }
        if known != (self.home.language, self.home.prefs.clone())
            && let Err(error) = self.home.save()
        {
            eprintln!("{error}");
        }
    }

    fn draw(&mut self, moment: &Moment, delta: f32) {
        let ui = &mut self.ui;
        if let Some(code) = &mut self.code {
            self.settings |= code_view::show(ui, code, moment.now);
            self.show_settings();
            self.ui.draw_tip();
            return;
        }
        let Some(work) = &mut self.work else {
            let wish = self.start.show(ui, &mut self.home);
            match wish {
                Some(Wish::Create(folder, name, template, wanted)) => {
                    let project = Project::create_with(&folder, &name, template, &wanted);
                    if let Ok(project) = &project {
                        self.home.trusted.push(project.root.clone());
                    }
                    self.open(project, moment.now);
                }
                Some(Wish::Theme) => {
                    let names: Vec<_> = Theme::names().collect();
                    let own = names.iter().position(|name| *name == self.home.prefs.theme);
                    names[(own.unwrap_or(0) + 1) % names.len()].clone_into(&mut self.home.prefs.theme);
                    if let Err(error) = self.home.save() {
                        eprintln!("{error}");
                    }
                }
                Some(Wish::Language) => {
                    self.home.language = self.home.language.other();
                }
                Some(Wish::Open(path)) => self.open_folder(&path, moment.now),
                Some(Wish::Settings) => self.settings = true,
                None => {}
            }
            self.show_settings();
            return;
        };
        let alone = self.full && work.playing;
        let mut rest = ui.screen;
        let bar = rest.take_top(if alone { 0.0 } else { 46.0 });
        let status = rest.take_bottom(if alone { 0.0 } else { 26.0 });
        let flying = Flying {
            way: [
                moment.bit(3) - moment.bit(2),
                moment.bit(4) - moment.bit(5),
                moment.bit(1) - moment.bit(0),
            ],
            fast: moment.bit(6) > 0.0,
        };
        let dock = &mut self.home.dock;
        if std::mem::take(&mut work.usual_layout) {
            *dock = Dock::default();
        }
        if work.desk.visible != dock.has(Pane::Code) {
            if work.desk.visible {
                dock.reveal(Pane::Code);
            } else {
                dock.remove(Pane::Code);
            }
        }
        if std::mem::take(&mut work.desk.raised) {
            dock.reveal(Pane::Code);
        }
        for (pane, toggled) in std::mem::take(&mut work.reveals) {
            if toggled {
                dock.toggle(pane);
            } else {
                dock.reveal(pane);
            }
        }
        work.catch_key(&moment.down);
        let (filter, sought) = (&mut self.filter, &mut self.sought);
        if alone {
            viewport::alone(ui, work, &flying, delta);
        } else {
            self.shell
                .show(ui, work, dock, rest, |ui, work, pane, rect| match pane {
                    Pane::View => viewport::show(ui, work, rect, &flying, delta),
                    Pane::Things => things::show(ui, work, rect, filter),
                    Pane::Inspector => inspector::show(ui, work, rect),
                    Pane::Code => desk::panel(ui, work, rect),
                    Pane::Drawer(tab) => drawer::show(ui, work, rect, tab, sought),
                });
            top::bar(ui, work, bar);
            top::status(ui, work, status);
        }
        carry::finish(ui, work);
        colors::show(ui, work);
        crate::bow::show(ui, work);
        palette::show(ui, work);
        settings::show(ui, work);
        menu::show(ui, work);
        if let Some(text) = work.clip.take() {
            ui.clipboard.put(&text);
        }
        keys::show(ui, work);
        question::show(ui, work);
        work.settle_reel(delta);
        ui.draw_tip();
        let typing = ui.is_typing()
            || work.grasp.is_some()
            || work.palette.is_some()
            || work.desk.focused
            || work.shells.focused;
        let down = if typing { Vec::new() } else { moment.down.clone() };
        let stick = if typing { [0.0; 4] } else { moment.stick };
        let swiped = ui.uses_fingers() && ui.pointer.down && work.over_game && !work.flat;
        let look = if work.captured {
            moment.look
        } else if swiped {
            ui.movement().map(|side| side * moment.scale)
        } else {
            [0.0; 2]
        };
        let swing = (look, stick, moment.pointer.scroll);
        work.control(down, swing, &moment.pointer.fingers);
    }

    pub fn drop_files(&mut self, files: Vec<PathBuf>) {
        if let Some(work) = &mut self.work {
            let name = files.first().and_then(|file| file.file_name());
            let name = name.map(|name| name.to_string_lossy().into_owned());
            work.cargo = Some((Cargo::Files(files), name.unwrap_or_default()));
            self.quiet = 0;
        }
    }

    pub fn frame(&mut self, moment: Moment) -> bool {
        let idle = self.work.is_none() && self.code.is_none();
        let news = self.poll_opening(moment.now)
            | self.poll_sdk()
            | (idle && self.start.poll(&self.home))
            | self.work.as_mut().is_some_and(|work| work.poll(moment.now))
            | self.code.as_mut().is_some_and(|code| code.poll(moment.now));
        if self
            .coming
            .as_ref()
            .is_some_and(|coming| moment.now - coming.asked < STILL)
        {
            return false;
        }
        let same = self.last.as_ref().is_some_and(|last| moment.same(last));
        self.quiet = if same && !news { self.quiet + 1 } else { 0 };
        let delta = self
            .last
            .as_ref()
            .map_or(0.016, |last| (moment.now - last.now) as f32);
        self.dress(&moment);
        self.last = Some(moment.clone());
        let plays = self.work.as_ref().is_some_and(|work| work.playing);
        if self.quiet > 2 && !plays && !self.ui.waits() {
            return false;
        }
        self.ui
            .begin(moment.size, moment.scale, moment.pointer.clone(), moment.now);
        self.shortcuts();
        self.draw(&moment, delta.min(0.1));
        self.ui.end();
        self.settle();
        if let Some(work) = self.work.as_mut().filter(|work| work.playing) {
            work.say(json!({ "do": "beat" }));
        }
        true
    }

    fn close_code(&mut self) {
        if let Some(mut code) = self.code.take() {
            code.finish();
            let place = code.root.to_string_lossy().into_owned();
            self.home.code.insert(place, code.saved());
            if let Err(error) = self.home.save() {
                eprintln!("{error}");
            }
        }
    }

    fn settle(&mut self) {
        if let Some(code) = self.code.as_mut().filter(|code| code.closing) {
            code.closing = code.may_close();
            if code.closing {
                self.close_code();
            }
        }
        let Some(work) = &mut self.work else { return };
        if let Some(next) = work.speak.take() {
            work.language = next;
            self.home.language = next;
            if let Err(error) = self.home.save() {
                eprintln!("{error}");
            }
        }
        if work.prefs != self.home.prefs && !self.ui.pointer.down {
            self.home.prefs = work.prefs.clone();
            if let Err(error) = self.home.save() {
                eprintln!("{error}");
            }
        }
        let place = work.project.root.to_string_lossy().into_owned();
        let known = self.home.views.get(&place).and_then(Value::as_object);
        if known.map_or(!work.views.is_empty(), |known| *known != work.views) {
            self.home.views.insert(place, work.views.clone().into());
            if let Err(error) = self.home.save() {
                eprintln!("{error}");
            }
        }
        if work.trusted && !self.home.trusted.contains(&work.project.root) {
            self.home.trusted.push(work.project.root.clone());
            if let Err(error) = self.home.save() {
                eprintln!("{error}");
            }
        }
        if work.closing && !work.may_close() {
            work.closing = false;
        }
        if work.closing {
            work.finish();
            self.work = None;
            self.start.again();
        }
    }

    pub fn paint(&mut self, gpu: &mut Gpu, size: [u32; 2]) -> Result<()> {
        if let Some(work) = &mut self.work
            && let Some(picture) = &mut work.picture
            && !picture.rgba.is_empty()
        {
            gpu.show_picture(picture.size, &picture.rgba);
            work.recycle();
        }
        if let Some(work) = &mut self.work {
            for (cell, picture) in work.thumbs.fresh.drain(..) {
                gpu.put_thumb(cell, &picture);
            }
        }
        if self.work.is_none()
            && let Some(thumbs) = &mut self.start.thumbs
        {
            for (cell, picture) in thumbs.fresh.drain(..) {
                gpu.put_thumb(cell, &picture);
            }
        }
        if let Some(work) = &mut self.work {
            if let Some(batch) = work.easel.batch.take() {
                let baked = gpu.bake(&batch);
                work.easel.hear(baked);
            } else if work.easel.is_left(self.ui.now()) {
                work.easel.forget();
                gpu.stop_baking();
            }
        }
        gpu.paint(&mut self.ui.draw, size, Theme::ground())?;
        if let Some(picker) = self.work.as_mut().and_then(|work| work.picker.as_mut())
            && picker.dropping
        {
            let [x, y] = self.ui.pointer.at.map(|side| (side * self.ui.draw.scale) as i32);
            picker.sample = Some(gpu.color_at([x, size[1] as i32 - 1 - y]));
        }
        Ok(())
    }

    pub fn finish(&mut self) {
        self.close_code();
        if let Some(spare) = self.spare.take() {
            drop(spare.take(Some(LAST_WAIT)));
        }
        if let Err(error) = self.home.save() {
            eprintln!("{error}");
        }
        if let Some(work) = &mut self.work {
            work.finish();
        }
        self.work = None;
    }

    pub fn describe(&self) -> Value {
        if let Some(code) = &self.code {
            let mut state = code.describe();
            state["settings"] = self.settings.into();
            return state;
        }
        match &self.work {
            Some(work) => {
                let mut state = work.describe();
                state["dock"] = self.home.dock.save();
                state["cursor"] = thrust_ui::word_of(self.ui.cursor).into();
                state
            }
            None => json!({ "start": true, "trouble": self.start.trouble, "settings": self.settings }),
        }
    }
}
