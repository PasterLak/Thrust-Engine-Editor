use thrust_play::prelude::*;

pub fn press(clock: Res<Clock>, mut controls: ResMut<Controls>) {
    let mut down = [0; 4];
    if let Some(number) = thrust_play::KEYS.iter().position(|key| *key == "2").filter(|_| clock.step % 10 == 0) {
        down[number / 32] = 1 << (number % 32);
    }
    controls.feed_keys(down);
}
