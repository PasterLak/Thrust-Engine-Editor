use thrust_play::prelude::*;

pub struct @KIND@ {
    pub speed: f32,
}
part!(@KIND@ { speed: 5.0 });

pub fn update(controls: Res<Controls>, mut things: Query<(&mut Body, &@KIND@)>) {
    things.each(|(body, own)| {
        let wanted = controls.walk() * own.speed;
        body.velocity.x = wanted.x;
        body.velocity.z = wanted.z;
    });
}
