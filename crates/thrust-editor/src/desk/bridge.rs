use super::deeds::{Aim, Button, short as short_path};
use super::ink::links::recolor;
use super::ink::{Ink, Piece};
use super::roots::Root;
use super::think::Aim as Pointed;
use super::view::Paper;
use super::{Desk, Page};
use crate::builder::Problem;
use crate::checks::bridges::read::{Kind, Met, read};
use crate::checks::bridges::{Bridges, Key, Spot, short};
use crate::checks::deeds::Deeds;
use crate::tongue::Tongue;
use crate::words::{Language, find};
use std::collections::BTreeSet;
use thrust_core::Result;
use thrust_ui::{Rect, Theme, Ui};

const LARGEST: usize = 200_000;
const NAMED: usize = 3;
const MOST: usize = 40;
const LEAST: f32 = 60.0;

struct Link {
    line: u32,
    met: Met,
    keys: Vec<Key>,
}

struct Tail {
    line: u32,
    words: &'static str,
    spots: Vec<Spot>,
}

#[derive(Default)]
pub struct Bridged {
    seen: Option<(u64, u64)>,
    links: Vec<Link>,
    tails: Vec<Tail>,
}

fn name_of(spot: &Spot) -> String {
    let file = spot.file.rsplit('/').next().unwrap_or_default();
    if spot.line == 0 { &spot.text } else { file }.to_owned()
}

impl Tail {
    fn shown(&self, language: Language) -> String {
        let words = find(language, self.words).unwrap_or(self.words);
        if self.words == "bridge.home" {
            let first = self.spots.first().map(short).unwrap_or_default();
            return format!("{words} {first}");
        }
        let mut names: Vec<String> = Vec::new();
        for name in self.spots.iter().map(name_of) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let count = names.len();
        names.truncate(NAMED);
        let more = if count > NAMED { " ..." } else { "" };
        format!("{words} {count}: {}{more}", names.join(", "))
    }
}

fn tail(deeds: &Deeds, own: &str, link: &Link) -> Option<Tail> {
    let bridges = &deeds.bridges;
    let away = |list: &[Spot]| -> Vec<Spot> {
        let others = list.iter().filter(|spot| spot.file != own);
        others.cloned().collect()
    };
    let met = &link.met;
    let word = |kind| bridges.word(&(kind, met.name.clone()));
    let (words, spots) = match met.kind {
        Kind::Message if met.makes => ("bridge.hearers", away(&word(Kind::Message)?.used)),
        Kind::Message => ("bridge.senders", away(&word(Kind::Message)?.born)),
        Kind::Shared if met.makes => {
            let word = word(Kind::Shared)?;
            ("bridge.users", [away(&word.born), away(&word.used)].concat())
        }
        Kind::Shared if met.sure => ("bridge.home", away(&word(Kind::Shared)?.born)),
        Kind::Deed if met.makes => {
            let callers = deeds.callers(own, &met.name);
            let calls = |spot: &Spot| callers.contains(&(spot.file.clone(), spot.line));
            let used = &word(Kind::Deed)?.used;
            (
                "bridge.users",
                used.iter().filter(|spot| calls(spot)).cloned().collect(),
            )
        }
        Kind::Value | Kind::Fact | Kind::Mind if met.makes => {
            let word = link.keys.first().and_then(|key| bridges.word(key))?;
            ("bridge.users", away(&word.used))
        }
        _ => return None,
    };
    (!spots.is_empty()).then_some(Tail {
        line: link.line,
        words,
        spots,
    })
}

impl Bridged {
    fn read(page: &Page, own: &str, deeds: &Deeds, seen: (u64, u64)) -> Self {
        let mut made = Self {
            seen: Some(seen),
            ..Self::default()
        };
        if page.text.text.len() > LARGEST {
            return made;
        }
        let link = |(line, met): (u32, Met)| Link {
            line,
            keys: deeds.bridges.resolve(own, &met),
            met,
        };
        made.links = read(own, &page.text.text).into_iter().map(link).collect();
        let mut facts = BTreeSet::new();
        for link in &made.links {
            let again = link.met.kind == Kind::Fact && link.met.makes && !facts.insert(&link.met.name);
            if again || made.tails.last().is_some_and(|last| last.line == link.line) {
                continue;
            }
            made.tails.extend(tail(deeds, own, link));
        }
        made
    }

    fn at(&self, page: &Page, place: usize) -> Option<&Link> {
        let line = page.text.line_of(place);
        let inside = place - page.text.start(line);
        let here = |link: &&Link| {
            link.line as usize == line + 1
                && (link.met.from..=link.met.to).contains(&inside)
                && link.met.to > 0
        };
        self.links.iter().find(here)
    }

    pub fn tint(&self, tongue: Tongue, painted: &mut [Vec<Piece>]) {
        for Link { line, met, keys } in &self.links {
            let first = keys.first().map(|key| key.0);
            let ink = match first {
                Some(Kind::Shared) if met.kind != Kind::Fact => Ink::Shared,
                Some(Kind::Value | Kind::Engine) if !met.makes && met.kind != Kind::Fact => Ink::Kind,
                Some(Kind::Message) if tongue == Tongue::Minds => Ink::Words,
                _ => continue,
            };
            if let Some(pieces) = painted.get_mut(*line as usize - 1).filter(|_| met.to > 0) {
                recolor(pieces, met.from, met.to, ink);
            }
        }
    }

    pub fn describe(&self) -> serde_json::Value {
        let shown = |tail: &Tail| format!("{}: {}", tail.line, tail.shown(Language::English));
        self.tails.iter().map(shown).collect()
    }
}

fn places(spots: &[Spot]) -> String {
    let mut all: Vec<_> = spots.iter().take(NAMED).map(short).collect();
    if spots.len() > NAMED {
        all.push("...".into());
    }
    all.join(", ")
}

fn about_key(bridges: &Bridges, key: &Key, met: &Met, say: impl Fn(&'static str) -> String) -> String {
    let word = bridges.word(key);
    let born = word.map_or(&[][..], |word| &word.born);
    let used = word.map_or(&[][..], |word| &word.used);
    let with = |words: &'static str, inner: &str| say(words).replace('#', inner);
    let (part, field) = key.1.split_once('.').unwrap_or((&key.1, ""));
    match key.0 {
        Kind::Shared if born.is_empty() => say("bridge.shared.none"),
        Kind::Shared => with("bridge.shared", &places(&born[..1])),
        Kind::Value => format!("{} {part}, {}", say("bridge.value"), places(born)),
        Kind::Engine if met.kind == Kind::Fact => format!("{} {part}", say("bridge.fact.engine")),
        Kind::Engine => format!("{} {part}: {field}", say("bridge.engine")),
        Kind::Fact if born.is_empty() => say("bridge.fact.scene"),
        Kind::Fact => with("bridge.fact", &places(born)),
        Kind::Message if met.makes && used.is_empty() => say("check.unheard"),
        Kind::Message if met.makes => with("bridge.heard", &places(used)),
        Kind::Message if born.is_empty() => say("check.unsent"),
        Kind::Message => with("bridge.sent", &places(born)),
        Kind::Thing => with("bridge.thing", &bridges.homes(key).join(", ")),
        Kind::Scene => with("bridge.scene", &bridges.homes(key).join(", ")),
        Kind::Mind => with("bridge.mind", &places(born)),
        _ => String::new(),
    }
}

impl Desk {
    pub(super) fn meet_bridges(&mut self) {
        let round = self.thoughts.round;
        let Some(page) = self.pages.get(self.shown) else {
            return;
        };
        let seen = (page.text.edition, round);
        if page.bridged.seen == Some(seen) {
            return;
        }
        let own = short_path(self, page).unwrap_or_default();
        let made = Bridged::read(page, &own, &self.thoughts.deeds, seen);
        if let Some(page) = self.page() {
            page.bridged = made;
            page.repaint();
        }
    }

    fn link_at(&self, place: usize) -> Option<(&Page, &Link)> {
        let page = self.pages.get(self.shown)?;
        let fresh = page.bridged.seen == Some((page.text.edition, self.thoughts.round));
        let link = page.bridged.at(page, place).filter(|_| fresh)?;
        Some((page, link))
    }

    fn about_link(&self, page: &Page, link: &Link, language: Language) -> String {
        let say = |key: &'static str| find(language, key).unwrap_or(key).to_owned();
        match link.met.kind {
            Kind::Built => return say("bridge.built"),
            Kind::Deed if !link.met.makes => {
                let own = short_path(self, page).unwrap_or_default();
                let origin = self.thoughts.deeds.origin(&own, &link.met.name);
                let place = origin.map(|at| {
                    let file = at.file.rsplit('/').next().unwrap_or_default();
                    format!("{file}:{}", at.line)
                });
                let place = place.map(|place| say("bridge.deed").replace('#', &place));
                return place.unwrap_or_default();
            }
            _ => {}
        }
        let bridges = &self.thoughts.deeds.bridges;
        let lines = link.keys.iter().take(NAMED);
        let minds = Tongue::of(&page.path) == Tongue::Minds;
        let bare = minds && link.met.kind == Kind::Path && !link.met.name.contains('.');
        let lines = lines.map(|key| {
            let about = about_key(bridges, key, &link.met, say);
            let owned = match key.0 {
                Kind::Shared => format!("shared.{}", key.1),
                Kind::Value => key.1.clone(),
                _ => return about,
            };
            if bare {
                format!("{about}. {}", say("bridge.write").replace('#', &owned))
            } else {
                about
            }
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    pub(super) fn aim_at_bridge(&mut self, place: Option<usize>, now: f64, language: Language) {
        if self.offer.is_some() {
            return;
        }
        let Some(place) = place else {
            return;
        };
        let Some((page, link)) = self.link_at(place) else {
            return;
        };
        let start = page.text.start(link.line as usize - 1);
        let range = [start + link.met.from, start + link.met.to];
        let about = self.about_link(page, link, language);
        self.thought.aim = (!about.is_empty()).then_some(Pointed {
            range,
            since: now,
            asked: true,
            about,
        });
    }

    fn across(&self) -> Option<(Vec<Spot>, bool)> {
        let page = self.pages.get(self.shown)?;
        let (_, link) = self.link_at(page.text.caret)?;
        let word = |key: &Key| self.thoughts.deeds.bridges.word(key);
        let words: Vec<_> = link.keys.iter().filter_map(word).collect();
        if words.is_empty() || link.keys.iter().all(|key| key.0 == Kind::Fact) {
            return None;
        }
        let back = link.met.makes;
        let lists = words
            .iter()
            .flat_map(|word| if back { &word.used } else { &word.born });
        let mut spots: Vec<_> = lists.filter(|spot| spot.line > 0).cloned().collect();
        if !back && link.met.kind != Kind::Message {
            spots.truncate(link.keys.len());
        }
        (!spots.is_empty()).then_some((spots, back || link.met.kind == Kind::Message))
    }

    fn rows_of(&self, spots: &[Spot]) -> Vec<Root> {
        let real = spots.iter().filter(|spot| spot.line > 0).take(MOST);
        let row = |spot: &Spot| Root {
            path: self.root.join(&spot.file),
            line: spot.line,
            first: spot.line,
            lines: vec![spot.text.clone()],
        };
        real.map(row).collect()
    }

    fn lead(&mut self, spots: &[Spot], at: usize, look: bool) -> Result<()> {
        let mut rows = self.rows_of(spots);
        if rows.len() > 1 || look && !rows.is_empty() {
            self.show_roots(at, rows);
            return Ok(());
        }
        let page = self.pages.get(self.shown);
        let here = page.map(|page| (page.path.clone(), page.text.line_of(at) as u32 + 1));
        match (here, rows.pop()) {
            (Some(here), Some(root)) => self.go_from(here, &root),
            _ => Ok(()),
        }
    }

    pub(super) fn cross(&mut self, look: bool) -> Result<bool> {
        let Some((spots, listed)) = self.across() else {
            return Ok(false);
        };
        let caret = self.pages.get(self.shown).map_or(0, |page| page.text.caret);
        if listed || !look {
            let first = if listed { &spots[..] } else { &spots[..1] };
            self.lead(first, caret, look)?;
            return Ok(true);
        }
        let paths: Vec<_> = spots
            .iter()
            .map(|spot| (self.root.join(&spot.file), spot.line))
            .collect();
        self.search_with(true, move || {
            let root = |(path, line): &(std::path::PathBuf, u32)| {
                let text = std::fs::read_to_string(path).unwrap_or_default();
                super::roots::at(path, &text.replace("\r\n", "\n"), *line)
            };
            paths.iter().filter_map(root).collect()
        })?;
        Ok(true)
    }

    pub(super) fn follow_tail(&mut self, index: usize) -> Result<()> {
        let page = self.pages.get(self.shown);
        let found = page.and_then(|page| {
            let tail = page.bridged.tails.get(index)?;
            let line = (tail.line as usize - 1).min(page.text.lines().saturating_sub(1));
            Some((tail.spots.clone(), page.text.start(line)))
        });
        match found {
            Some((spots, at)) => self.lead(&spots, at, false),
            None => Ok(()),
        }
    }
}

pub(super) fn buttons(
    ui: &mut Ui,
    page: &Page,
    paper: &Paper,
    problems: &[Problem],
    language: Language,
) -> Vec<Button> {
    let mut found = Vec::new();
    for (index, tail) in page.bridged.tails.iter().enumerate() {
        let line = tail.line as usize - 1;
        let told = |problem: &&Problem| problem.line == tail.line && page.owns(problem);
        if line >= page.text.lines() || problems.iter().any(|problem| told(&problem)) {
            continue;
        }
        let whole = paper.whole(line, page.scroll);
        if !paper.holds(whole) {
            continue;
        }
        let text = tail.shown(language);
        let left = paper.x(page.text.line(line).chars().count() + 3);
        let room = paper.right() - left - 12.0;
        if room < LEAST {
            continue;
        }
        let wide = (ui.draw.width(&text, Theme::SMALL) + 4.0).min(room);
        found.push(Button {
            rect: Rect::new(left, whole.y, wide, whole.h),
            text,
            aim: Aim::Tail(index),
        });
    }
    found
}
