use super::graph::{Graph, Wire};
use super::kinds::{Group, Kind, Type};
use super::view::{End, choice, ink_of, shown, title};
use crate::words::{Language, find};
use thrust_ui::{Color, Icon, Rect, Theme, Typed, Ui, id, with_alpha};

const LONG: f32 = 300.0;
const LINE: f32 = 27.0;
const MOST: usize = 12;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want {
    Add([f32; 2]),
    Wired([f32; 2], End),
    Between([f32; 2], Wire),
    Pick(u32),
    Node(u32),
    Wire(Wire),
    Frame(usize),
    Ground([f32; 2]),
    Rename(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    Find,
    Duplicate,
    Copy,
    Cut,
    Paste,
    Delete,
    Dissolve,
    Off,
    Fold,
    Watch,
    Usual,
    Setting,
    Above,
    All,
    Frame,
    Arrange,
    Home,
    Unlink,
    Between,
    Rename,
    Paint,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Answer {
    Kind(&'static Kind, usize),
    Choice(usize),
    Deed(Deed),
    Text(String),
}

struct Row {
    title: String,
    also: String,
    note: String,
    ink: Option<Color>,
    icon: Option<Icon>,
    answer: Answer,
}

pub struct Finder {
    pub want: Want,
    at: [f32; 2],
    rows: Vec<Row>,
    typed: bool,
    fresh: bool,
    chosen: usize,
    text: String,
}

impl Deed {
    fn sign(self) -> (&'static str, Icon, &'static str) {
        match self {
            Self::Find => ("shades.add", Icon::Plus, "A"),
            Self::Duplicate => ("act.duplicate", Icon::Twin, "Ctrl+D"),
            Self::Copy => ("act.copy", Icon::Copy, "Ctrl+C"),
            Self::Cut => ("bench.cut", Icon::Cut, "Ctrl+X"),
            Self::Paste => ("act.paste", Icon::Paste, "Ctrl+V"),
            Self::Delete => ("act.delete", Icon::Trash, "Delete"),
            Self::Dissolve => ("shades.dissolve", Icon::Cut, "Shift+Delete"),
            Self::Off => ("shades.off", Icon::Pause, "M"),
            Self::Fold => ("nodes.fold", Icon::Up, "H"),
            Self::Watch => ("shades.watch", Icon::Eye, "V"),
            Self::Usual => ("shades.usual", Icon::Undo, ""),
            Self::Setting => ("shades.setting", Icon::Rows, "S"),
            Self::Above => ("shades.above", Icon::Left, "L"),
            Self::All => ("nodes.all", Icon::Rows, "Ctrl+A"),
            Self::Frame => ("nodes.frame", Icon::Plus, "C"),
            Self::Arrange => ("nodes.arrange", Icon::Rows, "Q"),
            Self::Home => ("blocks.home", Icon::Target, "F"),
            Self::Unlink => ("nodes.unlink", Icon::Cut, ""),
            Self::Between => ("nodes.between", Icon::Plus, ""),
            Self::Rename => ("act.rename", Icon::Code, ""),
            Self::Paint => ("nodes.paint", Icon::Ball, ""),
        }
    }
}

pub fn fitting_in(kind: &Kind, given: Type) -> Option<usize> {
    let same = kind.ins.iter().position(|input| input.wants.kind() == given);
    same.or(if kind.ins.is_empty() { None } else { Some(0) })
}

pub fn fitting_out(kind: &Kind, wanted: Type) -> Option<usize> {
    let same = kind.outs.iter().position(|out| out.gives == wanted);
    same.or(if kind.outs.is_empty() { None } else { Some(0) })
}

fn kind_rows(language: Language, fits: impl Fn(&Kind) -> bool, likes: impl Fn(&Kind) -> bool) -> Vec<Row> {
    let mut kinds: Vec<_> = shown().filter(|kind| fits(kind)).collect();
    kinds.sort_by_key(|kind| !likes(kind));
    let mut rows = Vec::new();
    let mut inner = Vec::new();
    for kind in kinds {
        let name = title(language, kind);
        let group = Group::ALL
            .iter()
            .find(|(group, _)| *group == kind.group)
            .and_then(|(_, key)| find(language, &format!("shades.{key}")))
            .unwrap_or_default();
        let row = |title: String, also: String, pick: usize| Row {
            title,
            also,
            note: group.to_owned(),
            ink: Some(ink_of(kind.group)),
            icon: None,
            answer: Answer::Kind(kind, pick),
        };
        rows.push(row(name.to_owned(), kind.id.to_owned(), 0));
        for (index, (pick, _)) in kind.picks.iter().enumerate() {
            inner.push(row(
                format!("{name}: {}", choice(language, pick)),
                format!("{} {pick}", kind.id),
                index,
            ));
        }
    }
    rows.append(&mut inner);
    rows
}

impl Finder {
    fn new(at: [f32; 2], want: Want, rows: Vec<Row>, typed: bool) -> Self {
        Self {
            want,
            at,
            rows,
            typed,
            fresh: true,
            chosen: 0,
            text: String::new(),
        }
    }

    pub fn add(at: [f32; 2], want: Want, graph: &Graph, language: Language) -> Self {
        let given = |(id, out): (u32, usize)| graph.node(id).map_or(Type::One, |node| node.gives(out));
        let rows = match want {
            Want::Wired(_, End::Out(id, out)) => {
                let given = given((id, out));
                let likes = |kind: &Kind| kind.ins.iter().any(|input| input.wants.kind() == given);
                kind_rows(language, |kind| !kind.ins.is_empty(), likes)
            }
            Want::Wired(_, End::In(id, input)) => {
                let wanted = graph
                    .node(id)
                    .map_or(Type::One, |node| node.kind.ins[input].wants.kind());
                let likes = |kind: &Kind| kind.outs.iter().any(|out| out.gives == wanted);
                kind_rows(language, |_| true, likes)
            }
            Want::Between(_, wire) => {
                let given = given(wire.from);
                let likes = |kind: &Kind| kind.ins.iter().any(|input| input.wants.kind() == given);
                kind_rows(language, |kind| !kind.ins.is_empty(), likes)
            }
            _ => kind_rows(language, |_| true, |_| true),
        };
        Self::new(at, want, rows, true)
    }

    pub fn picks(at: [f32; 2], id: u32, kind: &'static Kind, language: Language) -> Self {
        let rows = kind.picks.iter().enumerate().map(|(index, (name, _))| Row {
            title: choice(language, name).to_owned(),
            also: (*name).to_owned(),
            note: String::new(),
            ink: None,
            icon: None,
            answer: Answer::Choice(index),
        });
        let rows: Vec<_> = rows.collect();
        let typed = rows.len() > MOST;
        Self::new(at, Want::Pick(id), rows, typed)
    }

    pub fn menu(at: [f32; 2], want: Want, deeds: &[Deed], language: Language) -> Self {
        let rows = deeds.iter().map(|deed| {
            let (key, icon, note) = deed.sign();
            Row {
                title: find(language, key).unwrap_or(key).to_owned(),
                also: String::new(),
                note: note.to_owned(),
                ink: None,
                icon: Some(icon),
                answer: Answer::Deed(*deed),
            }
        });
        Self::new(at, want, rows.collect(), false)
    }

    pub fn words(at: [f32; 2], want: Want, text: &str) -> Self {
        let mut finder = Self::new(at, want, Vec::new(), true);
        text.clone_into(&mut finder.text);
        finder
    }

    pub fn show(mut self, ui: &mut Ui, language: Language) -> (Option<Self>, Option<(Want, Answer)>) {
        let name = "shades-find";
        if std::mem::take(&mut self.fresh) && self.typed {
            ui.focus(name, &self.text);
        }
        let wanted = ui.typed_in(name).unwrap_or_default().to_lowercase();
        let words: Vec<_> = wanted.split_whitespace().collect();
        let short = words.is_empty();
        let asks = self.rows.is_empty();
        let mut found: Vec<usize> = (0..self.rows.len())
            .filter(|index| {
                let row = &self.rows[*index];
                let title = format!("{} {}", row.title.to_lowercase(), row.also);
                let inner = matches!(row.answer, Answer::Kind(kind, _) if row.also != kind.id);
                !(short && inner) && words.iter().all(|word| title.contains(word))
            })
            .collect();
        if !short {
            found.sort_by_key(|index| !self.rows[*index].title.to_lowercase().starts_with(words[0]));
        }
        let field = if self.typed { 34.0 } else { 0.0 };
        let lines = found.len().clamp(usize::from(!asks), MOST);
        let high = field + lines as f32 * LINE + 10.0;
        let place = Rect::new(
            self.at[0].min(ui.screen.right() - LONG - 6.0).max(6.0),
            self.at[1].min(ui.screen.bottom() - high - 6.0).max(6.0),
            LONG,
            high,
        );
        let away = (ui.pressed() || ui.right_pressed()) && !place.contains(ui.pointer.at);
        ui.open_modal(place);
        if ui.take(Typed::Escape) {
            ui.stop_typing();
            ui.close_modal();
            return (None, None);
        }
        ui.draw.shadow(place, 8.0, 14.0);
        ui.draw.fill(place, 8.0, Theme::panel());
        ui.draw.frame(place, 8.0, 1.0, Theme::edge());
        let mut rest = place.inset(5.0, 5.0);
        let count = found.len().max(1);
        for (typed, step) in [(Typed::Down, 1), (Typed::Up, count - 1)] {
            if ui.take(typed) {
                self.chosen = (self.chosen + step) % count;
                let top = self.chosen as f32 * LINE;
                let seen = ui.scrolled("shades-rows");
                let high = lines as f32 * LINE;
                ui.scroll_to(
                    "shades-rows",
                    seen.clamp((top + LINE - high).max(0.0), top.max(0.0)),
                );
            }
        }
        let enter = ui.take(Typed::Enter) || ui.take(Typed::Tab);
        if self.typed {
            let hint = if asks {
                ""
            } else {
                find(language, "blocks.find").unwrap_or_default()
            };
            if ui.live_field(name, rest.take_top(29.0), hint) {
                self.chosen = 0;
                ui.scroll_to("shades-rows", 0.0);
            }
            rest.take_top(5.0);
        }
        if found.is_empty() && !asks {
            let words = find(language, "bench.nothing").unwrap_or_default();
            ui.draw.label(rest, words, Theme::SMALL, Theme::faint(), 0.5);
        }
        let picked = self.list(ui, rest, &found);
        ui.close_modal();
        let picked = picked.or_else(|| {
            let chosen = found.get(self.chosen).copied();
            chosen.filter(|_| enter)
        });
        let answer = match picked {
            Some(index) => Some(self.rows[index].answer.clone()),
            None if asks && (enter || away) => {
                Some(Answer::Text(ui.typed_in(name).unwrap_or_default().to_owned()))
            }
            None => None,
        };
        if answer.is_some() || away || enter {
            if self.typed {
                ui.stop_typing();
            }
            return (None, answer.map(|answer| (self.want, answer)));
        }
        (Some(self), None)
    }

    fn list(&mut self, ui: &mut Ui, rest: Rect, found: &[usize]) -> Option<usize> {
        let offset = ui.scroll("shades-rows", rest, found.len() as f32 * LINE);
        let mut picked = None;
        ui.draw.push_clip(rest);
        for (line, index) in found.iter().enumerate() {
            let row = Rect::new(rest.x, rest.y + line as f32 * LINE - offset, rest.w, LINE);
            if row.bottom() < rest.y || row.y > rest.bottom() {
                continue;
            }
            let held = ui.touch(id(("shades-row", *index)), row);
            if held.over && ui.movement() != [0.0; 2] {
                self.chosen = line;
            }
            if self.chosen == line {
                ui.draw.fill(row, 5.0, with_alpha(Theme::accent(), 60));
            }
            if held.clicked {
                picked = Some(*index);
            }
            let own = &self.rows[*index];
            let mut inner = row.inset(8.0, 0.0);
            if let Some(ink) = own.ink {
                let mark = inner.take_left(14.0);
                ui.draw.fill(mark.middle(12.0, 12.0), 3.0, ink);
                inner.take_left(8.0);
            }
            if let Some(icon) = own.icon {
                let mark = inner.take_left(16.0);
                ui.icon(icon, mark.center(), 13.0, Theme::soft());
                inner.take_left(8.0);
            }
            if !own.note.is_empty() {
                let wide = ui.draw.width(&own.note, 11.0) + 6.0;
                let note = inner.take_right(wide);
                ui.draw.label(note, &own.note, 11.0, Theme::faint(), 1.0);
            }
            ui.draw.label(inner, &own.title, Theme::SIZE, Theme::text(), 0.0);
        }
        ui.draw.pop_clip();
        picked
    }
}
