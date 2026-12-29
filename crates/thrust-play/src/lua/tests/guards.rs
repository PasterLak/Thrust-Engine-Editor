use super::told::{kit, play};
use super::*;
use crate::lua::BROKEN;
use crate::lua::thrust::{speak, speak_watched};
use thrust_core::EventLog;

fn broken(body: &str, steps: usize) -> (Vec<String>, String) {
    let mut world = world_with(1);
    let seen = play(&mut world, kit(body), steps);
    let log = world.resource::<EventLog>().unwrap();
    let found = log.since(0).filter(|event| event.code == BROKEN);
    let texts = found.map(|event| event.text.clone()).collect();
    (texts, seen.last().unwrap().1.clone())
}

#[test]
fn a_broken_promise_is_told_with_its_line_and_the_game_goes_on() {
    let body = "health = 5
function hurt(power) needs power > 0 and power < 9 gives result >= 0 {
    return health - power
}
when start {
    way = -3
    seen = hurt(way)
    seen = \"{seen} {hurt(8)}\"
}";
    let (texts, seen) = broken(&body.replace("health = 5\n", "").replace("health", "5"), 2);
    assert_eq!(seen, "8 -3");
    assert_eq!(
        texts,
        [
            "scripts/hero.thrust:10: `hurt` needs power > 0 and power < 9, but power is -3",
            "scripts/hero.thrust:6: `hurt` promised result >= 0, but result is -3",
        ]
    );
}

#[test]
fn promises_hold_for_functions_that_wait_and_for_nothing() {
    let body = "function slow(count) needs count > 0 gives result = 2 {
    wait(0.1)
    if count > 1 { return 3 }
}
when start {
    way = nothing
    slow(way)
    slow(2)
    seen = \"end\"
}";
    let (texts, seen) = broken(&body.replace("count > 1 {", "count != nothing {"), 30);
    assert_eq!(seen, "end", "{texts:?}");
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts[0].ends_with("`slow` needs count > 0, but count is nothing"));
    assert!(texts[1].ends_with("promised result = 2, but result is nothing"));
}

#[test]
fn values_keep_to_their_limits_and_say_where_they_left_them() {
    let body = "every step { speed -= 1 }\nwhen start { coins = 3 }";
    let top = |text: &str| {
        text.replace("speed = 2", "speed = 2 in 0 to 10")
            .replace("coins = 0", "coins = 0 in 0 to 5")
    };
    let text = top(&format!("{}{body}", super::told::TOP));
    let watched: &'static Kit = Box::leak(Box::new(Kit {
        files: Box::leak(Box::new([File {
            text: Box::leak(text.into_boxed_str()),
            name: "hero",
            show: "scripts/hero.thrust",
            path: "",
            shape: kit("").files[0].shape,
        }])),
        types,
        copies: &[copy::<Hero>],
        live: true,
    }));
    let mut world = world_with(1);
    let seen = play(&mut world, watched, 5);
    assert_eq!(seen.last().unwrap().0, -3.0);
    let log = world.resource::<EventLog>().unwrap();
    let texts: Vec<_> = log.since(0).map(|event| event.text.clone()).collect();
    assert_eq!(
        texts[0],
        "scripts/hero.thrust:5: `speed` goes from 0 to 10, but it became -1"
    );
}

#[test]
fn a_finished_game_holds_nothing_of_the_checks() {
    let plain = "health = 10\nshared coins = 1\nfunction hurt(power) {\n    health -= power\n    return health\n}\nfunction slow() {\n    wait(1)\n    return 2\n}\nwhen start { hurt(2) coins += 1 }";
    let plain = plain.replace("hurt(2) coins", "hurt(2)\n    coins");
    let checked = plain
        .replace("health = 10", "health = 10 in 0 to 100")
        .replace("coins = 1", "coins = 1 in 0 to 9")
        .replace(
            "(power) {",
            "(power) needs power > 0 gives result >= 0 and health < 101 {",
        )
        .replace("slow() {", "slow() gives result = 2 {");
    assert_eq!(speak(&checked).unwrap().lua, speak(&plain).unwrap().lua);
    let watched = speak_watched(&checked).unwrap().lua;
    for word in ["kit.guard", "kit.within", "kit.bound"] {
        assert!(watched.contains(word), "{watched}");
    }
    let spoken = speak(&checked).unwrap();
    assert_eq!(
        spoken.ranges,
        [
            ("health".into(), [0.0, 100.0], false),
            ("coins".into(), [0.0, 9.0], true)
        ]
    );
}

#[test]
fn what_is_surely_wrong_is_found_before_the_game() {
    let wrong = |text: &str| speak(text).unwrap_err().text;
    let hurt = "function hurt(power, kind) needs power > 0 and kind in [\"fire\", \"ice\"] { print(kind) }\n";
    let call = |given: &str| {
        speak(&format!(
            "{hurt}when start {{\n way = 1\n print(way)\n hurt({given})\n}}"
        ))
    };
    assert_eq!(
        call("-5, \"ice\"").unwrap_err().text,
        "`hurt` needs power > 0 and kind in [\"fire\", \"ice\"]"
    );
    assert!(call("way, \"mud\"").is_err() && call("way, \"ice\"").is_ok() && call("2, \"fire\"").is_ok());
    assert_eq!(
        wrong("health = 200 in 0 to 100"),
        "`health` goes from 0 to 100, not to 200"
    );
    assert_eq!(
        wrong("health = 2 in 0 to 9\nwhen start { health = 10 }"),
        "`health` goes from 0 to 9, not to 10"
    );
    assert!(wrong("health = 2 in 9 to 0").contains("smaller"));
    assert!(wrong("health = \"a\" in 0 to 2").contains("limits are numbers"));
    assert!(wrong("health = 5 to 9").contains("in 0 to 100"));
}
