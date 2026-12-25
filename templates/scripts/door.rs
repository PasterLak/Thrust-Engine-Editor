use thrust_play::prelude::*;

pub struct @KIND@ {
    pub height: f32,
    pub seconds: f32,
    pub time: f32,
}
part!(@KIND@ {
    height: 3.0,
    seconds: 4.0,
    time: 0.0
});

pub fn update(clock: Res<Clock>, mut things: Query<(&mut Place, &mut @KIND@)>) {
    things.each(|(place, own)| {
        let wave = |time: f32| (1.0 - (time / own.seconds * std::f32::consts::TAU).cos()) * 0.5 * own.height;
        place.position.y += wave(own.time + clock.delta) - wave(own.time);
        own.time += clock.delta;
    });
}
