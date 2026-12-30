mod between;
mod cost;
mod guards;
mod records;
mod talks;
mod told;

use super::*;
use crate::part;
use crate::{Body, Place, Saves, resource};
use thrust_core::math::Vec3;

struct Hero {
    speed: f32,
    seen: String,
    aim: Vec3,
    memory: Memory,
}
part!(Hero {
    speed: 2.0,
    seen: String::new(),
    aim: Vec3::ZERO,
    memory: Memory::default()
});

struct Common {
    coins: f32,
}
resource!(Common { coins: 0.0 });

crate::rows!(Hero { speed, seen, aim });
crate::rows!(Common { coins });

impl Script for Hero {
    type Shared = Common;
    const FILE: usize = 0;
    const NAME: &'static str = "Hero";
    fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }
}

const HEAD: &str = "local Hero = part { speed = 2, seen = \"\", aim = vec(0, 0, 0) }\nshared { coins = 0 }\n";

fn types(registry: &mut Registry) {
    crate::engine_types(registry);
    registry.component::<Hero>();
    registry.resource::<Common>();
}

fn world_with(count: usize) -> World {
    let mut world = World::default();
    crate::begin(&mut world).unwrap();
    world.insert_resource(Common::default());
    if let Some(mut clock) = world.resource_mut::<crate::Clock>() {
        clock.delta = 0.5;
    }
    for _ in 0..count {
        world
            .spawn((Hero::default(), Place::default(), Body::default()))
            .unwrap();
    }
    world
}

fn kit_of(body: &str, live: bool, path: &'static str) -> &'static Kit {
    let text = Box::leak(format!("{HEAD}{body}").into_boxed_str());
    let tools: &[File] = Box::leak(Box::new([
        File {
            name: "hero",
            show: "scripts/hero.lua",
            path,
            text,
            shape: "fields.aim vec3,fields.seen text,fields.speed number,shared.coins number",
        },
        File {
            name: "tools",
            show: "scripts/tools.lua",
            path,
            text: "local tools = {}\nfunction tools.double(value) return value * 2 end\nreturn tools",
            shape: "",
        },
    ]));
    Box::leak(Box::new(Kit {
        files: if live { &tools[..1] } else { tools },
        types,
        copies: &[copy::<Hero>],
        live,
    }))
}

fn heroes(world: &mut World) -> Vec<(f32, String, Vec3, Vec3)> {
    let mut query = world.query::<(&Hero, &Place), ()>().unwrap();
    let query = query.on(world).unwrap();
    let rows = query.iter();
    rows.map(|(hero, place)| (hero.speed, hero.seen.clone(), hero.aim, place.position))
        .collect()
}

fn mistake(body: &str) -> String {
    let mut world = world_with(1);
    run::<Hero>(&mut world, kit_of(body, false, "")).unwrap();
    let log = world.resource::<EventLog>().unwrap();
    let last = log.since(0).last().map(|event| event.text.clone());
    last.unwrap_or_default()
}

#[test]
fn a_script_keeps_its_values_in_the_part_and_moves_its_thing() {
    let mut world = world_with(2);
    let kit = kit_of(
        "local tools = require \"tools\"
function Hero:start() self.seen = \"born\" shared.coins = shared.coins + 1 end
function Hero:update(delta)
  self.speed = tools.double(self.speed)
  self:move(self.speed * delta, 0, 0)
  self.y = self.x + 1
  self.aim = self:position() * 2 + vec(0, 0, 1)
  self:set(\"Body.velocity\", vec(1, 2, 3))
  self:set(\"Body.velocity\", self:get(\"Body.velocity\") * 2)
  self:remember(\"best\", shared.coins)
end",
        false,
        "",
    );
    run::<Hero>(&mut world, kit).unwrap();
    run::<Hero>(&mut world, kit).unwrap();
    let log = world.resource::<EventLog>().unwrap();
    assert_eq!(
        log.since(0).map(|event| event.text.clone()).collect::<Vec<_>>(),
        Vec::<String>::new()
    );
    for (speed, seen, aim, position) in heroes(&mut world) {
        assert_eq!((speed, seen.as_str()), (8.0, "born"));
        assert_eq!(position, Vec3::new(6.0, 7.0, 0.0));
        assert_eq!(aim, Vec3::new(12.0, 14.0, 1.0));
    }
    assert_eq!(world.resource::<Common>().unwrap().coins, 2.0);
    assert_eq!(world.resource::<Saves>().unwrap().number("best"), 2.0);
    let mut bodies = world.query::<&Body, ()>().unwrap();
    let bodies = bodies.on(&mut world).unwrap();
    assert!(
        bodies
            .iter()
            .all(|body| body.velocity == Vec3::new(2.0, 4.0, 6.0))
    );
}

#[test]
fn a_thing_takes_and_throws_the_body_in_front_of_it() {
    let mut world = world_with(1);
    let crates = [
        (7, "Crate", -2.0),
        (8, "Player", -1.0),
        (9, "Crate", 1.5),
        (10, "Crate", -3.5),
    ];
    for (id, name, z) in crates {
        let name = crate::Name { text: name.into() };
        let thing = crate::Thing { id, parent: 0 };
        let place = Place::at(Vec3::new(0.0, 0.0, z));
        world.spawn((thing, name, place, Body::default())).unwrap();
    }
    let kit = kit_of(
        "function Hero:update()
  self.seen = self:body_ahead(4, \"Player\") .. \" \" .. self:nearest_body(1.8, \"Player\")
    .. \" \" .. self:body_ahead(4) .. \" \" .. self:body_ahead(0.5)
  self:pull_body(7, self:from_own(0, 0, -1), 2)
  self:throw_body(9, vec(0, 3, 0))
  self.speed = self:pull_body(99, vec(0, 0, 0)) and 1 or 0
  self.aim = self:into_own(self:body_position(10))
end",
        false,
        "",
    );
    run::<Hero>(&mut world, kit).unwrap();
    let (speed, seen, aim, _) = heroes(&mut world).remove(0);
    assert_eq!((speed, seen.as_str()), (0.0, "7 9 8 0"));
    assert_eq!(aim, Vec3::new(0.0, 0.0, -3.5));
    let mut bodies = world.query::<(&crate::Thing, &Body), ()>().unwrap();
    let bodies = bodies.on(&mut world).unwrap();
    let speeds: Vec<_> = bodies
        .iter()
        .map(|(thing, body)| (thing.id, body.velocity))
        .collect();
    assert!(speeds.contains(&(7, Vec3::new(0.0, 0.0, 2.0))) && speeds.contains(&(9, Vec3::Y * 3.0)));
}

#[test]
fn copies_begin_with_their_own_call_and_things_can_go() {
    let mut world = world_with(1);
    let kit = kit_of(
        "function Hero:start() self:copy() self.speed = 9 end
function Hero:copied() self.seen = \"copy\" end
function Hero:message(name) if name == \"go\" and self.seen == \"\" then self:remove() end end",
        false,
        "",
    );
    run::<Hero>(&mut world, kit).unwrap();
    assert_eq!(heroes(&mut world).len(), 2);
    if let Some(mut radio) = world.resource_mut::<Radio>() {
        radio.send("go");
        radio.turn();
    }
    run::<Hero>(&mut world, kit).unwrap();
    let left = heroes(&mut world);
    assert_eq!((left.len(), left[0].0, left[0].1.as_str()), (1, 9.0, "copy"));
}

#[test]
fn mistakes_name_their_line_and_say_what_to_do() {
    let line = |body: &str| mistake(&format!("function Hero:update()\n{body}\nend"));
    for (body, words) in [
        ("self:move(\"a\", nil)", "move: value 1 has to be a number"),
        ("self.sped = 3", "`sped` is not known"),
        ("local a = self.sped", "`sped` is not known"),
        ("self.move(1, 2)", "with a colon"),
        ("count = 1", "local count"),
        ("shared.gems = 1", "`gems` is not shared"),
        ("local a = vec(1, 2) + nil", "a vector goes only"),
        ("self:set(\"Body.nothing\", 1)", "nothing at `Body.nothing`"),
        ("while true do end", "this never ends"),
        ("local a = nil + 1", "attempt to perform arithmetic"),
    ] {
        let text = line(body);
        assert!(text.starts_with("scripts/hero.lua:4: "), "{body}: {text}");
        assert!(text.contains(words), "{body}: {text}");
    }
    assert!(line("self.speed = \"fast\"").contains("`speed` has to be a number"));
    assert!(line("self.speed = 0 / 0").contains("`speed` has to be a number"));
    let text = mistake("function Hero:update( end");
    assert!(text.starts_with("scripts/hero.lua:3: "), "{text}");
}

#[test]
fn a_changed_file_is_taken_without_a_build_only_when_it_fits() {
    let path = std::env::temp_dir().join(format!("thrust-lua-{}.lua", std::process::id()));
    let shown: &'static str = Box::leak(path.to_string_lossy().into_owned().into_boxed_str());
    let write = |body: &str, seconds: u64| {
        std::fs::write(&path, body).unwrap();
        let time = SystemTime::now() + Duration::from_secs(seconds);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
        std::thread::sleep(LOOK + Duration::from_millis(30));
    };
    let one = "function Hero:update() self.seen = self.seen .. \"1\" end";
    write(&format!("{HEAD}{one}"), 1);
    let kit = kit_of(one, true, shown);
    let mut world = world_with(1);
    let mut engine = Engine::start(kit).unwrap();
    let mut step = |world: &mut World| {
        engine.look();
        let own = first(world);
        work::<Hero>(&engine, world, &[own]).unwrap()
    };
    assert_eq!(step(&mut world), None);
    write(&format!("{HEAD}{}", one.replace('1', "2")), 5);
    assert_eq!(step(&mut world), None);
    write(&format!("{HEAD}{} oops", one.replace('1', "3")), 9);
    assert_eq!(step(&mut world), None);
    write(&format!("local Hero = part {{ other = 1 }}\n{one}"), 13);
    assert_eq!(step(&mut world), None);
    assert_eq!(heroes(&mut world)[0].1, "1222");
    std::fs::remove_file(&path).unwrap();
}

fn first(world: &mut World) -> Entity {
    let mut query = world.query::<(Entity, &Hero), ()>().unwrap();
    let found = query.on(world).unwrap().iter().next().map(|(entity, _)| entity);
    found.unwrap()
}

fn story(body: &str, steps: usize) -> Vec<(f32, String, Vec3)> {
    let mut world = world_with(1);
    let kit = kit_of(body, true, "");
    let mut seen = Vec::new();
    for _ in 0..steps {
        run::<Hero>(&mut world, kit).unwrap();
        let (speed, text, _, place) = heroes(&mut world).remove(0);
        seen.push((speed, text, place));
    }
    seen
}

#[test]
fn a_script_waits_and_goes_on_where_it_was() {
    let seen = story(
        "function Hero:hop(count)
  for i = 1, count do
    self.seen = self.seen .. i
    wait()
  end
end
Hero:when(\"start\", function(self)
  self:hop(2)
  wait(1)
  while self.speed < 5 do
    if self.speed == 4 then break end
    self.speed = self.speed + 1
    wait()
  end
  self:glide(1, 3, 0)
  self.seen = self.seen .. \"!\"
end)
Hero:when(function(self) return self.speed > 3 end, function(self) shared.coins = shared.coins + 1 end)",
        10,
    );
    let texts: Vec<_> = seen.iter().map(|(_, text, _)| text.as_str()).collect();
    assert_eq!(texts[..3], ["1", "12", "12"]);
    assert_eq!(
        seen.iter().map(|(speed, ..)| *speed).collect::<Vec<_>>()[2..7],
        [2.0, 3.0, 4.0, 4.0, 4.0]
    );
    assert_eq!(seen[5].2.x, 1.5);
    assert_eq!((seen[6].2.x, texts[6]), (3.0, "12!"));
}

#[test]
fn a_message_to_one_thing_comes_to_its_script_only() {
    let kit = kit_of(
        "function Hero:message(name) self.seen = self.seen .. name .. \" \" end",
        false,
        "",
    );
    let mut world = world_with(2);
    let mut heroes_of = world.query::<(Entity, &Hero), ()>().unwrap();
    let first = heroes_of.on(&mut world).unwrap().iter().next().unwrap().0;
    let mut radio = world.resource_mut::<Radio>().unwrap();
    radio.send("all");
    radio.post("hit", "5", Some(first));
    radio.turn();
    drop(radio);
    run::<Hero>(&mut world, kit).unwrap();
    let seen: Vec<_> = heroes(&mut world).into_iter().map(|(_, seen, ..)| seen).collect();
    assert_eq!(seen, ["all hit ", "all "]);
}

#[test]
fn a_loop_that_never_ends_is_stopped_whatever_catches_its_error() {
    let forever = "function() while true do end end";
    for body in [
        format!("while true do pcall({forever}) end"),
        format!("while true do pcall(pcall, {forever}) end"),
        format!("while true do xpcall({forever}, function(text) return text end) end"),
        format!("while true do xpcall({forever}, {forever}) end"),
        format!("pcall({forever}) self.seen = \"on\""),
    ] {
        let text = mistake(&format!("function Hero:update()\n{body} end"));
        assert_eq!(text, "scripts/hero.lua:4: this never ends", "{body}");
    }
    let caught = "local good, text = pcall(error, \"no\", 0) local ok, sum = xpcall(math.max, print, 1, 2)
if good or text ~= \"no\" or not ok or sum ~= 2 or coroutine then error(\"wrong\") end";
    assert_eq!(mistake(&format!("function Hero:update()\n{caught} end")), "");
}

#[test]
fn a_script_that_takes_all_memory_is_stopped_and_the_values_stay() {
    let body = "function Hero:update()
  if shared.coins == 0 then shared.coins = 5 end
  local text = \"x\"
  while true do text = text .. text end
end";
    let mut world = world_with(2);
    let kit = kit_of(body, false, "");
    (0..3).for_each(|_| run::<Hero>(&mut world, kit).unwrap());
    let log = world.resource::<EventLog>().unwrap();
    let text = log.since(0).last().unwrap().text.clone();
    assert!(
        text.starts_with("scripts/hero.lua:1: the scripts need more than 512 MB"),
        "{text}"
    );
    assert_eq!(world.resource::<Common>().unwrap().coins, 5.0);
    let heap = "kept = kept or {}\nfunction Hero:update()
  shared.coins = shared.coins + 1
  for at = 1, 1e6 do kept[#kept + 1] = (\"x\"):rep(1000) .. at end
end";
    let mut world = world_with(1);
    let kit = kit_of(&format!("local {}", heap.replace("kept or ", "")), false, "");
    (0..4).for_each(|_| run::<Hero>(&mut world, kit).unwrap());
    assert!(world.resource::<Common>().unwrap().coins >= 1.0);
}

#[test]
fn waiting_in_a_wrong_place_is_explained() {
    let said = |body: &str| mistake(body);
    assert!(said("function Hero:update() wait(1) end").contains("hero.lua:3: `update` cannot wait"));
    assert!(
        said("local f = function() wait(1) end\nfunction Hero:update() f() end").contains("line of its own")
    );
    let text = said(
        "Hero:when(\"start\", function(self)\n  while true do\n  self.x = 1 if self.x < 0 then wait() end end\nend)",
    );
    assert!(text.contains("never ends"), "{text}");
    assert!(said("Hero:when(\"fly\", function(self) end)").contains("hero.lua:3: write :when"));
    assert!(said("Hero:when(\"start\", function(self)\n\n  wait()\n  self.nothing = 1\nend)").is_empty());
}

#[test]
fn values_come_back_whatever_a_script_puts_into_them() {
    let kit = kit_of(
        "function Hero:update(delta)
    self.aim = self.aim + vec(1, 0.5, 0) * 2
    self.speed = nil
    self.speed = 0.1
    self.seen = 4.5
    self.y = self.time
end",
        false,
        "",
    );
    let mut world = world_with(2);
    world.resource_mut::<crate::Clock>().unwrap().time = 0.7;
    run::<Hero>(&mut world, kit).unwrap();
    run::<Hero>(&mut world, kit).unwrap();
    for (speed, seen, aim, place) in heroes(&mut world) {
        assert_eq!((speed, seen.as_str(), place.y), (0.1, "4.5", 0.7));
        assert_eq!(aim, Vec3::new(4.0, 2.0, 0.0));
    }
}

#[test]
fn a_plain_table_is_a_vector_too_and_a_wrong_value_is_named() {
    let plain = kit_of(
        "function Hero:update() self.aim = { x = 1, y = 2, z = 3 } end",
        false,
        "",
    );
    let mut world = world_with(1);
    run::<Hero>(&mut world, plain).unwrap();
    assert_eq!(heroes(&mut world)[0].2, Vec3::new(1.0, 2.0, 3.0));
    let wrong = kit_of("function Hero:update() self.aim = 5 end", true, "");
    let error = run::<Hero>(&mut world_with(1), wrong).unwrap_err();
    assert!(
        error.message.contains("`aim` has to be vec(x, y, z), not 5"),
        "{}",
        error.message
    );
}
