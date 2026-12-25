use crate::{
    Body, Camera, Clock, Controls, Gravity, Lamp, Level, Look, Name, Person, Place, Press, Radio, Sound,
    Space, Sparks, Speech, Sprite, Text, Thing, Tiles, Touches, Track, Weather,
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
        .component::<Body>()
        .component::<Sound>()
        .component::<Sprite>()
        .component::<Text>()
        .component::<Tiles>()
        .component::<Press>()
        .component::<Person>()
        .component::<Sparks>()
        .component::<Speech>()
        .component::<Track>()
        .resource::<Clock>()
        .resource::<Controls>()
        .resource::<Weather>()
        .resource::<Gravity>()
        .resource::<Level>()
        .resource::<Touches>()
        .resource::<Space>()
        .resource::<Radio>();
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
