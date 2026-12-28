use crate::dock::Pane;
use crate::drawer::{Room, Tab};
use crate::library::Cargo;
use crate::limbs::Limb;
use crate::menu::{Item, Menu, item};
use crate::palette::{Mode, is_picture};
use crate::tongue::Tongue;
use crate::work::{Act, Aim, Deed, Spot, Work};

const WIDTH: f32 = 270.0;

type Groups = Vec<Vec<Item>>;

const PAINTS: [(&str, [f32; 3]); 8] = [
    ("paint.red", [0.9, 0.3, 0.27]),
    ("paint.orange", [0.95, 0.55, 0.2]),
    ("paint.yellow", [0.95, 0.8, 0.3]),
    ("paint.green", [0.4, 0.75, 0.35]),
    ("paint.teal", [0.25, 0.72, 0.72]),
    ("paint.blue", [0.33, 0.55, 0.95]),
    ("paint.violet", [0.62, 0.45, 0.92]),
    ("paint.pink", [0.92, 0.48, 0.7]),
];

fn care(work: &Work, spot: &Spot) -> Groups {
    let own = |key: &'static str, deed: Deed| item(work.t(key), "", Act::Disk(deed, spot.clone()));
    let mut first = vec![item(work.t("act.rename"), "", Act::Ask(Mode::Name(spot.clone())))];
    if !matches!(spot, Spot::Script(_)) {
        first.push(own("act.duplicate", Deed::Twin));
    }
    first.push(own("act.delete", Deed::Delete));
    if matches!(spot, Spot::Asset(path) if work.is_folder(path)) {
        first.push(own("folder.color", Deed::Palette));
    }
    let mut last = vec![own("folder.path", Deed::CopyPath)];
    if matches!(spot, Spot::Script(_)) || matches!(spot, Spot::Asset(path) if !work.is_folder(path)) {
        last.push(own("folder.outside", Deed::Outside));
    }
    last.push(own("folder.show", Deed::Show));
    vec![first, last]
}

fn fresh(work: &Work, folder: &str) -> Item {
    let folder = if Room::of(folder).is_some() { "" } else { folder };
    item(work.t("file.new"), "", Act::Ask(Mode::Fresh(folder.to_owned())))
}

fn uses(work: &Work, act: &Act, cargo: Option<&Cargo>) -> Vec<Item> {
    let own = |key: &'static str, act: Act| item(work.t(key), "", act);
    match (act, cargo) {
        (Act::Enter(folder), _) => vec![
            own("folder.open", act.clone()),
            own("folder.new", Act::Ask(Mode::Folder(folder.clone()))),
            fresh(work, folder),
            own("block.new", Act::NewBlock),
        ],
        (Act::OpenScene(name), _) => vec![
            own("folder.open", act.clone()),
            own("scene.start", Act::StartWith(name.clone())),
        ],
        (Act::EditMaterial(name), _) => vec![
            own("material.edit", act.clone()),
            own("folder.use", Act::Put(Cargo::Material(name.clone()))),
        ],
        (Act::OpenFile(path, _), cargo) => {
            let mut items = vec![own("folder.open", act.clone())];
            let turn = match Tongue::of(path) {
                _ if thrust_play_build::blocks::packs::is_pack(path) => None,
                Tongue::Lua => Some("turn.blocks"),
                Tongue::Blocks => Some("turn.lua"),
                _ => None,
            };
            items.extend(turn.map(|key| own(key, Act::Turn(path.clone()))));
            items.extend(cargo.map(|cargo| own("folder.use", Act::Put(cargo.clone()))));
            items
        }
        (_, Some(Cargo::Library(index))) => vec![
            own("folder.put", act.clone()),
            own("folder.bring", Act::Fetch(Cargo::Library(*index), Aim::Nowhere)),
        ],
        (_, Some(Cargo::Texture(path))) if is_picture(path) => vec![
            own(if work.flat { "folder.put" } else { "folder.use" }, act.clone()),
            own("folder.material", Act::MaterialFrom(path.clone())),
        ],
        (_, Some(Cargo::Sky(_))) => vec![own("folder.use", act.clone())],
        _ => vec![own("folder.put", act.clone())],
    }
}

pub fn paints(work: &Work, spot: &Spot) -> Menu {
    let own = |key: &'static str, deed: Deed| item(work.t(key), "", Act::Disk(deed, spot.clone()));
    let known = match spot {
        Spot::Asset(path) => work.folder_color(path),
        _ => None,
    };
    let ready = PAINTS.iter().map(|(key, color)| Item {
        marked: known == Some(*color),
        ..own(key, Deed::Paint(Some(*color)))
    });
    let last = vec![
        own("folder.color.own", Deed::Mix),
        own("folder.color.none", Deed::Paint(None)),
    ];
    Menu::new(work.menu_at, 190.0, vec![ready.collect(), last])
}

pub fn card(work: &Work, at: [f32; 2], act: &Act, cargo: Option<&Cargo>, spot: Option<&Spot>) -> Menu {
    let mut groups = vec![uses(work, act, cargo)];
    if let Some(Cargo::Texture(path) | Cargo::Model(path)) = cargo
        && matches!(spot, Some(Spot::Asset(_)))
    {
        let title = work.t("set.import.open");
        groups[0].push(item(title, "", Act::Import(path.clone())));
    }
    groups.extend(spot.into_iter().flat_map(|spot| care(work, spot)));
    Menu::new(at, WIDTH, groups)
}

fn of_tab(work: &Work, tab: Tab) -> Groups {
    let own = |key: &'static str, act: Act| item(work.t(key), "", act);
    let scene = || own("make.scene", Act::Ask(Mode::Scene));
    let material = || own("make.material", Act::Ask(Mode::Material));
    let script = || own("make.script", Act::Ask(Mode::Script));
    let root = &work.project.root;
    let show = |path: std::path::PathBuf| vec![own("folder.show", Act::Reveal(path))];
    let back = work.binned.last().map(|(path, _)| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        item(format!("{}: {name}", work.t("folder.back")), "", Act::Restore)
    });
    let back: Vec<_> = back.into_iter().collect();
    match tab {
        Tab::Files if let Some(room) = Room::of(&work.folder) => match room {
            Room::Scenes => vec![
                vec![
                    scene(),
                    own("make.copy", Act::Ask(Mode::SceneCopy)),
                    fresh(work, ""),
                ],
                back,
                show(root.join("scenes")),
            ],
            Room::Materials => vec![
                vec![material(), fresh(work, "")],
                back,
                show(root.join("materials")),
            ],
            Room::Scripts => vec![
                vec![
                    script(),
                    own("make.shader", Act::Ask(Mode::Shader)),
                    own("make.rules", Act::Ask(Mode::Rules)),
                    own("make.mind", Act::Ask(Mode::Mind)),
                    fresh(work, ""),
                ],
                vec![own("act.build", Act::Build), own("act.outside", Act::OpenOutside)],
                back,
                show(root.join("scripts")),
            ],
        },
        Tab::Files => vec![
            vec![
                own("folder.new", Act::Ask(Mode::Folder(work.folder.clone()))),
                fresh(work, &work.folder),
            ],
            vec![
                scene(),
                script(),
                material(),
                own("make.shader", Act::Ask(Mode::Shader)),
                own("make.rules", Act::Ask(Mode::Rules)),
                own("make.mind", Act::Ask(Mode::Mind)),
            ],
            back,
            show(root.join("assets").join(&work.folder)),
        ],
        Tab::Library => vec![show(work.library.folder.clone())],
        Tab::Speed | Tab::Search => Vec::new(),
        Tab::Shell => vec![vec![own("shell.new", Act::Shell(crate::shell::Deed::Fresh))]],
        Tab::Versions => vec![vec![own(
            "versions.refresh",
            Act::Versions(crate::versions::Deed::Look),
        )]],
        Tab::Motion => vec![vec![own("act.key", Act::Key), own("act.unkey", Act::Unkey)]],
        Tab::History => vec![vec![own("act.undo", Act::Undo), own("act.redo", Act::Redo)]],
        Tab::Problems => vec![vec![
            own("log.copy", Act::CopyLog),
            own("log.clear", Act::ClearLog),
        ]],
    }
}

pub fn ground(work: &Work, at: [f32; 2], tab: Tab) -> Menu {
    Menu::new(at, WIDTH, of_tab(work, tab))
}

fn add(work: &Work, kind: &'static str, inside: bool) -> Item {
    let act = if inside {
        Act::AddInside(kind)
    } else {
        Act::Add(kind)
    };
    item(work.word("add", kind), "", act)
}

fn solids(work: &Work) -> &'static [&'static str] {
    if work.flat {
        &crate::plane::KINDS
    } else {
        &crate::palette::SHAPES
    }
}

pub fn adding(work: &Work, at: [f32; 2], inside: bool) -> Menu {
    let all = |kinds: &[&'static str]| kinds.iter().map(|kind| add(work, kind, inside)).collect();
    let mut groups: Groups = vec![all(&["empty"]), all(solids(work))];
    groups.push(all(&["lamp", "camera", "sound", "sparks"]));
    if !work.flat {
        groups.push(all(&crate::effects::KINDS));
    }
    if !inside {
        groups.push(all(&["person", "car", "text", "button"]));
        groups.push(vec![item(work.t("things.more"), "", Act::Ask(Mode::Add))]);
    }
    Menu::new(at, 220.0, groups)
}

pub fn things(work: &Work, at: [f32; 2]) -> Menu {
    let own = |key: &'static str, keys: &'static str, act: Act| item(work.t(key), keys, act);
    let solid = if work.flat { "Square" } else { "Box" };
    let quick = ["empty", solid, "person", "lamp", "camera"]
        .into_iter()
        .map(|kind| Item {
            title: format!("{}: {}", work.t("things.new"), work.word("add", kind)),
            ..add(work, kind, false)
        });
    let quick = quick
        .chain([own("things.other", "", Act::Adding(false))])
        .collect();
    let mut held = Vec::new();
    if work.has_copies() {
        held.push(own("act.paste", "Ctrl+V", Act::Paste));
    }
    held.push(own("act.all", "Ctrl+A", Act::SelectAll));
    let folds = vec![
        own("things.open", "", Act::FoldAll(false)),
        own("things.fold", "", Act::FoldAll(true)),
    ];
    Menu::new(at, WIDTH, vec![quick, held, folds])
}

pub fn game(work: &Work, at: [f32; 2]) -> Menu {
    let own = |key: &'static str, keys: &'static str, act: Act| item(work.t(key), keys, act);
    let play = if work.playing { "act.pause" } else { "act.play" };
    let mut first = vec![own(play, "F5", Act::Play), own("act.step", "F10", Act::Step)];
    if work.running {
        first.push(own("act.stop", "Shift+F5", Act::Stop));
    } else {
        first.push(own("act.here", "Shift+F6", Act::PlayHere));
    }
    let views = vec![
        Item {
            marked: work.through_game,
            ..own("act.game", "F6", Act::Game)
        },
        Item {
            marked: work.is_board(),
            ..own("board.open", "", Act::Board(crate::board::Craft::Toggle))
        },
    ];
    let last = vec![
        own("drawer.speed", "", Act::Open(Tab::Speed)),
        own("act.restart", "", Act::Restart),
    ];
    Menu::new(at, WIDTH, vec![first, views, last])
}

pub fn status(work: &Work, at: [f32; 2]) -> Menu {
    let own = |key: &'static str, act: Act| item(work.t(key), "", act);
    let build = if work.building.job.is_some() {
        own("act.stop.build", Act::StopBuild)
    } else {
        own("act.build", Act::Build)
    };
    let last = vec![own("log.copy", Act::CopyLog), own("log.clear", Act::ClearLog)];
    Menu::new(
        at,
        WIDTH,
        vec![
            vec![own("act.log", Act::Log)],
            vec![build, own("act.restart", Act::Restart)],
            last,
        ],
    )
}

pub fn part(work: &Work, at: [f32; 2], name: &str, removable: bool) -> Menu {
    let own = |key: &'static str, act: Act| item(work.t(key), "", act);
    let mut rows = Vec::new();
    if let Some(path) = work.script_of(name) {
        rows.push(own("inspector.script", Act::OpenFile(path, 1)));
    }
    if removable {
        rows.push(own("inspector.remove", Act::RemovePart(name.to_owned())));
    }
    let limb = |key: &'static str, limb: Limb| own(key, Act::Limb(limb));
    let mut hold = Vec::new();
    if removable {
        hold.push(limb("limb.copy", Limb::Copy(name.to_owned())));
    }
    if let Some((part, _)) = work.limb.as_ref().filter(|_| work.selected().is_some()) {
        let title = format!("{}: {}", work.t("limb.paste"), work.word("part", part));
        hold.push(item(title, "", Act::Limb(Limb::Paste)));
    }
    if removable {
        hold.push(limb("limb.up", Limb::Shift(name.to_owned(), true)));
        hold.push(limb("limb.down", Limb::Shift(name.to_owned(), false)));
    }
    let folds = vec![
        limb("limb.close", Limb::FoldAll(true)),
        limb("limb.open", Limb::FoldAll(false)),
    ];
    let add = vec![own("inspector.add", Act::Ask(Mode::Part))];
    let add = if work.selected().is_some() {
        add
    } else {
        Vec::new()
    };
    let folds = if removable { folds } else { Vec::new() };
    Menu::new(at, WIDTH, vec![rows, hold, folds, add])
}

pub fn head(work: &Work, at: [f32; 2], pane: Pane, wide: bool) -> Menu {
    let own = |key: &'static str, act: Act| item(work.t(key), "", act);
    let mut groups = match pane {
        Pane::Drawer(tab) => of_tab(work, tab),
        Pane::Things => vec![
            vec![own("things.add", Act::Ask(Mode::Add))],
            vec![
                own("things.open", Act::FoldAll(false)),
                own("things.fold", Act::FoldAll(true)),
            ],
        ],
        Pane::Code => vec![vec![
            own("make.script", Act::Ask(Mode::Script)),
            own("act.outside", Act::OpenOutside),
        ]],
        _ => Vec::new(),
    };
    let mut last = vec![Item {
        marked: wide,
        ..own("desk.wide", Act::Widen(pane))
    }];
    if pane != Pane::View {
        last.push(own("pane.close", Act::Shut(pane)));
    }
    last.push(own("pane.usual", Act::UsualLayout));
    groups.push(last);
    Menu::new(at, WIDTH, groups)
}
