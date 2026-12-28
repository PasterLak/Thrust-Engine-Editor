use super::*;
use crate::{Body, Lamp, Look, Menu, Place, Thing, Touch, Track, begin, engine_types};
use thrust_core::math::Vec3;
use thrust_ecs::WorldLimits;

fn signal(when: When, of: &str, does: Deed, to: &str, what: &str) -> Signal {
    Signal {
        when,
        of: of.into(),
        does,
        to: to.into(),
        what: what.into(),
        ..Signal::default()
    }
}

fn stage() -> (World, Registry) {
    let mut world = World::new(WorldLimits::default());
    begin(&mut world).unwrap();
    let mut registry = Registry::default();
    engine_types(&mut registry);
    (world, registry)
}

fn named(world: &mut World, id: u32, parent: u32, name: &str, list: Vec<Signal>) -> Entity {
    let signals = Signals {
        list,
        ..Signals::default()
    };
    let name = Name { text: name.into() };
    let parts = (
        Thing { id, parent },
        name,
        Place::default(),
        Look::default(),
        signals,
    );
    world.spawn(parts).unwrap()
}

fn hides(world: &World, entity: Entity) -> bool {
    world.get::<Look>(entity).unwrap().hidden
}

#[test]
fn a_touch_opens_a_door_and_removes_the_coin() {
    let (mut world, registry) = stage();
    let door = named(&mut world, 1, 0, "Door", Vec::new());
    let handle = named(&mut world, 2, 1, "Handle", Vec::new());
    let list = vec![
        signal(When::Touch, "Player", Deed::Hide, "Door", ""),
        signal(When::Touch, "Player", Deed::Push, OTHER, "0 5 0"),
        signal(When::Touch, "Player", Deed::Remove, "", ""),
    ];
    let coin = named(&mut world, 3, 0, "Coin", list);
    let stranger = named(&mut world, 4, 0, "Rock", Vec::new());
    let player = named(&mut world, 5, 0, "Player 2", Vec::new());
    world.insert(player, (Body::default(),)).unwrap();
    for (other, open) in [(stranger, false), (player, true)] {
        world.resource_mut::<Touches>().unwrap().list = vec![Touch {
            first: other,
            second: coin,
            speed: 0.0,
        }];
        play_signals(&mut world, &registry, 0.1, false).unwrap();
        assert_eq!([hides(&world, door), hides(&world, handle)], [open; 2]);
        assert_eq!(world.contains(coin), !open);
    }
    assert_eq!(world.get::<Body>(player).unwrap().velocity, Vec3::Y * 5.0);
}

#[test]
fn signals_wait_repeat_and_run_once() {
    let (mut world, registry) = stage();
    let mut late = signal(When::Start, "", Deed::Animate, "", "");
    late.wait = 0.25;
    let mut once = signal(When::Every, "0.1", Deed::Set, "", "Lamp.power + 2");
    once.once = true;
    let list = vec![
        late,
        once,
        signal(When::Every, "0.2", Deed::Set, "", "Lamp.reach*2"),
    ];
    let lamp = named(&mut world, 1, 0, "Lamp", list);
    let lit = Lamp {
        power: 1.0,
        reach: 1.0,
        ..Lamp::default()
    };
    let track = Track {
        playing: false,
        ..Track::default()
    };
    world.insert(lamp, (lit, track)).unwrap();
    for step in 1..=4 {
        play_signals(&mut world, &registry, 0.1, false).unwrap();
        assert_eq!(world.get::<Track>(lamp).unwrap().playing, step > 3, "{step}");
    }
    let lamp = world.get::<Lamp>(lamp).unwrap();
    assert_eq!((lamp.power, lamp.reach), (3.0, 4.0));
}

#[test]
fn mistakes_are_told_and_change_nothing() {
    let (mut world, registry) = stage();
    let list = vec![
        signal(When::Start, "", Deed::Set, "", "Lamp.nothing = 3"),
        signal(When::Start, "", Deed::Hide, "Nobody", ""),
        signal(When::Start, "", Deed::Tell, "", "ready"),
        signal(When::Start, "", Deed::Copy, "", ""),
    ];
    let own = named(&mut world, 1, 0, "Box", list);
    let before = world.len();
    play_signals(&mut world, &registry, 0.1, false).unwrap();
    assert_eq!(world.len(), before + 1);
    assert_eq!(world.resource::<Radio>().unwrap().said, ["ready"]);
    let log = world.resource::<thrust_core::EventLog>().unwrap();
    assert_eq!(
        log.since(0).filter(|entry| entry.code == "signal.fault").count(),
        2
    );
    assert!(!hides(&world, own));
}

#[test]
fn what_repeats_keeps_its_pace() {
    let (mut world, registry) = stage();
    let list = vec![signal(When::Every, "0.25", Deed::Set, "", "Lamp.power + 1")];
    let lamp = named(&mut world, 1, 0, "Lamp", list);
    let lit = Lamp {
        power: 0.0,
        ..Lamp::default()
    };
    world.insert(lamp, (lit,)).unwrap();
    for _ in 0..100 {
        play_signals(&mut world, &registry, 0.1, false).unwrap();
    }
    assert_eq!(world.get::<Lamp>(lamp).unwrap().power, 40.0);
}

#[test]
fn a_copy_does_not_take_over_what_still_waits() {
    let (mut world, registry) = stage();
    let mut late = signal(When::Start, "", Deed::Remove, "", "");
    late.wait = 0.25;
    let list = vec![late, signal(When::Hear, "more", Deed::Copy, "", "")];
    let own = named(&mut world, 1, 0, "Box", list);
    play_signals(&mut world, &registry, 0.1, false).unwrap();
    world.resource_mut::<Radio>().unwrap().heard = vec!["more".into()];
    let before = world.len();
    play_signals(&mut world, &registry, 0.1, false).unwrap();
    Me::new(&mut world, own, &[], [false; 2]).copy("");
    assert_eq!(world.len(), before + 2);
    world.resource_mut::<Radio>().unwrap().heard.clear();
    for _ in 0..5 {
        play_signals(&mut world, &registry, 0.1, false).unwrap();
    }
    assert!(!world.contains(own));
    assert_eq!(world.len(), before + 1);
}

#[test]
fn a_copy_of_a_moving_thing_moves_where_it_was_made() {
    let (mut world, registry) = stage();
    let own = named(
        &mut world,
        1,
        0,
        "Gun",
        vec![signal(When::Hear, "fire", Deed::Copy, "Coin", "")],
    );
    world.get_mut::<Place>(own).unwrap().position = Vec3::X * 5.0;
    let coin = named(&mut world, 2, 0, "Coin", Vec::new());
    let frame = |at: f32| crate::Frame {
        at,
        position: Vec3::Y * at,
        ..crate::Frame::default()
    };
    let track = Track {
        frames: vec![frame(0.0), frame(4.0)],
        ease: false,
        ..Track::default()
    };
    world.insert(coin, (track,)).unwrap();
    crate::play_tracks(&mut world, &registry, 1.0).unwrap();
    world.resource_mut::<Radio>().unwrap().heard = vec!["fire".into()];
    play_signals(&mut world, &registry, 0.1, false).unwrap();
    crate::play_tracks(&mut world, &registry, 1.0).unwrap();
    let copies = world.entities().filter(|one| *one != coin && *one != own);
    let places: Vec<_> = copies.filter_map(|one| world.get::<Place>(one)).collect();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].position.x, 5.0);
    assert_eq!(world.get::<Place>(coin).unwrap().position.x, 0.0);
}

#[test]
fn a_menu_is_closed_from_inside_and_the_game_is_saved() {
    let (mut world, registry) = stage();
    let menu = named(&mut world, 1, 0, "Pause", Vec::new());
    let other = named(&mut world, 2, 0, "Options", Vec::new());
    for own in [menu, other] {
        let open = Menu {
            open: true,
            ..Menu::default()
        };
        world.insert(own, (open,)).unwrap();
    }
    named(&mut world, 3, 1, "Row", Vec::new());
    let list = vec![
        signal(When::Click, "", Deed::Save, "", "one"),
        signal(When::Click, "", Deed::Close, "", ""),
        signal(When::Click, "", Deed::Open, "Options", STAY),
        signal(When::Click, "", Deed::Rebind, "", "Jump"),
        signal(When::Click, "", Deed::Scene, "", "Cave"),
        signal(When::Click, "", Deed::Quit, "", ""),
    ];
    let button = named(&mut world, 4, 3, "Continue", list);
    let press = Press {
        clicked: true,
        ..Press::default()
    };
    world.insert(button, (press,)).unwrap();
    play_signals(&mut world, &registry, 0.1, true).unwrap();
    let open = [menu, other].map(|menu| world.get::<Menu>(menu).unwrap().open);
    assert_eq!(open, [false, true]);
    assert_eq!(world.resource::<crate::Saves>().unwrap().save, "one");
    assert_eq!(world.resource::<crate::Binds>().unwrap().waits(), Some("Jump"));
    let level = world.resource::<crate::Level>().unwrap();
    assert!(level.quit && level.next == "Cave");
}
