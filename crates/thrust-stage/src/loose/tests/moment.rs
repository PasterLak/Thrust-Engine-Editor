use super::*;

const MAKER: &str = "front = \"\"\nfree = 0\nkept = \"\"\nwhen start {\n remember_text(\"hero\", \"Ada\")\n kept = recall_text(\"hero\")\n make(\"Lamp post\", 5, 1, 2)\n make(\"Nobody\")\n}\nevery step {\n front = thing_ahead(9)\n free = free_ahead(9)\n}\n";
const POST: &str = "turns = 0\nborn = 0\nwhen start { born += 1 }\nevery step { turns += delta }\n";

fn stage(name: &str) -> Session {
    let root = project(name, &[("maker.thrust", MAKER), ("post.thrust", POST)]);
    std::fs::create_dir_all(root.join("prefabs")).unwrap();
    let post = json!({ "name": "Lamp post", "things": [
        { "id": 1, "parent": 0, "parts": { "Name": { "text": "Post" }, "Place": { "position": [9, 9, 9] }, "Post": {} } },
        { "id": 2, "parent": 1, "parts": { "Name": { "text": "Bulb" }, "Place": { "position": [0, 3, 0] }, "Lamp": {} } },
    ] });
    std::fs::write(root.join("prefabs/Lamp post.json"), post.to_string()).unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let body = json!({ "motion": "Fixed", "solid": "Box" });
    let things = json!({ "things": [
        { "id": 1, "parts": { "Name": { "text": "Maker" }, "Place": {}, "Maker": {} } },
        { "id": 2, "parts": { "Name": { "text": "Wall" }, "Place": { "position": [0, 0, -4] }, "Body": body } },
    ] });
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    session
}

#[test]
fn a_script_makes_prefabs_and_knows_what_is_ahead() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut session = stage("making");
    steps(&mut session, 5);
    let maker = part(&mut session, 1, "Maker");
    assert_eq!((&maker["front"], &maker["kept"]), (&json!("Wall"), &json!("Ada")));
    let free = maker["free"].as_f64().unwrap();
    assert!((3.0..4.0).contains(&free), "{free}");
    assert_eq!(part(&mut session, 3, "Place")["position"], json!([5.0, 1.0, 2.0]));
    assert_eq!(part(&mut session, 4, "Place")["position"], json!([0.0, 3.0, 0.0]));
    assert_eq!(part(&mut session, 3, "Post")["born"], 1.0);
    let (world, _) = session.parts();
    assert_eq!(world.entities().count(), 4);
    let things = world
        .entities()
        .filter_map(|entity| world.get::<thrust_play::Thing>(entity));
    let mut family: Vec<_> = things.map(|thing| (thing.id, thing.parent)).collect();
    family.sort_unstable();
    assert_eq!(family, [(1, 0), (2, 0), (3, 0), (4, 3)]);
}

#[test]
fn time_passes_slower_and_a_shake_ends() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut session = stage("slower");
    steps(&mut session, 5);
    let turns = |session: &mut Session| part(session, 3, "Post")["turns"].as_f64().unwrap();
    let first = turns(&mut session);
    steps(&mut session, 60);
    let usual = turns(&mut session) - first;
    let change = |session: &mut Session, act: fn(&mut thrust_play::blocks::Moment)| {
        let (world, _) = session.parts();
        act(&mut world.resource_mut::<thrust_play::blocks::Moment>().unwrap());
    };
    change(&mut session, |moment| {
        moment.speed = 0.25;
        (moment.shake, moment.shake_left, moment.shake_time) = (1.0, 0.5, 0.5);
    });
    let swing = |session: &mut Session| {
        let (world, _) = session.parts();
        world
            .resource::<thrust_play::blocks::Moment>()
            .unwrap()
            .swing()
            .length()
    };
    let before = turns(&mut session);
    steps(&mut session, 5);
    assert!(swing(&mut session) > 0.0);
    steps(&mut session, 55);
    assert_eq!(swing(&mut session), 0.0);
    let slow = turns(&mut session) - before;
    assert!(
        (usual - 1.0).abs() < 0.03 && (slow - 0.25).abs() < 0.02,
        "{usual} {slow}"
    );
}

#[test]
fn small_helpers_of_numbers_and_lists() {
    let text = "a = 0\nb = 0\nc = 0\nd = 0\nfruit = \"\"\nwhen start {\n a = limit(7, 0, 5)\n b = mix(0, 10, 0.25)\n c = closer(0, 10, 3)\n d = closer(9, 10, 3)\n fruit = pick([\"fig\", \"fig\"])\n}\n";
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("helpers", &[("helper.thrust", text)]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let things = json!({ "things": [{ "id": 1, "parts": { "Helper": {} } }] });
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 2);
    let own = part(&mut session, 1, "Helper");
    let found = ["a", "b", "c", "d", "fruit"].map(|name| own[name].clone());
    assert_eq!(
        found,
        [json!(5.0), json!(2.5), json!(3.0), json!(10.0), json!("fig")]
    );
}

#[test]
fn rewinding_takes_the_time_back() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut session = stage("rewound");
    steps(&mut session, 40);
    let mut moment = session
        .world
        .resource_mut::<thrust_play::blocks::Moment>()
        .unwrap();
    moment.speed = 0.5;
    drop(moment);
    steps(&mut session, 40);
    let slow = session.time();
    assert!(slow < 1.1, "{slow}");
    session.rewind(30).unwrap();
    let step = session.at();
    assert!(step <= 30);
    assert_eq!(session.time(), step as f32 / 60.0);
}
