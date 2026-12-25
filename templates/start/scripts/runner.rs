use thrust_play::prelude::*;

pub struct Runner {
    pub speed: f32,
    pub jump: f32,
}
part!(Runner { speed: 5.0, jump: 6.0 });

pub fn walk(controls: Res<Controls>, mut runners: Query<(&mut Body, &mut Sound, &Runner)>) {
    runners.each(|(body, sound, runner)| {
        let hurry = if controls.held(Button::Run) { 2.0 } else { 1.0 };
        let wanted = controls.walk() * runner.speed * hurry;
        body.velocity.x = wanted.x;
        body.velocity.z = wanted.z;
        if body.grounded && controls.pressed(Button::Jump) {
            body.velocity.y = runner.jump;
            sound.start();
        }
    });
}
