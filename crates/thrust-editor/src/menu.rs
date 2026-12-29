mod nest;

pub use nest::{Item, Menu, item, nested, show};

use crate::dock::Pane;
use crate::drawer::Tab;
use crate::palette::Mode;
use crate::settings::Page;
use crate::work::{Act, Bond, Work};
use thrust_ui::Icon;

const MOST_FOUND: usize = 5;
const LONGEST: usize = 60;
const BUFFERS: [&[&str]; 4] = [
    &[""],
    &["light", "shadow", "mirror", "glow"],
    &["color", "normal", "rough", "metal", "shade"],
    &["depth", "place", "uv"],
];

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
        let inside = crate::making::things(work, true);
        middle.push(nested(work.t("things.inside"), Icon::Plus, inside));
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
                own("act.agents", "", Act::Agents),
                own("act.assets", "", Act::OpenAssets),
            ],
            vec![own("act.close", "", Act::Close)],
        ],
        1 => {
            let mut groups = crate::making::things(work, false);
            groups.push(vec![crate::making::files(work)]);
            groups
        }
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
                own(
                    if work.tries.is_busy() {
                        "act.stop_try"
                    } else {
                        "act.try"
                    },
                    "",
                    Act::Try,
                ),
                own("act.full", "F11", Act::Full),
            ],
            found(work),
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

fn found(work: &Work) -> Vec<Item> {
    let list = work.tries.found.iter().take(MOST_FOUND).enumerate();
    let own = list.map(|(index, own)| {
        let words = thrust_wire::text(own, "text")
            .chars()
            .take(LONGEST)
            .collect::<String>();
        item(
            format!("{}: {words}", work.t("try.again")),
            "",
            Act::Replay(index),
        )
    });
    own.collect()
}
