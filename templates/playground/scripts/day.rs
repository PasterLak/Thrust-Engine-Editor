use thrust_play::prelude::*;

pub struct Day {
    pub minutes: f32,
}
part!(Day { minutes: 10.0 });

pub fn pass(clock: Res<Clock>, mut weather: ResMut<Weather>, days: Query<&Day>) {
    for day in days.iter() {
        weather.hour = (weather.hour + clock.delta * 24.0 / (day.minutes.max(0.1) * 60.0)) % 24.0;
    }
}
