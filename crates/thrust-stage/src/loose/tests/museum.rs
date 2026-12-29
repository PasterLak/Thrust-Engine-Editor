use super::castle::{at, expect, hit, open, put};
use super::*;
use thrust_play::core::math::{Vec2, Vec3};
use thrust_play::{Button, Controls, Mind, Name};

fn number(session: &mut Session, name: &str, path: &str) -> f64 {
    let (part, field) = path.split_once('.').unwrap();
    let id = id_of(session, name);
    let value = self::part(session, id, part)[field].clone();
    value.as_f64().unwrap_or_else(|| f64::from(value == true))
}

fn id_of(session: &mut Session, name: &str) -> u32 {
    let (world, _) = session.parts();
    let entity = world
        .entities()
        .find(|entity| world.get::<Name>(*entity).is_some_and(|own| own.text == name));
    world.get::<thrust_play::Thing>(entity.unwrap()).unwrap().id
}

fn thought(session: &mut Session, name: &str, part: &str) -> String {
    let id = id_of(session, name);
    self::part(session, id, part)["thought"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[track_caller]
fn until(session: &mut Session, most: u32, done: impl Fn(&mut Session) -> bool) {
    for _ in 0..most {
        steps(session, 1);
        if done(session) {
            return;
        }
    }
    let minds: Vec<_> = ["Gustav", "Otto"]
        .map(|name| (thought(session, name, "Guard"), at(session, name)))
        .into();
    expect(session, &[], &[]);
    panic!("{minds:?} {:?}", at(session, "Player"));
}

#[test]
fn the_museum_is_alive_and_can_be_robbed() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("museum", "museum");
    let own = &mut own;
    steps(own, 300);
    expect(own, &[], &[]);
    assert_eq!(number(own, "Player", "Thief.caught"), 0.0);

    until(own, 3600, |own| number(own, "Gustav", "Guard.next_stop") == 4.0);
    until(own, 3600, |own| number(own, "Otto", "Guard.next_stop") == 1.0);

    put(own, "Sausage", 6.5, -4.5);
    until(own, 3600, |own| thought(own, "Rex", "Dog") == "SAUSAGE!");
    until(own, 1200, |own| at(own, "Sausage").y < -50.0);

    put(own, "Player", 11.0, -3.4);
    steps(own, 2);
    hit(own, "E");
    put(own, "Player", 1.4, -0.5);
    until(own, 1800, |own| {
        thought(own, "Berta", "Cleaner") == "The fuse, again!"
    });

    let before = number(own, "Player", "Thief.caught");
    let guard = at(own, "Gustav");
    put(own, "Player", guard.x + 1.5, guard.y);
    until(own, 60, |own| thought(own, "Gustav", "Guard") == "A thief!");
    until(own, 600, |own| number(own, "Player", "Thief.caught") > before);
    assert!(at(own, "Player").x < 2.5);
    until(own, 3600, |own| {
        thought(own, "Berta", "Cleaner") != "The fuse, again!"
    });

    for (x, y) in [(1.7, 3.6), (9.0, 3.8), (16.6, -3.8)] {
        put(own, "Player", x, y);
        steps(own, 1);
        hit(own, "E");
    }
    put(own, "Player", 1.4, -0.5);
    steps(own, 5);
    until(own, 60, |own| thought(own, "Gustav", "Guard") == "But how...?");
    expect(own, &[], &[]);
    let (world, _) = own.parts();
    let minds = world
        .entities()
        .filter(|entity| world.get::<Mind>(*entity).is_some());
    assert_eq!(minds.count(), 4);
    drop(std::fs::remove_dir_all(root));
}

const WAYS: [(&str, &[(f32, f32)]); 3] = [
    (
        "Crown",
        &[(1.4, -0.5), (3.5, -0.5), (3.5, 1.5), (1.9, 2.4), (1.9, 3.6)],
    ),
    ("Mask", &[(1.4, -0.5), (9.5, -0.5), (9.3, 2.0), (9.2, 3.8)]),
    (
        "Vase",
        &[
            (17.0, -0.5),
            (13.5, -0.5),
            (13.5, -3.2),
            (16.6, -3.2),
            (16.6, -3.7),
        ],
    ),
];

fn hold(session: &mut Session, way: Vec3) {
    let on = |yes: bool, button: Button| if yes { 1 << button as u32 } else { 0 };
    let held = on(way.x > 0.07, Button::Right)
        | on(way.x < -0.07, Button::Left)
        | on(way.y > 0.07, Button::Forward)
        | on(way.y < -0.07, Button::Back);
    let (world, _) = session.parts();
    world.resource_mut::<Controls>().unwrap().feed(held, Vec2::ZERO);
}

fn quiet(session: &mut Session, goal: (f32, f32)) -> bool {
    let from = at(session, "Player");
    let goal = Vec3::new(goal.0, goal.1, 0.0);
    ["Gustav", "Otto"].iter().all(|name| {
        let guard = at(session, name);
        guard.distance(from) > 4.5 && guard.distance(goal) > 4.4 && (guard.y + 0.5).abs() > 1.4
    })
}

fn has(session: &mut Session, treasure: &str) -> bool {
    number(session, treasure, "Treasure.taken") > 0.0
}

#[test]
fn a_patient_thief_wins_with_keys_alone() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("museum", "museum-keys");
    let own = &mut own;
    steps(own, 200);
    let mut caught = 0.0;
    let mut place = 0;
    let mut left = 60 * 300;
    while thought(own, "Otto", "Guard") != "But how...?" {
        left -= 1;
        if left == 0 {
            let taken = WAYS.map(|(treasure, _)| has(own, treasure));
            let guards = ["Gustav", "Otto"].map(|name| at(own, name));
            panic!("{} {caught} {place} {taken:?} {guards:?}", at(own, "Player"));
        }
        let next = WAYS.iter().find(|(treasure, _)| !has(own, treasure));
        let way = next.map_or(&[(1.4, -0.5)][..], |(_, way)| *way);
        let last = way.len() - 1;
        let from = at(own, "Player");
        let hidden = number(own, "Player", "Thief.hidden") > 0.0;
        let seen = ["Gustav", "Otto"].map(|name| number(own, name, "Guard.spots"));
        let now = number(own, "Player", "Thief.caught");
        if now > caught || seen.iter().any(|sees| *sees > 0.0) {
            (caught, place) = (now, 0);
        }
        let goal = way[place.min(last)];
        let ahead = Vec3::new(goal.0 - from.x, goal.1 - from.y, 0.0);
        let there = ahead.x.abs() < 0.1 && ahead.y.abs() < 0.1;
        let waits = hidden && !quiet(own, way[last]) && (there || from.x < 2.0);
        hold(own, if waits { Vec3::ZERO } else { ahead });
        steps(own, 1);
        if there && !waits {
            if place == last {
                hit(own, "E");
                for back in way.iter().rev().chain(&[(1.4, -0.5)]) {
                    go_back(own, *back, caught);
                }
                place = 0;
            } else {
                place += 1;
            }
        }
    }
    expect(own, &[], &[]);
    drop(std::fs::remove_dir_all(root));
}

fn go_back(session: &mut Session, goal: (f32, f32), caught: f64) {
    for _ in 0..600 {
        let from = at(session, "Player");
        let ahead = Vec3::new(goal.0 - from.x, goal.1 - from.y, 0.0);
        let there = ahead.x.abs() < 0.1 && ahead.y.abs() < 0.1;
        if there || number(session, "Player", "Thief.caught") > caught {
            return;
        }
        hold(session, ahead);
        steps(session, 1);
    }
}
