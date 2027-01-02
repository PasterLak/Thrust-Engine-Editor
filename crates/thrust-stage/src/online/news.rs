use super::lines::{HOST, News};
use super::record::{STATE, State};
use super::things::{is_tame, seat_of};
use super::{DRIFT, Guest, HOLDS, Online};
use serde_json::{Value, json};
use thrust_core::Result;
use thrust_ecs::World;
use thrust_net::Reader;
use thrust_play::{Level, Multiplayer, Radio, Synced, Values, listed};
use thrust_reflect::Registry;

const LONGEST_NAME: usize = 32;
const LONGEST_WORD: usize = 4096;

fn words(value: &Value, most: usize) -> Option<String> {
    let text = value.as_str()?;
    (text.len() <= most).then(|| text.to_owned())
}

fn number(value: &Value, name: &str) -> u32 {
    value[name]
        .as_u64()
        .and_then(|own| u32::try_from(own).ok())
        .unwrap_or(0)
}

impl Online {
    pub(super) fn read_news(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        for news in std::mem::take(&mut self.news) {
            match news {
                News::Came(seat) => {
                    self.guests.retain(|own| own.seat != seat);
                    self.guests.push(Guest {
                        seat,
                        name: String::new(),
                        ready: false,
                        ahead: None,
                    });
                    self.send_scene(seat, world);
                }
                News::Left(seat) => self.see_off(seat, world),
                News::Letter(from, bytes) => {
                    if let Ok(letter) = serde_json::from_slice(&bytes) {
                        self.read(from, &letter, world, registry)?;
                    }
                }
                News::Murmur(from, bytes) => self.read_states(from, &bytes),
            }
        }
        for (message, data) in std::mem::take(&mut self.told) {
            if let Some(mut radio) = world.resource_mut::<Radio>() {
                match data {
                    Some(data) => radio.post(&message, &data, None),
                    None => radio.send(&message),
                }
            }
        }
        Ok(())
    }

    pub(super) fn send_scene(&mut self, seat: u32, world: &mut World) {
        let level = world.resource::<Level>();
        let (name, given) = level.map_or_else(Default::default, |own| (own.name.clone(), own.given.clone()));
        let letter = json!({ "do": "scene", "epoch": self.epoch, "name": name, "given": given });
        self.send(seat, &letter, world);
    }

    fn tell_names(&mut self, world: &mut World) {
        let others = self.guests.iter().map(|own| own.name.clone());
        self.names = std::iter::once(self.name.clone()).chain(others).collect();
        let letter = json!({ "do": "names", "names": self.names });
        let all: Vec<_> = self.guests.iter().map(|own| own.seat).collect();
        for seat in all {
            self.send(seat, &letter, world);
        }
    }

    fn see_off(&mut self, seat: u32, world: &mut World) {
        self.guests.retain(|own| own.seat != seat);
        let theirs = self
            .things
            .all
            .iter()
            .filter(|(_, own)| own.owner == seat || own.home == seat);
        let theirs: Vec<_> = theirs.map(|(net, own)| (*net, own.home == seat)).collect();
        for (net, leaves) in theirs {
            if leaves {
                self.things.drop_one(world, net);
                self.tell(&json!({ "do": "gone", "epoch": self.epoch, "id": net }), 0, world);
            } else {
                self.give(world, net, HOST);
                self.tell(
                    &json!({ "do": "owner", "epoch": self.epoch, "id": net, "owner": HOST }),
                    0,
                    world,
                );
            }
        }
        self.tell_names(world);
    }

    pub(super) fn tell_one(&mut self, world: &mut World, registry: &Registry, net: u32, to: Option<u32>) {
        let Some(things) = self.things.packed(world, registry, net) else {
            return;
        };
        let letter = json!({ "do": "new", "epoch": self.epoch, "things": things, "owner": seat_of(net) });
        match to {
            Some(seat) => self.send(seat, &letter, world),
            None => self.tell(&letter, seat_of(net), world),
        }
    }

    pub(super) fn tell_made(&mut self, world: &mut World, registry: &Registry, to: u32) {
        for net in self.things.roots(world) {
            if seat_of(net) != to {
                self.tell_one(world, registry, net, Some(to));
            }
        }
    }

    fn welcome(&mut self, seat: u32, world: &mut World, registry: &Registry) {
        let epoch = self.epoch;
        for net in self.things.lost.clone() {
            self.send(seat, &json!({ "do": "gone", "epoch": epoch, "id": net }), world);
        }
        self.tell_made(world, registry, seat);
        let held = self.things.all.iter().filter(|(_, own)| !own.made);
        let held: Vec<_> = held.map(|(net, own)| (*net, own.owner, own.values())).collect();
        for (net, owner, values) in held {
            for (path, value) in values {
                let letter = json!({ "do": "set", "epoch": epoch, "id": net, "path": path, "value": value });
                self.send(seat, &letter, world);
            }
            if owner != HOST {
                self.send(
                    seat,
                    &json!({ "do": "owner", "epoch": epoch, "id": net, "owner": owner }),
                    world,
                );
            }
        }
        for (name, value) in self.shared_values(world) {
            self.send(
                seat,
                &json!({ "do": "value", "name": name, "value": value }),
                world,
            );
        }
    }

    fn read(&mut self, from: u32, letter: &Value, world: &mut World, registry: &Registry) -> Result<()> {
        let deed = letter["do"].as_str().unwrap_or_default();
        match deed {
            "hello" if self.hosts => {
                let name = words(&letter["name"], LONGEST_NAME * 4).unwrap_or_default();
                let name: String = name
                    .chars()
                    .filter(|own| !own.is_control())
                    .take(LONGEST_NAME)
                    .collect();
                if let Some(guest) = self.guests.iter_mut().find(|own| own.seat == from) {
                    guest.name = name;
                }
                self.tell_names(world);
                return Ok(());
            }
            "names" if !self.hosts => {
                let names = letter["names"].as_array().into_iter().flatten();
                self.names = names
                    .filter_map(|own| words(own, LONGEST_NAME * 4))
                    .take(64)
                    .collect();
                return Ok(());
            }
            "scene" if !self.hosts => {
                let name = words(&letter["name"], 256).unwrap_or_default();
                if name.is_empty() || !is_tame(&letter["name"]) {
                    return Ok(());
                }
                self.going = Some(number(letter, "epoch"));
                if let Some(mut level) = world.resource_mut::<Level>() {
                    level.next = name;
                    level.along = words(&letter["given"], usize::MAX).unwrap_or_default();
                }
                return Ok(());
            }
            "say" => {
                let name = words(&letter["name"], LONGEST_WORD).unwrap_or_default();
                if Self::is_shared_message(world, &name) {
                    self.told.push((name, words(&letter["data"], LONGEST_WORD)));
                    self.pass_on(from, letter, world);
                }
                return Ok(());
            }
            "value" => {
                let (Some(name), Some(word)) = (
                    words(&letter["name"], LONGEST_WORD),
                    words(&letter["value"], LONGEST_WORD),
                ) else {
                    return Ok(());
                };
                let shared = world.resource::<Multiplayer>();
                if shared.is_some_and(|own| listed(&own.values).any(|own| own == name)) {
                    if let Some(mut values) = world.resource_mut::<Values>() {
                        values.set(&name, &word);
                    }
                    self.values.insert(name, word);
                    self.pass_on(from, letter, world);
                }
                return Ok(());
            }
            _ => {}
        }
        if self.going.is_some() || number(letter, "epoch") != self.epoch {
            return Ok(());
        }
        let net = number(letter, "id");
        match deed {
            "ready" if self.hosts => {
                if let Some(guest) = self.guests.iter_mut().find(|own| own.seat == from) {
                    guest.ready = true;
                }
                self.welcome(from, world, registry);
            }
            "new" => {
                let owner = if self.hosts { from } else { number(letter, "owner") };
                let known = owner != self.me && (!self.hosts || number(letter, "owner") == from);
                if known
                    && self
                        .things
                        .arrive(world, registry, &letter["things"], (owner, self.me))?
                {
                    self.pass_on(from, letter, world);
                }
            }
            "gone" => {
                self.things.drop_one(world, net);
                self.pass_on(from, letter, world);
            }
            "set" => {
                let (path, value) = (letter["path"].as_str().unwrap_or_default(), &letter["value"]);
                if let Some(entry) = self.things.all.get_mut(&net) {
                    let owns = !self.hosts || entry.owner == from;
                    entry.change(world, registry, path, value, owns);
                    self.pass_on(from, letter, world);
                }
            }
            "owner" => self.hand_over(from, net, number(letter, "owner"), world),
            _ => {}
        }
        Ok(())
    }

    fn pass_on(&mut self, from: u32, letter: &Value, world: &mut World) {
        if self.hosts {
            self.tell(letter, from, world);
        }
    }

    fn hand_over(&mut self, from: u32, net: u32, owner: u32, world: &mut World) {
        let Some(entry) = self.things.all.get(&net) else {
            return;
        };
        if !self.hosts {
            self.give(world, net, owner);
            return;
        }
        let (now, turned) = (entry.owner, entry.turned);
        let taken = world.get::<Synced>(entry.entity).is_some_and(|own| own.taken);
        let held = now != HOST && now != from && self.step.wrapping_sub(turned) < HOLDS;
        let fair = (owner == from && taken && !held) || (owner == HOST && now == from && entry.home == HOST);
        let next = if fair { owner } else { now };
        if fair {
            self.give(world, net, owner);
        }
        let letter = json!({ "do": "owner", "epoch": self.epoch, "id": net, "owner": next });
        if fair {
            self.tell(&letter, from, world);
        } else {
            self.send(from, &letter, world);
        }
    }

    fn read_states(&mut self, from: u32, bytes: &[u8]) {
        let now = self.now();
        let mut reader = Reader::new(bytes);
        let (Ok(stamp), Ok(epoch)) = (reader.u64().map(f64::from_bits), reader.u32()) else {
            return;
        };
        let Some(guest) = self.guests.iter_mut().find(|own| own.seat == from && own.ready) else {
            return;
        };
        if epoch != self.epoch || !stamp.is_finite() {
            return;
        }
        let ahead = stamp - now;
        let kept = guest.ahead.filter(|own| (own - ahead).abs() < 2.0);
        guest.ahead = Some(kept.map_or(ahead, |own| (own - DRIFT).max(ahead)));
        while let (Ok(net), Ok(part)) = (reader.u32(), reader.take(STATE)) {
            let (Some(state), Some(entry)) = (State::read(part), self.things.all.get_mut(&net)) else {
                return;
            };
            if entry.owner == from {
                entry.trail.push(stamp, state);
            }
        }
    }
}
