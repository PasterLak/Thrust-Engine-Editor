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

#[test]
fn a_list_in_a_record_is_changed_in_its_place() {
    let seen = last(
        "when start {\n    hero = { name: \"Ada\", bag: [], old: [\"a\", \"b\"] }\n    hero.bag.add(\"key\")\n\
         hero.bag.add(5)\n    hero.bag.add({ name: \"Fish\", price: 1 })\n    hero.bag[3].price += 2\n\
         hero.bag[2] = 6\n    hero.old.remove(\"a\")\n    held = \"key\" in hero.bag\n    sum = 0\n\
         for item in hero.old { sum += 1 }\n    kept = hero.bag[3]\n    kept.price += 1\n\
         seen = \"{hero.bag.count} {hero.bag[1]} {hero.bag[2] + 1} {hero.bag[3].price} {hero.old} {held} {sum}\"\n}",
        1,
    );
    assert_eq!(seen, "3 key 7 4 b true 1");
}

#[test]
fn a_list_in_a_record_survives_in_values_and_deep_inside() {
    let seen = last(
        "when start {\n    team = { first: { bag: [\"x\"], none: [] } }\n    team.first.bag.add(\"y\")\n    wait(0.05)\n\
         team.first.none.add(1)\n    all = [team]\n    all[1].first.bag.add(\"z\")\n    all[1].first.bag.remove_at(1)\n\
         team.first.none.clear()\n    seen = \"{team.first.bag} {team.first.none.count} {all[1].first.bag}\"\n}",
        20,
    );
    assert_eq!(seen, "x, y 0 y, z");
}

#[test]
fn vectors_live_in_records_and_everything_goes_to_json_and_back() {
    let seen = last(
        "when start {\n    way = { at: vec(1, 2, 3), all: [vec(4, 5, 6)] }\n    far = way.at + way.all[1]\n\
         way.at = vec(7, 8, 9)\n    told = to_json(way)\n    back = from_json(told)\n    list = from_json(\"[1, 2]\")\n\
         list.add(3)\n    dot = { x: 1, y: 2 }\n    dot.x = 5\n\
         seen = \"{far.x} {back.at.z} {back = way} {list} {dot.x} {from_json(\"oh\") = nothing} {to_json([1, \"a\"])}\"\n}",
        1,
    );
    assert_eq!(seen, "5 9 true 1, 2, 3 5 true [1,\"a\"]");
}

#[test]
fn a_script_extends_a_component_and_owns_its_values() {
    let text = "extends Body\nwhen start {\n    mass = 5\n    mass += 2\n    velocity = vec(0, 3, 0)\n\
                }\n";
    let seen = last(
        &format!("{text}every step {{ seen = \"{{mass}} {{me.mass}}\" }}"),
        2,
    );
    assert_eq!(seen, "7 7");
}

#[test]
fn a_wrong_extension_is_told_with_its_line() {
    let wrong = |text: &str| crate::lua::thrust::speak(text).unwrap_err();
    for (text, line, words) in [
        ("extends Bodi", 1, "maybe you mean `Body`"),
        ("extends Place", 1, "every thing has Place"),
        ("extends Body\nextends Joint", 2, "one component only"),
        ("extends Body\nmass = 2", 2, "Body has `mass` already"),
        ("extends Body\nwhen start { mass = \"a\" }", 2, "holds a number"),
        ("extends Body\nfunction hit(mass) { }", 2, "known already"),
        (
            "extends Body\nwhen start { print(mas) }",
            2,
            "maybe you mean `mass`",
        ),
    ] {
        let found = wrong(text);
        assert!(found.line == line && found.text.contains(words), "{found:?}");
    }
    assert!(crate::lua::thrust::speak("extends = 3").is_ok());
}

#[test]
fn where_picks_from_a_list() {
    let seen = last(
        "when start {\n    bag = [{ name: \"Hat\", price: 5 }, { name: \"Axe\", price: 9 }, { name: \"Egg\", price: 1 }]\n\
         most = 6\n    wait(0.1)\n    cheap = bag where one.price < most\n    names = \"\"\n\
         for item in bag where item.price > 1 and item.name != \"Hat\" { names = \"{names}{item.name}\" }\n\
         for item in cheap { names = \"{names}{item.name}\" }\n\
         rich = length(bag where one.price > most)\n    most = 0\n\
         few = (bag where not (one.price > most)).count\n\
         inner = length(bag where length([1, 2, 3] where one > 2) = one.price)\n\
         seen = \"{names} {cheap.count} {rich} {few} {inner}\"\n}",
        20,
    );
    assert_eq!(seen, "AxeHatEgg 2 1 0 1");
    let wrong = |text: &str| crate::lua::thrust::speak(text).unwrap_err().text;
    assert!(wrong("when start { x = 5 where one > 2 }").contains("where picks from a list"));
    assert!(wrong("when start { x = [1] where }").contains("a question after where"));
    assert!(wrong("when start { x = one }").contains("there is no value `one`"));
}

#[test]
fn where_picks_things_and_the_nearest_of_them() {
    let seen = last(
        "when start {\n    near = nearest(all(\"Twin\") where one.x > 0)\n\
         none = nearest(all(\"Twin\") where one.x > 900)\n    seen = \"{length(all(\"Twin\"))} {near = nothing} {none = nothing}\"\n}",
        1,
    );
    assert_eq!(seen, "0 true true");
}

#[test]
fn this_and_self_lead_to_me() {
    let wrong = crate::lua::thrust::speak("when start { a = this.x }").unwrap_err();
    assert!(wrong.text.contains("is called `me` here"), "{}", wrong.text);
}

#[test]
fn a_part_of_another_thing_is_read_and_changed_by_its_name() {
    let mut world = world_with(1);
    let name = Name { text: "Box".into() };
    let place = Place::at(Vec3::new(1.0, 0.0, 0.0));
    let other = world.spawn((name, place, Hero::default())).unwrap();
    let kit = kit(
        "when start {\n    crate_one = thing(\"Box\")\n    crate_one.Place.scale = vec(2, 3, 4)\n    crate_one.Hero.speed = 7\n\
         crate_one.Hero.speed += 1\n    own = me\n    own.Hero.speed = 5\n    seen = \"{crate_one.Place.scale.y} {crate_one.Hero.speed} {speed}\"\n}",
    );
    let seen = play(&mut world, kit, 1);
    assert!(seen.iter().any(|(_, text)| text == "3 8 5"), "{seen:?}");
    let place = world.get::<Place>(other).unwrap();
    assert_eq!(place.scale, Vec3::new(2.0, 3.0, 4.0));
}

#[test]
fn records_hold_places() {
    let seen = last(
        "when start {\n    spots = []\n    for n in 0 to 2 { spots.add({ at: vec(n, 1, 0) }) }\n\
         at = vec(0, 0, 0)\n    up = vec(0, 1, 0)\n    for n in 1 to 2 {\n        spots[n].at = at\n\
         at = at + up * 2\n    }\n    way = (spots[2].at - spots[1].at).unit()\n    note = { text: \"a\", key: 1, data: 2 }\n    note.text = \"b\"\n    note.key += 4\n    seen = \"{at.y} {way.y} {note.text} {note.key} {note.data}\"\n}",
        1,
    );
    assert_eq!(seen, "4 1 b 5 2");
}
