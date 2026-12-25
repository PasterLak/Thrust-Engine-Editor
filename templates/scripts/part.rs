use thrust_play::prelude::*;

pub struct @KIND@ {
    pub speed: f32,
}
part!(@KIND@ { speed: 1.0 });

pub fn update(clock: Res<Clock>, mut things: Query<(&mut Place, &@KIND@)>) {
    things.each(|(place, own)| {
        place.position.y += own.speed * clock.delta;
    });
}
