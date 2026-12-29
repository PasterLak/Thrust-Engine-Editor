mod areas;
pub mod ask;
pub mod bridges;
mod code;
pub mod deeds;
mod facts;
mod files;
pub mod show;

use crate::document::{State, Thing};
use crate::project::PREFABS;
use deeds::Deeds;
use facts::{Book, Defaults, Scene, Uses};
use files::Files;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_core::Error;
use thrust_play::places::Places;
use thrust_play::rules::placed;
use thrust_play_build::{folder, loose, lua::Start};
use thrust_rules::Reason;
use thrust_wire::text;

const COMMON: &str = include_str!("checks/common.rules");
const PAUSE: f64 = 0.5;
const MOST: usize = 200;
const DEEPEST: usize = 3;
const LONGEST: usize = 40;
const NOT: &str = "not ";
pub const FOLDER: &str = "checks";

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Place {
    #[default]
    Nowhere,
    Thing(String, u32),
    File(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub severe: bool,
    pub who: String,
    pub text: String,
    pub about: String,
    pub why: String,
    pub rule: Option<(String, u32)>,
    pub place: Place,
}

pub struct Order {
    pub scene: String,
    pub things: Vec<Arc<Thing>>,
    pub world: Arc<Map<String, Value>>,
    pub catalogue: Option<Value>,
    pub files: bool,
}

struct Texts {
    files: Vec<(String, String)>,
    game: HashSet<String>,
}

impl Texts {
    fn read(root: &Path, game: bool) -> Self {
        let mut files = vec![(String::new(), COMMON.to_owned())];
        let places = Places::of(root);
        let census = places.census();
        let kinds: &[&str] = if game { &["rules", FOLDER] } else { &[FOLDER] };
        let mut game = HashSet::new();
        for file in kinds.iter().flat_map(|kind| census.of(kind)) {
            let name = places.within(&file.path).unwrap_or_default();
            let text = std::fs::read_to_string(&file.path).unwrap_or_default();
            if file.kind != FOLDER {
                game.insert(name.clone());
            }
            files.push((name, text.trim_start_matches('\u{feff}').to_owned()));
        }
        Self { files, game }
    }

    fn whole(&self) -> String {
        let texts: Vec<_> = self.files.iter().map(|(_, text)| text.as_str()).collect();
        texts.join("\n")
    }

    fn place(&self, mut line: usize) -> (&str, u32) {
        for (name, text) in &self.files {
            let count = text.matches('\n').count() + 1;
            if line <= count {
                return (name, line as u32);
            }
            line -= count;
        }
        ("", 0)
    }
}

fn plain(text: String, rule: Option<(String, u32)>) -> Finding {
    Finding {
        severe: true,
        who: String::new(),
        text,
        about: String::new(),
        why: String::new(),
        rule,
        place: Place::Nowhere,
    }
}

#[derive(Default)]
struct Story {
    lines: Vec<String>,
    lacks: HashSet<String>,
}

impl Story {
    fn tell(&mut self, reason: &Reason, texts: &Texts, depth: usize, proof: usize) {
        if self.lines.len() == LONGEST {
            return;
        }
        let mut said = format!("{}{}", "  ".repeat(depth), reason.fact);
        if let Some(line) = reason.line {
            let (file, line) = texts.place(line);
            let file = file.rsplit('/').next().unwrap_or_default();
            if !file.is_empty() {
                said.push_str(&format!("   {file}:{line}"));
            }
        }
        self.lines.push(said);
        let lacks = reason.fact.starts_with(NOT);
        if proof < DEEPEST && (!lacks || self.lacks.insert(reason.fact.clone())) {
            self.tell_all(&reason.because, texts, depth + 1, proof);
        }
    }

    fn tell_all(&mut self, reasons: &[Reason], texts: &Texts, depth: usize, proof: usize) {
        let lacks = |own: &&Reason| own.fact.starts_with(NOT);
        let (missing, known): (Vec<_>, Vec<_>) = reasons.iter().partition(lacks);
        for own in missing {
            self.tell(own, texts, depth, 0);
        }
        for own in known {
            self.tell(own, texts, depth, proof + 1);
        }
    }
}

fn findings(book: &mut Book, texts: &Texts) -> Vec<Finding> {
    let mut found = Vec::new();
    for (name, wide, severe) in [
        ("wrong", 2, true),
        ("wrong_about", 3, true),
        ("hint", 2, false),
        ("hint_about", 3, false),
    ] {
        let Ok(relation) = book.rules.relation(name, wide) else {
            continue;
        };
        let rows: Vec<Vec<_>> = book.rules.rows(relation).map(<[_]>::to_vec).collect();
        for row in rows {
            let words: Vec<_> = row
                .iter()
                .map(|value| match value {
                    thrust_rules::Value::Number(number) => number.to_string(),
                    value => book.rules.text_of(*value).unwrap_or_default().to_owned(),
                })
                .collect();
            let Some(reason) = book.rules.explain_whole(relation, &row) else {
                continue;
            };
            let (file, line) = reason.line.map_or(("", 0), |line| texts.place(line));
            if texts.game.contains(file) {
                continue;
            }
            let mut story = Story::default();
            story.tell_all(&reason.because, texts, 0, 0);
            let why = story.lines.join("\n");
            let title = |word: &String| book.titles.get(word).unwrap_or(word).clone();
            found.push(Finding {
                severe,
                who: title(&words[0]),
                text: words[1].clone(),
                about: words.get(2).map(title).unwrap_or_default(),
                why,
                rule: (!file.is_empty()).then(|| (file.to_owned(), line)),
                place: book.places.get(&words[0]).cloned().unwrap_or_default(),
            });
        }
    }
    found
}

type Outcome = (Vec<Finding>, Uses);

fn solved(texts: &Texts, scene: &Scene, defaults: &Defaults, files: &Files) -> Result<Outcome, Error> {
    let mut book = Book::new(&texts.whole())?;
    book.take_files(files)?;
    book.take_scene(scene, defaults, files)?;
    book.rules.solve()?;
    Ok((findings(&mut book, texts), book.used))
}

fn checked(root: &Path, scene: &Scene, defaults: &Defaults, files: &Files) -> Outcome {
    let texts = Texts::read(root, true);
    let error = match solved(&texts, scene, defaults, files) {
        Ok(found) => return found,
        Err(error) => error,
    };
    let texts = Texts::read(root, false);
    solved(&texts, scene, defaults, files).unwrap_or_else(|_| {
        let bare = Texts::read(root, false);
        let own = Book::new(&bare.whole()).err().unwrap_or(error);
        let (line, text) = placed(&own);
        let (file, line) = bare.place(line as usize);
        (vec![plain(text, Some((file.to_owned(), line)))], Uses::new())
    })
}

fn start(value: &Start) -> Value {
    match value {
        Start::Flag(flag) => json!(flag),
        Start::Number(number) => json!(number),
        Start::Text(text) => json!(text),
        Start::Flat(place) => json!(place),
        Start::Space(place) => json!(place),
        Start::List(list) => json!(list),
    }
}

fn defaults_of(root: &Path, catalogue: Option<&Value>) -> Defaults {
    let mut found = Defaults::new();
    let paths = folder::all(root).into_iter();
    let (paths, foreign): (Vec<_>, Vec<_>) = paths.partition(|path| loose::runs(path));
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let texts: Vec<_> = paths.iter().map(read).collect();
    let files: Vec<_> = paths
        .iter()
        .zip(&texts)
        .map(|(path, text)| (path.as_path(), text.as_str()))
        .collect();
    let others: Vec<_> = foreign.iter().map(read).collect();
    let others: Vec<_> = foreign
        .iter()
        .zip(&others)
        .map(|(path, text)| (path.as_path(), text.as_str()))
        .collect();
    let known = loose::scan(&files, &others).map(|(known, _)| known.pages);
    for page in known.unwrap_or_default() {
        let fields = page.fields.iter();
        let fields: Map<_, _> = fields.map(|(name, own)| (name.clone(), start(own))).collect();
        if let Some(part) = page.part {
            found.insert(part, Value::Object(fields));
        }
    }
    let parts = catalogue.and_then(|own| own.get("parts")?.as_array());
    for part in parts.into_iter().flatten() {
        found.insert(text(part, "name").to_owned(), part["value"].clone());
    }
    found
}

fn state_of(root: &Path, name: &str) -> Option<State> {
    let path = Places::of(root).scene(name);
    State::read(&crate::home::read(&path).ok()?).ok()
}

#[derive(Default)]
struct Kept {
    files: Files,
    defaults: Defaults,
    scenes: BTreeMap<String, Outcome>,
    deeds: Deeds,
}

impl Kept {
    fn renew(&mut self, root: &Path, catalogue: Option<&Value>, but: &str) {
        self.files = Files::read(root);
        self.defaults = defaults_of(root, catalogue);
        self.deeds = Deeds::read(root, &self.deeds);
        self.scenes.clear();
        for name in self.files.scenes.iter().filter(|name| *name != but) {
            let Some(state) = state_of(root, name) else {
                continue;
            };
            let scene = Scene {
                name,
                things: &state.things,
                world: &state.world,
            };
            let found = checked(root, &scene, &self.defaults, &self.files);
            self.scenes.insert(name.clone(), found);
        }
    }

    fn news(&self) -> News {
        let own = self.scenes.values().flat_map(|(_, used)| used);
        let mut uses: HashMap<String, Vec<String>> = HashMap::new();
        for (who, file) in own.chain(&self.files.uses) {
            let known = uses.entry(file.clone()).or_default();
            if !known.contains(who) {
                known.push(who.clone());
            }
        }
        News {
            found: self.all(),
            uses,
            deeds: self.deeds.clone(),
        }
    }

    fn all(&self) -> Vec<Finding> {
        let mut all: Vec<Finding> = Vec::new();
        let mut known = HashSet::new();
        for finding in self.scenes.values().flat_map(|(found, _)| found) {
            let place = format!("{:?}", finding.place);
            if known.insert((
                finding.who.clone(),
                finding.text.clone(),
                finding.about.clone(),
                place,
            )) {
                all.push(finding.clone());
            }
        }
        all.extend(self.deeds.findings());
        all.sort_by_key(|finding| !finding.severe);
        all.truncate(MOST);
        all
    }
}

pub fn whole(root: &Path) -> Vec<Finding> {
    let mut kept = Kept::default();
    kept.renew(root, None, "");
    if kept.scenes.is_empty() {
        let world = Map::new();
        let scene = Scene {
            name: "",
            things: &[],
            world: &world,
        };
        let found = checked(root, &scene, &kept.defaults, &kept.files);
        kept.scenes.insert(String::new(), found);
    }
    let mut found = code::findings(root);
    found.extend(kept.all());
    found
}

pub fn report(root: &Path) -> (String, bool) {
    let found = whole(root);
    let mut said = Vec::new();
    for finding in &found {
        let mark = if finding.severe { "wrong" } else { "hint " };
        said.push(format!(
            "{mark}  {}",
            finding.line(crate::words::Language::English)
        ));
        said.extend(finding.why.lines().map(|line| format!("         {line}")));
    }
    said.extend(code::note(root));
    said.push(format!("{} findings\n", found.len()));
    let clean = !found.iter().any(|finding| finding.severe);
    (said.join("\n"), clean)
}

impl Finding {
    pub fn line(&self, language: crate::words::Language) -> String {
        let text = crate::words::find(language, &self.text).unwrap_or(&self.text);
        let mut line = if self.who.is_empty() {
            text.to_owned()
        } else {
            format!("{}: {text}", self.who)
        };
        if !self.about.is_empty() {
            line = format!("{line}: {}", self.about);
        }
        match &self.place {
            Place::Thing(scene, _) => format!("{line}  ({scene})"),
            _ => line,
        }
    }
}

#[derive(Default)]
struct News {
    found: Vec<Finding>,
    uses: HashMap<String, Vec<String>>,
    deeds: Deeds,
}

pub struct Checks {
    pub found: Vec<Finding>,
    uses: HashMap<String, Vec<String>>,
    pub rounds: u32,
    pub deeds: Option<Deeds>,
    orders: Sender<Order>,
    news: Receiver<News>,
    looked: Option<(String, u64)>,
    due: Option<f64>,
    files: bool,
    busy: bool,
}

impl Checks {
    pub fn new(root: &Path) -> Self {
        let (orders, waiting) = channel::<Order>();
        let (tell, news) = channel();
        let root = root.to_owned();
        let work = move || {
            let mut kept = Kept::default();
            let mut catalogue = None;
            for order in waiting {
                if order.catalogue.is_some() {
                    catalogue = order.catalogue;
                }
                let own = !order.scene.starts_with(PREFABS);
                if order.files {
                    kept.renew(&root, catalogue.as_ref(), &order.scene);
                }
                let scene = Scene {
                    name: &order.scene,
                    things: &order.things,
                    world: &order.world,
                };
                if own {
                    let found = checked(&root, &scene, &kept.defaults, &kept.files);
                    kept.scenes.insert(order.scene.clone(), found);
                }
                if tell.send(kept.news()).is_err() {
                    break;
                }
            }
        };
        let _ = thread::Builder::new().name("checks".into()).spawn(work);
        Self {
            found: Vec::new(),
            uses: HashMap::new(),
            rounds: 0,
            deeds: None,
            orders,
            news,
            looked: None,
            due: None,
            files: true,
            busy: false,
        }
    }

    pub fn stale(&mut self) {
        self.files = true;
        self.looked = None;
    }

    pub fn users(&self, file: &str) -> &[String] {
        self.uses.get(file).map_or(&[], Vec::as_slice)
    }

    pub fn describe(&self) -> Value {
        let one = |own: &Finding| {
            json!({
                "severe": own.severe, "who": own.who, "text": own.text, "about": own.about, "why": own.why,
                "rule": own.rule.as_ref().map(|(file, line)| format!("{file}:{line}")),
            })
        };
        json!({ "rounds": self.rounds, "found": self.found.iter().map(one).collect::<Vec<_>>() })
    }

    pub fn severe(&self) -> usize {
        self.found.iter().filter(|finding| finding.severe).count()
    }

    pub fn poll(&mut self, scene: &str, state: &State, edition: u64, catalogue: &Value, now: f64) -> bool {
        let mut fresh = false;
        while let Ok(news) = self.news.try_recv() {
            (self.busy, fresh) = (false, true);
            (self.found, self.uses) = (news.found, news.uses);
            self.deeds = Some(news.deeds);
            self.rounds += 1;
        }
        let same = |looked: &(String, u64)| looked.0 == scene && looked.1 == edition;
        if !self.looked.as_ref().is_some_and(same) {
            self.files |= self.looked.as_ref().is_some_and(|looked| looked.0 != scene);
            self.looked = Some((scene.to_owned(), edition));
            self.due = Some(now + PAUSE);
        }
        if self.busy || catalogue.is_null() || self.due.is_none_or(|due| now < due) {
            return fresh;
        }
        let files = std::mem::take(&mut self.files);
        let order = Order {
            scene: scene.to_owned(),
            things: state.things.clone(),
            world: state.world.clone(),
            catalogue: files.then(|| catalogue.clone()),
            files,
        };
        self.due = None;
        self.busy = self.orders.send(order).is_ok();
        fresh
    }
}

#[cfg(test)]
mod tests;
