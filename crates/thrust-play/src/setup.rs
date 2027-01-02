use crate::{
    Actor, Answers, Backdrop, Baked, Bar, Binds, Body, Camera, CameraArm, Car, CharacterController, Chase,
    Clock, Controls, Effect, Field, Gravity, Joint, Lamp, Land, Level, Look, Menu, Mix, Name, Picture, Place,
    Press, Radio, Saves, Scan, Screen, Signals, Sound, Space, Sparks, Speech, Sprite, Text, Thing, Tiles,
    Touches, Track, Tracked, Walker, Weather, Wheel,
};
use thrust_core::{EventLog, Result};
use thrust_ecs::World;
use thrust_reflect::Registry;

const EVENTS: usize = 1024;

pub const INNER: [&str; 30] = [
    "Thing",
    "Speech",
    "ShatterPiece",
    "Elsewhere",
    "Clock",
    "Controls",
    "Touches",
    "Level",
    "Radio",
    "TalkState",
    "Mix",
    "Moment",
    "Making",
    "Answers",
    "Values",
    "Saves",
    "NameIndex",
    "Phrasebook",
    "Rulebook",
    "Graphs",
    "GraphicsState",
    "Marks",
    "Stream",
    "Photo",
    "Reel",
    "FrameRate",
    "Monitor",
    "Phone",
    "Binds",
    "Sight",
];

pub fn engine_types(registry: &mut Registry) {
    registry
        .component::<Thing>()
        .component::<crate::Lasting>()
        .component::<Name>()
        .component::<Place>()
        .component::<Look>()
        .component::<Camera>()
        .component::<Lamp>()
        .component::<Baked>()
        .component::<Scan>()
        .component::<Screen>()
        .component::<crate::Scatter>()
        .component::<crate::Decals>()
        .component::<crate::Rooms>()
        .component::<crate::Profile>()
        .component::<crate::Lens>()
        .component::<Body>()
        .component::<crate::Collider>()
        .component::<Joint>()
        .component::<crate::Shatters>()
        .component::<crate::ShatterPiece>()
        .component::<crate::Synced>()
        .component::<crate::Elsewhere>()
        .component::<Car>()
        .component::<Wheel>()
        .component::<Chase>()
        .component::<Sound>()
        .component::<crate::Outline>()
        .component::<Sprite>()
        .component::<Backdrop>()
        .component::<crate::Polygon>()
        .component::<crate::Dock>()
        .component::<crate::Rows>()
        .component::<crate::Style>()
        .component::<Text>()
        .component::<Tiles>()
        .component::<crate::WorldPanel>()
        .component::<Press>()
        .component::<Bar>()
        .component::<Field>()
        .component::<Menu>()
        .component::<crate::Toggle>()
        .component::<crate::Choice>()
        .component::<crate::Feel>()
        .component::<crate::Tip>()
        .component::<crate::Drag>()
        .component::<crate::Holder>()
        .component::<crate::Thumb>()
        .component::<crate::Appear>()
        .component::<crate::Each>()
        .component::<CharacterController>()
        .component::<CameraArm>()
        .component::<Sparks>()
        .component::<Speech>()
        .component::<Track>()
        .component::<Tracked>()
        .component::<Actor>()
        .component::<Effect>()
        .component::<crate::Plume>()
        .component::<crate::Stir>()
        .component::<crate::Cloth>()
        .component::<crate::Pinch>()
        .component::<crate::Bones>()
        .component::<crate::Fingers>()
        .component::<crate::Grasp>()
        .component::<crate::Handheld>()
        .component::<Land>()
        .component::<Walker>()
        .component::<Signals>()
        .component::<crate::MoveRules>()
        .component::<crate::Mind>()
        .component::<crate::Formulas>()
        .resource::<crate::blocks::NameIndex>()
        .resource::<Clock>()
        .resource::<Controls>()
        .resource::<Weather>()
        .resource::<Picture>()
        .resource::<crate::Air>()
        .resource::<crate::Indoors>()
        .resource::<crate::Studio>()
        .resource::<crate::Acoustics>()
        .resource::<crate::Soundtrack>()
        .resource::<crate::Graphics>()
        .resource::<crate::GraphicsState>()
        .resource::<crate::FrameRate>()
        .resource::<crate::Monitor>()
        .resource::<crate::Multiplayer>()
        .resource::<crate::Phone>()
        .resource::<crate::Language>()
        .resource::<crate::Phrasebook>()
        .resource::<Gravity>()
        .resource::<Level>()
        .resource::<Touches>()
        .resource::<crate::Marks>()
        .resource::<crate::Stream>()
        .resource::<crate::Photo>()
        .resource::<crate::Reel>()
        .resource::<Space>()
        .resource::<Radio>()
        .resource::<crate::blocks::TalkState>()
        .resource::<Mix>()
        .resource::<crate::blocks::Moment>()
        .resource::<crate::blocks::Making>()
        .resource::<Answers>()
        .resource::<crate::Values>()
        .resource::<Saves>()
        .resource::<crate::Rulebook>()
        .resource::<crate::Graphs>()
        .resource::<Binds>()
        .resource::<crate::Sight>();
}

pub fn begin(world: &mut World) -> Result<()> {
    world.insert_resource(Clock::default());
    world.insert_resource(Weather::default());
    world.insert_resource(Picture::default());
    world.insert_resource(crate::Air::default());
    world.insert_resource(crate::Indoors::default());
    world.insert_resource(crate::Studio::default());
    world.insert_resource(crate::Acoustics::default());
    world.insert_resource(crate::Soundtrack::default());
    world.insert_resource(crate::Graphics::default());
    world.insert_resource(crate::GraphicsState::default());
    world.insert_resource(crate::FrameRate::default());
    world.insert_resource(crate::Monitor::default());
    world.insert_resource(crate::Multiplayer::default());
    world.insert_resource(crate::Phone::default());
    world.insert_resource(crate::Language::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Level::default());
    world.insert_resource(Touches::default());
    world.insert_resource(crate::Marks::default());
    world.insert_resource(crate::Stream::default());
    world.insert_resource(crate::Photo::default());
    world.insert_resource(crate::Reel::default());
    world.insert_resource(Controls::default());
    world.insert_resource(Space::default());
    world.insert_resource(Radio::default());
    world.insert_resource(Mix::default());
    world.insert_resource(crate::blocks::Moment::default());
    world.insert_resource(crate::blocks::Making::default());
    world.insert_resource(Answers::default());
    world.insert_resource(crate::Values::default());
    world.insert_resource(Saves::default());
    world.insert_resource(crate::Rulebook::default());
    world.insert_resource(crate::Graphs::default());
    world.insert_resource(Binds::default());
    world.insert_resource(crate::Sight::default());
    world.insert_resource(EventLog::new(EVENTS));
    Ok(())
}

#[macro_export]
macro_rules! game {
    () => {
        include!(concat!(env!("OUT_DIR"), "/scripts.rs"));
        $crate::reload::export!(PROJECT);
    };
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use thrust_reflect::{Reflect, Value};

    struct Spin {
        speed: f32,
        label: String,
    }
    part!(Spin {
        speed: 90.0,
        label: "fast".into()
    });

    #[test]
    fn a_reload_knows_everything_a_script_can_ask_for() {
        let mut world = World::default();
        crate::begin(&mut world).unwrap();
        world
            .spawn((crate::Name::default(), Place::default(), Spin::default()))
            .unwrap();
        crate::blocks::Me::each::<Spin>(&mut world, |_, me| me.say("on", None)).unwrap();
        let mut registry = thrust_reflect::Registry::default();
        crate::engine_types(&mut registry);
        registry.component::<Spin>();
        let known = |name: &str| {
            registry.resources().iter().any(|kind| kind.path == name)
                || registry.components().iter().any(|kind| kind.path == name)
        };
        let types = world.known_types();
        let names = types
            .iter()
            .map(|kind| kind.name)
            .filter(|name| name.starts_with("thrust_play::"));
        let unknown: Vec<_> = names.filter(|name| !known(name)).collect();
        assert_eq!(unknown, Vec::<&str>::new());
    }

    #[test]
    fn missing_fields_take_the_declared_defaults() {
        let value: Value = [("label".to_owned(), Value::from("slow"))].into_iter().collect();
        for spin in [Spin::adapt(Some(&value)), Spin::parse(&value)] {
            let spin = spin.unwrap();
            assert_eq!((spin.speed, spin.label.as_str()), (90.0, "slow"));
        }
        assert_eq!(Spin::adapt(None).unwrap().speed, 90.0);
    }
}
