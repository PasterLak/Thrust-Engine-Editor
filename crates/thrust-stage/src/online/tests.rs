use super::lines::{Hosting, Joined};
use super::{Online, Time, things};
use crate::session::{STEP, Session};
use serde_json::{Value, json};
use thrust_core::math::Vec3;
use thrust_ecs::Entity;
use thrust_net::{Guest, GuestDesc, Host, HostDesc, LoopNet, Storm, Weather};
use thrust_play::{
    Body, Camera, Elsewhere, Lamp, Level, Look, Multiplayer, Name, NetState, Place, Radio, Synced, Values,
};

struct Table {
    sides: Vec<Session>,
    net: LoopNet,
    host: u32,
    now: f64,
}

fn thing(id: u32, parent: u32, name: &str, at: [f32; 3], more: Value) -> Value {
    let mut parts = json!({ "Name": { "text": name }, "Place": { "position": at } });
    parts
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    json!({ "id": id, "parent": parent, "parts": parts })
}

fn yard() -> Value {
    json!({ "world": { "Multiplayer": { "messages": "goal", "values": "score" } }, "things": [
        thing(1, 0, "Ground", [0.0; 3], json!({ "Look": { "shape": "Plane" }, "Body": { "motion": "Fixed" }, "Place": { "scale": [60, 1, 60] } })),
        thing(2, 0, "Hero", [0.0, 1.0, 0.0], json!({
            "Look": {}, "Body": { "upright": true }, "Synced": { "whose": "EachPlayer", "fields": "Lamp.power" }, "Lamp": {}
        })),
        thing(3, 2, "Eye", [0.0, 1.0, 0.0], json!({ "Camera": {} })),
        thing(4, 0, "Crate", [5.0, 0.5, 0.0], json!({ "Look": {}, "Body": {}, "Synced": { "taken": true } })),
        thing(5, 0, "Coin", [9.0, 1.0, 0.0], json!({ "Look": {}, "Synced": {} })),
    ] })
}

fn session(now: f64) -> Session {
    let root = std::env::temp_dir().join("thrust-online-tests");
    let mut session = Session::built(&thrust_play::lua::slots::PROJECT, &root).unwrap();
    session.load(&yard()).unwrap();
    session.call("yard");
    session.online.time = Time::Told(now);
    session
}

impl Table {
    fn new() -> Self {
        let net = LoopNet::default();
        let mut host = session(0.0);
        let link = net.link();
        let address = link.address();
        let wire = Host::new(Storm::new(link, Weather::default(), 1), HostDesc::default()).unwrap();
        host.online.open(Box::new(Hosting(wire)), true);
        host.step().unwrap();
        host.online.fresh = true;
        Self {
            sides: vec![host],
            net,
            host: address,
            now: 0.0,
        }
    }

    fn join(&mut self) {
        let mut guest = session(self.now);
        guest.step().unwrap();
        let weather = Weather {
            delay: 0.05,
            jitter: 0.01,
            loss: 0.05,
            ..Weather::default()
        };
        let link = Storm::new(self.net.link(), weather, 7 + self.sides.len() as u64);
        let wire = Guest::new(link, self.host, GuestDesc::default());
        guest.online.open(Box::new(Joined(wire)), false);
        self.sides.push(guest);
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 {
            self.now += f64::from(STEP);
            for side in &mut self.sides {
                side.online.time = Time::Told(self.now);
                side.step().unwrap();
                let next = side
                    .world
                    .resource_mut::<Level>()
                    .map(|mut own| std::mem::take(&mut own.next));
                if let Some(next) = next.filter(|next| !next.is_empty()) {
                    side.enter(&yard(), &next).unwrap();
                }
            }
        }
    }

    fn find(&self, side: usize, name: &str) -> Option<Entity> {
        let world = &self.sides[side].world;
        world
            .entities()
            .find(|own| world.get::<Name>(*own).is_some_and(|own| own.text == name))
    }

    fn place(&self, side: usize, name: &str) -> Vec3 {
        let own = self.find(side, name).unwrap();
        self.sides[side].world.get::<Place>(own).unwrap().position
    }

    fn away(&self, side: usize, name: &str) -> bool {
        let own = self.find(side, name).unwrap();
        self.sides[side].world.get::<Elsewhere>(own).is_some()
    }
}

#[test]
fn players_see_each_other_and_what_the_host_moves() {
    let mut table = Table::new();
    table.join();
    table.run(2.0);
    table.join();
    table.run(2.0);
    for side in 0..3 {
        let own = table.sides[side].world.resource::<Multiplayer>().unwrap();
        assert_eq!((own.me, own.count), (side as u32 + 1, 3), "{}", own.trouble);
        assert_eq!(own.state == NetState::Hosting, side == 0);
        for other in 1..=3 {
            let name = format!("Hero ({other})");
            assert_eq!(
                table.find(side, &name).is_some(),
                other != side + 1,
                "{side} {other}"
            );
        }
        assert!(table.find(side, "Hero").is_some() && !table.away(side, "Hero"));
        assert_eq!(table.away(side, "Crate"), side != 0);
        let world = &table.sides[side].world;
        let eyes = world.entities().filter(|own| world.get::<Camera>(*own).is_some());
        assert_eq!(eyes.count(), 1);
    }
    assert!((table.place(1, "Hero").x - 1.5).abs() < 0.1);
    for _ in 0..60 {
        let hero = table.find(1, "Hero").unwrap();
        let world = &mut table.sides[1].world;
        world.get_mut::<Body>(hero).unwrap().velocity.z = 3.0;
        table.run(1.0 / 60.0 + 1e-4);
    }
    table.run(1.0);
    let own = table.place(1, "Hero");
    assert!(own.z > 1.5, "{own}");
    for side in [0, 2] {
        let seen = table.place(side, "Hero (2)");
        assert!(seen.distance(own) < 0.05, "{seen} {own}");
    }
    let crate_ = table.find(0, "Crate").unwrap();
    table.sides[0].world.get_mut::<Place>(crate_).unwrap().position = Vec3::new(5.0, 3.0, 2.0);
    table.run(2.0);
    for side in [1, 2] {
        assert!(table.place(side, "Crate").distance(table.place(0, "Crate")) < 0.02);
    }
}

#[test]
fn changes_messages_values_and_ends_reach_everyone_also_late() {
    let mut table = Table::new();
    table.join();
    table.run(2.0);
    let coin = table.find(1, "Coin").unwrap();
    table.sides[1].world.despawn(coin);
    let hero = table.find(1, "Hero").unwrap();
    let world = &mut table.sides[1].world;
    world.get_mut::<Lamp>(hero).unwrap().power = 77.0;
    world.get_mut::<Look>(hero).unwrap().color = Vec3::new(1.0, 0.0, 0.0);
    world.resource_mut::<Values>().unwrap().set("score", "5");
    world.resource_mut::<Values>().unwrap().set("own", "5");
    world.resource_mut::<Radio>().unwrap().post("goal", "left", None);
    let side = &mut table.sides[1];
    side.online.tell_messages(&mut side.world);
    let mut heard = 0;
    for _ in 0..60 {
        table.run(1.0 / 60.0 + 1e-4);
        heard += usize::from(table.sides[0].world.resource::<Radio>().unwrap().heard("goal"));
    }
    assert_eq!(heard, 1);
    table.join();
    table.run(2.0);
    for side in [0, 2] {
        assert!(table.find(side, "Coin").is_none());
        let own = table.find(side, "Hero (2)").unwrap();
        let world = &table.sides[side].world;
        assert_eq!(world.get::<Lamp>(own).unwrap().power, 77.0);
        assert_eq!(world.get::<Look>(own).unwrap().color.y, 0.0);
        let values = world.resource::<Values>().unwrap();
        assert_eq!((values.get("score"), values.get("own")), (Some("5"), None));
    }
    let enemy = table.find(2, "Hero (2)").unwrap();
    table.sides[2].world.get_mut::<Lamp>(enemy).unwrap().power = 11.0;
    table.run(1.0);
    for (side, name) in [(0, "Hero (2)"), (1, "Hero")] {
        let own = table.find(side, name).unwrap();
        assert_eq!(table.sides[side].world.get::<Lamp>(own).unwrap().power, 11.0);
    }
    table.sides[1].world.resource_mut::<Multiplayer>().unwrap().leave = true;
    table.run(11.5);
    assert!(table.find(0, "Hero (2)").is_none() && table.find(2, "Hero (2)").is_none());
    assert!(table.find(1, "Hero (1)").is_none() && !table.away(1, "Crate"));
    assert_eq!(
        table.sides[1].world.resource::<Multiplayer>().unwrap().state,
        NetState::Alone
    );
}

#[test]
fn what_a_player_makes_or_pushes_is_theirs() {
    let mut table = Table::new();
    table.join();
    table.join();
    table.run(2.0);
    let world = &mut table.sides[1].world;
    let bullet = (
        Name {
            text: "Bullet".into(),
        },
        Place {
            position: Vec3::new(0.0, 2.0, 5.0),
            ..Place::default()
        },
        thrust_play::Thing::default(),
        Synced::default(),
    );
    let bullet = world.spawn(bullet).unwrap();
    table.run(1.0);
    assert!(table.away(0, "Bullet") && table.away(2, "Bullet") && !table.away(1, "Bullet"));
    table.sides[1].world.despawn(bullet);
    table.run(1.0);
    assert!(table.find(0, "Bullet").is_none() && table.find(2, "Bullet").is_none());
    let third = table.find(2, "Hero").unwrap();
    table.sides[2].world.get_mut::<Place>(third).unwrap().position.z = -6.0;
    table.run(0.5);
    let hero = table.find(1, "Hero").unwrap();
    for _ in 0..120 {
        table.sides[1].world.get_mut::<Body>(hero).unwrap().velocity.x = 3.0;
        table.run(1.0 / 60.0 + 1e-4);
    }
    let own = table.place(1, "Crate").x;
    assert!(own > 5.5, "{own}");
    table.run(1.2);
    for side in [0, 2] {
        assert!((table.place(side, "Crate").x - table.place(1, "Crate").x).abs() < 0.1);
    }
    table.sides[1].world.get_mut::<Place>(hero).unwrap().position.x = -3.0;
    table.run(4.0);
    assert!(!table.away(0, "Crate") && table.away(1, "Crate"));
    assert!((table.place(0, "Crate").x - table.place(1, "Crate").x).abs() < 0.02);
}

#[test]
fn everyone_follows_the_host_into_the_next_scene() {
    let mut table = Table::new();
    table.join();
    table.run(2.0);
    table.sides[1]
        .world
        .resource_mut::<Level>()
        .unwrap()
        .go_with("else", "");
    table.run(0.5);
    assert_eq!(table.sides[1].world.resource::<Level>().unwrap().name, "yard");
    table.sides[0]
        .world
        .resource_mut::<Level>()
        .unwrap()
        .go_with("cave", "gift");
    table.run(2.0);
    for side in 0..2 {
        assert_eq!(table.sides[side].world.resource::<Level>().unwrap().name, "cave");
        let other = format!("Hero ({})", 2 - side);
        assert!(table.find(side, &other).is_some());
        let heroes = table.sides[side]
            .world
            .entities()
            .filter(|own| table.sides[side].world.get::<Synced>(*own).is_some());
        assert_eq!(heroes.count(), 4);
    }
}

#[test]
fn a_game_is_found_and_joined_over_real_sockets() {
    let port = 20_000 + std::process::id() % 30_000;
    let mut sides = [session(0.0), session(0.0)];
    for side in &mut sides {
        side.online.time = Time::Real(std::time::Instant::now());
        side.online.stay_here();
        side.world.resource_mut::<Multiplayer>().unwrap().port = port;
    }
    let change = |side: &mut Session, work: &dyn Fn(&mut Multiplayer)| {
        work(&mut side.world.resource_mut::<Multiplayer>().unwrap());
    };
    change(&mut sides[0], &|own| (own.host, own.name) = (true, "Ann".into()));
    change(&mut sides[1], &|own| {
        (own.search, own.name) = (true, "Bob".into())
    });
    let mut asked = false;
    for _ in 0..600 {
        for side in &mut sides {
            side.step().unwrap();
            let next = side
                .world
                .resource_mut::<Level>()
                .map(|mut own| std::mem::take(&mut own.next));
            if let Some(next) = next.filter(|next| !next.is_empty()) {
                side.enter(&yard(), &next).unwrap();
                side.world.resource_mut::<Multiplayer>().unwrap().port = port;
            }
        }
        let own = sides[1].world.resource::<Multiplayer>().unwrap();
        assert!(own.trouble.is_empty(), "{}", own.trouble);
        let game = own.games.iter().find(|game| game.contains("Ann 1/4")).cloned();
        if let Some(game) = game.filter(|_| !asked) {
            asked = true;
            change(&mut sides[1], &|own| own.join.clone_from(&game));
        }
        let names = &sides[1].world.resource::<Multiplayer>().unwrap().names;
        let world = &sides[0].world;
        let came = world
            .entities()
            .any(|own| world.get::<Name>(own).is_some_and(|own| own.text == "Hero (2)"));
        if *names == ["Ann", "Bob"] && came {
            sides[0].load(&yard()).unwrap();
            assert!(!sides[0].online.is_on() && sides[1].online.is_on());
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{asked}");
}

#[test]
fn a_changed_program_cannot_reach_outside_the_game() {
    use super::things::is_tame;
    assert!(is_tame(
        &json!({ "Look": { "model": "models/fox.glb" }, "all": [1, "a: b"] })
    ));
    for path in [
        "../secret",
        "C:/Windows",
        "/etc/passwd",
        "a\\..\\b",
        "\\\\server\\x",
    ] {
        assert!(
            !is_tame(&json!({ "parts": [{ "Look": { "model": path } }] })),
            "{path}"
        );
    }
    let mut online = Online::new("Test");
    online.idle();
}

#[test]
fn paths_from_others_stay_inside_the_game() {
    for bad in [
        "../a.png",
        "a/..",
        "a\\..\\b",
        "/etc/a",
        "\\\\pc\\a",
        "C:/a",
        "c:a.png",
    ] {
        assert!(!things::is_tame(&json!({ "Look": [bad] })), "{bad}");
    }
    for good in ["assets/a.png", "1:05", "Wait...", "A: hello", ""] {
        assert!(things::is_tame(&json!(good)), "{good}");
    }
}
