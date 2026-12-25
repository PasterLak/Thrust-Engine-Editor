use thrust_play::prelude::*;

pub struct Walker {
    pub speed: f32,
    pub jump: f32,
}
part!(Walker { speed: 5.0, jump: 6.0 });

pub fn walk(controls: Res<Controls>, mut walkers: Query<(&mut Body, &mut Sound, &Walker)>) {
    walkers.each(|(body, sound, walker)| {
        let hurry = if controls.held(Button::Run) { 2.0 } else { 1.0 };
        let wanted = controls.walk() * walker.speed * hurry;
        body.velocity.x = wanted.x;
        body.velocity.z = wanted.z;
        if body.grounded && controls.pressed(Button::Jump) {
            body.velocity.y = walker.jump;
            sound.start();
        }
    });
}
