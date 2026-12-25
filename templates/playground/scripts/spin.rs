use thrust_play::prelude::*;

pub struct Spin {
    pub speed: f32,
}
part!(Spin { speed: 45.0 });

pub fn turn(clock: Res<Clock>, mut things: Query<(&mut Place, &Spin)>) {
    things.each(|(place, spin)| {
        place.rotation.y = (place.rotation.y + spin.speed * clock.delta) % 360.0;
    });
}
