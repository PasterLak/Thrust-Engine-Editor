mod lines;
mod news;
mod open;
mod record;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
mod things;

use lines::{HOST, Line, News, Wire};
use record::State;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Instant;
use things::Things;
use thrust_core::{EventLog, Result};
use thrust_ecs::World;
use thrust_net::{LanBeacon, LanSearch, Shot};
use thrust_play::{
    Body, Level, Motion, Multiplayer, NetState, Radio, Synced, Touches, Values, Whose, listed,
};
use thrust_reflect::Registry;

const EVERY: u32 = 3;
const LOOKS: u32 = 6;
const FRESHEN: u32 = 30;
const HOLDS: u32 = 18;
const CALM: u32 = 60;
const STILL: f32 = 0.05;
const MOVING: f32 = 0.5;
const SHEET: u8 = 0;
const THING: u8 = 1;
const QUIET: f64 = 0.15;
const LATE: f64 = 0.1;
const DRIFT: f64 = 0.0005;

struct Guest {
    seat: u32,
    name: String,
    ready: bool,
    ahead: Option<f64>,
}

enum Time {
    Real(Instant),
    #[cfg(test)]
    Told(f64),
}

pub struct Online {
    game: open::Game,
    wire: Option<Box<dyn Wire>>,
    hosts: bool,
    beacon: Option<LanBeacon>,
    search: Option<LanSearch>,
    time: Time,
    updated: f64,
    step: u32,
    me: u32,
    epoch: u32,
    fresh: bool,
    travels: bool,
    going: Option<u32>,
    things: Things,
    guests: Vec<Guest>,
    names: Vec<String>,
    name: String,
    invite: String,
    trouble: String,
    shots: Vec<(u32, Shot)>,
    news: Vec<News>,
    told: Vec<(String, Option<String>)>,
    values: HashMap<String, String>,
}

impl Online {
    pub fn new(title: &str) -> Self {
        Self {
            game: open::Game::new(title),
            wire: None,
            hosts: false,
            beacon: None,
            search: None,
            time: Time::Real(Instant::now()),
            updated: 0.0,
            step: 0,
            me: 0,
            epoch: 0,
            fresh: true,
            travels: false,
            going: None,
            things: Things::default(),
            guests: Vec::new(),
            names: Vec::new(),
            name: String::new(),
            invite: String::new(),
            trouble: String::new(),
            shots: Vec::new(),
            news: Vec::new(),
            told: Vec::new(),
            values: HashMap::new(),
        }
    }

    #[cfg(any(test, feature = "live"))]
    pub fn stay_here(&mut self) {
        self.game.stays = true;
    }

    pub fn is_on(&self) -> bool {
        self.wire.is_some() && self.me != 0
    }

    fn now(&self) -> f64 {
        match self.time {
            Time::Real(start) => start.elapsed().as_secs_f64(),
            #[cfg(test)]
            Time::Told(now) => now,
        }
    }

    pub fn goes_on(&mut self) {
        self.travels = true;
    }

    pub fn new_scene(&mut self) {
        if !std::mem::take(&mut self.travels) {
            self.hang_up();
            self.trouble.clear();
            self.search = None;
        }
        self.fresh = true;
        self.things = Things::default();
        self.shots.clear();
    }

    pub fn idle(&mut self) {
        if self.wire.is_some() && self.now() - self.updated > QUIET {
            self.exchange();
        }
    }

    fn exchange(&mut self) {
        let now = self.now();
        self.updated = now;
        if let Some(wire) = &mut self.wire
            && let Err(error) = wire.update(now, &self.shots, &mut self.news)
        {
            self.trouble = error.message.to_string();
        }
        if let Some(beacon) = &mut self.beacon {
            let _ = beacon.update();
        }
        if let Some(search) = &mut self.search {
            let _ = search.update(now);
        }
    }

    fn send(&mut self, to: u32, letter: &Value, world: &mut World) {
        let Some(wire) = &mut self.wire else {
            return;
        };
        if let Err(error) = wire.write(to, letter.to_string().as_bytes())
            && let Some(mut log) = world.resource_mut::<EventLog>()
        {
            log.push(error.code, error.message.to_string());
        }
    }

    fn tell(&mut self, letter: &Value, except: u32, world: &mut World) {
        if !self.hosts {
            if except != HOST && self.going.is_none() {
                self.send(HOST, letter, world);
            }
            return;
        }
        let all = self.guests.iter().filter(|own| own.ready && own.seat != except);
        let all: Vec<_> = all.map(|own| own.seat).collect();
        for seat in all {
            self.send(seat, letter, world);
        }
    }

    fn hang_up(&mut self) {
        if let Some(wire) = &mut self.wire {
            let _ = wire.close();
        }
        (self.wire, self.beacon) = (None, None);
        (self.me, self.hosts, self.going, self.epoch) = (0, false, None, 0);
        self.invite.clear();
        self.names.clear();
        self.guests.clear();
        self.news.clear();
        self.told.clear();
        self.values.clear();
        self.shots.clear();
    }

    fn shut(&mut self, world: &mut World, why: &str) {
        let strangers = self.things.all.iter().filter(|(_, own)| own.home != self.me);
        let strangers: Vec<_> = strangers
            .filter(|(_, own)| own.made)
            .map(|(net, _)| *net)
            .collect();
        for net in strangers {
            self.things.drop_one(world, net);
        }
        let left: Vec<_> = self.things.all.keys().copied().collect();
        for net in left {
            self.things.assign(world, net, self.me, self.me);
            if let Some(entity) = self.things.all.get(&net).map(|own| own.entity)
                && let Some(mut own) = world.get_mut::<Synced>(entity)
            {
                own.owner = 0;
            }
        }
        let _ = self.things.remember_scene(world);
        self.hang_up();
        why.clone_into(&mut self.trouble);
    }

    fn open(&mut self, wire: Box<dyn Wire>, hosts: bool) {
        self.wire = Some(wire);
        self.hosts = hosts;
        self.me = if hosts { HOST } else { 0 };
        self.trouble.clear();
    }

    fn obey(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        let Some(own) = world.resource::<Multiplayer>() else {
            return Ok(());
        };
        let (host, join, leave) = (own.host, own.join.clone(), own.leave);
        let (port, seats, wants) = (own.port.clamp(1, 65_000) as u16, own.seats, own.search);
        if !own.name.is_empty() {
            self.name.clone_from(&own.name);
        }
        if self.name.is_empty() {
            "Player".clone_into(&mut self.name);
        }
        if let Some(mut own) = world.resource_mut::<Multiplayer>() {
            (own.host, own.leave) = (false, false);
            own.join.clear();
        }
        if leave && self.wire.is_some() {
            self.shut(world, "");
        }
        if host && self.wire.is_none() {
            match self.game.host(port, seats) {
                Ok((wire, beacon)) => {
                    self.open(wire, true);
                    self.beacon = beacon;
                    self.invite = open::own_address().map_or_else(String::new, |own| format!("{own}:{port}"));
                    self.begin_hosting(world, registry)?;
                }
                Err(error) => self.trouble = format!("port: {}", error.message),
            }
        }
        if !join.is_empty() && self.wire.is_none() {
            match self.game.join(&join, port) {
                Ok(wire) => self.open(wire, false),
                Err(error) => self.trouble = format!("address: {}", error.message),
            }
        }
        if wants != self.search.is_some() {
            self.search = wants.then(|| self.game.search(port).ok()).flatten();
        }
        Ok(())
    }

    fn begin_hosting(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        self.epoch = 1;
        self.names = vec![self.name.clone()];
        self.things.begin(world, registry, HOST)
    }

    pub fn before(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        self.step = self.step.wrapping_add(1);
        if std::mem::take(&mut self.fresh) {
            self.things.remember_scene(world)?;
            if self.hosts {
                self.epoch += 1;
                self.things.begin(world, registry, HOST)?;
                self.guests.iter_mut().for_each(|own| own.ready = false);
                let all: Vec<_> = self.guests.iter().map(|own| own.seat).collect();
                for seat in all {
                    self.send_scene(seat, world);
                }
            } else if let Some(epoch) = self.going.take() {
                self.epoch = epoch;
                self.things.begin(world, registry, self.me)?;
                self.send(HOST, &json!({ "do": "ready", "epoch": epoch }), world);
                self.tell_made(world, registry, HOST);
            }
        }
        self.obey(world, registry)?;
        if self.wire.is_some() || self.search.is_some() {
            self.exchange();
        }
        if self.wire.is_some() {
            self.read_news(world, registry)?;
        }
        match self.wire.as_ref().map(|wire| wire.line()) {
            Some(Line::Closed(why)) => self.shut(world, why),
            Some(Line::Open(seat)) if !self.hosts && self.me == 0 => {
                self.me = seat;
                let name = self.name.clone();
                self.send(HOST, &json!({ "do": "hello", "name": name }), world);
            }
            _ => {}
        }
        self.show(world);
        self.describe(world);
        Ok(())
    }

    fn show(&mut self, world: &mut World) {
        let now = self.now();
        if self.hosts {
            for guest in &self.guests {
                let Some(ahead) = guest.ahead else {
                    continue;
                };
                let all = self.things.all.values().filter(|own| own.owner == guest.seat);
                for entry in all {
                    if let Some(state) = entry.trail.at(now + ahead - LATE) {
                        things::lay(world, entry.entity, &state);
                    }
                }
            }
            return;
        }
        let Some((old, new, share)) = self.wire.as_ref().and_then(|wire| wire.seen()) else {
            return;
        };
        let sheet = self.epoch.to_le_bytes();
        let same = |shot: &Shot| shot.find(SHEET.into()).is_some_and(|own| own.bytes == sheet);
        if self.going.is_some() || !same(new) {
            return;
        }
        for (net, entry) in &self.things.all {
            if entry.owner == self.me {
                continue;
            }
            let state = |shot: &Shot| State::read(shot.find(*net)?.bytes);
            let Some(next) = state(new) else {
                continue;
            };
            let from = state(old).filter(|_| same(old)).unwrap_or(next);
            things::lay(world, entry.entity, &from.between(&next, share));
        }
    }

    fn describe(&mut self, world: &mut World) {
        let line = self.wire.as_ref().map(|wire| wire.line());
        let state = match line {
            None | Some(Line::Closed(_)) => NetState::Alone,
            Some(Line::Waiting) => NetState::Joining,
            Some(Line::Open(_)) if self.hosts => NetState::Hosting,
            Some(Line::Open(_)) => NetState::Playing,
        };
        if let Some(beacon) = self.beacon.as_mut().filter(|_| self.step.is_multiple_of(FRESHEN)) {
            let seats = world.resource::<Multiplayer>().map_or(0, |own| own.seats);
            let name: String = self.name.chars().take(20).collect();
            let _ = beacon.describe(format!("{name} {}/{seats}", self.names.len()).as_bytes());
        }
        let games = self.search.iter().flat_map(LanSearch::games);
        let games = games.map(|own| format!("{} {}", own.address, String::from_utf8_lossy(&own.info)));
        let games: Vec<_> = games.collect();
        let trip = self.wire.as_ref().map_or(0.0, |wire| wire.trip());
        if let Some(mut own) = world.resource_mut::<Multiplayer>() {
            (own.state, own.me, own.trip) = (state, self.me, trip);
            own.count = self.names.len() as u32;
            own.name.clone_from(&self.name);
            own.names.clone_from(&self.names);
            own.invite.clone_from(&self.invite);
            own.trouble.clone_from(&self.trouble);
            own.games = games;
        }
    }

    pub fn after(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        if !self.is_on() {
            return Ok(());
        }
        if !self.hosts {
            if self.going.is_some() || self.epoch == 0 {
                return Ok(());
            }
            if let Some(mut level) = world.resource_mut::<Level>() {
                level.next.clear();
            }
        }
        for net in self.things.find_gone(world) {
            self.tell(&json!({ "do": "gone", "epoch": self.epoch, "id": net }), 0, world);
        }
        for net in self.things.find_new(world, registry, self.me)? {
            self.tell_one(world, registry, net, None);
        }
        self.take_over(world);
        self.tell_changes(world, registry);
        self.tell_messages(world);
        if self.step.is_multiple_of(EVERY) {
            self.send_states(world)?;
        }
        Ok(())
    }

    fn tell_changes(&mut self, world: &mut World, registry: &Registry) {
        let mut all = Vec::new();
        for (net, entry) in &mut self.things.all {
            if (self.step + net).is_multiple_of(LOOKS) {
                let changes = entry.changed(world, registry, entry.owner == self.me);
                all.extend(changes.into_iter().map(|(path, value)| (*net, path, value)));
            }
        }
        for (net, path, value) in all {
            let letter = json!({ "do": "set", "epoch": self.epoch, "id": net, "path": path, "value": value });
            self.tell(&letter, 0, world);
        }
        if !self.step.is_multiple_of(LOOKS) {
            return;
        }
        for (name, word) in self.shared_values(world) {
            if self.values.get(&name) != Some(&word) {
                self.values.insert(name.clone(), word.clone());
                self.tell(&json!({ "do": "value", "name": name, "value": word }), 0, world);
            }
        }
    }

    fn shared_values(&self, world: &World) -> Vec<(String, String)> {
        let (Some(own), Some(values)) = (world.resource::<Multiplayer>(), world.resource::<Values>()) else {
            return Vec::new();
        };
        let all =
            listed(&own.values).filter_map(|name| Some((name.to_owned(), values.get(name)?.to_owned())));
        all.collect()
    }

    fn is_shared_message(world: &World, message: &str) -> bool {
        world.resource::<Multiplayer>().is_some_and(|own| {
            listed(&own.messages).any(|known| thrust_play::is_same_message(known, message))
        })
    }

    fn tell_messages(&mut self, world: &mut World) {
        let sent = world.resource::<Radio>().map(Radio::sent).unwrap_or_default();
        for (message, data) in sent {
            if Self::is_shared_message(world, &message) {
                self.tell(&json!({ "do": "say", "name": message, "data": data }), 0, world);
            }
        }
    }

    fn take_over(&mut self, world: &mut World) {
        let touches = world
            .resource::<Touches>()
            .map(|own| own.list.clone())
            .unwrap_or_default();
        let mut claimed = Vec::new();
        for touch in touches {
            for (one, two) in [(touch.first, touch.second), (touch.second, touch.first)] {
                let (Some(mine), Some(net)) = (self.things.ids.get(&one), self.things.ids.get(&two)) else {
                    continue;
                };
                let (Some(mine), Some(other)) = (self.things.all.get(mine), self.things.all.get(net)) else {
                    continue;
                };
                let hero = world
                    .get::<Synced>(one)
                    .is_some_and(|own| own.whose == Whose::EachPlayer);
                let fast = world
                    .get::<Body>(one)
                    .is_some_and(|own| own.velocity.length() > MOVING);
                let free = world
                    .get::<Body>(two)
                    .is_some_and(|own| own.motion == Motion::Free);
                let taken = world.get::<Synced>(two).is_some_and(|own| own.taken);
                let rested = self.step.wrapping_sub(other.turned) > HOLDS;
                if mine.owner == self.me
                    && other.owner != self.me
                    && (hero || fast)
                    && free
                    && taken
                    && rested
                {
                    claimed.push((*net, self.me));
                }
            }
        }
        for (net, entry) in &mut self.things.all {
            if self.hosts || entry.owner != self.me || entry.home == self.me {
                continue;
            }
            let moves = world
                .get::<Body>(entry.entity)
                .is_some_and(|own| own.velocity.length() > STILL || own.spin.length() > STILL * 60.0);
            entry.calm = if moves { 0 } else { entry.calm + 1 };
            if entry.calm > CALM {
                claimed.push((*net, HOST));
            }
        }
        for (net, owner) in claimed {
            self.give(world, net, owner);
            self.tell(
                &json!({ "do": "owner", "epoch": self.epoch, "id": net, "owner": owner }),
                0,
                world,
            );
        }
    }

    fn give(&mut self, world: &mut World, net: u32, owner: u32) {
        self.things.assign(world, net, owner, self.me);
        if let Some(entry) = self.things.all.get_mut(&net) {
            entry.turned = self.step;
        }
    }

    fn send_states(&mut self, world: &mut World) -> Result<()> {
        if self.hosts {
            let seats: Vec<_> = self
                .guests
                .iter()
                .filter(|own| own.ready)
                .map(|own| own.seat)
                .collect();
            let mut shots: Vec<_> = seats.into_iter().map(|seat| (seat, Shot::default())).collect();
            let mut bytes = Vec::with_capacity(record::STATE);
            for (seat, shot) in &mut shots {
                shot.put(SHEET.into(), SHEET, &self.epoch.to_le_bytes());
                for (net, entry) in self.things.all.iter().filter(|(_, own)| own.owner != *seat) {
                    if let Some(state) = things::state_of(world, entry.entity) {
                        bytes.clear();
                        state.write(&mut bytes);
                        shot.put(*net, THING, &bytes);
                    }
                }
            }
            self.shots = shots;
            return Ok(());
        }
        let stamp = self.now();
        let begin = |out: &mut Vec<u8>, epoch: u32| {
            out.clear();
            out.extend(stamp.to_le_bytes());
            out.extend(epoch.to_le_bytes());
        };
        let mut packet = Vec::with_capacity(thrust_net::MOST_MURMUR_BYTES);
        begin(&mut packet, self.epoch);
        let head = packet.len();
        for (net, entry) in &mut self.things.all {
            if entry.owner != self.me {
                continue;
            }
            let Some(state) = things::state_of(world, entry.entity) else {
                continue;
            };
            if entry.sent == Some(state) && !(self.step / EVERY + net).is_multiple_of(FRESHEN / EVERY) {
                continue;
            }
            entry.sent = Some(state);
            packet.extend(net.to_le_bytes());
            state.write(&mut packet);
            if packet.len() + record::STATE + 4 > thrust_net::MOST_MURMUR_BYTES {
                if let Some(wire) = &mut self.wire {
                    wire.murmur(&packet)?;
                }
                begin(&mut packet, self.epoch);
            }
        }
        if let Some(wire) = self.wire.as_mut().filter(|_| packet.len() > head) {
            wire.murmur(&packet)?;
        }
        Ok(())
    }
}

impl Drop for Online {
    fn drop(&mut self) {
        if let Some(wire) = &mut self.wire {
            let _ = wire.close();
        }
    }
}
