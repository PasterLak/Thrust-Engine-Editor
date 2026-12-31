use super::*;
use crate::{Name, Radio};

pub(super) const TOP: &str = "speed = 2\nseen = \"\"\naim = vec(0, 0, 0)\nshared coins = 0\n";

pub(super) fn kit(body: &str) -> &'static Kit {
    let text = Box::leak(format!("{TOP}{body}").into_boxed_str());
    let file = File {
        name: "hero",
        show: "scripts/hero.thrust",
        path: "",
        text,
        shape: "fields.aim vec3,fields.seen text,fields.speed number,shared.coins number",
    };
    Box::leak(Box::new(Kit {
        files: Box::leak(Box::new([file])),
        types,
        copies: &[copy::<Hero>],
        live: true,
    }))
}

pub(super) fn play(world: &mut World, kit: &'static Kit, steps: usize) -> Vec<(f32, String)> {
    let mut seen = Vec::new();
    for _ in 0..steps {
        if let Err(error) = run::<Hero>(world, kit) {
            panic!("{}", error.message);
        }
        if let Some((speed, text, ..)) = heroes(world).into_iter().next() {
            seen.push((speed, text));
        }
    }
    seen
}

fn texts(body: &str, steps: usize) -> Vec<String> {
    let mut world = world_with(1);
    let seen = play(&mut world, kit(body), steps);
    seen.into_iter().map(|(_, text)| text).collect()
}

fn send(world: &mut World, words: &[&str]) {
    let mut radio = world.resource_mut::<Radio>().unwrap();
    words.iter().for_each(|word| radio.send(word));
    radio.turn();
}

fn add(world: &mut World, name: &str, x: f32) -> Entity {
    let name = Name { text: name.into() };
    let place = Place::at(Vec3::new(x, 0.0, 0.0));
    world.spawn((name, place, Hero::default())).unwrap()
}

#[test]
fn values_events_and_texts_work() {
    let seen = texts(
        "when start {
    speed += 1
    coins += 2
}
every step {
    x += 2 per second
    seen = \"{speed} {coins} {x} {grounded()}\"
}",
        2,
    );
    assert_eq!(seen, ["3 2 1 false", "3 2 2 false"]);
}

#[test]
fn a_value_of_an_event_lives_through_waiting() {
    let seen = texts(
        "function mark(text) {
    seen = \"{seen}{text}\"
    wait(0.5)
}
when start {
    word = \"a\"
    bag = [1, \"b\"]
    place = vec(1, 2, 3)
    for item in bag {
        mark(item)
        word = \"{word}{item}\"
    }
    bag.add(\"c\")
    wait(0.5)
    mark(\"{word} {bag.count} {bag[3]} {place.z}\")
    for n in 3 down to 1 {
        if n = 2 { break }
        mark(n)
    }
    mark(empty_text(5))
}
function empty_text(number) {
    if number > 3 { return \"!\" }
    return \"?\"
}",
        8,
    );
    assert_eq!(seen[1], "1b");
    assert_eq!(seen[7], "1ba1b 3 c 33!", "{seen:?}");
}

#[test]
fn a_running_event_skips_the_same_event() {
    let body = "when hear(\"go\") {
    seen = \"{seen}a\"
    wait(1)
    seen = \"{seen}b\"
}
when hear { seen = \"{seen}{message}\" }";
    let mut world = world_with(1);
    let kit = kit(body);
    send(&mut world, &["go"]);
    play(&mut world, kit, 1);
    send(&mut world, &["go", "stay"]);
    play(&mut world, kit, 1);
    send(&mut world, &[]);
    assert_eq!(play(&mut world, kit, 2)[1].1, "agogostayb");
}

#[test]
fn a_function_that_waits_keeps_its_own_values_beside_the_message() {
    let body = "when hear {
    fade(1)
    fade(2)
    seen = \"{seen}{message}\"
}
function fade(goal) {
    wait()
    seen = \"{seen}{goal}\"
}";
    let mut world = world_with(1);
    let kit = kit(body);
    send(&mut world, &["go"]);
    play(&mut world, kit, 1);
    send(&mut world, &[]);
    assert_eq!(play(&mut world, kit, 5)[4].1, "12go");
}

#[test]
fn every_few_seconds_keeps_its_pace() {
    let mut world = world_with(1);
    if let Some(mut clock) = world.resource_mut::<crate::Clock>() {
        clock.delta = 0.3;
    }
    let seen = play(&mut world, kit("every 1 { speed += 1 }"), 101);
    let last = seen.last().unwrap().0;
    assert!((last - 32.0).abs() <= 1.0, "{last}");
}

#[test]
fn other_things_are_read_changed_and_removed() {
    let mut world = world_with(0);
    let hero = add(&mut world, "Hero", 0.0);
    for (name, x) in [("Robot", 5.0), ("Robot 2", 2.0), ("Door", 9.0)] {
        add(&mut world, name, x);
    }
    let body = "when start {
    if name != \"Hero\" { stop }
    robot = nearest(\"Robot\")
    robot.speed -= 10
    robot.y = 4
    wait(0.5)
    seen = \"{robot} {robot.speed} {robot.y} {all(\"Robot\").count} {distance_to(robot) > 4}\"
    for one in all(\"Robot\") {
        one.aim = vec(1, 1, 1)
        coins += one.speed
    }
    if robot = \"Robot\" and robot in [\"Door\", \"Robot\"] { coins += 100 }
    robot.remove()
    thing(\"Door\").seen = \"open\"
    if nearest(\"Ghost\") = nothing { coins += 1000 }
    me.speed = 7
}";
    let kit = kit(body);
    play(&mut world, kit, 3);
    let own = world.get::<Hero>(hero).unwrap();
    assert_eq!((own.seen.as_str(), own.speed), ("Robot 2 -8 4 2 true", 7.0));
    assert_eq!(world.resource::<Common>().unwrap().coins, 1094.0);
    let left: Vec<_> = heroes(&mut world);
    assert_eq!(left.len(), 3);
    assert!(left.iter().any(|(_, seen, ..)| seen == "open"));
    assert!(left.iter().any(|(_, _, aim, _)| *aim == Vec3::ONE));
}

#[test]
fn a_touch_gives_the_touched_thing_once() {
    let mut world = world_with(0);
    let hero = add(&mut world, "Hero", 0.0);
    let (one, two) = (add(&mut world, "Robot", 0.5), add(&mut world, "Robot 2", -0.5));
    let body = "when touch(\"Robot\") {
    if name = \"Hero\" {
        other.speed -= 1
        coins += 1
    }
}";
    play(&mut world, kit(body), 3);
    let speed = |entity: Entity| world.get::<Hero>(entity).unwrap().speed;
    assert_eq!([hero, one, two].map(speed), [2.0, 1.0, 1.0]);
    assert_eq!(world.resource::<Common>().unwrap().coins, 2.0);
}

#[test]
fn mistakes_while_playing_name_the_line_and_the_reason() {
    let said = |body: &str| {
        let error = run::<Hero>(&mut world_with(1), kit(&format!("when start {{\n{body}\n}}")));
        error.unwrap_err().message.to_string()
    };
    for (body, words) in [
        (
            "robot = nearest(\"Robot\")\nrobot.speed = 1",
            "hero.thrust:7: `robot` is nothing here",
        ),
        (
            "bag = [1]\nsay(bag[3])",
            "hero.thrust:7: the list has 1 item, there is no item 3",
        ),
        (
            "thing(\"Door\").x = 1",
            "hero.thrust:6: there is no `Door` in the scene",
        ),
        ("while true { }", "hero.thrust:6: this never ends"),
        (
            "say(\"a\")\nsay(me.wrong2)",
            "hero.thrust:7: this thing has no value `wrong2`",
        ),
        ("healt = 1\nfoo()", "hero.thrust:7: there is no command `foo`"),
    ] {
        let text = said(body);
        assert!(text.contains(words), "{body}: {text}");
    }
}

#[test]
fn a_wait_of_nothing_still_lets_the_game_go_on() {
    let seen = texts(
        "every 0 { speed += 1 }
when start { forever { wait(0) coins += 1 } }
every step { seen = \"{speed} {coins}\" }"
            .replace("wait(0) ", "wait(0)\n")
            .as_str(),
        5,
    );
    assert!(seen[4].starts_with('6') || seen[4].starts_with('5'), "{seen:?}");
}

#[test]
fn a_script_reaches_its_neighbours_on_the_same_thing() {
    let mut world = world_with(1);
    let text = "when start {\n Body.friction = 0.25\n Body.friction += 0.5\n speed = Body.friction\n me.speed += 1\n}";
    run::<Hero>(&mut world, kit(text)).unwrap();
    let own = world.entities().next().unwrap();
    assert_eq!(world.get::<Hero>(own).unwrap().speed, 1.75);
}

#[test]
fn a_shared_function_of_another_file_works_for_who_calls_it() {
    let tools = File {
        name: "my_tools",
        show: "scripts/my_tools.thrust",
        path: "",
        text: "shared coins\nshared function half(value) { return value / 2 }\n\
               shared function jump(far) {\n    x += half(far)\n    coins += 1\n    return x\n}\n",
        shape: "",
    };
    let text = "speed = 2\nseen = \"\"\naim = vec(0, 0, 0)\nshared coins = 0\n\
                when start {\n    speed = MyTools.jump(8)\n    MyTools.jump(2)\n    seen = \"{x} {coins}\"\n}\n";
    let hero = File {
        text,
        ..kit("").files[0]
    };
    let kit = Box::leak(Box::new(Kit {
        files: Box::leak(Box::new([hero, tools])),
        types,
        copies: &[copy::<Hero>],
        live: false,
    }));
    let mut world = world_with(1);
    let start = first(&mut world);
    let from = world.get::<Place>(start).unwrap().position.x;
    let seen = play(&mut world, kit, 1);
    assert_eq!(seen[0], (from + 4.0, format!("{} 2", from + 5.0)));
}

#[test]
fn a_shared_function_keeps_away_from_values_of_one_thing() {
    let wrong = |text: &str| crate::lua::thrust::speak(text).unwrap_err().text;
    let own = "speed = 1\nfunction go() { x += 1 }\n";
    for (body, told) in [
        ("return speed", "`speed` belongs to one thing"),
        ("speed = 2", "`speed` belongs to one thing"),
        ("go()", "`go` belongs to one thing"),
        ("wait(1)", "cannot wait"),
    ] {
        let text = wrong(&format!("{own}shared function f() {{\n    {body}\n}}"));
        assert!(text.contains(told), "{body}: {text}");
    }
}

#[test]
fn a_new_language_runs_with_only_its_row() {
    let file = File {
        name: "hero",
        show: "scripts/hero.tiny",
        path: "",
        text: "have speed 2\nhave seen \"\"\nhave aim vec(0,0,0)\nadd 3 to speed",
        shape: "fields.aim vec3,fields.seen text,fields.speed number",
    };
    let kit = Box::leak(Box::new(Kit {
        files: Box::leak(Box::new([file])),
        types,
        copies: &[copy::<Hero>],
        live: true,
    }));
    let seen = play(&mut world_with(1), kit, 2);
    let speeds: Vec<_> = seen.into_iter().map(|(speed, _)| speed).collect();
    assert_eq!(speeds, [5.0, 8.0]);
}
