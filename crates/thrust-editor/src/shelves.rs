use crate::drawer::Tab;
use crate::menu::Menu;
use crate::work::{Act, Work};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

const LOOKS: usize = 200;
const SIZES: [f32; 2] = [0.6, 2.0];
const CATCH: f32 = 0.05;

fn size_at(part: f32) -> f32 {
    let from_middle = part.clamp(0.0, 1.0) * 2.0 - 1.0;
    if from_middle.abs() < CATCH * 2.0 {
        1.0
    } else if from_middle < 0.0 {
        1.0 + from_middle * (1.0 - SIZES[0])
    } else {
        1.0 + from_middle * (SIZES[1] - 1.0)
    }
}

fn part_of(size: f32) -> f32 {
    let end = if size < 1.0 {
        1.0 - SIZES[0]
    } else {
        SIZES[1] - 1.0
    };
    (0.5 + (size - 1.0) / end * 0.5).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sort {
    #[default]
    Name,
    Kind,
    Newest,
    Size,
}

impl Sort {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Name, "name"),
        (Self::Kind, "kind"),
        (Self::Newest, "newest"),
        (Self::Size, "size"),
    ];

    pub fn of(name: &str) -> Self {
        let found = Self::ALL.iter().find(|(_, known)| *known == name);
        found.map_or(Self::Name, |(sort, _)| *sort)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Folder,
    Prefab,
    Model,
    Picture,
    Sound,
    Other,
}

pub const KINDS: [(Kind, Icon, &str); 4] = [
    (Kind::Prefab, Icon::Keep, "prefab"),
    (Kind::Model, Icon::Box, "model"),
    (Kind::Picture, Icon::Picture, "picture"),
    (Kind::Sound, Icon::Sound, "sound"),
];

#[derive(Clone, PartialEq, Debug)]
pub enum Shelf {
    Sort(&'static str),
    Turn,
    List(bool),
    Ends,
    Only(Option<Kind>),
}

#[derive(Clone, Copy, Debug)]
pub struct Fact {
    pub size: u64,
    pub time: SystemTime,
}

pub struct Mark {
    pub name: String,
    pub kind: Kind,
    pub fact: Option<Fact>,
    pub points: i32,
}

fn chunks(name: &str) -> Vec<(u64, String)> {
    let mut out = vec![(0, String::new())];
    let mut digits = String::new();
    for letter in name.to_lowercase().chars() {
        if letter.is_ascii_digit() {
            digits.push(letter);
            continue;
        }
        if !digits.is_empty() {
            let number = digits.parse().unwrap_or(u64::MAX);
            out.push((number, String::new()));
            digits.clear();
        }
        if let Some(last) = out.last_mut() {
            last.1.push(letter);
        }
    }
    if !digits.is_empty() {
        out.push((digits.parse().unwrap_or(u64::MAX), String::new()));
    }
    out
}

pub fn order(marks: &[Mark], sort: Sort, turned: bool, searching: bool) -> Vec<usize> {
    let mut places: Vec<usize> = (0..marks.len()).collect();
    let names: Vec<_> = marks.iter().map(|mark| chunks(&mark.name)).collect();
    places.sort_by(|a, b| {
        let (one, two) = (&marks[*a], &marks[*b]);
        let folders = (one.kind != Kind::Folder).cmp(&(two.kind != Kind::Folder));
        let time = |mark: &Mark| mark.fact.map(|fact| fact.time);
        let size = |mark: &Mark| mark.fact.map(|fact| fact.size);
        let sort = if one.kind == Kind::Folder && two.kind == Kind::Folder {
            Sort::Name
        } else {
            sort
        };
        let own = match sort {
            Sort::Name if searching => two.points.cmp(&one.points),
            Sort::Name => std::cmp::Ordering::Equal,
            Sort::Kind => one.kind.cmp(&two.kind),
            Sort::Newest => time(two).cmp(&time(one)),
            Sort::Size => size(two).cmp(&size(one)),
        };
        let own = own.then_with(|| names[*a].cmp(&names[*b]));
        folders.then(if turned { own.reverse() } else { own })
    });
    places
}

pub fn weight(size: u64) -> String {
    match size {
        0..1024 => format!("{size} B"),
        1024..1_048_576 => format!("{:.0} KB", size as f64 / 1024.0),
        _ => format!("{:.1} MB", size as f64 / 1_048_576.0),
    }
}

pub fn age(work: &Work, time: SystemTime) -> String {
    let minutes = time.elapsed().map_or(0, |passed| passed.as_secs() / 60);
    let (count, key) = match minutes {
        0 => return work.t("age.now").to_owned(),
        1..60 => (minutes, "age.minutes"),
        60..1440 => (minutes / 60, "age.hours"),
        _ => (minutes / 1440, "age.days"),
    };
    format!("{count} {}", work.t(key))
}

pub fn gather(work: &mut Work, paths: impl Iterator<Item = PathBuf>) {
    let unknown: Vec<_> = paths.filter(|path| !work.facts.contains_key(path)).collect();
    for path in unknown.into_iter().take(LOOKS) {
        let data = std::fs::metadata(&path).ok();
        let fact = data.and_then(|data| {
            let time = data.modified().ok()?;
            Some(Fact {
                size: data.len(),
                time,
            })
        });
        work.facts.insert(path, fact);
    }
}

pub fn fact(work: &Work, path: Option<&Path>) -> Option<Fact> {
    *work.facts.get(path?)?
}

pub fn tools(ui: &mut Ui, work: &mut Work, head: &mut Rect, tab: Tab) {
    let mut act = None;
    let list = work.prefs.list;
    let (icon, key) = if list {
        (Icon::Grid, "shelf.grid")
    } else {
        (Icon::List, "shelf.list")
    };
    if ui.icon_button(
        "shelf-look",
        head.take_right(28.0),
        icon,
        Tone::Quiet,
        work.t(key),
    ) {
        act = Some(Shelf::List(!list));
    }
    if !list && head.w > 420.0 {
        head.take_right(8.0);
        let place = head.take_right(70.0);
        let held = ui.touch(id("shelf-size"), place);
        let line = Rect::new(place.x, place.center()[1] - 1.5, place.w, 3.0);
        ui.draw.fill(line, 1.5, Theme::raised());
        if held.down {
            work.prefs.card = size_at((ui.pointer.at[0] - place.x) / place.w);
        }
        let [middle, y] = place.center();
        ui.draw
            .fill(Rect::new(middle - 1.0, y - 5.0, 2.0, 10.0), 1.0, Theme::raised());
        let spot = [place.x + place.w * part_of(work.prefs.card), y];
        ui.draw
            .dot(spot, 6.0, if held.over { Theme::accent() } else { Theme::soft() });
        ui.tooltip(held, place, work.t("shelf.size"));
    }
    head.take_right(8.0);
    let sort = Sort::of(&work.prefs.sort);
    let own = Sort::ALL.iter().find(|(own, _)| *own == sort);
    let own = own.map_or("name", |(_, name)| *name);
    let icon = if work.prefs.turned { Icon::Up } else { Icon::Down };
    if ui.icon_button(
        "shelf-turn",
        head.take_right(28.0),
        icon,
        Tone::Quiet,
        work.t("shelf.turn"),
    ) {
        act = Some(Shelf::Turn);
    }
    let title = work.word("shelf.by", own);
    let wide = ui.draw.width(&title, Theme::SIZE) + 30.0;
    let place = head.take_right(wide);
    if ui.button("shelf-sort", place, &title, Tone::Plain) {
        let rows = Sort::ALL.map(|(own, name)| {
            let title = work.word("shelf.by", name);
            (title, Act::Shelf(Shelf::Sort(name)), own == sort)
        });
        let mut rows = Vec::from(rows);
        if tab == Tab::Files {
            let title = work.t("set.ends").to_owned();
            rows.push((title, Act::Shelf(Shelf::Ends), work.prefs.ends));
        }
        let place = Rect::new(place.x, place.y, wide.max(190.0), place.h);
        work.menu = Some(Menu::choices(place, rows));
    }
    head.take_right(10.0);
    if tab == Tab::Files && head.w > 260.0 {
        for (kind, icon, name) in KINDS.into_iter().rev() {
            let own = work.only == Some(kind);
            let tone = if own { Tone::Main } else { Tone::Quiet };
            let tip = work.word("shelf.only", name);
            if ui.icon_button(("shelf-only", name), head.take_right(28.0), icon, tone, &tip) {
                act = Some(Shelf::Only((!own).then_some(kind)));
            }
            head.take_right(3.0);
        }
        head.take_right(8.0);
    }
    if let Some(act) = act {
        work.shelf(act);
    }
}

impl Work {
    pub fn shelf(&mut self, shelf: Shelf) {
        match shelf {
            Shelf::Sort(name) => name.clone_into(&mut self.prefs.sort),
            Shelf::Turn => self.prefs.turned = !self.prefs.turned,
            Shelf::Ends => self.prefs.ends = !self.prefs.ends,
            Shelf::List(list) => self.prefs.list = list,
            Shelf::Only(kind) => self.only = kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn mark(name: &str, kind: Kind, size: u64, time: u64) -> Mark {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(time);
        Mark {
            name: name.into(),
            kind,
            fact: Some(Fact { size, time }),
            points: 0,
        }
    }

    #[test]
    fn the_usual_size_is_the_middle_of_the_slider() {
        assert_eq!(
            [size_at(0.0), size_at(0.5), size_at(1.0)],
            [SIZES[0], 1.0, SIZES[1]]
        );
        assert_eq!(part_of(1.0), 0.5);
        for size in [0.6, 0.8, 1.3, 2.0] {
            assert!((size_at(part_of(size)) - size).abs() < 1e-4);
        }
    }

    #[test]
    fn files_are_sorted_as_people_expect() {
        let marks = [
            mark("wall 10", Kind::Picture, 5, 1),
            mark("wall 2", Kind::Picture, 9, 3),
            mark("Zoo", Kind::Folder, 0, 0),
            mark("car", Kind::Model, 7, 2),
        ];
        assert_eq!(order(&marks, Sort::Name, false, false), [2, 3, 1, 0]);
        assert_eq!(order(&marks, Sort::Name, true, false), [2, 0, 1, 3]);
        assert_eq!(order(&marks, Sort::Kind, false, false), [2, 3, 1, 0]);
        assert_eq!(order(&marks, Sort::Newest, false, false), [2, 1, 3, 0]);
        assert_eq!(order(&marks, Sort::Size, false, false), [2, 1, 3, 0]);
        assert_eq!(
            [weight(12), weight(2048), weight(3 << 20)],
            ["12 B", "2 KB", "3.0 MB"]
        );
    }
}
