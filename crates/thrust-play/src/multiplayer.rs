use crate::{part, resource};
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose {
    Host,
    EachPlayer,
}
reflect!(
    enum Whose {
        Host,
        EachPlayer,
    }
);

pub struct Synced {
    pub whose: Whose,
    pub fields: String,
    pub taken: bool,
    pub apart: Vec3,
    pub owner: u32,
    pub away: bool,
}
part!(Synced {
    whose: Whose::Host,
    fields: String::new(),
    taken: false,
    apart: Vec3::new(1.5, 0.0, 0.0),
    owner: 0,
    away: false,
});

pub struct Elsewhere {
    pub owner: u32,
}
part!(Elsewhere { owner: 0 });

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetState {
    Alone,
    Hosting,
    Joining,
    Playing,
}
reflect!(
    enum NetState {
        Alone,
        Hosting,
        Joining,
        Playing,
    }
);

#[derive(Clone)]
pub struct Multiplayer {
    pub port: u32,
    pub seats: u32,
    pub messages: String,
    pub values: String,
    pub host: bool,
    pub join: String,
    pub leave: bool,
    pub search: bool,
    pub name: String,
    pub state: NetState,
    pub me: u32,
    pub count: u32,
    pub names: Vec<String>,
    pub games: Vec<String>,
    pub invite: String,
    pub trouble: String,
    pub trip: f32,
}
resource!(Multiplayer {
    port: 7777,
    seats: 4,
    messages: String::new(),
    values: String::new(),
    host: false,
    join: String::new(),
    leave: false,
    search: false,
    name: String::new(),
    state: NetState::Alone,
    me: 0,
    count: 0,
    names: Vec::new(),
    games: Vec::new(),
    invite: String::new(),
    trouble: String::new(),
    trip: 0.0,
});

pub fn listed(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|own| !own.is_empty())
}

pub fn is_away(world: &World, entity: Entity) -> bool {
    world.get::<Elsewhere>(entity).is_some()
}

pub(crate) fn here(world: &World, all: &mut Vec<Entity>) {
    all.retain(|entity| !is_away(world, *entity));
}
