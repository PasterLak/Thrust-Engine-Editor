use thrust_play::prelude::*;

pub struct Turn {
    pub speed: f32,
}
part!(Turn { speed: 70.0 });

pub fn turn(clock: Res<Clock>, mut things: Query<(&mut Place, &Turn)>) {
    things.each(|(place, turn)| {
        place.rotation.y = (place.rotation.y + turn.speed * clock.delta) % 360.0;
    });
}
