use thrust_play::prelude::*;

pub struct Player {
    pub speed: f32,
    pub turn: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub turned: bool,
}
part!(Player {
    speed: 2.5,
    turn: 30.0,
    yaw: 0.0,
    pitch: 0.0,
    turned: false
});

pub struct Eyes {
    pub height: f32,
}
part!(Eyes { height: 1.65 });

pub fn walk(
    clock: Res<Clock>,
    controls: Res<Controls>,
    tracked: Query<(&Place, &Tracked)>,
    mut players: Query<(&mut Place, &mut Body, &mut Player), Without<Tracked>>,
    mut eyes: Query<(&mut Place, &Eyes), (Without<Tracked>, Without<Player>)>,
) {
    let mut worn = None;
    let mut stick = 0.0;
    for (place, tracked) in tracked.iter().filter(|(_, tracked)| tracked.seen) {
        match tracked.follows {
            Follows::Head => worn = Some(place.forward()),
            Follows::RightHand => stick = tracked.stick.x,
            Follows::LeftHand => {}
        }
    }
    let mut seen = None;
    players.each(|(place, body, player)| {
        let facing = match worn {
            Some(forward) => {
                let pushed = stick.abs() > 0.7;
                if pushed && !player.turned {
                    player.yaw -= player.turn * stick.signum();
                }
                player.turned = pushed;
                player.pitch = 0.0;
                (-forward.x).atan2(-forward.z)
            }
            None => {
                player.yaw -= controls.look.x * 0.12;
                player.pitch = (player.pitch - controls.look.y * 0.12).clamp(-88.0, 88.0);
                player.yaw.to_radians()
            }
        };
        let wanted = Quat::from_rotation_y(facing) * controls.walk() * player.speed;
        body.velocity.x = wanted.x;
        body.velocity.z = wanted.z;
        let feet = place.position - Vec3::Y * place.scale.y * 0.5;
        seen = Some((
            feet + body.velocity * clock.delta,
            Vec3::new(player.pitch, player.yaw, 0.0),
        ));
    });
    if let Some((position, rotation)) = seen {
        eyes.each(|(place, eyes)| {
            place.position = position + Vec3::Y * eyes.height;
            place.rotation = rotation;
        });
    }
}
