use super::*;

const GATE: &str = "when start {\n load_scene(\"scenes/cave.scene.json\", { door: \"left\", bag: [\"key\", 5], hero: { name: \"Ada\" } })\n}\n";
const CAVE: &str = "given door = \"\"\ngiven bag = []\ngiven hero = { name: \"\" }\ngiven level = 7\nseen = \"\"\ncame = 0\nwhen start {\n data = scene_data()\n if door = \"left\" and hero.name = \"Ada\" and level = 7 { came = bag.count }\n seen = \"{data.door} {data.bag.count} {data.bag[2] + 1} {data.hero.name} {data.none = nothing}\"\n save_game(\"one\")\n}\n";

fn given(session: &mut Session) -> serde_json::Value {
    let (world, _) = session.parts();
    let given = world.resource::<thrust_play::Level>().unwrap().given.clone();
    serde_json::from_str(&given).unwrap_or_default()
}

#[test]
fn a_scene_brings_values_into_the_next_one_and_keeps_them() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("brings", &[("gate.thrust", GATE), ("cave.thrust", CAVE)]);
    std::fs::create_dir_all(root.join("scenes")).unwrap();
    let scene = |part: &str| json!({ "version": 1, "things": [{ "id": 1, "parts": { "Name": { "text": "One" }, part: {} } }] });
    std::fs::write(root.join("scenes/cave.scene.json"), scene("Cave").to_string()).unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    session.load(&scene("Gate")).unwrap();
    steps(&mut session, 2);
    let (name, problems) = session.travel().unwrap().unwrap();
    assert_eq!((name.as_str(), problems.len()), ("cave", 0));
    steps(&mut session, 2);
    let cave = part(&mut session, 1, "Cave");
    assert_eq!(
        (&cave["seen"], &cave["came"]),
        (&json!("left 2 6 Ada true"), &json!(2.0))
    );
    let brought = given(&mut session);
    assert_eq!(brought["bag"][0], "key");
    session.travel().unwrap();
    session.hand(String::new());
    let (world, _) = session.parts();
    world.resource_mut::<thrust_play::Saves>().unwrap().load = "one".into();
    session.travel().unwrap().unwrap();
    assert_eq!(given(&mut session), brought);
    let (world, _) = session.parts();
    let one = world.entities().next().unwrap();
    thrust_play::blocks::Me::outside(world, one).restart();
    session.travel().unwrap().unwrap();
    assert_eq!(given(&mut session), brought);
    let (world, _) = session.parts();
    let one = world.entities().next().unwrap();
    thrust_play::blocks::Me::outside(world, one).load_scene("cave");
    session.travel().unwrap().unwrap();
    assert!(given(&mut session).is_null());
}
