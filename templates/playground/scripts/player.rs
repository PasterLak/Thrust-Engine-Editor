use thrust_play::prelude::*;

const LOWEST: f32 = -15.0;

pub struct Player {
    pub speed: f32,
    pub jump: f32,
    pub sense: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub start: Vec3,
}
part!(Player {
    speed: 5.0,
    jump: 5.5,
    sense: 0.12,
    yaw: 0.0,
    pitch: 0.0,
    start: Vec3::ZERO
});

pub struct Eyes {
    pub height: f32,
}
part!(Eyes { height: 0.7 });

type Seen<'a> = (&'a mut Place, Option<&'a mut Body>, Option<&'a mut Player>, Option<&'a Eyes>);

pub fn walk(clock: Res<Clock>, controls: Res<Controls>, mut things: Query<Seen<'static>>) {
    let mut head = None;
    things.each(|(place, body, player, _)| {
        let (Some(body), Some(player)) = (body, player) else { return };
        if player.start == Vec3::ZERO {
            player.start = place.position;
        }
        if place.position.y < LOWEST {
            place.position = player.start;
            body.velocity = Vec3::ZERO;
        }
        player.yaw -= controls.look.x * player.sense;
        player.pitch = (player.pitch - controls.look.y * player.sense).clamp(-88.0, 88.0);
        let hurry = if controls.held(Button::Run) { 1.8 } else { 1.0 };
        let way = Quat::from_rotation_y(player.yaw.to_radians()) * controls.walk();
        let wanted = way * player.speed * hurry;
        let grip = if body.grounded { 14.0 } else { 4.0 };
        let share = 1.0 - (-grip * clock.delta).exp();
        body.velocity.x += (wanted.x - body.velocity.x) * share;
        body.velocity.z += (wanted.z - body.velocity.z) * share;
        if body.grounded && controls.pressed(Button::Jump) {
            body.velocity.y = player.jump;
        }
        head = Some((
            place.position + body.velocity * clock.delta,
            Vec3::new(player.pitch, player.yaw, 0.0),
        ));
    });
    let Some((position, rotation)) = head else { return };
    things.each(|(place, _, _, eyes)| {
        if let Some(eyes) = eyes {
            place.position = position + Vec3::Y * eyes.height;
            place.rotation = rotation;
        }
    });
}
