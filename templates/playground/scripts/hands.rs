use crate::player::{Eyes, Player};
use thrust_play::prelude::*;

pub struct Hands {
    pub reach: f32,
    pub throw: f32,
    pub shot: f32,
    pub holding: bool,
}
part!(Hands {
    reach: 4.0,
    throw: 14.0,
    shot: 32.0,
    holding: false
});

pub struct Held {
    pub distance: f32,
}
part!(Held { distance: 2.2 });

pub struct Fading {
    pub left: f32,
}
part!(Fading { left: 12.0 });

type Hand<'a> = (&'a Place, &'a mut Hands, &'a Eyes);
type Solid<'a> = (Entity, &'a Place, &'a mut Body, Option<&'a Held>);

pub fn hold(
    controls: Res<Controls>,
    mut commands: Commands,
    mut hands: Query<Hand<'static>>,
    mut solids: Query<Solid<'static>, Without<Player>>,
) {
    hands.each(|(eyes, hands, _)| {
        let (from, way) = (eyes.position, eyes.forward());
        let (used, fired) = (controls.pressed(Button::Use), controls.pressed(Button::Fire));
        let mut nearest: Option<(f32, Entity)> = None;
        let mut holding = false;
        solids.each(|(entity, place, body, held)| {
            if body.motion != Motion::Free || body.trigger {
                return;
            }
            if let Some(held) = held {
                holding = true;
                body.velocity = (from + way * held.distance - place.position) * 12.0;
                body.spin *= 0.8;
                if fired {
                    body.velocity = way * hands.throw;
                }
                if fired || used {
                    commands.remove::<(Held,)>(entity);
                }
                return;
            }
            let off = place.position - from;
            let along = off.dot(way);
            let aside = (off - way * along).length();
            let wide = place.scale.max_element().clamp(0.3, 1.2) * 0.7;
            if along > 0.3 && along < hands.reach && aside < wide && nearest.is_none_or(|(best, _)| along < best) {
                nearest = Some((along, entity));
            }
        });
        hands.holding = holding && !fired && !used;
        if holding {
            return;
        }
        if let Some((_, entity)) = nearest.filter(|_| used) {
            commands.insert(entity, (Held::default(),));
            hands.holding = true;
        } else if fired {
            let look = Look {
                shape: Shape::Ball,
                color: Vec3::new(1.0, 0.35, 0.08),
                roughness: 0.3,
                glow: 1.5,
                ..Look::default()
            };
            let body = Body {
                velocity: way * hands.shot,
                density: 45.0,
                bounce: 0.5,
                ..Body::default()
            };
            let place = Place {
                scale: Vec3::splat(0.25),
                ..Place::at(from + way * 0.9)
            };
            commands.spawn((place, look, body, Fading::default()));
        }
    });
}

pub fn fade(clock: Res<Clock>, mut commands: Commands, mut things: Query<(Entity, &mut Fading)>) {
    things.each(|(entity, own)| {
        own.left -= clock.delta;
        if own.left <= 0.0 {
            commands.despawn(entity);
        }
    });
}
