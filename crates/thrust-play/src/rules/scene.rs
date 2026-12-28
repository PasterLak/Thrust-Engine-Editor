use super::machine::{Machine, Named, Seen as Row, Watched};
use super::say::snake;
use crate::lua::slots::part_name;
use crate::{Level, Name, Place, Radio, Thing, Touches, split_reference};
use thrust_core::QuickMap;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::{Entity, World};
use thrust_reflect::{Registry, Value as Data};
use thrust_rules::Value;

const NEAR: f32 = 3.0;
const DEEPEST: usize = 32;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Want {
    Things,
    Touching,
    Near,
    PartOf,
    Heard,
    Scene,
    Values(String),
}

pub fn wants(name: &str, width: usize) -> Want {
    match (name, width) {
        ("thing", 1) => Want::Things,
        ("touches", 2) => Want::Touching,
        ("near", 2) => Want::Near,
        ("part_of", 2) => Want::PartOf,
        ("heard", 1) => Want::Heard,
        ("scene", 1) => Want::Scene,
        _ => Want::Values(name.to_owned()),
    }
}

fn name_of(machine: &mut Machine, world: &World, entity: Entity) -> Option<Value> {
    let name = world.get::<Name>(entity)?;
    (!name.text.is_empty()).then(|| machine.name(&name.text))
}

fn values(machine: &mut Machine, data: &Data, out: &mut Vec<Value>) {
    match data {
        Data::Bool(flag) => out.push(machine.name(if *flag { "yes" } else { "no" })),
        Data::Number(number) => {
            let number = number.as_f64().unwrap_or_default();
            out.push(Value::Number(number.round() as i64));
        }
        Data::String(text) if !text.is_empty() => out.push(machine.name(split_reference(text).0)),
        Data::Array(list) if list.iter().all(Data::is_string) => {
            list.iter().for_each(|item| values(machine, item, out));
        }
        _ => {}
    }
}

fn places(world: &World, named: &[Named]) -> Vec<(Vec3, Value)> {
    let mut known = QuickMap::default();
    let parent = |own: &Named| {
        world
            .get::<Thing>(own.entity)
            .is_some_and(|thing| thing.parent != 0)
    };
    let all = if named.iter().any(parent) { usize::MAX } else { 0 };
    for entity in world.entities().take(all) {
        if let Some(thing) = world.get::<Thing>(entity) {
            known.insert(thing.id, entity);
        }
    }
    let whole = |own: &Named| {
        let entity = own.entity;
        let place = world.get::<Place>(entity)?;
        let mut above = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
        if above == 0 {
            return Some((place.position, own.value));
        }
        let mut matrix = place.matrix();
        for _ in 0..DEEPEST {
            let Some(parent) = known.get(&above).filter(|_| above != 0) else {
                break;
            };
            let own = world.get::<Place>(*parent);
            matrix = own.map_or(Affine3A::IDENTITY, Place::matrix) * matrix;
            above = world.get::<Thing>(*parent).map_or(0, |thing| thing.parent);
        }
        Some((matrix.translation.into(), own.value))
    };
    named.iter().filter_map(whole).collect()
}

fn near(world: &World, named: &[Named], out: &mut Vec<Row>) {
    let mut all = places(world, named);
    all.sort_by(|one, other| one.0.x.total_cmp(&other.0.x));
    for (index, (place, name)) in all.iter().enumerate() {
        let beside = all[index + 1..].iter();
        for (other, twin) in beside.take_while(|(other, _)| other.x - place.x <= NEAR) {
            if place.distance_squared(*other) <= NEAR * NEAR && name != twin {
                out.extend([Row::of(&[*name, *twin]), Row::of(&[*twin, *name])]);
            }
        }
    }
}

struct Search<'w> {
    name: &'w str,
    width: usize,
    world: &'w World,
    registry: &'w Registry,
    named: &'w [Named],
}

impl Search<'_> {
    fn field(&self, own: &str) -> Option<String> {
        let rest = self.name.strip_prefix(snake(own).as_str())?;
        rest.strip_prefix('_').map(str::to_owned)
    }

    fn parts(&self, machine: &mut Machine, out: &mut Vec<Row>) {
        let mut found = Vec::new();
        for kind in self.registry.components() {
            let own = part_name(kind);
            let whole = self.width == 1 && snake(own) == self.name;
            let field = self.field(own);
            if !whole && field.is_none() {
                continue;
            }
            let has = |own: &&Named| (kind.has)(self.world, own.entity);
            for own in self.named.iter().filter(has) {
                let (entity, name) = (own.entity, own.value);
                if whole {
                    out.push(Row::of(&[name]));
                    continue;
                }
                let path = field.as_deref().unwrap_or_default();
                let Some(data) = (kind.pick)(self.world, entity, &[path]) else {
                    break;
                };
                if self.width == 1 {
                    out.extend((data == Data::Bool(true)).then(|| Row::of(&[name])));
                } else {
                    found.clear();
                    values(machine, &data, &mut found);
                    out.extend(found.iter().map(|value| Row::of(&[name, *value])));
                }
            }
        }
    }

    fn shared(&self, machine: &mut Machine, out: &mut Vec<Row>) {
        for kind in self.registry.resources() {
            let own = if kind.name == "Everyone" {
                "Shared"
            } else {
                kind.name
            };
            if let Some(field) = self.field(own)
                && let Some(data) = (kind.pick)(self.world, &[&field])
            {
                let mut found = Vec::new();
                values(machine, &data, &mut found);
                out.extend(found.iter().map(|value| Row::of(&[*value])));
            }
        }
    }
}

pub fn rows(
    machine: &mut Machine,
    own: &Watched,
    world: &World,
    registry: &Registry,
    named: &[Named],
) -> Vec<Row> {
    let mut out = Vec::new();
    match &own.want {
        Want::Things => out.extend(named.iter().map(|own| Row::of(&[own.value]))),
        Want::Touching => {
            let touches = world.resource::<Touches>();
            for touch in touches.iter().flat_map(|touches| &touches.list) {
                let pair = [touch.first, touch.second].map(|entity| name_of(machine, world, entity));
                if let [Some(one), Some(other)] = pair {
                    out.extend([Row::of(&[one, other]), Row::of(&[other, one])]);
                }
            }
        }
        Want::Near => near(world, named, &mut out),
        Want::PartOf => {
            let mut names = Vec::new();
            for own in named {
                if let Some(thing) = world.get::<Thing>(own.entity) {
                    names.push((thing.id, thing.parent, own.value));
                }
            }
            names.sort_unstable_by_key(|(id, ..)| *id);
            for (_, parent, name) in &names {
                let above = names.binary_search_by_key(parent, |(id, ..)| *id);
                out.extend(above.ok().map(|above| Row::of(&[*name, names[above].2])));
            }
        }
        Want::Heard => {
            let radio = world.resource::<Radio>();
            for message in radio.iter().flat_map(|radio| &radio.heard) {
                out.push(Row::of(&[machine.name(message)]));
            }
        }
        Want::Scene => {
            let level = world.resource::<Level>();
            if let Some(level) = level.filter(|level| !level.name.is_empty()) {
                out.push(Row::of(&[machine.name(&level.name)]));
            }
        }
        Want::Values(name) if own.width <= 2 => {
            let search = Search {
                name,
                width: own.width,
                world,
                registry,
                named,
            };
            search.parts(machine, &mut out);
            if own.width == 1 {
                search.shared(machine, &mut out);
            }
        }
        Want::Values(_) => {}
    }
    out
}
