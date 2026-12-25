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
