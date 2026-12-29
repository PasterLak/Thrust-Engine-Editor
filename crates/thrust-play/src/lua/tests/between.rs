use super::told::play;
use super::*;
use crate::Name;

fn kit(hero: &str, tools: &str, end: &str) -> &'static Kit {
    let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
    let hero = File {
        name: "hero",
        show: "scripts/hero.lua",
        path: "",
        text: leak(format!("{HEAD}{hero}")),
        shape: "",
    };
    let tools = File {
        name: "far_tools",
        show: leak(format!("scripts/far_tools.{end}")),
        path: "",
        text: leak(tools.to_owned()),
        shape: "",
    };
    Box::leak(Box::new(Kit {
        files: Box::leak(Box::new([hero, tools])),
        types,
        copies: &[copy::<Hero>],
        live: false,
    }))
}

fn add(world: &mut World, name: &str, x: f32) -> Entity {
    let name = Name { text: name.into() };
    let place = Place::at(Vec3::new(x, 0.0, 0.0));
    world.spawn((name, place, Hero::default())).unwrap()
}

#[test]
fn lua_calls_shared_functions_of_thrust_script() {
    let tools = "shared coins\nshared function half(value) { return value / 2 }\n\
                 shared function jump(far) {\n    x += half(far)\n    coins += 1\n    return x\n}\n\
                 shared function far(name) { return nearest(name).x }\n";
    let hero = "function Hero:start()\n\
                self.x = 1\n\
                self.speed = common(\"FarTools\").jump(self, 8)\n\
                self.seen = shared.coins .. \" \" .. common(\"far tools\").far(self, \"Door\")\nend";
    let mut world = world_with(0);
    let own = add(&mut world, "Hero", 0.0);
    world
        .spawn((Name { text: "Door".into() }, Place::at(Vec3::new(9.0, 0.0, 0.0))))
        .unwrap();
    play(&mut world, kit(hero, tools, "thrust"), 1);
    let hero = world.get::<Hero>(own).unwrap();
    assert_eq!((hero.speed, hero.seen.as_str()), (5.0, "1 9"));
}

#[test]
fn lua_offers_functions_that_keep_their_checks() {
    let tools = "function common.mix(self, one, two)\n    self.x = self.x + 1\n    return (one + two) / 2\nend\n\
                 function common.start(self) return 7 end";
    let hero = "function Hero:start()\n\
                local far = common(\"FarTools\")\n\
                self.speed = far.mix(self, 2, 4) + far.start(self)\nend";
    let mut world = world_with(1);
    assert_eq!(play(&mut world, kit(hero, tools, "lua"), 1)[0].0, 10.0);
    let wrong = "function Hero:start()\ncommon(\"FarTools\").mis(self)\nend";
    let kit = kit(wrong, tools, "lua");
    let kit = Box::leak(Box::new(Kit {
        files: kit.files,
        types,
        copies: &[],
        live: true,
    }));
    let error = run::<Hero>(&mut world_with(1), kit).unwrap_err();
    assert!(error.message.contains("hero.lua:4"), "{}", error.message);
    assert!(error.message.contains("no script has this shared function `mis`"));
}

#[test]
fn thrust_script_calls_functions_of_lua() {
    let tools = "function common.mix(self, one, two)\n    self.x = self.x + 1\n    return (one + two) / 2\nend\n\
                 function common.start(self) return 7 end";
    let text = "speed = 2\nseen = \"\"\naim = vec(0, 0, 0)\nshared coins = 0\n\
                when start {\n    speed = FarTools.mix(2, 4) + FarTools.start()\n    seen = \"{x}\"\n}\n";
    let mut files = kit("", tools, "lua").files.iter();
    let own = File {
        name: "hero",
        show: "scripts/hero.thrust",
        path: "",
        text,
        shape: "",
    };
    let tools = files.nth(1).unwrap();
    let tools = File {
        name: tools.name,
        show: tools.show,
        path: "",
        text: tools.text,
        shape: "",
    };
    let kit = Box::leak(Box::new(Kit {
        files: Box::leak(Box::new([own, tools])),
        types,
        copies: &[],
        live: false,
    }));
    let mut world = world_with(1);
    let seen = play(&mut world, kit, 1);
    assert_eq!(seen[0].0, 10.0);
}

#[test]
fn lua_holds_other_things_and_reaches_neighbours() {
    let hero = "function Hero:start()\n\
                if self.name ~= \"Hero\" then return end\n\
                local robot = nearest(\"Robot\")\n\
                robot.speed = robot.speed + 5\n\
                robot:put(4, 0, 0)\n\
                self:link(\"path\", self.name, robot)\n\
                self:set(\"Body.friction\", 0.25)\n\
                self.seen = self:distance_to(robot) .. \" \" .. #all(\"Robot\") .. \" \" .. thing(\"Door\").x\n\
                self.seen = self.seen .. \" \" .. self:next_on_way(\"path\", self.name, robot)\n\
                self.seen = self.seen .. \" \" .. self:get(\"Body.friction\")\n\
                self:say(robot)\nend";
    let mut world = world_with(0);
    let own = add(&mut world, "Hero", 0.0);
    world.insert(own, (Body::default(),)).unwrap();
    let near = add(&mut world, "Robot 2", 2.0);
    let far = add(&mut world, "Robot", 30.0);
    add(&mut world, "Door", 7.0);
    play(&mut world, kit(hero, "", "lua"), 1);
    let speed = |entity: Entity| world.get::<Hero>(entity).unwrap().speed;
    assert_eq!([speed(near), speed(far)], [7.0, 2.0]);
    let seen = &world.get::<Hero>(own).unwrap().seen;
    assert_eq!(seen, "4 2 7 Robot 2 0.25");
    assert_eq!(world.get::<crate::Speech>(own).unwrap().text, "Robot 2");
}
