use super::edits::{Done, add, arm, change, delete, shown, swap, until};
use super::read::{Is, Item, Sheet, Wrong};
use super::tokens::Dialect;

const MIND: &str = "// Who?\nmind guard {\n    // tired\n    when Guard.breath < 5 until Guard.breath > 70 { stand } // why\n    when near(player, 6) { say(\"Stop }\", 1) follow(player, 2) }\n\n    use walker\n    if x == 1 { a } else if y { b } else { c }\n    choose {\n        want 1 { eat }\n        want 2 { }\n    }\n    mood = 2 wait random(2, 6)\n}\n";
const RULES: &str = "% One\neats(fox, 'a.b').\nkin(X, Y) :- parent(P, X), % why\n    not same(X, Y), X != Y.\neats(cow, grass). % so\n";

fn minds(text: &str) -> Sheet {
    Sheet::read(text, Dialect::Minds)
}

fn rules(text: &str) -> Sheet {
    Sheet::read(text, Dialect::Rules)
}

fn kinds(items: &[Item]) -> Vec<Is> {
    let mut found = Vec::new();
    items
        .iter()
        .for_each(|item| item.each(&mut |own| found.push(own.is)));
    found
}

fn wrongs(sheet: &Sheet) -> Vec<Is> {
    let mut found = Vec::new();
    let mut note = |own: &Item| found.extend(own.wrong.is_some().then_some(own.is));
    sheet.items.iter().for_each(|item| item.each(&mut note));
    found
}

fn text(done: Result<Done, &'static str>) -> String {
    done.unwrap().text
}

fn files(folder: &str, end: &str) -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let games = std::fs::read_dir(root).unwrap().flatten();
    let inner = games.filter_map(|game| std::fs::read_dir(game.path().join(folder)).ok());
    let paths = inner.flatten().flatten().map(|file| file.path());
    paths
        .filter(|path| path.extension().is_some_and(|own| own == end))
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            (path.display().to_string(), text)
        })
        .collect()
}

#[test]
fn a_mind_is_read_with_its_places() {
    let sheet = minds(MIND);
    assert!(wrongs(&sheet).is_empty(), "{:?}", sheet.items);
    let own = &sheet.items[0];
    let first: Vec<_> = own.kids.iter().map(|kid| kid.is).collect();
    let wanted = [
        Is::When,
        Is::When,
        Is::Use,
        Is::Fork,
        Is::Choose,
        Is::Deed,
        Is::Wait,
    ];
    assert_eq!(first, wanted);
    assert_eq!(shown(&sheet, &own.kids[0], 1), "Guard.breath > 70");
    assert_eq!(sheet.said(own.kids[1].kids[0].whole), "say(\"Stop }\", 1)");
    assert_eq!(
        kinds(&own.kids[3].kids),
        [Is::If, Is::Deed, Is::ElseIf, Is::Deed, Is::Else, Is::Deed]
    );
    assert_eq!(sheet.said(own.kids[5].whole), "mood = 2");
    assert_eq!(sheet.said(own.kids[6].whole), "wait random(2, 6)");
    assert_eq!(sheet.trail_at_line(4), Some(vec![0, 1]));
    assert_eq!(sheet.trail_at_line(7), Some(vec![0, 3, 0]));
    assert_eq!(sheet.trail_at_line(9), Some(vec![0, 4, 0]));
    assert_eq!(sheet.trail_at_line(5), Some(vec![0]));
}

#[test]
fn rules_are_read_with_their_places() {
    let sheet = rules(RULES);
    assert!(wrongs(&sheet).is_empty(), "{:?}", sheet.items);
    let own = &sheet.items[1];
    assert_eq!(kinds(&own.kids), [Is::Holds, Is::Fails, Is::Compares]);
    let names: Vec<_> = own.kids.iter().map(|kid| sheet.relation(kid)).collect();
    assert_eq!(names, [Some("parent"), Some("same"), None]);
    assert_eq!(sheet.said(own.whole).lines().count(), 2);
    assert_eq!(sheet.relation(own), Some("kin"));
    assert_eq!(sheet.notes_above(sheet.items[0].whole[0]).len(), 1);
}

#[test]
fn laws_are_read_as_blocks() {
    let text = "never open(D), not key_of(D).\nalways warm(X) :- near(X, fire).\nalways won(yes).\nnever.\n";
    let sheet = rules(text);
    assert_eq!(wrongs(&sheet), [], "{:?}", sheet.items);
    let kids: Vec<_> = sheet.items.iter().map(|own| kinds(&own.kids)).collect();
    assert_eq!(kids[0], [Is::Holds, Is::Fails]);
    assert_eq!((kids[1].len(), kids[2].len()), (1, 0));
}

#[test]
fn the_files_of_all_example_games_are_understood() {
    let (all, laws) = (files("minds", "mind"), files("rules", "rules"));
    assert!(all.len() > 5 && laws.len() > 3);
    for (path, text) in all {
        let sheet = minds(&text);
        assert!(wrongs(&sheet).is_empty(), "{path}");
        assert!(!kinds(&sheet.items).contains(&Is::Broken), "{path}");
    }
    for (path, text) in laws {
        assert!(wrongs(&rules(&text)).is_empty(), "{path}");
    }
}

#[test]
fn wrong_text_stays_at_its_node() {
    let sheet =
        minds("mind a {\n  when near( { flee }\n  go(\n  sleep , ;\n  when x flee\n}\nstray\nmind b { nap");
    let root = &sheet.items[0];
    assert!(matches!(&root.kids[0].wrong, Some(Wrong::Told(told)) if !told.contains("line")));
    assert_eq!(sheet.said(root.kids[1].whole), "go(");
    assert_eq!(sheet.said(root.kids[2].whole), "sleep");
    assert_eq!(sheet.said(root.kids[3].whole), ", ;");
    assert_eq!(root.kids[4].wrong, Some(Wrong::Key("visual.wrong.brace")));
    assert_eq!(sheet.items[1].is, Is::Broken);
    assert_eq!(sheet.items[2].wrong, Some(Wrong::Key("visual.wrong.open")));
    let sheet = rules("a(X) :- .\nb(X) :- c(X)\nd(1.\ne(x) :- f(, not g(X), X >= .");
    assert_eq!(sheet.items.len(), 4);
    assert!(sheet.items[..3].iter().any(|own| own.wrong.is_some()));
    assert_eq!(
        sheet.items[0].kids[0].wrong,
        Some(Wrong::Key("visual.wrong.condition"))
    );
    assert_eq!(sheet.items[1].wrong, Some(Wrong::Key("visual.wrong.dot")));
    for text in [
        "{", "}", "mind", "mind a", "\"", "when {", "a :-", ".", ",", "'", ":-", "é ü.", "not", "a(",
    ] {
        minds(text);
        rules(text);
        minds(&format!("mind m {{ {text}"));
        rules(&format!("m(X) :- {text}"));
    }
    minds(&format!("mind m {{ {}", "when x { ".repeat(20_000)));
}

#[test]
fn a_changed_condition_changes_only_its_own_letters() {
    let sheet = minds(MIND);
    let next = text(change(&sheet, &[0, 0], 0, "Guard.breath < 15 "));
    assert_eq!(next, MIND.replace("breath < 5", "breath < 15"));
    let next = text(change(&sheet, &[0, 0], 1, ""));
    assert_eq!(next, MIND.replace(" until Guard.breath > 70", ""));
    let next = text(change(&sheet, &[0, 1, 1], 0, "walk_to(a) sit"));
    assert_eq!(next, MIND.replace("follow(player, 2)", "walk_to(a) sit"));
    let next = change(&sheet, &[0, 1], 0, "near(player,").unwrap();
    assert_eq!(next.text, MIND.replace("near(player, 6)", "near(player,"));
    assert!(minds(&next.text).at(&next.trail).unwrap().wrong.is_some());
    for bad in ["near } mind x {", "a { b }", "x // gone", "\"open", "a until b"] {
        assert!(change(&sheet, &[0, 1], 0, bad).is_err(), "{bad}");
    }
    for bad in ["eat }", "eat // x", "say(\"a", "go("] {
        assert!(change(&sheet, &[0, 1, 0], 0, bad).is_err(), "{bad}");
    }
    assert_eq!(text(change(&sheet, &[0, 1], 0, " ")), MIND);
    let sheet = minds("mind a { when { b } }");
    let next = text(change(&sheet, &[0, 0], 0, "x > 1"));
    assert_eq!(next, "mind a { when x > 1 { b } }");
}

#[test]
fn notes_inside_a_condition_survive() {
    let own = "mind a {\n  when near(b, 2) // close\n    and dark { sit }\n}\n";
    let sheet = minds(own);
    let item = sheet.at(&[0, 0]).unwrap();
    assert_eq!(shown(&sheet, item, 0), "near(b, 2) and dark");
    let next = text(change(&sheet, &[0, 0], 0, "near(b, 3) and dark"));
    assert_eq!(next, own.replace("2)", "3)"));
    let next = text(change(&sheet, &[0, 0], 0, "near(b, 2) and darker"));
    assert_eq!(next, own.replace("dark", "darker"));
    let whole = change(&sheet, &[0, 0], 0, "alone");
    assert_eq!(whole, Err("visual.note.inside"));
}

#[test]
fn branches_are_deleted_and_their_neighbours_stay() {
    let sheet = minds(MIND);
    let when = "    when near(player, 6) { say(\"Stop }\", 1) follow(player, 2) }\n";
    assert_eq!(text(delete(&sheet, &[0, 1])), MIND.replace(when, ""));
    let kept = "    // tired\n    // why\n";
    assert!(text(delete(&sheet, &[0, 0])).contains(kept));
    assert_eq!(
        text(delete(&sheet, &[0, 5])),
        MIND.replace("mood = 2 wait", "wait")
    );
    assert_eq!(
        text(delete(&sheet, &[0, 3, 1])),
        MIND.replace(" else if y { b }", "")
    );
    assert_eq!(
        text(delete(&sheet, &[0, 1, 0])),
        MIND.replace(" say(\"Stop }\", 1)", "")
    );
    let sheet = rules(RULES);
    assert_eq!(
        text(delete(&sheet, &[1, 0])),
        RULES.replace(" parent(P, X), %", " %")
    );
    assert_eq!(text(delete(&sheet, &[1, 2])), RULES.replace(", X != Y", ""));
    assert_eq!(
        text(delete(&sheet, &[1, 1])),
        RULES.replace("not same(X, Y), X", "X")
    );
    let sheet = rules("a(X) :- b(X).");
    assert_eq!(text(delete(&sheet, &[0, 0])), "a(X).");
    assert_eq!(text(delete(&sheet, &[0])), "");
}

#[test]
fn branches_move_with_their_notes_and_back() {
    let sheet = minds(MIND);
    let down = swap(&sheet, &[0, 0], 1).unwrap();
    assert_eq!(down.trail, [0, 1]);
    assert!(
        down.text
            .contains("follow(player, 2) }\n    // tired\n    when Guard.breath")
    );
    assert!(down.text.contains("{ stand } // why\n\n    use walker"));
    assert_eq!(text(swap(&minds(&down.text), &[0, 1], 0)), MIND);
    let arms = text(swap(&sheet, &[0, 3, 0], 1));
    assert_eq!(
        arms,
        MIND.replace("x == 1 { a } else if y { b }", "y { b } else if x == 1 { a }")
    );
    assert!(swap(&sheet, &[0, 3, 1], 2).is_err());
    assert!(swap(&sheet, &[0, 6], 7).is_err());
    let sheet = rules(RULES);
    let moved = text(swap(&sheet, &[0], 2));
    assert!(moved.starts_with("% One\neats(cow, grass). % so\nkin"));
    assert!(moved.ends_with("X != Y.\neats(fox, 'a.b').\n"));
    let moved = text(swap(&sheet, &[1, 0], 1));
    assert!(moved.contains("not same(X, Y), % why\n    parent(P, X), X"));
}

#[test]
fn new_branches_take_the_depth_of_their_neighbours() {
    let sheet = minds(MIND);
    let next = text(add(&sheet, &[0], 1, "when dark { }"));
    assert_eq!(next, MIND.replace("// why\n", "// why\n    when dark { }\n"));
    let next = text(add(&sheet, &[0, 1], 2, "wait 1"));
    assert_eq!(next, MIND.replace("2) }", "2) wait 1 }"));
    let next = text(add(&sheet, &[0, 4, 1], 0, "eat"));
    assert_eq!(next, MIND.replace("want 2 { }", "want 2 { eat }"));
    let next = text(add(&sheet, &[0, 0], 1, "if a { }"));
    let block = "{\n        stand\n        if a { }\n    } // why";
    assert_eq!(next, MIND.replace("{ stand } // why", block));
    let next = text(add(&sheet, &[0], 7, "eat"));
    assert_eq!(next, MIND.replace("6)\n}", "6)\n    eat\n}"));
    let next = text(add(&minds(""), &[], 0, "mind a { }"));
    assert_eq!(next, "mind a { }\n");
    assert!(add(&sheet, &[0], 1, "eat }").is_err());
    let next = text(until(&sheet, &[0, 1], "x > 1"));
    assert_eq!(next, MIND.replace("(player, 6)", "(player, 6) until x > 1"));
    let next = text(arm(&sheet, &[0, 3, 0], Some("z")));
    assert_eq!(next, MIND.replace("{ b }", "{ b } else if z { }"));
    assert!(arm(&sheet, &[0, 3, 0], None).is_err());
    let next = text(arm(&minds("mind a { if x { b } }"), &[0, 0, 0], None));
    assert_eq!(next, "mind a { if x { b } else { } }");
}

#[test]
fn new_rules_and_conditions_find_their_place() {
    let sheet = rules(RULES);
    let next = text(add(&sheet, &[1], 1, "old(X)"));
    assert_eq!(next, RULES.replace("X), % why", "X), old(X), % why"));
    let next = text(add(&sheet, &[1], 3, "old(X)"));
    assert_eq!(next, RULES.replace("X != Y.", "X != Y, old(X)."));
    let next = text(add(&sheet, &[0], 0, "hungry(fox)"));
    assert_eq!(next, RULES.replace("'a.b').", "'a.b') :- hungry(fox)."));
    let next = text(add(&sheet, &[], 1, "eats(a, b)."));
    assert_eq!(next, RULES.replace("'a.b').\n", "'a.b').\neats(a, b).\n"));
    let next = text(add(&sheet, &[], 3, "eats(a, b)."));
    assert_eq!(next, format!("{RULES}eats(a, b).\n"));
    let next = text(add(&sheet, &[], 3, "new(a) :- b."));
    assert_eq!(next, format!("{RULES}\nnew(a) :- b.\n"));
    assert!(add(&sheet, &[1], 1, "a(X). b(X)").is_err());
    assert!(add(&sheet, &[1], 1, "a(X) % x").is_err());
    let next = change(&sheet, &[1, 2], 0, "X").unwrap();
    assert!(rules(&next.text).at(&next.trail).unwrap().wrong.is_some());
    assert_eq!(next.text, RULES.replace("X != Y.", "X."));
    assert!(change(&sheet, &[1, 2], 0, "X != 'Y").is_err());
}

#[test]
fn every_edit_of_the_examples_goes_back_without_a_trace() {
    let mut count = 0;
    let all = files("minds", "mind")
        .into_iter()
        .map(|own| (own.1, Dialect::Minds));
    let laws = files("rules", "rules")
        .into_iter()
        .map(|own| (own.1, Dialect::Rules));
    for (own, dialect) in all.chain(laws) {
        let sheet = Sheet::read(&own, dialect);
        let mut trails: Vec<Vec<usize>> = (0..sheet.items.len()).map(|index| vec![index]).collect();
        let mut next = 0;
        while let Some(trail) = trails.get(next).cloned() {
            next += 1;
            let item = sheet.at(&trail).unwrap();
            trails.extend((0..item.kids.len()).map(|kid| [&trail[..], &[kid]].concat()));
            for slot in 0..item.words.len() {
                let words = shown(&sheet, item, slot);
                let longer = change(&sheet, &trail, slot, &format!("{words}x"));
                if let Ok(longer) = longer {
                    let back = Sheet::read(&longer.text, dialect);
                    if kinds(&back.items) != kinds(&sheet.items) {
                        continue;
                    }
                    assert_eq!(text(change(&back, &trail, slot, &words)), own);
                    count += 1;
                }
            }
            let index = trail[trail.len() - 1];
            if let Ok(down) = swap(&sheet, &trail, index + 1) {
                let back = Sheet::read(&down.text, dialect);
                assert_eq!(back.notes.len(), sheet.notes.len());
                assert_eq!(text(swap(&back, &down.trail, index)), own);
                count += 1;
            }
            let less = Sheet::read(&text(delete(&sheet, &trail)), dialect);
            let inside = |note: &&[usize; 2]| note[0] > item.whole[0] && note[1] < item.whole[1];
            let kept = sheet.notes.len() - sheet.notes.iter().filter(inside).count();
            assert_eq!(less.notes.len(), kept, "{trail:?}\n{own}");
        }
    }
    assert!(count > 500, "{count}");
}
