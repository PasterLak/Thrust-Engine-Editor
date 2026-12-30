use super::*;
use crate::flat::gpu::Quad;

fn piece(axes: [f32; 4], at: [f32; 2], kind: f32) -> Piece {
    Piece {
        layer: 0,
        page: 2,
        foot: 0.0,
        quad: Quad {
            axes,
            place: [at[0], at[1], kind, 0.0],
            source: [0.0, 0.0, 1.0, 1.0],
            color: [1.0, 0.0, 0.0, 1.0],
        },
    }
}

fn mood(light: f32) -> Mood {
    Mood {
        light,
        places: Vec::new(),
        colors: Vec::new(),
        shade: Vec::new(),
    }
}

fn made(piece: Piece) -> Vec<Stroke> {
    let frame = Frame {
        middle: Vec2::ZERO,
        half: vec2(16.0, 9.0),
        game: true,
        only_screen: true,
        anchors: true,
        glass: (Vec2::ZERO, 1.8),
    };
    strokes(&[piece], (&frame, [1600, 900]), &mood(1.0), None, |_| false)
}

#[test]
fn a_box_lands_on_its_pixels_with_up_turned_down() {
    let made = made(piece([1.0, 0.0, 0.0, 2.0], [-15.0, 7.0], PLAIN));
    assert_eq!(made[0].middle, vec2(50.0, 100.0));
    assert_eq!(made[0].half, vec2(50.0, 100.0));
    assert_eq!(made[0].color, [255, 0, 0, 255]);
}

#[test]
fn neighbours_share_an_edge_between_pixels() {
    let [left, right] = [0.503, 1.509].map(|at| made(piece([0.503, 0.0, 0.0, 1.0], [at, 0.0], PICTURE))[0]);
    assert_eq!(left.middle.x + left.half.x, right.middle.x - right.half.x);
}

#[test]
fn a_picture_upside_down_turns_its_source() {
    let made = made(piece([1.0, 0.0, 0.0, -1.0], [0.0, 0.0], PICTURE));
    let Ink::Picture { source, .. } = made[0].ink else {
        panic!("not a picture");
    };
    assert_eq!(source, [0.0, 1.0, 1.0, 0.0]);
}

#[test]
fn a_turn_to_the_left_stays_one() {
    let made = made(piece([0.0, 1.0, -1.0, 0.0], [0.0, 0.0], PLAIN));
    assert!((made[0].turn + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
}

#[test]
fn a_triangle_becomes_two_corners_of_the_same_area() {
    let made = made(piece([2.0, 0.0, 0.0, 1.0], [0.0, 0.0], TRIANGLE));
    let area: f32 = made.iter().map(|own| (own.half.x * 2.0 - 0.5) * own.half.y).sum();
    assert_eq!(made.len(), 2);
    assert!((area - 10_000.0).abs() < 1.0, "{area}");
    assert!(made.iter().all(|own| matches!(own.ink, Ink::Corner { .. })));
}

#[test]
fn a_stretched_circle_is_an_oval() {
    assert_eq!(
        made(piece([1.0, 0.0, 0.0, 1.0], [0.0; 2], CIRCLE))[0].ink,
        Ink::Shape { radius: 50.0 }
    );
    assert_eq!(
        made(piece([2.0, 0.0, 0.0, 1.0], [0.0; 2], CIRCLE))[0].ink,
        Ink::Oval
    );
}

#[test]
fn a_lamp_lights_the_cells_near_it() {
    let mut mood = mood(0.2);
    mood.places.push([0.0, 0.0, 4.0, 0.0]);
    mood.colors.push([1.0; 4]);
    let frame = Frame::screen([1600, 900]);
    let floor = piece([9.0, 0.0, 0.0, 5.0], [0.0, 0.0], PLAIN);
    let list = strokes(&[floor], (&frame, [1600, 900]), &mood, None, |_| false);
    let red = |at: Vec2| {
        let near = |own: &&Stroke| (own.middle - at).abs().cmple(own.half).all();
        list.iter().find(near).map(|own| own.color[0])
    };
    assert_eq!(red(vec2(1.0, 1.0)), Some(51));
    assert!(red(vec2(801.0, 451.0)) > Some(240));
    assert!(list.len() < 25_000);
}

#[test]
fn two_edges_of_a_seam_cover_as_much_as_one_box() {
    for opacity in [0.2, 0.6, 1.0] {
        let cover = 0.5 + seam(opacity);
        let both = 1.0 - (1.0 - opacity * cover) * (1.0 - opacity * cover);
        assert!((both - opacity).abs() < 1e-3, "{opacity}: {both}");
    }
}
