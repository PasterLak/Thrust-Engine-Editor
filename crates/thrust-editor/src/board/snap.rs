use thrust_play::SCREEN;
use thrust_ui::Rect;

const NEAR: f32 = 6.0;
const MARGIN: f32 = 0.4;
const STEP: f32 = 0.1;
const SMALLEST: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Guide {
    Across(f32),
    Down(f32),
}

pub fn moved(rect: Rect, [x, y]: [f32; 2]) -> Rect {
    Rect::new(rect.x + x, rect.y + y, rect.w, rect.h)
}

fn sides(rect: &Rect, axis: usize) -> [f32; 3] {
    let (from, size) = if axis == 0 {
        (rect.x, rect.w)
    } else {
        (rect.y, rect.h)
    };
    [from, from + size * 0.5, from + size]
}

fn guide(axis: usize, at: f32) -> Guide {
    if axis == 0 {
        Guide::Down(at)
    } else {
        Guide::Across(at)
    }
}

fn targets(others: &[Rect], rect: Rect, axis: usize) -> Vec<f32> {
    let unit = rect.w.min(rect.h).max(1.0) / SCREEN;
    let [low, middle, high] = sides(&rect, axis);
    let edge = MARGIN * unit;
    let own = [middle, low, high, low + edge, high - edge];
    let near = others.iter().flat_map(|other| sides(other, axis));
    own.into_iter().chain(near).collect()
}

fn closest(sides: &[f32], targets: &[f32]) -> Option<(f32, f32)> {
    let pairs = sides
        .iter()
        .flat_map(|side| targets.iter().map(move |target| (target - side, *target)));
    let best = pairs.min_by(|(one, _), (two, _)| one.abs().total_cmp(&two.abs()));
    best.filter(|(away, _)| away.abs() < NEAR)
}

fn stepped(at: f32, rect: Rect, axis: usize) -> f32 {
    let step = rect.w.min(rect.h).max(1.0) / SCREEN * STEP;
    let middle = rect.center()[axis];
    ((at - middle) / step).round() * step + middle - at
}

pub fn settle(own: Rect, others: &[Rect], rect: Rect, snaps: bool) -> ([f32; 2], Vec<Guide>) {
    let mut guides = Vec::new();
    if !snaps {
        return ([0.0; 2], guides);
    }
    let shift = [0, 1].map(|axis| {
        let own = sides(&own, axis);
        match closest(&own, &targets(others, rect, axis)) {
            Some((away, at)) => {
                guides.push(guide(axis, at));
                away
            }
            None => stepped(own[1], rect, axis),
        }
    });
    (shift, guides)
}

pub fn sized(
    start: Rect,
    grip: [f32; 2],
    way: [f32; 2],
    (others, rect): (&[Rect], Rect),
    (snaps, keep): (bool, bool),
) -> (Rect, Vec<Guide>) {
    let mut guides = Vec::new();
    let [mut wide, mut high] = [0, 1].map(|axis| {
        let [low, _, top] = sides(&start, axis);
        let size = top - low;
        if grip[axis] == 0.0 {
            return size;
        }
        let edge = if grip[axis] > 0.0 { top } else { low } + way[axis];
        let mut shift = 0.0;
        if snaps {
            shift = match closest(&[edge], &targets(others, rect, axis)) {
                Some((away, at)) => {
                    guides.push(guide(axis, at));
                    away
                }
                None => stepped(edge, rect, axis),
            };
        }
        (size + (way[axis] + shift) * grip[axis]).max(SMALLEST)
    });
    if keep {
        let [across, down] = [wide / start.w.max(1.0), high / start.h.max(1.0)];
        let share = match grip {
            [0.0, _] => down,
            [_, 0.0] => across,
            _ => across.max(down),
        };
        (wide, high) = (start.w * share, start.h * share);
    }
    let from = |low: f32, old: f32, new: f32, grip: f32| match grip {
        grip if grip > 0.0 => low,
        grip if grip < 0.0 => low + old - new,
        _ => low + (old - new) * 0.5,
    };
    let x = from(start.x, start.w, wide, grip[0]);
    let y = from(start.y, start.h, high, grip[1]);
    (Rect::new(x, y, wide, high), guides)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 1600.0,
        h: 1000.0,
    };

    #[test]
    fn a_piece_is_caught_by_the_middle_and_by_its_neighbours() {
        let own = Rect::new(703.0, 303.0, 200.0, 100.0);
        let (shift, guides) = settle(own, &[Rect::new(100.0, 300.0, 50.0, 20.0)], SHEET, true);
        assert_eq!(shift, [-3.0, -3.0]);
        assert_eq!(guides, [Guide::Down(800.0), Guide::Across(300.0)]);
        assert_eq!(settle(own, &[], SHEET, false).0, [0.0; 2]);
        let (shift, guides) = settle(Rect::new(212.0, 222.0, 60.0, 30.0), &[], SHEET, true);
        assert!(guides.is_empty());
        assert!((shift[0] + 2.0).abs() < 0.01 && (shift[1] - 3.0).abs() < 0.01);
    }

    #[test]
    fn the_side_across_stays_when_a_grip_is_pulled() {
        let start = Rect::new(400.0, 400.0, 200.0, 100.0);
        let free = (false, false);
        let (left, _) = sized(start, [-1.0, 0.0], [-50.0, 90.0], (&[], SHEET), free);
        assert_eq!(
            [left.x, left.right(), left.y, left.h],
            [350.0, 600.0, 400.0, 100.0]
        );
        let (tiny, _) = sized(start, [1.0, 1.0], [-900.0, -900.0], (&[], SHEET), free);
        assert_eq!(
            [tiny.x, tiny.y, tiny.w, tiny.h],
            [400.0, 400.0, SMALLEST, SMALLEST]
        );
        let (even, _) = sized(start, [1.0, 1.0], [200.0, 0.0], (&[], SHEET), (false, true));
        assert_eq!([even.w, even.h], [400.0, 200.0]);
    }
}
