use crate::dock::Pane;
use crate::drawer::Tab;
use crate::palette::Mode;
use crate::settings::Page;
use crate::signs;
use crate::work::{Act, Bond, Deed, Work};
use thrust_ui::{Icon, Rect, Theme, Typed, Ui, id, with_alpha};

const ROW: f32 = 28.0;
const GAP: f32 = 9.0;

pub struct Item {
    pub title: String,
    pub keys: &'static str,
    pub act: Act,
    pub marked: bool,
}

pub struct Menu {
    pub at: [f32; 2],
    pub width: f32,
    pub groups: Vec<Vec<Item>>,
    chosen: Option<usize>,
}

pub fn item(title: impl Into<String>, keys: &'static str, act: Act) -> Item {
    Item {
        title: title.into(),
        keys,
        act,
        marked: false,
    }
}

const BUFFERS: [&[&str]; 4] = [
    &[""],
    &["light", "shadow", "mirror", "glow"],
    &["color", "normal", "rough", "metal", "shade"],
    &["depth", "place", "uv"],
];

impl Menu {
    pub fn new(at: [f32; 2], width: f32, groups: Vec<Vec<Item>>) -> Self {
        let groups = groups.into_iter().filter(|group| !group.is_empty()).collect();
        Self {
            at,
            width,
            groups,
            chosen: None,
        }
    }

    pub fn choices(rect: Rect, choices: Vec<(String, Act, bool)>) -> Self {
        let items = choices.into_iter().map(|(title, act, marked)| Item {
            marked,
            ..item(title, "", act)
        });
        Self::new([rect.x, rect.bottom() + 3.0], rect.w, vec![items.collect()])
    }

    pub fn picked(mut self) -> Self {
        self.chosen = Some(0);
        self
    }

    fn height(&self) -> f32 {
        let rows: usize = self.groups.iter().map(Vec::len).sum();
        rows as f32 * ROW + self.groups.len().saturating_sub(1) as f32 * GAP + 10.0
    }
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(mut menu) = work.menu.take() else {
        return;
    };
    let (width, height) = (menu.width.max(150.0), menu.height());
    let x = menu.at[0].min(ui.screen.w - width - 6.0).max(6.0);
    let y = menu.at[1].min(ui.screen.h - height - 6.0).max(6.0);
    let place = Rect::new(x, y, width, height);
    let away = (ui.pressed() || ui.right_pressed()) && !place.contains(ui.pointer.at);
    if ui.take(Typed::Escape) || away {
        ui.open_modal(place);
        ui.close_modal();
        return;
    }
    let count: usize = menu.groups.iter().map(Vec::len).sum();
    if ui.take(Typed::Down) {
        menu.chosen = Some(menu.chosen.map_or(0, |chosen| (chosen + 1) % count));
    }
    if ui.take(Typed::Up) {
        menu.chosen = Some(
            menu.chosen
                .map_or(count - 1, |chosen| (chosen + count - 1) % count),
        );
    }
    let enter = ui.take(Typed::Enter);
    ui.open_modal(place);
    ui.draw.shadow(place, 8.0, 14.0);
    ui.draw.fill(place, 8.0, Theme::panel());
    ui.draw.frame(place, 8.0, 1.0, Theme::edge());
    let mut rest = place.inset(5.0, 5.0);
    let mut picked = None;
    let mut index = 0;
    let signed = menu.groups.iter().flatten().any(|item| {
        signs::of_act(&item.act).is_some_and(|icon| icon != Icon::Clock)
            || matches!(item.act, Act::Disk(Deed::Paint(_), _))
    });
    for (number, group) in menu.groups.iter().enumerate() {
        if number > 0 {
            let line = rest.take_top(GAP);
            let middle = Rect::new(line.x + 6.0, line.center()[1], line.w - 12.0, 1.0);
            ui.draw.fill(middle, 0.0, Theme::edge());
        }
        for item in group {
            let row = rest.take_top(ROW);
            let held = ui.touch(id(("menu", index)), row);
            if held.over && ui.movement() != [0.0; 2] {
                menu.chosen = Some(index);
            }
            if menu.chosen == Some(index) {
                ui.draw.fill(row, 5.0, with_alpha(Theme::accent(), 60));
            }
            if held.clicked || (enter && menu.chosen == Some(index)) {
                picked = Some(item.act.clone());
            }
            let mut line = row.inset(9.0, 0.0);
            if item.marked {
                let mark = line.take_right(12.0);
                ui.draw.dot(mark.center(), 3.0, Theme::accent());
            }
            if signed {
                let mark = line.take_left(16.0);
                if let Act::Disk(Deed::Paint(Some(color)), _) = &item.act {
                    ui.draw.dot(mark.center(), 6.0, crate::colors::ink(*color));
                } else if let Some(icon) = signs::of_act(&item.act) {
                    ui.icon(icon, mark.center(), 13.0, Theme::soft());
                }
                line.take_left(9.0);
            }
            let wide = ui.draw.width(item.keys, Theme::SMALL);
            let keys = line.take_right(wide + 1.0);
            ui.draw.label(keys, item.keys, Theme::SMALL, Theme::faint(), 1.0);
            ui.draw.label(line, &item.title, Theme::SIZE, Theme::text(), 0.0);
            index += 1;
        }
    }
    ui.close_modal();
    match picked {
        Some(act) => {
            work.menu_at = menu.at;
            work.act(act);
        }
        None => work.menu = Some(menu),
    }
}

pub fn for_selection(work: &Work, at: [f32; 2]) -> Menu {
    let own = |key: &'static str, keys: &'static str, act: Act| item(work.t(key), keys, act);
    let mut groups = Vec::new();
    if work.selected().is_some() {
        groups.push(vec![
            own("act.focus", "F", Act::Focus),
            own("act.rename", "F2", Act::Rename),
            own("act.duplicate", "Ctrl+D", Act::Duplicate),
            own("act.arrange", "", Act::Arranging),
            own("act.rows", "", Act::Rows),
            own("act.join", "", Act::Join),
            own("act.wire", "", Act::Wire),
            own("act.drop", "End", Act::Drop),
            own("act.copy", "Ctrl+C", Act::Copy),
            if work.is_seen() {
                own("things.hide", "", Act::Hide(true))
            } else {
                own("things.reveal", "", Act::Hide(false))
            },
        ]);
    }
    let mut middle = Vec::new();
    if work.has_copies() {
        middle.push(own("act.paste", "Ctrl+V", Act::Paste));
    }
    if work.selected().is_some() {
        middle.push(own("things.inside", "", Act::Adding(true)));
        middle.push(own("inspector.add", "", Act::Ask(Mode::Part)));
        middle.push(own("make.script", "", Act::Ask(Mode::Script)));
        middle.push(own("act.parent", "", Act::Ask(Mode::Parent)));
        if work.selected().is_some_and(|thing| thing.parent != 0) {
            middle.push(own("act.unparent", "", Act::SetParent(0)));
        }
        middle.push(own(
            "act.key",
            if work.prefs.blender { "I" } else { "" },
            Act::Key,
        ));
        if work.bond_of(work.selection).is_some() {
            groups.push(vec![
                own("bond.open", "", Act::Bond(Bond::Open)),
                Item {
                    marked: work.is_bared(work.selection),
                    ..own("bond.bare", "", Act::Bond(Bond::Bare))
                },
                own("bond.push", "", Act::Bond(Bond::Push)),
                own("bond.pull", "", Act::Bond(Bond::Pull)),
                own("bond.all", "", Act::Bond(Bond::All)),
                own("bond.free", "", Act::Bond(Bond::Free)),
            ]);
        }
        middle.push(own("act.prefab", "", Act::SavePrefab));
    } else {
        middle.push(own("things.add", "", Act::Ask(Mode::Add)));
    }
    groups.push(middle);
    if work.selected().is_some() {
        groups.push(vec![own("act.delete", "Delete", Act::Delete)]);
    }
    Menu::new(at, 250.0, groups)
}

pub fn scenes(work: &Work, at: [f32; 2]) -> Menu {
    let own = work.scenes.iter().map(|name| Item {
        marked: *name == work.scene,
        ..item(name.clone(), "", Act::OpenScene(name.clone()))
    });
    let make = vec![
        item(work.t("make.scene"), "", Act::Ask(Mode::Scene)),
        item(work.t("make.copy"), "", Act::Ask(Mode::SceneCopy)),
        item(work.t("scene.start"), "", Act::StartWith(work.scene.clone())),
    ];
    Menu::new(at, 270.0, vec![own.collect(), make])
}

pub fn views(work: &Work, at: [f32; 2]) -> Menu {
    let own = (0..work.count_views()).map(|index| {
        let title = format!("{} {}", work.t("view"), index + 1);
        item(title, "", Act::GoView(index))
    });
    let mut last = vec![item(work.t("view.keep"), "", Act::KeepView)];
    if work.count_views() > 0 {
        last.push(item(work.t("view.forget"), "", Act::ForgetViews));
    }
    Menu::new(at, 230.0, vec![own.collect(), last])
}

pub fn buffers(work: &Work, at: [f32; 2]) -> Menu {
    let own = |name: &'static str| Item {
        marked: work.buffer == name,
        ..item(buffer_name(work, name), "", Act::Buffer(name))
    };
    let [first, light, surface, more] = BUFFERS;
    let groups = [first, light, surface, more].map(|group| group.iter().copied().map(own).collect());
    Menu::new(at, 230.0, groups.into())
}

pub fn buffer_name(work: &Work, name: &str) -> String {
    let name = if name.is_empty() { "whole" } else { name };
    work.word("buffer", name)
}

pub fn top(work: &Work, index: usize, at: [f32; 2]) -> Menu {
    let own = |key: &'static str, keys: &'static str, act: Act| item(work.t(key), keys, act);
    let marked = |key: &'static str, keys: &'static str, act: Act, marked: bool| Item {
        marked,
        ..item(work.t(key), keys, act)
    };
    let add = |kind: &'static str| item(work.word("add", kind), "", Act::Add(kind));
    let groups = match index {
        0 => vec![
            vec![
                own("set.project", "", Act::Settings(Page::Project)),
                own("set.export", "", Act::Settings(Page::Export)),
                own("set.editor", "Ctrl+,", Act::Settings(Page::Editor)),
            ],
            vec![
                own("act.save", "Ctrl+S", Act::Save),
                own("act.build", "F7", Act::Build),
                if work.bakery.is_busy() {
                    own("act.stop_bake", "", Act::StopBake)
                } else {
                    own("act.bake", "", Act::Bake)
                },
                own("set.render", "", Act::Settings(Page::Render)),
                own("set.keys", "", Act::Settings(Page::Keys)),
                own("set.headset", "", Act::Settings(Page::Headset)),
            ],
            vec![
                own("act.code", "F4", Act::OpenCode),
                own("act.outside", "", Act::OpenOutside),
                own("act.assets", "", Act::OpenAssets),
            ],
            vec![own("act.close", "", Act::Close)],
        ],
        1 => vec![
            if work.flat {
                crate::plane::KINDS.map(add).into()
            } else {
                ["Box", "Ball", "Cylinder", "Cone", "Plane", "text"]
                    .map(add)
                    .into()
            },
            crate::gui::KINDS
                .into_iter()
                .chain(crate::lists::KINDS)
                .map(add)
                .collect(),
            if work.flat {
                Vec::new()
            } else {
                ["land"]
                    .into_iter()
                    .chain(crate::effects::KINDS)
                    .map(add)
                    .collect()
            },
            crate::joints::KINDS.map(add).into(),
            ["person", "car", "lamp", "camera", "sound", "empty"]
                .into_iter()
                .chain(["screen", "bakery", "hands"].into_iter().filter(|_| !work.flat))
                .map(add)
                .collect(),
            vec![
                own("make.script", "", Act::Ask(Mode::Script)),
                own("make.material", "", Act::Ask(Mode::Material)),
                own("make.shader", "", Act::Ask(Mode::Shader)),
                own("make.rules", "", Act::Ask(Mode::Rules)),
                own("make.mind", "", Act::Ask(Mode::Mind)),
                own("make.scene", "", Act::Ask(Mode::Scene)),
                own("act.prefab", "", Act::SavePrefab),
            ],
        ],
        2 => vec![
            vec![
                own("act.undo", "Ctrl+Z", Act::Undo),
                own("act.redo", "Ctrl+Y", Act::Redo),
                own("drawer.history", "", Act::Open(Tab::History)),
                own("drawer.versions", "", Act::Open(Tab::Versions)),
            ],
            vec![
                own("act.copy", "Ctrl+C", Act::Copy),
                own("act.paste", "Ctrl+V", Act::Paste),
                own("act.duplicate", "Ctrl+D", Act::Duplicate),
                own("act.arrange", "", Act::Arranging),
                own("act.rows", "", Act::Rows),
                own("act.join", "", Act::Join),
                own("act.wire", "", Act::Wire),
                own("act.drop", "End", Act::Drop),
                own("act.delete", "Delete", Act::Delete),
            ],
            vec![
                own("act.all", "Ctrl+A", Act::SelectAll),
                own("keys", "F1", Act::Keys),
            ],
        ],
        _ => vec![
            vec![
                own("act.focus", "F", Act::Focus),
                own("side.top", "", Act::LookFrom(0.0, -1.55)),
                own("side.front", "", Act::LookFrom(0.0, 0.0)),
                own("side.right", "", Act::LookFrom(std::f32::consts::FRAC_PI_2, 0.0)),
                marked(
                    "act.game",
                    "F6",
                    Act::Game,
                    work.through_game && work.board.is_none(),
                ),
                marked(
                    "board.open",
                    "",
                    Act::Board(crate::board::Craft::Toggle),
                    work.board.is_some(),
                ),
                own("act.camera", "", Act::Camera),
                own("act.here", "Shift+F6", Act::PlayHere),
            ],
            vec![
                marked("set.grid", "", Act::Grid, work.prefs.grid),
                marked("set.snap", "Ctrl+G", Act::Snap, work.prefs.snap),
                marked("buffers", "", Act::Buffers, !work.buffer.is_empty()),
            ],
            vec![
                own("drawer.files", "F9", Act::Open(Tab::Files)),
                own("drawer.library", "", Act::Open(Tab::Library)),
                own("drawer.motion", "", Act::Open(Tab::Motion)),
                own("drawer.history", "", Act::Open(Tab::History)),
                own("drawer.versions", "", Act::Open(Tab::Versions)),
                own("drawer.speed", "", Act::Open(Tab::Speed)),
                own("act.log", "F8", Act::Log),
                own("drawer.shell", "Ctrl+`", Act::OpenShell),
                own("drawer.search", "Ctrl+Shift+F", Act::Search),
            ],
            vec![
                own("pane.things", "", Act::Pane(Pane::Things)),
                own("pane.inspector", "", Act::Pane(Pane::Inspector)),
                own("pane.code", "F4", Act::Pane(Pane::Code)),
                own("pane.usual", "", Act::UsualLayout),
            ],
        ],
    };
    Menu::new(at, 260.0, groups)
}
