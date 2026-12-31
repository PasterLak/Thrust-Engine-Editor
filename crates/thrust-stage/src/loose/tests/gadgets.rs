use super::*;
use thrust_core::math::Vec2;
use thrust_play::{Button, Controls, Drag, Press, Widget};

fn thing(id: u32, parent: u32, name: &str, parts: Value) -> Value {
    let mut parts = parts;
    parts["Name"] = json!({ "text": name });
    json!({ "id": id, "parent": parent, "parts": parts })
}

fn wired(when: &str, of: &str, does: &str, to: &str, what: &str, only: &str) -> Value {
    json!({
        "when": when, "of": of, "does": does, "to": to, "what": what, "only": only, "wait": 0.0, "once": false,
    })
}

fn click(session: &mut Session, id: u32, share: f32) {
    let (world, _) = session.parts();
    let entity = scene::find(world, id).unwrap();
    session.widgets.list = vec![Widget {
        entity,
        at: Vec2::ZERO,
        share,
        rise: 0.5,
    }];
    for held in [1 << Button::Click as u32, 0] {
        let (world, _) = session.parts();
        if let Some(mut press) = world.get_mut::<Press>(entity) {
            press.over = true;
        }
        world.resource_mut::<Controls>().unwrap().feed(held, Vec2::ZERO);
        session.step().unwrap();
    }
    let (world, _) = session.parts();
    if let Some(mut press) = world.get_mut::<Press>(entity) {
        press.over = false;
    }
}

fn home(session: &mut Session, id: u32) -> (u32, f32) {
    let (world, _) = session.parts();
    let own = scene::find(world, id).unwrap();
    let parent = world.get::<thrust_play::Thing>(own).unwrap().parent;
    (parent, world.get::<thrust_play::Place>(own).unwrap().scale.x)
}

fn carry(session: &mut Session, id: u32, to: u32) -> (u32, f32) {
    let (world, _) = session.parts();
    let [own, to] = [id, to].map(|id| scene::find(world, id).unwrap());
    (session.widgets.holder, session.widgets.chosen) = (Some(to), Some(own));
    for held in [1 << Button::Click as u32, 0] {
        let (world, _) = session.parts();
        world.resource_mut::<Controls>().unwrap().feed(held, Vec2::ZERO);
        session.step().unwrap();
    }
    let (world, _) = session.parts();
    assert!(!world.get::<Drag>(own).unwrap().held);
    home(session, id)
}

fn values(session: &mut Session) -> Value {
    let (world, registry) = session.parts();
    let kind = registry.find_resource("Values").unwrap();
    (kind.pick)(world, &["words"]).unwrap()
}

#[test]
fn an_interface_without_scripts_counts_chooses_and_opens_pages() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("gadgets", &[]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let tab = |on: bool, value: &str| {
        json!({ "Press": {}, "Toggle": {
            "tick": "Whole", "group": "tabs", "on": on, "value": value, "shows": "page", "opens": value,
        }})
    };
    let things = json!({ "things": [
        thing(1, 0, "Switch", json!({
            "Toggle": { "shows": "loud", "message": "turned" },
            "Signals": { "list": [
                wired("Change", "", "Set", "", "times + 1", ""),
                wired("Change", "", "Set", "", "best = {times}", "loud"),
            ]},
        })),
        thing(2, 0, "Level", json!({ "Choice": { "options": "Easy; Normal; Hard", "shows": "level" } })),
        thing(3, 0, "One", tab(true, "Bags")),
        thing(4, 0, "Two", tab(false, "Map")),
        thing(5, 0, "Bags", json!({ "Sprite": {} })),
        thing(6, 0, "Map", json!({ "Sprite": {} })),
        thing(7, 0, "Judge", json!({
            "Bar": {},
            "Signals": { "list": [wired("Becomes", "times >= 2 and level = hard", "Set", "", "Bar.value = 0.25", "")] },
        })),
        thing(8, 0, "Asleep", json!({ "Press": { "off": true }, "Toggle": {} })),
    ]});
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 2);
    let shut = |session: &mut Session| {
        let (world, _) = session.parts();
        let shut = crate::gadgets::shut_pages(world, &[]).unwrap();
        [5, 6].map(|id| shut.contains(&scene::find(world, id).unwrap()))
    };
    assert_eq!(shut(&mut session), [false, true]);
    click(&mut session, 1, 0.5);
    assert_eq!(part(&mut session, 1, "Toggle")["on"], true);
    click(&mut session, 1, 0.5);
    assert_eq!(part(&mut session, 1, "Toggle")["on"], false);
    assert_eq!(part(&mut session, 7, "Bar")["value"], json!(0.7));
    click(&mut session, 2, 0.1);
    let choice = part(&mut session, 2, "Choice");
    assert_eq!((&choice["chosen"], &choice["word"]), (&json!(3), &json!("Hard")));
    steps(&mut session, 1);
    assert_eq!(part(&mut session, 7, "Bar")["value"], 0.25);
    click(&mut session, 4, 0.5);
    assert_eq!(part(&mut session, 3, "Toggle")["on"], false);
    assert_eq!(shut(&mut session), [true, false]);
    click(&mut session, 8, 0.5);
    assert_eq!(part(&mut session, 8, "Toggle")["on"], false);
    assert_eq!(
        values(&mut session),
        json!(["false", "2.0", "1.0", "Hard", "Map"])
    );
    drop(session);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_list_shows_what_there_is_and_things_go_from_cell_to_cell() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("cells", &[]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let place = |scale: f32| json!({ "position": [0.0, 0.0, 0.0], "scale": [scale, scale, 1.0] });
    let things = json!({ "things": [
        thing(1, 0, "Quests", json!({ "Rows": {}, "Each": { "of": "quests" } })),
        thing(2, 1, "Line", json!({ "Text": { "words": "{number}. {item}" } })),
        thing(3, 2, "Mark", json!({ "Sprite": {} })),
        thing(4, 0, "Start", json!({ "Signals": { "list": [
            wired("Start", "", "Set", "", "quests = Find Ada; Go home", ""),
        ]}})),
        thing(5, 0, "Bag", json!({ "Place": place(2.0), "Sprite": { "layer": 5 }, "Holder": { "takes": "sword" } })),
        thing(6, 0, "Belt", json!({ "Place": place(4.0), "Sprite": { "layer": 9 }, "Holder": {}, "Signals": { "list": [
            wired("Drop", "sword", "Set", "", "worn = yes", ""),
        ]}})),
        thing(7, 5, "Sword", json!({ "Place": place(0.5), "Sprite": { "layer": 6 }, "Drag": { "kind": "sword" } })),
        thing(8, 6, "Apple", json!({ "Place": place(0.25), "Sprite": {}, "Drag": { "kind": "apple" } })),
    ]});
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 3);
    let lines = |session: &mut Session| {
        let (world, _) = session.parts();
        let texts = world.entities().filter_map(|own| {
            let thing = world.get::<thrust_play::Thing>(own)?;
            let text = world.get::<thrust_play::Text>(own)?;
            (thing.parent == 1 && crate::gadgets::is_copy(thing.id)).then(|| text.words.clone())
        });
        let mut texts: Vec<_> = texts.collect();
        texts.sort();
        let marks = crate::widgets::all::<thrust_play::Sprite>(world).unwrap().len();
        (texts, marks)
    };
    let two = vec!["1. Find Ada".to_owned(), "2. Go home".to_owned()];
    assert_eq!(lines(&mut session), (two, 7));
    let (world, _) = session.parts();
    let known = world.resource_mut::<thrust_play::Values>();
    known.unwrap().set("quests", "1");
    steps(&mut session, 1);
    assert_eq!(lines(&mut session), (vec!["1. 1".to_owned()], 6));
    assert_eq!(carry(&mut session, 8, 5), (6, 0.25));
    assert_eq!(carry(&mut session, 7, 6), (5, 0.5));
    let (world, _) = session.parts();
    let bag = scene::find(world, 5).unwrap();
    world.get_mut::<thrust_play::Holder>(bag).unwrap().takes.clear();
    carry(&mut session, 7, 6);
    let parents = [7, 8].map(|id| home(&mut session, id));
    assert_eq!(parents, [(6, 0.25), (5, 0.5)]);
    assert_eq!(part(&mut session, 7, "Sprite")["layer"], 10);
    assert_eq!(values(&mut session), json!(["1", "true"]));
    drop(session);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn blocks_reach_every_value_of_every_thing() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let program = json!({
        "variables": [
            { "name": "seen", "kind": "text", "start": "" },
            { "name": "loud", "kind": "text", "start": "" },
        ],
        "stacks": [{ "blocks": [
            { "is": "when_start", "slots": [] },
            { "is": "put_value", "slots": ["Music.Toggle.on", "yes"] },
            { "is": "put_value", "slots": ["Music.Place.position.y", "4.5"] },
            { "is": "put_value", "slots": ["Bar.value", { "is": "larger", "slots": ["0.25", "0.5"] }] },
            { "is": "put_value", "slots": ["coins", "12"] },
            { "is": "set", "slots": ["seen", { "is": "value_at", "slots": ["coins"] }] },
            { "is": "if", "slots": [{ "is": "is_on", "slots": ["Music.Toggle.on"] }], "arms": [[
                { "is": "set", "slots": ["loud", { "is": "value_at", "slots": ["Bar.value"] }] },
            ]] },
        ]}],
    });
    let root = project("reach", &[("hero.blocks", &program.to_string())]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let things = json!({ "things": [
        thing(1, 0, "Hero", json!({ "Hero": {}, "Bar": {}, "Sprite": {} })),
        thing(2, 0, "Music", json!({ "Toggle": {}, "Place": {} })),
    ]});
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 3);
    assert_eq!(part(&mut session, 2, "Toggle")["on"], true);
    assert_eq!(part(&mut session, 2, "Place")["position"], json!([0.0, 4.5, 0.0]));
    let hero = part(&mut session, 1, "Hero");
    assert_eq!((&hero["seen"], &hero["loud"]), (&json!("12"), &json!("0.5")));
    drop(session);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_list_is_pulled_and_fields_keep_variables() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("pulled", &[]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let mut things = vec![
        thing(
            1,
            0,
            "List",
            json!({ "Rows": { "shown": 4, "pulls": true }, "Sprite": {} }),
        ),
        thing(
            2,
            0,
            "Age",
            json!({
                "Text": { "words": "" }, "Field": { "numbers": true, "greatest": 50.0, "shows": "age", "active": true },
            }),
        ),
    ];
    for row in 0..10 {
        things.push(thing(
            10 + row,
            1,
            &format!("Row {row}"),
            json!({ "Sprite": {}, "Press": {} }),
        ));
    }
    assert_eq!(
        session.load(&json!({ "things": things })).unwrap(),
        Vec::<String>::new()
    );
    let (world, _) = session.parts();
    let [list, row] = [1, 12].map(|id| scene::find(world, id).unwrap());
    let mut widgets = thrust_play::Widgets::default();
    let held = 1 << Button::Click as u32;
    let mut pull = |session: &mut Session, held: u32, rise: f32| {
        let under = Some(list);
        session
            .pull_list(&mut widgets, held, under, &[(list, rise)])
            .unwrap();
        let (world, _) = session.parts();
        world.resource_mut::<Controls>().unwrap().feed(held, Vec2::ZERO);
        world.get::<thrust_play::Rows>(list).unwrap().first
    };
    assert_eq!(pull(&mut session, held, 0.1), 0);
    let (world, _) = session.parts();
    world.get_mut::<Press>(row).unwrap().down = true;
    assert_eq!(pull(&mut session, held, 0.62), 2);
    assert!(!session.parts().0.get::<Press>(row).unwrap().down);
    assert_eq!(pull(&mut session, held, 9.0), 6);
    assert_eq!(pull(&mut session, held, 0.1), 0);
    assert_eq!(pull(&mut session, 0, 0.9), 0);
    session.widgets.typed = "7x3\n".into();
    session.step().unwrap();
    assert_eq!(part(&mut session, 2, "Text")["words"], "50");
    assert_eq!(values(&mut session), json!(["50.0"]));
    drop(session);
    std::fs::remove_dir_all(&root).unwrap();
}
