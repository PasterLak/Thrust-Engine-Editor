use crate::everyone::Everyone;
use thrust_play::prelude::*;

pub struct Shade {
    pub sees: f32,
    pub calm: f32,
}
part!(Shade { sees: 11.0, calm: 0.0 });

pub fn hunt(
    clock: Res<Clock>,
    mut everyone: ResMut<Everyone>,
    mut radio: ResMut<Radio>,
    mut people: Query<(&Place, &mut Person)>,
    mut shades: Query<(&mut Shade, &mut Walker, &Place)>,
) {
    let mut player = None;
    people.each(|(place, _)| player = Some(place.position));
    let Some(player) = player else { return };
    let mut hit = None;
    shades.each(|(shade, walker, place)| {
        shade.calm = (shade.calm - clock.delta).max(0.0);
        let way = player - place.position;
        let hunts = shade.calm == 0.0 && way.length() < shade.sees && everyone.lives > 0.0;
        if hunts && walker.follow.is_empty() {
            walker.follow = "Player".into();
        } else if !hunts && !walker.follow.is_empty() {
            walker.follow.clear();
            walker.going = false;
        }
        if hunts && way.length() < 1.3 {
            shade.calm = 5.0;
            hit = Some(way.normalize_or_zero() * 3.0 + Vec3::Y);
        }
    });
    if let Some(push) = hit {
        everyone.lives -= 1.0;
        radio.send("hit");
        people.each(|(_, person)| person.fall(push));
    }
}
