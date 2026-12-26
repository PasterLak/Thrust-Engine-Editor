use crate::{
    Actor, Answers, Backdrop, Baked, Bar, Binds, Body, Camera, Car, Chase, Clock, Controls, Effect, Field,
    Gravity, Joint, Lamp, Land, Level, Look, Menu, Mix, Name, Person, Place, Press, Radio, Saves, Signals,
    Sound, Space, Sparks, Speech, Sprite, Text, Thing, Tiles, Touches, Track, Tracked, Walker, Weather,
    Wheel,
};
use thrust_core::{EventLog, Result};
use thrust_ecs::World;
use thrust_reflect::Registry;

const EVENTS: usize = 256;

pub fn engine_types(registry: &mut Registry) {
    registry
        .component::<Thing>()
        .component::<Name>()
        .component::<Place>()
        .component::<Look>()
        .component::<Camera>()
        .component::<Lamp>()
        .component::<Baked>()
        .component::<Body>()
        .component::<Joint>()
        .component::<Car>()
        .component::<Wheel>()
        .component::<Chase>()
        .component::<Sound>()
        .component::<Sprite>()
        .component::<Backdrop>()
        .component::<crate::Dock>()
        .component::<crate::Rows>()
        .component::<crate::Style>()
        .component::<Text>()
        .component::<Tiles>()
        .component::<Press>()
        .component::<Bar>()
        .component::<Field>()
        .component::<Menu>()
        .component::<Person>()
        .component::<Sparks>()
        .component::<Speech>()
        .component::<Track>()
        .component::<Tracked>()
        .component::<Actor>()
        .component::<Effect>()
        .component::<Land>()
        .component::<Walker>()
        .component::<Signals>()
        .resource::<Clock>()
        .resource::<Controls>()
        .resource::<Weather>()
        .resource::<Gravity>()
        .resource::<Level>()
        .resource::<Touches>()
        .resource::<Space>()
        .resource::<Radio>()
        .resource::<Mix>()
        .resource::<Answers>()
        .resource::<Saves>();
}

pub fn begin(world: &mut World) -> Result<()> {
    world.insert_resource(Clock::default());
    world.insert_resource(Weather::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Level::default());
    world.insert_resource(Touches::default());
    world.insert_resource(Controls::default());
    world.insert_resource(Space::default());
    world.insert_resource(Radio::default());
    world.insert_resource(Mix::default());
    world.insert_resource(Answers::default());
    world.insert_resource(Saves::default());
    world.insert_resource(Binds::default());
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
    fn missing_fields_take_the_declared_defaults() {
        let value: Value = [("label".to_owned(), Value::from("slow"))].into_iter().collect();
        for spin in [Spin::adapt(Some(&value)), Spin::parse(&value)] {
            let spin = spin.unwrap();
            assert_eq!((spin.speed, spin.label.as_str()), (90.0, "slow"));
        }
        assert_eq!(Spin::adapt(None).unwrap().speed, 90.0);
    }
}
