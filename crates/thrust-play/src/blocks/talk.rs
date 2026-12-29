use super::Me;
use crate::{Controls, Name, SCREEN, resource};
use thrust_core::math::Vec2;
use thrust_ecs::{Entity, World};

const FRESH: f32 = 0.25;
const PACE: f32 = 45.0;
const WIDEST: f32 = 13.0;
const EDGE: f32 = 0.4;
const INNER: f32 = 0.35;
const ROW: f32 = 0.62;

pub struct TalkState {
    pub asker: Option<Entity>,
    pub last: Option<Entity>,
    pub who: String,
    pub words: String,
    pub choices: Vec<String>,
    pub chosen: u32,
    pub since: f32,
    pub seen: f32,
    pub over: f32,
    pub whole: bool,
    pub open: bool,
    pub free: bool,
    pub point: Vec2,
}
resource!(TalkState {
    asker: None,
    last: None,
    who: String::new(),
    words: String::new(),
    choices: Vec::new(),
    chosen: 0,
    since: 0.0,
    seen: -1.0,
    over: -1.0,
    whole: false,
    open: false,
    free: false,
    point: Vec2::ZERO,
});

pub fn talk_of(world: &mut World, own: Entity, what: &str, given: &[&str]) -> String {
    let mut me = Me::new(world, own, &[], [false; 2]);
    let text = |place: usize| given.get(place).copied().unwrap_or_default();
    let seconds = || text(0).parse::<f32>().unwrap_or_default();
    match what {
        "say" => {
            let seconds = seconds();
            me.say(text(1), (seconds > 0.0).then_some(seconds));
            String::new()
        }
        "tell" => {
            let until = (!text(1).is_empty()).then(|| text(1) == "1");
            let done = me.tell(text(2), given.get(3).copied(), seconds(), until);
            u8::from(done).to_string()
        }
        "ask" => {
            let choices = given.iter().map(|own| (*own).to_owned()).collect();
            me.ask(choices).unwrap_or(0).to_string()
        }
        _ => u8::from(me.talking()).to_string(),
    }
}

impl TalkState {
    pub fn is_on(&self, time: f32) -> bool {
        self.asker.is_some() && time >= self.seen && time - self.seen <= FRESH
    }

    pub fn holds(&self, time: f32) -> bool {
        (self.is_on(time) && !self.free) || self.over == time
    }

    pub fn letters(&self, time: f32) -> usize {
        if self.whole || !self.choices.is_empty() {
            usize::MAX
        } else {
            ((time - self.since) * PACE).max(0.0) as usize
        }
    }

    pub fn wide(half: Vec2) -> f32 {
        (half.x * 2.0 - EDGE * 2.0).clamp(1.0, WIDEST)
    }

    pub fn row(&self, place: usize) -> f32 {
        let below = self.choices.len().saturating_sub(place + 1) as f32;
        EDGE + INNER - SCREEN * 0.5 + (below + 0.5) * ROW
    }

    pub fn row_height() -> f32 {
        ROW
    }

    pub fn floor() -> f32 {
        EDGE - SCREEN * 0.5
    }

    pub fn inner() -> f32 {
        INNER
    }

    fn begin(&mut self, own: Entity, time: f32, keeps: bool) {
        if !(keeps && self.last == Some(own) && self.over == time) {
            self.who.clear();
            self.words.clear();
        }
        self.choices.clear();
        self.asker = Some(own);
        self.since = time;
        (self.chosen, self.whole) = (0, false);
        (self.open, self.free) = (false, false);
    }

    fn end(&mut self, time: f32) {
        self.last = self.asker.take();
        self.over = if self.free { -1.0 } else { time };
    }

    fn row_at(&self, at: Vec2, half: Vec2) -> Option<usize> {
        let near = |place: &usize| (at.y - self.row(*place)).abs() <= ROW * 0.5;
        let inside = at.x.abs() <= Self::wide(half) * 0.5;
        (0..self.choices.len()).find(near).filter(|_| inside)
    }
}

impl Me<'_> {
    fn talk(&mut self, keeps: bool) -> Option<TalkState> {
        if self.world.resource::<TalkState>().is_none() {
            self.world.insert_resource(TalkState::default());
        }
        let (own, time) = (self.own, self.time);
        let mut talk = self.world.resource_mut::<TalkState>()?;
        let on = talk.is_on(time);
        if on && talk.asker != Some(own) {
            return None;
        }
        if !on {
            talk.begin(own, time, keeps);
        }
        talk.seen = time;
        Some(std::mem::take(&mut *talk))
    }

    fn back(&mut self, talk: TalkState) {
        self.world.insert_resource(talk);
    }

    fn agrees(&self) -> bool {
        ["E", "enter", "space"].iter().any(|key| self.pressed(key))
    }

    pub fn tell(&mut self, words: &str, who: Option<&str>, seconds: f32, until: Option<bool>) -> bool {
        let Some(mut talk) = self.talk(false) else {
            return false;
        };
        let name = || self.world.get::<Name>(self.own).map(|name| name.text.clone());
        talk.who = who.map_or_else(|| name().unwrap_or_default(), str::to_owned);
        words.clone_into(&mut talk.words);
        talk.choices.clear();
        talk.free = until.is_some();
        talk.open = until.is_none() && seconds <= 0.0;
        let told = talk.letters(self.time) >= words.chars().count();
        let pressed = talk.since < self.time && (self.agrees() || self.pressed("mouse"));
        let done = match until {
            Some(done) => done,
            None if seconds > 0.0 => self.time - talk.since >= seconds,
            None => pressed && told,
        };
        talk.whole |= pressed;
        if done {
            talk.end(self.time);
        }
        self.back(talk);
        done
    }

    pub fn ask(&mut self, choices: Vec<String>) -> Option<usize> {
        if choices.is_empty() {
            return Some(0);
        }
        let mut talk = self.talk(true)?;
        (talk.choices, talk.open, talk.free) = (choices, true, false);
        let count = talk.choices.len() as u32;
        let chosen = talk.chosen.min(count - 1);
        let step = u32::from(self.pressed("down")) + (count - 1) * u32::from(self.pressed("up"));
        talk.chosen = (chosen + step) % count;
        let mut done = talk.since < self.time && self.agrees();
        let controls = self.world.resource::<Controls>().copied().unwrap_or_default();
        let scale = (controls.half.y / (SCREEN * 0.5)).max(1e-6);
        let point = (controls.point - controls.middle) / scale;
        let clicks = self.pressed("mouse") && talk.since < self.time;
        if let Some(row) = talk.row_at(point, controls.half / scale)
            && (clicks || point.distance(talk.point) > 0.01)
        {
            talk.chosen = row as u32;
            done |= clicks;
        }
        talk.point = point;
        for place in 0..count.min(9) {
            if talk.since < self.time && self.pressed(&(place + 1).to_string()) {
                (talk.chosen, done) = (place, true);
            }
        }
        let found = done.then_some(talk.chosen as usize + 1);
        if done {
            talk.end(self.time);
        }
        self.back(talk);
        found
    }

    pub fn talking(&self) -> bool {
        let talk = self.world.resource::<TalkState>();
        talk.is_some_and(|talk| talk.holds(self.time))
    }
}
