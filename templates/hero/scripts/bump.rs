use thrust_play::prelude::*;

pub struct Bump {
    pub push: f32,
    pub up: f32,
}
part!(Bump { push: 5.0, up: 2.0 });

pub fn bump(
    touches: Res<Touches>,
    things: Query<(Entity, &Place, &Bump)>,
    mut people: Query<(Entity, &Place, &mut Person)>,
) {
    let bumps: Vec<_> = things
        .iter()
        .map(|(own, place, bump)| (own, place.position, bump.push, bump.up))
        .collect();
    people.each(|(own, place, person)| {
        if person.fallen {
            return;
        }
        for (thing, from, push, up) in &bumps {
            let hit = touches.list.iter().any(|touch| touch.other(own) == Some(*thing));
            if hit {
                let away = (place.position - *from).with_y(0.0).normalize_or_zero();
                person.fall(away * *push + Vec3::Y * *up);
            }
        }
    });
}
