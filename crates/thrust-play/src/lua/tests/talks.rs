use super::told::{kit, play};
use super::*;
use crate::blocks::TalkState;
use crate::{Button, Clock, Controls};

const TALK: &str = "function ask_name() {
    answer = ask([\"Ada\", \"Bruno\"])
    return \"{answer}!\"
}
function mark(text) { seen = \"{seen}{text} \" }
when start {
    tell(\"Hello\")
    mark(\"told\")
    who = ask_name()
    mark(who)
    talk {
        \"One\" once { mark(\"one\") }
        \"Two\" if speed > 2 { mark(\"two\") }
        \"Three\" {
            speed = 3
            choose {
                \"Yes\" { mark(\"yes\") }
                \"No\" { break }
            }
        }
    }
    tell(\"Walk\", until: coins = 1)
    mark(\"over\")
}
every step { if talking() { aim = vec(1, 0, 0) } else { aim = vec(0, 0, 0) } }
";

fn step(world: &mut World, kit: &'static Kit, buttons: &[Button]) -> String {
    if let Some(mut clock) = world.resource_mut::<Clock>() {
        clock.time += clock.delta;
    }
    if world.resource::<Controls>().is_none() {
        world.insert_resource(Controls::default());
    }
    if let Some(mut controls) = world.resource_mut::<Controls>() {
        let look = thrust_core::math::Vec2::ZERO;
        controls.settle();
        controls.feed(0, look);
        controls.feed(buttons.iter().fold(0, |all, own| all | 1 << *own as u32), look);
    }
    play(world, kit, 1)[0].1.trim().to_owned()
}

fn choices(world: &World) -> Vec<String> {
    world.resource::<TalkState>().unwrap().choices.clone()
}

#[test]
fn a_talk_waits_for_the_player_and_remembers_what_was_asked() {
    let (mut world, kit) = (world_with(1), kit(TALK));
    world.resource_mut::<Clock>().unwrap().delta = 0.1;
    let go = &[Button::Use];
    assert_eq!(step(&mut world, kit, go), "");
    assert_eq!(world.resource::<TalkState>().unwrap().words, "Hello");
    assert_eq!(
        step(&mut world, kit, go),
        "",
        "the first press shows the whole text"
    );
    assert_eq!(step(&mut world, kit, go), "told");
    assert_eq!(choices(&world), ["Ada", "Bruno"]);
    assert_eq!(world.resource::<TalkState>().unwrap().words, "Hello");
    step(&mut world, kit, &[Button::Back]);
    assert_eq!(step(&mut world, kit, go), "told Bruno!");
    assert_eq!(choices(&world), ["One", "Three"]);
    assert_eq!(step(&mut world, kit, go), "told Bruno! one");
    assert_eq!(choices(&world), ["Three"]);
    step(&mut world, kit, go);
    assert_eq!(choices(&world), ["Yes", "No"]);
    step(&mut world, kit, go);
    assert_eq!(choices(&world), ["Two", "Three"]);
    step(&mut world, kit, &[Button::Forward]);
    step(&mut world, kit, go);
    step(&mut world, kit, &[Button::Forward]);
    assert_eq!(step(&mut world, kit, go), "told Bruno! one yes");
    let talk = world.resource::<TalkState>().unwrap();
    assert_eq!((talk.words.as_str(), talk.free), ("Walk", true));
    let own = first(&mut world);
    step(&mut world, kit, &[]);
    assert_eq!(world.get::<Hero>(own).unwrap().aim, Vec3::ZERO);
    assert_eq!(step(&mut world, kit, go), "told Bruno! one yes");
    world.resource_mut::<Common>().unwrap().coins = 1.0;
    assert_eq!(step(&mut world, kit, &[]), "told Bruno! one yes over");
}
