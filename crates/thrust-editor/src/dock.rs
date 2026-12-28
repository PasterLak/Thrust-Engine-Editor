use crate::drawer::Tab;
use serde_json::{Value, json};
use thrust_ui::Rect;

pub const STRIP: f32 = 30.0;
const GAP: f32 = 4.0;
const LEAST: [f32; 2] = [140.0, 90.0];
const GRASP: f32 = 120.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    View,
    Things,
    Inspector,
    Code,
    Drawer(Tab),
}

pub const PANES: [(Pane, &str); 13] = [
    (Pane::View, "view"),
    (Pane::Things, "things"),
    (Pane::Inspector, "inspector"),
    (Pane::Code, "code"),
    (Pane::Drawer(Tab::Files), "files"),
    (Pane::Drawer(Tab::Library), "library"),
    (Pane::Drawer(Tab::Motion), "motion"),
    (Pane::Drawer(Tab::History), "history"),
    (Pane::Drawer(Tab::Versions), "versions"),
    (Pane::Drawer(Tab::Speed), "speed"),
    (Pane::Drawer(Tab::Problems), "problems"),
    (Pane::Drawer(Tab::Shell), "shell"),
    (Pane::Drawer(Tab::Search), "search"),
];

const USUAL: [Tab; 4] = [Tab::Files, Tab::Library, Tab::Motion, Tab::Problems];
const RARE: [Tab; 5] = [Tab::History, Tab::Versions, Tab::Speed, Tab::Shell, Tab::Search];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Tab(Pane, usize),
    Side(Pane, Side),
    Edge(Side),
    Float(Rect),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tabs {
    pub panes: Vec<Pane>,
    pub shown: usize,
    pub folded: bool,
}

#[derive(Clone, PartialEq, Debug)]
enum Node {
    Tabs(Tabs),
    Split {
        down: bool,
        share: f32,
        parts: Box<[Node; 2]>,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Float {
    pub tabs: Tabs,
    pub rect: Rect,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Dock {
    root: Node,
    pub floats: Vec<Float>,
    pub wide: Option<Pane>,
}

pub struct Edge {
    pub path: Vec<usize>,
    pub rect: Rect,
    pub down: bool,
    pub room: f32,
    pub share: f32,
}

#[derive(Default)]
pub struct Layout {
    pub groups: Vec<(Rect, Tabs, bool)>,
    pub edges: Vec<Edge>,
}

impl Tabs {
    fn new(panes: &[Pane]) -> Self {
        Self {
            panes: panes.to_vec(),
            shown: 0,
            folded: false,
        }
    }

    pub fn pane(&self) -> Option<Pane> {
        self.panes.get(self.shown).copied()
    }

    fn put(&mut self, pane: Pane, index: usize) {
        self.shown = index.min(self.panes.len());
        self.panes.insert(self.shown, pane);
        self.folded = false;
    }

    fn drop(&mut self, pane: Pane) -> bool {
        let Some(index) = self.panes.iter().position(|own| *own == pane) else {
            return false;
        };
        self.panes.remove(index);
        if index < self.shown || self.shown >= self.panes.len() {
            self.shown = self.shown.saturating_sub(1);
        }
        true
    }

    fn save(&self) -> Value {
        json!({ "panes": self.panes.iter().map(|pane| name(*pane)).collect::<Vec<_>>(), "shown": self.shown, "folded": self.folded })
    }

    fn read(value: &Value, seen: &mut Vec<Pane>) -> Option<Self> {
        let names = value.get("panes")?.as_array()?;
        let mut panes = Vec::new();
        for (pane, _) in names
            .iter()
            .filter_map(|own| PANES.iter().find(|(_, name)| own == name))
        {
            if !seen.contains(pane) {
                seen.push(*pane);
                panes.push(*pane);
            }
        }
        let shown = value.get("shown").and_then(Value::as_u64).unwrap_or(0) as usize;
        let shown = shown.min(panes.len().checked_sub(1)?);
        let folded = value.get("folded").and_then(Value::as_bool).unwrap_or(false);
        Some(Self { panes, shown, folded })
    }
}

pub fn name(pane: Pane) -> &'static str {
    let own = PANES.iter().find(|(known, _)| *known == pane);
    own.map_or("", |(_, name)| name)
}

impl Node {
    fn split(down: bool, share: f32, first: Self, second: Self) -> Self {
        Self::Split {
            down,
            share,
            parts: Box::new([first, second]),
        }
    }

    fn beside(self, side: Side, pane: Pane, share: f32) -> Self {
        let fresh = Self::Tabs(Tabs::new(&[pane]));
        let down = matches!(side, Side::Up | Side::Down);
        match side {
            Side::Left | Side::Up => Self::split(down, share, fresh, self),
            Side::Right | Side::Down => Self::split(down, 1.0 - share, self, fresh),
        }
    }

    fn tabs(&mut self, pane: Pane) -> Option<&mut Tabs> {
        match self {
            Self::Tabs(tabs) => tabs.panes.contains(&pane).then_some(tabs),
            Self::Split { parts, .. } => {
                let [first, second] = &mut **parts;
                first.tabs(pane).or_else(|| second.tabs(pane))
            }
        }
    }

    fn holder(&mut self, pane: Pane) -> Option<&mut Self> {
        if let Self::Tabs(tabs) = self {
            return if tabs.panes.contains(&pane) {
                Some(self)
            } else {
                None
            };
        }
        let Self::Split { parts, .. } = self else {
            return None;
        };
        let [first, second] = &mut **parts;
        first.holder(pane).or_else(|| second.holder(pane))
    }

    fn without(self, pane: Pane) -> Option<Self> {
        match self {
            Self::Tabs(mut tabs) => {
                tabs.drop(pane);
                (!tabs.panes.is_empty()).then_some(Self::Tabs(tabs))
            }
            Self::Split { down, share, parts } => {
                let [first, second] = *parts;
                match (first.without(pane), second.without(pane)) {
                    (Some(first), Some(second)) => Some(Self::split(down, share, first, second)),
                    (first, second) => first.or(second),
                }
            }
        }
    }

    fn is_folded(&self) -> bool {
        match self {
            Self::Tabs(tabs) => tabs.folded,
            Self::Split { .. } => false,
        }
    }

    fn least(&self, down: bool) -> f32 {
        match self {
            Self::Tabs(tabs) if down && tabs.folded => STRIP,
            Self::Tabs(tabs) if !down => match tabs.pane() {
                Some(Pane::View) => 220.0,
                Some(Pane::Code) => 280.0,
                _ => LEAST[0],
            },
            Self::Tabs(_) => LEAST[1],
            Self::Split { down: own, parts, .. } => {
                let [one, two] = [0, 1].map(|index| parts[index].least(down));
                if *own == down {
                    one + GAP + two
                } else {
                    one.max(two)
                }
            }
        }
    }

    fn settle(&mut self, may_fold: bool) {
        match self {
            Self::Tabs(tabs) => tabs.folded &= may_fold,
            Self::Split { down, parts, .. } => parts.iter_mut().for_each(|part| part.settle(*down)),
        }
    }

    fn lay(&self, rect: Rect, path: &mut Vec<usize>, may_fold: bool, out: &mut Layout) {
        let (down, share, parts) = match self {
            Self::Tabs(tabs) => {
                let mut tabs = tabs.clone();
                tabs.folded &= may_fold;
                out.groups.push((rect, tabs, may_fold));
                return;
            }
            Self::Split { down, share, parts } => (*down, *share, parts),
        };
        let room = (if down { rect.h } else { rect.w }) - GAP;
        let least = [0, 1].map(|index| parts[index].least(down));
        let squeeze = (room / (least[0] + least[1])).min(1.0);
        let least = least.map(|least| least * squeeze);
        let folded = [down && parts[0].is_folded(), down && parts[1].is_folded()];
        let first = match folded {
            [_, true] => room - STRIP,
            [true, false] => STRIP,
            _ => (room * share).min(room - least[1]).max(least[0]),
        };
        let mut rest = rect;
        let [one, edge] = if down {
            [first, GAP].map(|room| rest.take_top(room))
        } else {
            [first, GAP].map(|room| rest.take_left(room))
        };
        if folded == [false; 2] {
            out.edges.push(Edge {
                path: path.clone(),
                rect: edge,
                down,
                share: first / room.max(1.0),
                room,
            });
        }
        for (index, place) in [one, rest].into_iter().enumerate() {
            path.push(index);
            parts[index].lay(place, path, down, out);
            path.pop();
        }
    }

    fn save(&self) -> Value {
        match self {
            Self::Tabs(tabs) => tabs.save(),
            Self::Split { down, share, parts } => {
                json!({ "down": down, "share": share, "parts": [parts[0].save(), parts[1].save()] })
            }
        }
    }

    fn read(value: &Value, seen: &mut Vec<Pane>, depth: usize) -> Option<Self> {
        let Some(parts) = value.get("parts").and_then(Value::as_array) else {
            return Tabs::read(value, seen).map(Self::Tabs);
        };
        if depth > 16 {
            return None;
        }
        let first = parts.first().and_then(|part| Self::read(part, seen, depth + 1));
        let second = parts.get(1).and_then(|part| Self::read(part, seen, depth + 1));
        let share = value.get("share").and_then(Value::as_f64).unwrap_or(0.5) as f32;
        match (first, second) {
            (Some(first), Some(second)) => {
                let down = value.get("down").and_then(Value::as_bool).unwrap_or(false);
                Some(Self::split(down, share.clamp(0.02, 0.98), first, second))
            }
            (first, second) => first.or(second),
        }
    }
}

pub fn within(area: Rect, rect: Rect) -> Rect {
    let x = rect.x.min(area.right() - GRASP).max(area.x + GRASP - rect.w);
    let y = rect.y.min(area.bottom() - STRIP).max(area.y);
    Rect::new(x, y, rect.w, rect.h)
}

impl Default for Dock {
    fn default() -> Self {
        let drawers = USUAL.map(Pane::Drawer);
        let tabs = |pane| Node::Tabs(Tabs::new(&[pane]));
        let top = Node::split(false, 0.22, tabs(Pane::Things), tabs(Pane::View));
        let left = Node::split(true, 0.72, top, Node::Tabs(Tabs::new(&drawers)));
        Self {
            root: Node::split(false, 0.8, left, tabs(Pane::Inspector)),
            floats: Vec::new(),
            wide: None,
        }
    }
}

impl Dock {
    pub fn read(value: Option<&Value>) -> Self {
        let mut seen = Vec::new();
        let root = value.and_then(|value| Node::read(value.get("root")?, &mut seen, 0));
        let Some(root) = root else { return Self::default() };
        let floats = value.and_then(|value| value.get("floats")?.as_array());
        let floats = floats.into_iter().flatten().filter_map(|float| {
            let [x, y, w, h] = thrust_wire::numbers::<4>(float.get("rect"))?;
            Some(Float {
                tabs: Tabs::read(float.get("tabs")?, &mut seen)?,
                rect: Rect::new(x, y, w, h),
            })
        });
        let mut root = root;
        root.settle(false);
        let mut dock = Self {
            root,
            floats: floats.collect(),
            wide: None,
        };
        if !dock.has(Pane::View) {
            dock.root = dock.root.beside(Side::Right, Pane::View, 0.6);
        }
        if value.is_some_and(|value| value.to_string().contains("\"scripts\"")) {
            RARE.iter().for_each(|tab| dock.remove(Pane::Drawer(*tab)));
        }
        dock
    }

    pub fn save(&self) -> Value {
        let float = |float: &Float| {
            let Rect { x, y, w, h } = float.rect;
            json!({ "tabs": float.tabs.save(), "rect": [x, y, w, h] })
        };
        json!({ "root": self.root.save(), "floats": self.floats.iter().map(float).collect::<Vec<_>>() })
    }

    pub fn tabs(&mut self, pane: Pane) -> Option<&mut Tabs> {
        let floats = self.floats.iter_mut().map(|float| &mut float.tabs);
        let mut floats = floats.filter(|tabs| tabs.panes.contains(&pane));
        self.root.tabs(pane).or_else(|| floats.next())
    }

    pub fn has(&mut self, pane: Pane) -> bool {
        self.tabs(pane).is_some()
    }

    pub fn is_shown(&mut self, pane: Pane) -> bool {
        self.wide.is_none_or(|wide| wide == pane)
            && self
                .tabs(pane)
                .is_some_and(|tabs| tabs.pane() == Some(pane) && !tabs.folded)
    }

    pub fn layout(&self, rect: Rect) -> Layout {
        let mut out = Layout::default();
        self.root.lay(rect, &mut Vec::new(), false, &mut out);
        out
    }

    pub fn resize(&mut self, path: &[usize], wanted: f32) {
        let mut node = &mut self.root;
        for index in path {
            let Node::Split { parts, .. } = node else { return };
            node = &mut parts[*index];
        }
        if let Node::Split { share, .. } = node {
            *share = wanted.clamp(0.02, 0.98);
        }
    }

    pub fn remove(&mut self, pane: Pane) {
        if self.wide == Some(pane) {
            self.wide = None;
        }
        for float in &mut self.floats {
            float.tabs.drop(pane);
        }
        self.floats.retain(|float| !float.tabs.panes.is_empty());
        let root = std::mem::replace(&mut self.root, Node::Tabs(Tabs::new(&[])));
        self.root = root.without(pane).unwrap_or_else(|| Node::Tabs(Tabs::new(&[])));
        self.root.settle(false);
    }

    pub fn send(&mut self, pane: Pane, target: Target) {
        let alone = |dock: &mut Self| dock.tabs(pane).is_some_and(|tabs| tabs.panes.len() == 1);
        let mut target = target;
        if let Target::Tab(anchor, index) = &mut target
            && let Some(tabs) = self.tabs(*anchor)
            && let Some(own) = tabs.panes.iter().position(|known| *known == pane)
        {
            *index -= usize::from(own < *index);
        }
        if let Target::Tab(anchor, _) | Target::Side(anchor, _) = &mut target
            && *anchor == pane
        {
            if alone(self) {
                return;
            }
            let near = self
                .tabs(pane)
                .and_then(|tabs| tabs.panes.iter().find(|own| **own != pane).copied());
            *anchor = near.unwrap_or(Pane::View);
        }
        let docked = self.root.tabs(pane).is_some_and(|tabs| tabs.panes.len() == 1);
        if docked && matches!(self.root, Node::Tabs(_)) {
            return;
        }
        self.remove(pane);
        match target {
            Target::Tab(anchor, index) => {
                if let Some(tabs) = self.tabs(anchor) {
                    tabs.put(pane, index);
                }
            }
            Target::Side(anchor, side) => {
                if let Some(holder) = self.root.holder(anchor) {
                    let own = std::mem::replace(holder, Node::Tabs(Tabs::new(&[])));
                    *holder = own.beside(side, pane, 0.5);
                } else if let Some(tabs) = self.tabs(anchor) {
                    let last = tabs.panes.len();
                    tabs.put(pane, last);
                }
            }
            Target::Edge(side) => {
                let own = std::mem::replace(&mut self.root, Node::Tabs(Tabs::new(&[])));
                self.root = own.beside(side, pane, 0.25);
            }
            Target::Float(rect) => self.floats.push(Float {
                tabs: Tabs::new(&[pane]),
                rect,
            }),
        }
        self.root.settle(false);
    }

    pub fn reveal(&mut self, pane: Pane) {
        if self.wide.is_some_and(|wide| wide != pane) {
            self.wide = None;
        }
        if !self.has(pane) {
            let near = PANES.iter().map(|(near, _)| *near);
            let near = near.filter(|near| matches!((near, pane), (Pane::Drawer(_), Pane::Drawer(_))));
            let near = near.collect::<Vec<_>>().into_iter().find(|near| self.has(*near));
            let target = match (near, pane) {
                (Some(near), _) => Target::Tab(near, usize::MAX),
                (None, Pane::Drawer(_)) => Target::Side(Pane::View, Side::Down),
                (None, Pane::Things) => Target::Edge(Side::Left),
                (None, Pane::Inspector) => Target::Edge(Side::Right),
                (None, _) => Target::Side(Pane::View, Side::Right),
            };
            self.send(pane, target);
        }
        if let Some(tabs) = self.tabs(pane) {
            tabs.folded = false;
            tabs.shown = tabs.panes.iter().position(|own| *own == pane).unwrap_or(0);
        }
        if let Some(index) = self
            .floats
            .iter()
            .position(|float| float.tabs.panes.contains(&pane))
        {
            self.raise(index);
        }
    }

    pub fn toggle(&mut self, pane: Pane) {
        if !self.is_shown(pane) {
            self.reveal(pane);
            return;
        }
        let layout = self.layout(Rect::new(0.0, 0.0, 1600.0, 900.0));
        let docked = layout
            .groups
            .iter()
            .find(|(_, tabs, _)| tabs.panes.contains(&pane));
        let foldable = docked.is_none_or(|(.., foldable)| *foldable);
        match self.tabs(pane) {
            Some(tabs) if foldable => tabs.folded = true,
            _ => self.remove(pane),
        }
    }

    pub fn raise(&mut self, index: usize) {
        let float = self.floats.remove(index);
        self.floats.push(float);
    }
}

#[cfg(test)]
mod tests;
