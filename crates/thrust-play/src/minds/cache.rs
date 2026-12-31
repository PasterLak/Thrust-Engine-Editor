use crate::blocks::{Me, is_called};
use crate::goal::Goal;
use crate::lua::slots::part_name;
use crate::rules::is_plain;
use crate::{Name, Place};
use thrust_core::QuickMap;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_reflect::Registry;

const SHARED: &str = "shared";

#[derive(Clone, Copy)]
enum Owner {
    Part(usize),
    World(usize),
}

#[derive(Default)]
pub struct Cache {
    owners: QuickMap<String, Vec<Owner>>,
    named: QuickMap<String, (u32, Vec<(Entity, Vec3)>)>,
    turn: u32,
    kinds: QuickMap<String, Vec<Owner>>,
    facts: QuickMap<String, String>,
}

fn has_field(kind: &str, name: &str) -> bool {
    let inner = kind.strip_prefix('{').unwrap_or_default();
    let (mut depth, mut start) = (0, 0);
    for (at, sign) in inner.char_indices() {
        match sign {
            '{' | '[' | '(' | '<' => depth += 1,
            '}' | ']' | ')' | '>' => depth -= 1,
            ':' if depth == 0 && inner[start..at].trim() == name => return true,
            ',' if depth == 0 => start = at + 1,
            _ => {}
        }
    }
    false
}

impl Cache {
    pub fn begin(&mut self) {
        self.turn = self.turn.wrapping_add(1);
        if self.named.len() > 256 {
            self.named.clear();
        }
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    fn learn(&mut self, registry: &Registry, name: &str) {
        if !self.owners.contains_key(name) {
            let ours = |path: &str| path.starts_with("thrust_play::") && !path.contains("Slot<");
            let parts = registry.components().iter().enumerate();
            let parts = parts.filter(|(_, kind)| has_field(&(kind.kind)(), name));
            let mut found: Vec<_> = parts
                .map(|(at, kind)| (ours(kind.path), Owner::Part(at)))
                .collect();
            let all = registry.resources().iter().enumerate();
            let all = all.filter(|(_, kind)| kind.name == "Everyone" || !ours(kind.path));
            let all = all.filter(|(_, kind)| has_field(&(kind.kind)(), name));
            found.extend(all.map(|(at, _)| (false, Owner::World(at))));
            found.sort_by_key(|(ours, owner)| (*ours, matches!(owner, Owner::World(_))));
            let found = found.into_iter().map(|(_, owner)| owner).collect();
            self.owners.insert(name.to_owned(), found);
        }
    }

    pub fn field<'r>(&mut self, registry: &'r Registry, me: &Me, name: &str) -> Option<Goal<'r>> {
        self.learn(registry, name);
        self.owners.get(name)?.iter().find_map(|owner| match owner {
            Owner::Part(at) => {
                let kind = registry.components().get(*at)?;
                (kind.has)(me.world, me.own).then_some(Goal::Part(kind, me.own))
            }
            Owner::World(_) => None,
        })
    }

    pub fn owner<'r>(&mut self, registry: &'r Registry, me: &Me, name: &str) -> Option<Goal<'r>> {
        self.learn(registry, name);
        self.owners.get(name)?.iter().find_map(|owner| match owner {
            Owner::Part(at) => {
                let kind = registry.components().get(*at)?;
                (kind.has)(me.world, me.own).then_some(Goal::Part(kind, me.own))
            }
            Owner::World(at) => registry.resources().get(*at).map(Goal::World),
        })
    }

    fn owners(&mut self, registry: &Registry, name: &str) -> &[Owner] {
        if !self.kinds.contains_key(name) {
            let parts = registry.components().iter().enumerate();
            let parts = parts.filter(|(_, kind)| part_name(kind) == name);
            let all = registry.resources().iter().enumerate();
            let all = all.filter(|(_, kind)| kind.name == name);
            let parts = parts.map(|(at, _)| Owner::Part(at));
            let found = parts.chain(all.map(|(at, _)| Owner::World(at))).collect();
            self.kinds.insert(name.to_owned(), found);
        }
        self.kinds.get(name).map_or(&[], Vec::as_slice)
    }

    fn part<'r>(&mut self, registry: &'r Registry, me: &Me, entity: Entity, name: &str) -> Option<Goal<'r>> {
        self.owners(registry, name).iter().find_map(|owner| match owner {
            Owner::Part(at) => {
                let kind = registry.components().get(*at)?;
                (kind.has)(me.world, entity).then_some(Goal::Part(kind, entity))
            }
            Owner::World(_) => None,
        })
    }

    fn world<'r>(&mut self, registry: &'r Registry, name: &str) -> Option<Goal<'r>> {
        self.owners(registry, name).iter().find_map(|owner| match owner {
            Owner::World(at) => registry.resources().get(*at).map(Goal::World),
            Owner::Part(_) => None,
        })
    }

    pub fn goal<'r, 'p>(
        &mut self,
        registry: &'r Registry,
        me: &Me,
        path: &'p str,
    ) -> Option<(Goal<'r>, &'p str)> {
        let Some((first, rest)) = path.split_once('.') else {
            return Some((self.owner(registry, me, path)?, path));
        };
        if let Some(goal) = self.part(registry, me, me.own, first) {
            return Some((goal, rest));
        }
        if first == SHARED
            && let Some(goal) = self.world(registry, "Everyone")
        {
            return Some((goal, rest));
        }
        if let Some((second, last)) = rest.split_once('.')
            && let Some((entity, _)) = self.nearest(me, first)
        {
            return Some((self.part(registry, me, entity, second)?, last));
        }
        if let Some(goal) = self.world(registry, first) {
            return Some((goal, rest));
        }
        Some((self.owner(registry, me, first)?, path))
    }

    pub fn all(&mut self, me: &Me, name: &str) -> &[(Entity, Vec3)] {
        let turn = self.turn;
        if self.named.get(name).is_none_or(|(seen, _)| *seen != turn) {
            let world: &World = me.world;
            let same = |entity: &Entity| {
                let own = world.get::<Name>(*entity);
                own.is_some_and(|own| is_called(&own.text, name) || is_plain(&own.text, name))
            };
            let found = world
                .entities()
                .filter(same)
                .filter(|entity| world.get::<Place>(*entity).is_some());
            let found = found.filter_map(|entity| Some((entity, me.spot_at(entity)?)));
            let found: Vec<_> = found.collect();
            match self.named.get_mut(name) {
                Some(known) => *known = (turn, found),
                None => {
                    self.named.insert(name.to_owned(), (turn, found));
                }
            }
        }
        self.named.get(name).map_or(&[], |(_, known)| known.as_slice())
    }

    pub fn nearest(&mut self, me: &Me, name: &str) -> Option<(Entity, f32)> {
        let own = me.spot()?;
        let flat = me.flat;
        let away = |spot: Vec3| {
            let way = spot - own;
            if flat {
                way.truncate().length()
            } else {
                way.length()
            }
        };
        let others = self.all(me, name).iter().filter(|(entity, _)| *entity != me.own);
        let others = others.map(|(entity, spot)| (*entity, away(*spot)));
        others.min_by(|one, two| one.1.total_cmp(&two.1))
    }

    pub fn count(&mut self, me: &Me, name: &str) -> usize {
        self.all(me, name).len()
    }

    pub fn fact(&mut self, text: &str, make: impl FnOnce() -> String) -> &str {
        if !self.facts.contains_key(text) {
            if self.facts.len() > 1024 {
                self.facts.clear();
            }
            self.facts.insert(text.to_owned(), make());
        }
        self.facts.get(text).map_or("", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_compared_without_being_written_down() {
        for name in ["Red Door", " red  door ", "Tür 3", "a_b", "__a", "", "Red-Door!"] {
            for other in ["red_door", "tür_3", "a_b", "_a", "", "red_door_", "red"] {
                assert_eq!(
                    is_plain(name, other),
                    crate::rules::plain(name) == other,
                    "{name} {other}"
                );
            }
        }
    }

    #[test]
    fn only_own_fields_are_found() {
        let kind = "{speed: f32, spot: {x: f32}, list: [text], end: bool}";
        let found = ["speed", "spot", "list", "end", "x", "f32"].map(|name| has_field(kind, name));
        assert_eq!(found, [true, true, true, true, false, false]);
    }
}
