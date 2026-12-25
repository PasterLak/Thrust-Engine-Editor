use thrust_play::prelude::*;

pub struct Knock {
    pub quiet: f32,
}
part!(Knock { quiet: 1.0 });

pub fn knock(touches: Res<Touches>, mut things: Query<(Entity, &mut Sound, &Knock)>) {
    things.each(|(own, sound, knock)| {
        let hits = touches.list.iter().filter(|touch| touch.other(own).is_some());
        let hardest = hits.map(|touch| touch.speed).fold(0.0, f32::max);
        if hardest > knock.quiet {
            sound.volume = (hardest / 8.0).clamp(0.1, 1.0);
            sound.start();
        }
    });
}
