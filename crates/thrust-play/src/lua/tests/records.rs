use super::told::{kit, play};
use super::*;
use crate::Radio;

fn last(body: &str, steps: usize) -> String {
    let mut world = world_with(1);
    let kit = kit(body);
    let mut seen = Vec::new();
    for _ in 0..steps {
        seen.extend(play(&mut world, kit, 1));
        world.resource_mut::<Radio>().unwrap().turn();
    }
    seen.pop().unwrap().1
}

#[test]
fn a_record_is_read_changed_and_shown() {
    let seen = last(
        "when start {\n    item = { name: \"Sword\", price: 10, magic: true, by: { name: \"Ann\", age: 30 } }\n\
         item.price += 5\n    item.by.age += 1\n    item.name = \"Axe\"\n    friend = item\n\
         seen = \"{item.name} {item.price} {item.magic} {item.by.age} {item.count = nothing} {friend = item}\"\n}",
        1,
    );
    assert_eq!(seen, "Axe 15 true 31 true true");
}

#[test]
fn records_live_in_lists_and_change_in_their_place() {
    let seen = last(
        "when start {\n    bag = []\n    bag.add({ name: \"Bread\", price: 2 })\n\
         bag.add({\n        name: \"Fish\"\n        price: 4\n    })\n    bag[1].price = 3\n\
         for item in bag {\n        if item.name = \"Fish\" { item.price += 1 }\n    }\n\
         sum = 0\n    for item in bag { sum += item.price }\n    fish = bag[2]\n    bag.remove(fish)\n\
         seen = \"{sum} {bag.count} {bag[1].name} {fish}\"\n}",
        1,
    );
    assert_eq!(seen, "8 1 Bread name: Fish, price: 5");
}

#[test]
fn texts_in_records_keep_every_sign() {
    let seen = last(
        "when start {\n    item = { words: \"a \\\"b\\\", \\{c\\}: д\\\\\", deep: { x: -1.5 } }\n\
         bag = [item]\n    seen = \"{bag[1].words} {bag[1].deep.x}\"\n}",
        1,
    );
    assert_eq!(seen, "a \"b\", {c}: д\\ -1.5");
}

#[test]
fn a_record_waits_and_a_copy_in_a_waiting_loop_is_told() {
    let seen = last(
        "when start {\n    item = { price: 1 }\n    wait(0.1)\n    item.price += 1\n    seen = \"{item.price}\"\n}",
        20,
    );
    assert_eq!(seen, "2");
    let text = "when start {\n    bag = [{ a: 1 }]\n    for item in bag {\n        wait(1)\n        item.a = 2\n    }\n}";
    let wrong = crate::lua::thrust::speak(text).unwrap_err();
    assert!(
        wrong.line == 5 && wrong.text.contains("is a copy"),
        "{}",
        wrong.text
    );
}

#[test]
fn every_letter_is_heard_once_with_its_data() {
    let seen = last(
        "when start {\n    send(\"hit\", { power: 5 })\n    send(\"hit\", { power: 7 })\n    send(\"hit\")\n\
         send(\"hit\", { power: 100 }, to: \"Nobody\")\n    send(\"hit\", { power: 1 }, to: me)\n}\n\
         when hear(\"hit\") {\n    speed += 1\n    if message.power != nothing { coins += message.power }\n\
         seen = \"{speed} {coins}\"\n}",
        3,
    );
    assert_eq!(seen, "6 13");
}

#[test]
fn a_change_is_noticed_once() {
    let seen = last(
        "every step { if coins < 3 { coins += 1 } }\n\
         when changes(coins) {\n    speed += 1\n    seen = \"{speed}\"\n}",
        9,
    );
    assert_eq!(seen, "5");
}
