use super::*;
use crate::{Body, Motion, Place, Walker};
use thrust_core::math::{Affine3A, Vec3};

const NAMES: [&str; 14] = [
    "Fox",
    "fox",
    "Fox 1",
    "FOX 2",
    "Fox 12",
    "Door",
    "Door#3",
    "door#3",
    "Wolf 1 2",
    "Lamp a",
    "Größe 1",
    "",
    "Straw berry 7",
    "3",
];
const ASKED: [&str; 12] = [
    "Fox", "fox", "FOX 2", "Door", "Door#3", "Door#7", "Nobody#0", "Größe", "Wolf 1", "Nobody", "", "Lamp a",
];

struct Luck(u64);

impl Luck {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) as usize % most
    }
}

fn first(world: &World, name: &str) -> Option<Entity> {
    let same = |entity: &Entity| {
        let own = world.get::<Name>(*entity);
        own.is_some_and(|own| own.text.eq_ignore_ascii_case(name)) || is_exactly(world, *entity, name)
    };
    world.entities().find(same)
}

fn of_id(world: &World, id: u32) -> Option<Entity> {
    let same = |entity: &Entity| world.get::<Thing>(*entity).is_some_and(|thing| thing.id == id);
    world.entities().find(same).filter(|_| id != 0)
}

fn spot(world: &World, entity: Entity) -> Option<Vec3> {
    let mut matrix = world.get::<Place>(entity)?.matrix();
    let mut above = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
    for _ in 0..16 {
        let Some(parent) = of_id(world, above) else { break };
        let own = world.get::<Place>(parent);
        matrix = own.map_or(Affine3A::IDENTITY, Place::matrix) * matrix;
        above = world.get::<Thing>(parent).map_or(0, |thing| thing.parent);
    }
    Some(matrix.translation.into())
}

fn nearest(world: &World, own: Entity, name: &str) -> Option<Entity> {
    let from = world.get::<Place>(own).map_or(Vec3::ZERO, |place| place.position);
    let away = |entity: &Entity| spot(world, *entity).map_or(f32::MAX, |spot| spot.distance_squared(from));
    let all = world.entities();
    let all = all.filter(|entity| *entity != own && is_meant(world, *entity, name));
    all.min_by(|one, two| away(one).total_cmp(&away(two)))
}

fn check(world: &mut World, own: Entity, about: &str) {
    for name in ASKED {
        assert_eq!(
            first_called(world, name),
            first(world, name),
            "{about}: first {name}"
        );
        let mut wanted: Vec<_> = world.entities().collect();
        wanted.retain(|entity| *entity != own && is_meant(world, *entity, name));
        let near = nearest(world, own, name);
        let me = Me::new(world, own, &[], [false; 2]);
        assert_eq!(me.find(name), near, "{about}: nearest {name}");
        let mut found: Vec<_> = me.all_meant(name).collect();
        found.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(found, wanted, "{about}: all {name}");
    }
    for id in 0..40 {
        let wanted = of_id(world, id);
        let me = Me::new(world, own, &[], [false; 2]);
        assert_eq!(me.thing_of(id), wanted, "{about}: number {id}");
    }
    let all: Vec<_> = world.entities().collect();
    for entity in all {
        let wanted = spot(world, entity);
        let me = Me::new(world, own, &[], [false; 2]);
        assert_eq!(me.spot_at(entity), wanted, "{about}: spot");
    }
}

fn ids(world: &World) -> Known {
    let all = world.entities();
    let all = all.filter_map(|entity| Some((world.get::<Thing>(entity)?.id, entity)));
    all.filter(|(id, _)| *id != 0).collect()
}

fn disturb(world: &mut World, own: Entity, luck: &mut Luck) -> &'static str {
    let all: Vec<_> = world.entities().filter(|entity| *entity != own).collect();
    let other = all[luck.below(all.len())];
    let name = NAMES[luck.below(NAMES.len())];
    match luck.below(6) {
        0 => {
            world.despawn(other);
            "removed"
        }
        1 => {
            let mut me = Me::new(world, other, &[], [false; 2]);
            me.put_value("Name.text", &format!("{name} "));
            me.put_value("Name.text", name);
            "renamed"
        }
        2 => {
            Me::new(world, own, &[], [false; 2]).copy(name);
            "copied"
        }
        3 => {
            let _ = world.insert(other, (Walker::default(),));
            "moved to other parts"
        }
        4 => {
            let mut me = Me::new(world, other, &[], [false; 2]);
            me.put_value("Body.bounce", "0.5");
            me.put(Vec3::new(1.0, 2.0, 3.0));
            "changed"
        }
        _ => {
            let _ = world.remove::<(Walker,)>(other);
            "lost a part"
        }
    }
}

#[test]
fn the_index_answers_like_a_search_whatever_happens_in_a_step() {
    for seed in 0..12 {
        let mut luck = Luck(seed);
        let mut world = World::default();
        crate::begin(&mut world).unwrap();
        let own = world
            .spawn((Place::default(), Name { text: "Fox".into() }))
            .unwrap();
        for id in 1..32 {
            let parent = [0, 0, luck.below(32) as u32][luck.below(3)];
            let twin = seed % 4 == 3 && id == 9;
            let thing = Thing {
                id: if twin { 5 } else { id },
                parent: if parent == id { 0 } else { parent },
            };
            let at = Vec3::new(luck.below(4) as f32, luck.below(3) as f32, 0.0);
            let place = Place {
                position: at,
                ..Place::default()
            };
            let text = NAMES[luck.below(NAMES.len())].into();
            let entity = world.spawn((thing, place, Name { text })).unwrap();
            if luck.below(2) == 0 {
                let body = Body {
                    motion: Motion::Free,
                    ..Body::default()
                };
                world.insert(entity, (body,)).unwrap();
            }
        }
        for step in 0..8 {
            indexed(&mut world, |world| {
                check(world, own, "at first");
                for _ in 0..4 {
                    let done = disturb(world, own, &mut luck);
                    check(world, own, &format!("seed {seed}, step {step}, {done}"));
                }
            });
            let wanted = ids(&world);
            assert_eq!(*known_ids(&mut world), wanted);
            let all: Vec<_> = world.entities().filter(|entity| *entity != own).collect();
            world.despawn(all[luck.below(all.len())]);
            let kind = world.spawn((Name { text: "Door".into() },)).unwrap();
            let wanted = ids(&world);
            assert_eq!(*known_ids(&mut world), wanted);
            let thing = Thing {
                id: 32 + step,
                parent: 0,
            };
            world.insert(kind, (thing,)).unwrap();
            let wanted = ids(&world);
            assert_eq!(*known_ids(&mut world), wanted);
        }
    }
}
