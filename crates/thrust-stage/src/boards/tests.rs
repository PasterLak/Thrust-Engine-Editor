#![allow(clippy::unwrap_used)]
use super::*;
use crate::eye::places;
use thrust_core::math::vec3;
use thrust_ecs::WorldLimits;
use thrust_play::{Name, Place, Sprite, Text};

fn room() -> (World, Entity, Entity, Entity) {
    let mut world = World::new(WorldLimits::default());
    let place = Place {
        position: vec3(1.0, 1.5, -2.0),
        rotation: vec3(0.0, 90.0, 0.0),
        scale: Vec3::splat(0.08),
    };
    let board = WorldPanel {
        span: 20.0,
        ..WorldPanel::default()
    };
    let thing = |id, parent| Thing { id, parent };
    let own = world.spawn((thing(1, 0), Name::default(), place, board)).unwrap();
    let sprite = |on_screen| Sprite {
        on_screen,
        ..Sprite::default()
    };
    let inner = Place {
        position: vec3(5.0, 2.5, 0.0),
        scale: vec3(4.0, 2.0, 1.0),
        ..Place::default()
    };
    let button = world.spawn((thing(2, 1), inner, sprite(true))).unwrap();
    let beside = world
        .spawn((thing(3, 0), Place::default(), sprite(true), Text::default()))
        .unwrap();
    (world, own, button, beside)
}

#[test]
fn a_ray_meets_the_front_of_a_board_and_what_lies_there() {
    let (mut world, own, button, _) = room();
    let known = places(&mut world).unwrap();
    let to = vec3(1.0, 1.7, -2.4);
    let from = vec3(4.0, 1.7, -2.4);
    let found = aim(&mut world, &known, (from, to - from), None).unwrap().unwrap();
    assert_eq!(found.board, own);
    assert!((found.away - 3.0).abs() < 1e-3);
    let point = found.frame.point(found.cursor);
    assert!(point.distance(Vec2::new(5.0, 2.5)) < 1e-3, "{point}");
    let behind = vec3(-3.0, 1.7, -2.4);
    assert!(
        aim(&mut world, &known, (behind, to - behind), None)
            .unwrap()
            .is_none()
    );
    let far = vec3(9.0, 1.7, -2.4);
    assert!(aim(&mut world, &known, (far, to - far), None).unwrap().is_none());

    let families = families(&mut world, &known, &[own]).unwrap();
    assert_eq!(families[&own].len(), 1);
    assert!(families[&own].contains(&button));

    let mut cut = known.as_ref().clone();
    cut.retain(|_, entity| *entity != own);
    let mut flat = Flat::new(None, Path::new("nowhere")).unwrap();
    flat.only = Some(families[&own].clone());
    let sheet = sheet_of(&world, &known, own).unwrap();
    let size = world.get::<WorldPanel>(own).unwrap().pixels(metres(&sheet));
    assert_eq!(size, [1600, 800]);
    flat.sync(&mut world, &cut, &found.frame, size).unwrap();
    let strokes = flat.strokes(&found.frame, size, None);
    assert_eq!(strokes.len(), 1);
    assert!(strokes[0].middle.distance(Vec2::new(1200.0, 200.0)) < 1.0);
    let items = flat.hand_over();
    assert_eq!(flat::pick(&items, point.extend(0.0), |_| true), Some(button));
}

#[test]
fn a_finger_touches_only_close_to_the_board() {
    let (mut world, _, _, _) = room();
    let known = places(&mut world).unwrap();
    let ray = (vec3(1.0, 9.0, 9.0), Vec3::Y);
    let mut touch = |x: f32| aim(&mut world, &known, ray, Some(vec3(x, 1.5, -2.0))).unwrap();
    assert!(touch(1.2).is_none());
    let near = touch(1.05).unwrap();
    assert!((near.depth - 0.05).abs() < 1e-3 && near.away == 0.0);
    assert!(touch(0.98).unwrap().depth < 0.0);
    assert!(touch(0.9).is_none());
}

#[test]
fn only_the_changed_rows_are_painted_again() {
    let mut stroke = Stroke {
        middle: Vec2::new(50.0, 40.0),
        half: Vec2::new(10.0, 5.0),
        turn: 0.0,
        color: [255; 4],
        ink: crate::flat::Ink::Shape { radius: 0.0 },
    };
    let old = [stroke];
    assert_eq!(brush::changed(&old, &old, 100), None);
    let mut canvas = Canvas::blank([100, 100]);
    let mut brush = Brush::default();
    brush.paint(&mut canvas, [0, 100], &old, &HashMap::new());
    assert_eq!(canvas.pixels()[40 * 100 + 50], u32::MAX);
    stroke.color = [255, 0, 0, 255];
    stroke.turn = 0.4;
    let rows = brush::changed(&old, &[stroke], 100).unwrap();
    assert!(rows[0] > 20 && rows[1] < 60);
    brush.paint(&mut canvas, rows, &[stroke], &HashMap::new());
    assert_eq!(canvas.pixels()[40 * 100 + 50].to_le_bytes(), [255, 0, 0, 255]);
    assert_eq!(canvas.pixels()[70 * 100 + 50], 0);
}
