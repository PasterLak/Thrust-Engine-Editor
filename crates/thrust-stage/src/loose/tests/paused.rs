use super::*;
use thrust_ecs::Entity;
use thrust_play::{Bar, Clock, Menu, Touch, Touches};

const COUNT: &str = "local Count = part { turns = 0, passed = 0, bumps = 0, letters = 0 }
function Count:update(delta)
  self.turns = self.turns + 1
  self.passed = self.passed + delta
  if self.turns == 1 then self:send(\"hello\") end
end
function Count:touch()
  self.bumps = self.bumps + 1
end
function Count:message(name)
  self.letters = self.letters + 1
end";

fn open(session: &mut Session, menu: Entity, scripts: bool) {
    let mut menu = session.world.get_mut::<Menu>(menu).unwrap();
    (menu.open, menu.scripts) = (true, scripts);
}

#[test]
fn scripts_run_behind_a_pausing_menu_only_when_it_says_so() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("paused", &[("count.lua", COUNT)]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let place = json!({ "position": [0.0, 0.0, 0.0] });
    let things = json!({ "things": [
        { "id": 1, "parts": { "Place": place, "Count": {} } },
        { "id": 2, "parts": { "Menu": {} } },
        { "id": 3, "parts": { "Bar": { "message": "pulled" } } },
    ]});
    assert!(session.load(&things).unwrap().is_empty());
    let menu = scene::find(&session.world, 2).unwrap();
    let count = scene::find(&session.world, 1).unwrap();

    open(&mut session, menu, false);
    steps(&mut session, 3);
    assert_eq!(part(&mut session, 1, "Count")["turns"], 0.0);

    session.world.resource_mut::<Touches>().unwrap().list = vec![Touch {
        first: count,
        second: menu,
        speed: 1.0,
    }];
    open(&mut session, menu, true);
    steps(&mut session, 5);
    let own = part(&mut session, 1, "Count");
    assert_eq!((&own["turns"], &own["passed"]), (&json!(5.0), &json!(0.0)));
    assert_eq!((&own["bumps"], &own["letters"]), (&json!(0.0), &json!(1.0)));
    assert_eq!(session.at(), 0);
    let bar = scene::find(&session.world, 3).unwrap();
    session.world.get_mut::<Bar>(bar).unwrap().changed = true;
    steps(&mut session, 1);
    assert_eq!(part(&mut session, 1, "Count")["letters"], 2.0);
    assert_eq!(session.world.resource::<Touches>().unwrap().list.len(), 1);
    assert!(session.world.resource::<Clock>().unwrap().delta > 0.0);

    session.world.get_mut::<Menu>(menu).unwrap().open = false;
    steps(&mut session, 6);
    let own = part(&mut session, 1, "Count");
    assert_eq!(own["turns"], 12.0);
    assert!((own["passed"].as_f64().unwrap() - 0.1).abs() < 0.001);
    assert_eq!(session.at(), 6);
    drop(session);
    std::fs::remove_dir_all(root).unwrap();
}
