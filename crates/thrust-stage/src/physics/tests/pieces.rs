use super::*;

fn table(world: &mut World, legs: bool) -> Entity {
    let top = Collider {
        size: Vec3::new(4.0, 0.2, 0.4),
        offset: Vec3::Y,
        ..Collider::default()
    };
    let own = Thing { id: 1, parent: 0 };
    let body = Body {
        mass: 10.0,
        ..Body::default()
    };
    let table = world
        .spawn((Place::at(Vec3::Y * 0.05), body, top, Look::default(), own))
        .unwrap();
    for (id, side) in [(2, -1.8), (3, 1.8)].into_iter().filter(|_| legs) {
        let leg = Collider {
            size: Vec3::new(0.2, 1.0, 2.0),
            offset: Vec3::Y * 0.5,
            ..Collider::default()
        };
        world
            .spawn((Place::at(Vec3::X * side), leg, Thing { id, parent: 1 }))
            .unwrap();
    }
    table
}

#[test]
fn shapes_of_children_join_the_body_above_them() {
    let mut world = world();
    let table = table(&mut world, true);
    let ball = Place {
        scale: Vec3::splat(0.3),
        ..Place::at(Vec3::new(0.0, 0.2, 0.0))
    };
    let look = Look {
        shape: Shape::Ball,
        ..Look::default()
    };
    let ball = world.spawn((ball, Body::default(), look)).unwrap();
    let mut physics = Physics::default();
    let touches = run(&mut physics, &mut world, 1);
    let handle = physics.kept[&table].handle;
    let touches = touches + run(&mut physics, &mut world, 120);
    assert!(physics.kept[&table].handle == handle);
    assert_eq!((physics.kept.len(), physics.owners.len()), (3, 5));
    let body = physics.world.bodies.get(handle).unwrap();
    assert!((body.mass() - 10.0).abs() < 0.01, "{}", body.mass());
    let height = |entity| world.get::<Place>(entity).unwrap().position.y;
    assert!(height(table).abs() < 0.03, "{}", height(table));
    assert!(height(ball) < 0.3, "{}", height(ball));
    assert!(touches > 0);
}

#[test]
fn a_changed_or_missing_piece_makes_the_body_anew() {
    let mut world = world();
    let table = table(&mut world, true);
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 60);
    let legs: Vec<_> = {
        let mut query = world.query::<(Entity, &Collider, &Thing), ()>().unwrap();
        let all = query.on(&mut world).unwrap();
        let legs = all.iter().filter(|(.., thing)| thing.parent == 1);
        legs.map(|(entity, ..)| entity).collect()
    };
    legs.into_iter().for_each(|leg| {
        world.despawn(leg);
    });
    run(&mut physics, &mut world, 120);
    assert_eq!(physics.owners.len(), 2);
    let height = world.get::<Place>(table).unwrap().position.y;
    assert!(height < -0.5, "{height}");
}
