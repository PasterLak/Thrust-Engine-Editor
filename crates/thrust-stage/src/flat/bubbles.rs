use thrust_core::math::Vec2;

fn meets(at: Vec2, half: Vec2, [other, size]: [Vec2; 2], gap: f32) -> bool {
    let away = (at - other).abs() - half - size;
    away.max_element() < gap * 0.99
}

pub fn place(wanted: Vec2, half: Vec2, (center, room): (Vec2, Vec2), others: &[[Vec2; 2]], gap: f32) -> Vec2 {
    let first = wanted.clamp(center - room, center + room);
    let free = |at: Vec2| others.iter().all(|other| !meets(at, half, *other, gap));
    if free(first) {
        return first;
    }
    let beside = others.iter().flat_map(|[other, size]| {
        let away = size.y + half.y + gap;
        [other.y + away, other.y - away]
    });
    let inside = |y: &f32| (y - center.y).abs() <= room.y;
    let spots = beside.filter(inside).map(|y| Vec2::new(first.x, y));
    let near = |spot: &Vec2| (spot.y - first.y).abs();
    spots
        .filter(|spot| free(*spot))
        .min_by(|one, other| near(one).total_cmp(&near(other)))
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubbles_side_by_side_do_not_cover_each_other() {
        let (half, all) = (Vec2::new(3.0, 0.5), (Vec2::ZERO, Vec2::new(6.0, 4.5)));
        let mut others = Vec::new();
        for x in [-1.0, 0.0, 1.0, 9.0] {
            let at = place(Vec2::new(x, 4.4), half, all, &others, 0.1);
            assert!(others.iter().all(|other| !meets(at, half, *other, 0.1)));
            assert!(at.x <= 6.0 && at.y.abs() <= 4.5);
            others.push([at, half]);
        }
        assert_eq!(others[0][0], Vec2::new(-1.0, 4.4));
    }

    #[test]
    fn a_full_screen_keeps_the_first_place() {
        let others = [[Vec2::ZERO, Vec2::splat(20.0)]];
        let all = (Vec2::ZERO, Vec2::splat(4.0));
        assert_eq!(place(Vec2::ONE, Vec2::ONE, all, &others, 0.1), Vec2::ONE);
    }
}
