use super::castle::{expect, find, hit, know, open, put, walk};
use super::*;

const PEOPLE: [&str; 5] = ["Ada", "Bruno", "Clara", "Dora", "Emil"];
const CLUES: [&str; 5] = [
    "Glove",
    "Torn Sleeve",
    "Book of Debts",
    "Broken Locker",
    "List of Keys",
];

fn word(name: &str) -> String {
    name.to_lowercase().replace(' ', "_")
}

fn begin(own: &mut Session, waits: u32) -> String {
    steps(own, waits);
    hit(own, "E");
    let killers = find(own, "did_it(Who)");
    assert_eq!(killers.len(), 1, "{killers:?}");
    killers[0].clone()
}

#[test]
fn every_case_has_one_proof_and_it_names_the_killer() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("detective", "vane-cases");
    let own = &mut own;
    let mut killers = Vec::new();
    for round in 0..40 {
        let killer = begin(own, round % 7 + 1);
        for person in PEOPLE {
            know(own, &format!("talked({})", word(person)));
        }
        for clue in CLUES.iter().filter(|clue| **clue != "Broken Locker") {
            know(own, &format!("found({})", word(clue)));
        }
        steps(own, 2);
        assert_eq!(find(own, "doubt(Who)").len(), 2);
        expect(own, &[], &["guilty(_)"]);
        know(own, "found(broken_locker)");
        steps(own, 2);
        assert_eq!(find(own, "guilty(Who)"), std::slice::from_ref(&killer));
        assert_eq!(find(own, "lies(Who)").len(), 2);
        assert_eq!(find(own, "goal(What, _)"), ["The proof is complete"]);
        killers.push(killer);
        hit(own, "R");
        expect(own, &[], &["open(_)", "talked(_)", "was(_, _)", "did_it(_)"]);
    }
    killers.sort();
    killers.dedup();
    assert_eq!(killers.len(), 5, "{killers:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_false_trace_convicts_an_innocent_who_is_accused_too_early() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("detective", "vane-wrong");
    let own = &mut own;
    let killer = begin(own, 3);
    for clue in ["glove", "book_of_debts", "list_of_keys"] {
        know(own, &format!("found({clue})"));
    }
    steps(own, 2);
    let found = find(own, "guilty(Who)");
    assert!(found.len() == 1 && found[0] != killer, "{found:?} {killer}");
    know(own, &format!("accused({})", word(&found[0])));
    steps(own, 2);
    expect(own, &["verdict(_, wrong)"], &["verdict(_, right)"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_case_can_be_solved_with_keys_alone() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("detective", "vane-keys");
    let own = &mut own;
    let killer = begin(own, 11);
    let doors = [(2.5, 0.0), (7.5, 0.0), (13.5, 0.0), (4.5, 0.0), (12.5, 0.0)];
    let places = [(2.6, 3.0), (7.9, 3.0), (13.6, 3.0), (4.4, -4.0), (12.4, -4.0)];
    for (index, (door, place)) in doors.iter().zip(&places).enumerate() {
        walk(own, &[*door, (door.0, place.1), *place]);
        hit(own, "E");
        steps(own, 2);
        hit(own, "E");
        steps(own, 2);
        let done = find(own, "talked(Who)").len() + find(own, "found(What)").len();
        assert_eq!(done, index * 2 + 2, "at {place:?}");
        if index == 0 {
            hit(own, "Q");
            expect(own, &["refused(_)"], &["over(case)"]);
            steps(own, 150);
            expect(own, &[], &["accused(_)"]);
        }
        walk(own, &[(door.0, place.1), *door]);
    }
    let at = PEOPLE.iter().position(|person| *person == killer).unwrap();
    walk(own, &[doors[at], (doors[at].0, places[at].1), places[at]]);
    hit(own, "Q");
    expect(own, &["verdict(_, right)"], &[]);
    put(own, "Player", 8.0, 0.0);
    std::fs::remove_dir_all(root).unwrap();
}
