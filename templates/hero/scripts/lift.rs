use thrust_play::prelude::*;

pub struct Lift {
    pub way: Vec3,
    pub seconds: f32,
    pub time: f32,
}
part!(Lift {
    way: Vec3::new(0.0, 3.0, 0.0),
    seconds: 8.0,
    time: 0.0
});

pub fn ride(clock: Res<Clock>, mut lifts: Query<(&mut Place, &mut Lift)>) {
    lifts.each(|(place, lift)| {
        let share = |time: f32| 0.5 - 0.5 * (time / lift.seconds * std::f32::consts::TAU).cos();
        place.position += lift.way * (share(lift.time + clock.delta) - share(lift.time));
        lift.time = (lift.time + clock.delta) % lift.seconds;
    });
}
