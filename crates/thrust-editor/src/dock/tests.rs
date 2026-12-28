use super::*;

const FILES: Pane = Pane::Drawer(Tab::Files);

fn count(dock: &Dock) -> usize {
    let layout = dock.layout(Rect::new(0.0, 0.0, 1600.0, 800.0));
    let docked: usize = layout.groups.iter().map(|(_, tabs, _)| tabs.panes.len()).sum();
    docked
        + dock
            .floats
            .iter()
            .map(|float| float.tabs.panes.len())
            .sum::<usize>()
}

#[test]
fn panes_are_never_lost_or_doubled() {
    let mut dock = Dock::default();
    RARE.iter().for_each(|tab| dock.reveal(Pane::Drawer(*tab)));
    assert_eq!(count(&dock), PANES.len() - 1);
    let rect = Rect::new(10.0, 10.0, 300.0, 200.0);
    let targets = [
        Target::Float(rect),
        Target::Tab(Pane::Inspector, 0),
        Target::Side(Pane::View, Side::Up),
        Target::Edge(Side::Down),
        Target::Side(Pane::Things, Side::Left),
    ];
    for target in targets.into_iter().chain(targets) {
        for (pane, _) in PANES.into_iter().filter(|(pane, _)| *pane != Pane::Code) {
            dock.send(pane, target);
            assert_eq!(count(&dock), PANES.len() - 1, "{pane:?} {target:?}");
        }
    }
    assert_eq!(Dock::read(Some(&dock.save())), dock);
}

#[test]
fn groups_fill_the_place_and_fold_to_a_strip() {
    let mut dock = Dock::default();
    let area = Rect::new(0.0, 0.0, 1600.0, 800.0);
    dock.toggle(FILES);
    let layout = dock.layout(area);
    let (rect, tabs, _) = layout
        .groups
        .iter()
        .find(|(_, tabs, _)| tabs.panes.contains(&FILES))
        .unwrap();
    assert!(tabs.folded && rect.h == STRIP && rect.bottom() == 800.0);
    dock.toggle(FILES);
    assert!(dock.is_shown(FILES));
    dock.reveal(Pane::Code);
    assert!(dock.is_shown(Pane::Code) && dock.is_shown(Pane::View));
    dock.toggle(Pane::Inspector);
    let layout = dock.layout(area);
    assert!(
        layout
            .groups
            .iter()
            .all(|(rect, ..)| rect.h > 0.0 && rect.right() <= 1600.0)
    );
}

#[test]
fn a_damaged_layout_becomes_the_usual_one() {
    assert_eq!(Dock::read(Some(&json!({ "root": 5 }))), Dock::default());
    let mut dock = Dock::read(Some(&json!({ "root": { "panes": ["things", "things", "odd"] } })));
    assert!(dock.has(Pane::View) && dock.has(Pane::Things));
    assert_eq!(count(&dock), 2);
}

#[test]
fn a_divider_leaves_room_for_every_pane_beside_it() {
    let mut dock = Dock::default();
    dock.send(Pane::Code, Target::Side(Pane::View, Side::Right));
    let area = Rect::new(0.0, 46.0, 1600.0, 830.0);
    dock.resize(&[], 0.02);
    let layout = dock.layout(area);
    assert!(
        layout
            .groups
            .iter()
            .all(|(rect, ..)| rect.w >= 139.9 && rect.h >= 89.9)
    );
    let edge = layout.edges.iter().find(|edge| edge.path.is_empty()).unwrap();
    assert!(edge.share > 0.2);
    let small = dock.layout(Rect::new(0.0, 0.0, 200.0, 100.0));
    assert!(
        small
            .groups
            .iter()
            .all(|(rect, ..)| rect.w >= 0.0 && rect.h >= 0.0)
    );
}

#[test]
fn a_floating_window_can_always_be_grasped() {
    let area = Rect::new(0.0, 46.0, 1600.0, 830.0);
    for [x, y] in [[-900.0, -80.0], [5000.0, 5000.0], [20.0, 100.0]] {
        let rect = within(area, Rect::new(x, y, 380.0, 320.0));
        assert!(rect.y >= area.y && rect.y + STRIP <= area.bottom());
        assert!(rect.right() >= 120.0 && rect.x <= 1480.0);
    }
    let free = Rect::new(20.0, 100.0, 380.0, 320.0);
    assert_eq!(within(area, free), free);
}

#[test]
fn a_pane_beside_another_never_folds_to_an_empty_column() {
    let area = Rect::new(0.0, 0.0, 1600.0, 800.0);
    let dock = Dock::default();
    let layout = dock.layout(area);
    let foldable = |pane| {
        layout
            .groups
            .iter()
            .any(|(_, tabs, may)| *may && tabs.panes.contains(&pane))
    };
    assert!(!foldable(Pane::Things) && !foldable(Pane::View) && foldable(FILES));
    let mut old = dock.save();
    old["root"]["parts"][0]["parts"][0]["parts"][0]["folded"] = true.into();
    assert!(Dock::read(Some(&old)).is_shown(Pane::Things));
}

#[test]
fn a_layout_with_windows_that_are_gone_is_tidied() {
    let old = json!({ "root": { "panes": ["view", "files", "scenes", "scripts", "history", "library"] } });
    let mut dock = Dock::read(Some(&old));
    assert!(dock.has(FILES) && !dock.has(Pane::Drawer(Tab::History)));
    assert_eq!(count(&dock), 3);
    let kept = json!({ "root": { "panes": ["view", "files", "history"] } });
    assert!(Dock::read(Some(&kept)).has(Pane::Drawer(Tab::History)));
}
