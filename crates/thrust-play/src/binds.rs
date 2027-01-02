use crate::{Button, described};
use serde_json::Value;
use thrust_core::Result;
use thrust_ecs::Resource;
use thrust_reflect::Reflect;

pub const USUAL: [(Button, &str, &[&str]); 12] = [
    (Button::Forward, "Forward", &["W", "Up", "Pad Up", "Stick Up"]),
    (Button::Back, "Back", &["S", "Down", "Pad Down", "Stick Down"]),
    (Button::Left, "Left", &["A", "Left", "Pad Left", "Stick Left"]),
    (
        Button::Right,
        "Right",
        &["D", "Right", "Pad Right", "Stick Right"],
    ),
    (Button::Jump, "Jump", &["Space", "South"]),
    (Button::Down, "Down", &["C", "Left Ctrl", "East"]),
    (Button::Run, "Run", &["Left Shift", "Left Stick"]),
    (Button::Use, "Use", &["E", "West"]),
    (Button::Fire, "Fire", &["Left Mouse", "Right Trigger"]),
    (Button::Aim, "Aim", &["Right Mouse", "Left Trigger"]),
    (Button::Accept, "Accept", &["Enter", "South"]),
    (Button::Cancel, "Cancel", &["Escape", "Start"]),
];

pub const KEYS: [&str; 87] = [
    "Left Mouse",
    "Right Mouse",
    "Middle Mouse",
    "Space",
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "Left Shift",
    "Right Shift",
    "Left Ctrl",
    "Right Ctrl",
    "Left Alt",
    "Right Alt",
    "Up",
    "Down",
    "Left",
    "Right",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    ",",
    ".",
    "/",
    ";",
    "'",
    "-",
    "=",
    "[",
    "]",
    "\\",
    "`",
    "Page Up",
    "Page Down",
    "Delete",
    "Insert",
    "Home",
    "End",
    "Num Enter",
    "Num +",
    "Num -",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Pause",
];

pub const PADS: [&str; 21] = [
    "South",
    "East",
    "West",
    "North",
    "Left Shoulder",
    "Right Shoulder",
    "Left Trigger",
    "Right Trigger",
    "Select",
    "Start",
    "Guide",
    "Left Stick",
    "Right Stick",
    "Pad Up",
    "Pad Down",
    "Pad Left",
    "Pad Right",
    "Stick Up",
    "Stick Down",
    "Stick Left",
    "Stick Right",
];

pub const ALL_BACK: &str = "*";
const MOUSE: &str = "Left Mouse";
const CLICK: usize = Button::Click as usize;

#[derive(Clone, PartialEq, Debug)]
pub struct Bind {
    pub name: String,
    pub keys: Vec<String>,
}
described!(Bind {
    name: String::new(),
    keys: Vec::new()
});

#[derive(Clone, Debug)]
pub struct Binds {
    pub list: Vec<Bind>,
    own: Vec<Bind>,
    waits: Option<String>,
    last: Vec<String>,
    hushed: bool,
    tapped: [u32; 4],
    down: [u32; 4],
    pub fresh: bool,
}
impl Resource for Binds {}

impl Reflect for Binds {
    fn kind() -> String {
        "{}".into()
    }

    fn show(&self) -> Value {
        Value::Object(serde_json::Map::new())
    }

    fn parse(_: &Value) -> Result<Self> {
        Ok(Self::default())
    }

    fn encode(&self, out: &mut Vec<u8>) {
        self.own.encode(out);
        self.changed().encode(out);
    }

    fn decode(input: &mut &[u8]) -> Result<Self> {
        let mut binds = Self::new(&Vec::decode(input)?);
        binds.recall(&Vec::<Bind>::decode(input)?);
        Ok(binds)
    }

    fn adapt(_: Option<&Value>) -> Result<Self> {
        Ok(Self::default())
    }

    fn patch(&mut self, _: &Value) -> Result<()> {
        Ok(())
    }
}

impl Default for Binds {
    fn default() -> Self {
        Self::new(&[])
    }
}

pub fn hashed(name: &str) -> u32 {
    let letters = name.trim().to_lowercase();
    letters.bytes().fold(0x811C_9DC5, |hash: u32, one| {
        (hash ^ u32::from(one)).wrapping_mul(0x0100_0193)
    })
}

pub fn key_number(name: &str) -> Option<usize> {
    let mut known = KEYS.iter().chain(&PADS);
    known.position(|key| key.eq_ignore_ascii_case(name))
}

fn same(one: &str, two: &str) -> bool {
    hashed(one) == hashed(two)
}

impl Binds {
    pub fn new(own: &[Bind]) -> Self {
        let mut list: Vec<_> = USUAL
            .iter()
            .map(|(_, name, keys)| Bind {
                name: (*name).into(),
                keys: keys.iter().map(|key| (*key).to_owned()).collect(),
            })
            .collect();
        for bind in own {
            if bind.name.trim().is_empty() {
                continue;
            }
            let known = list.iter().position(|known: &Bind| same(&known.name, &bind.name));
            match known {
                Some(known) => list[known].keys.clone_from(&bind.keys),
                None if list.len() < CLICK => list.push(bind.clone()),
                None => {}
            }
        }
        Self {
            own: list.clone(),
            list,
            waits: None,
            last: Vec::new(),
            hushed: false,
            tapped: [0; 4],
            down: [0; 4],
            fresh: false,
        }
    }

    pub fn recall(&mut self, known: &[Bind]) {
        for bind in known {
            if let Some(own) = self.list.iter_mut().find(|own| own.name == bind.name) {
                own.keys.clone_from(&bind.keys);
            }
        }
    }

    pub fn renew(&mut self) {
        self.list.clone_from(&self.own);
        (self.waits, self.hushed, self.fresh) = (None, false, false);
    }

    pub fn changed(&self) -> Vec<Bind> {
        let pairs = self.list.iter().zip(&self.own);
        let moved = pairs.filter(|(now, own)| now != own);
        moved.map(|(now, _)| now.clone()).collect()
    }

    pub fn names(&self) -> [u32; 32] {
        let mut names = [0; 32];
        for (place, bind) in names.iter_mut().zip(&self.list) {
            *place = hashed(&bind.name);
        }
        names
    }

    pub fn mask(&self, down: &[&str]) -> u32 {
        let on = |bind: &Bind| bind.keys.iter().any(|key| down.contains(&key.as_str()));
        let own = self.list.iter().enumerate().filter(|(_, bind)| on(bind));
        let mask = own.fold(0, |mask, (bit, _)| mask | 1 << bit);
        mask | u32::from(down.contains(&MOUSE)) << CLICK
    }

    pub fn down(&self, down: &[&str]) -> [u32; 4] {
        let mut keys = [0; 4];
        for number in down.iter().filter_map(|key| key_number(key)) {
            keys[number / 32] |= 1 << (number % 32);
        }
        keys
    }

    pub fn keys_down(&mut self) -> [u32; 4] {
        let tapped = std::mem::take(&mut self.tapped);
        std::array::from_fn(|part| tapped[part] | self.down[part])
    }

    pub fn take(&mut self, down: &[&str]) -> u32 {
        self.down = [0; 4];
        let fresh = down.iter().find(|key| !self.last.iter().any(|last| last == *key));
        let fresh = fresh.map(|key| (*key).to_owned());
        if self.last != down {
            self.last = down.iter().map(|key| (*key).to_owned()).collect();
        }
        if self.waits.is_some()
            && let Some(key) = fresh
            && let Some(name) = self.waits.take()
        {
            self.hushed = true;
            if key != "Escape" {
                self.rebind(&name, &key);
            }
        }
        if self.waits.is_some() || self.hushed {
            self.hushed &= !down.is_empty();
            return 0;
        }
        self.down = self.down(down);
        for (tapped, down) in self.tapped.iter_mut().zip(self.down) {
            *tapped |= down;
        }
        self.mask(down)
    }

    pub fn wait_for(&mut self, name: &str) {
        if name == ALL_BACK {
            self.list.clone_from(&self.own);
            self.fresh = true;
        } else {
            self.waits = Some(name.to_owned());
        }
    }

    pub fn waits(&self) -> Option<&str> {
        self.waits.as_deref()
    }

    pub fn rebind(&mut self, name: &str, key: &str) {
        let Some(own) = self.list.iter().position(|bind| same(&bind.name, name)) else {
            return;
        };
        let pad = PADS.contains(&key);
        let of_kind = |known: &String| PADS.contains(&known.as_str()) == pad;
        let old = self.list[own].keys.iter().find(|known| of_kind(known)).cloned();
        if old.as_deref() == Some(key) {
            return;
        }
        for (place, bind) in self.list.iter_mut().enumerate() {
            if place == own {
                bind.keys.retain(|known| !of_kind(known));
                bind.keys.insert(0, key.to_owned());
            } else if let Some(taken) = bind.keys.iter().position(|known| known == key) {
                match &old {
                    Some(old) => bind.keys[taken].clone_from(old),
                    None => drop(bind.keys.remove(taken)),
                }
            }
        }
        self.fresh = true;
    }

    pub fn shown(&self, name: &str) -> Option<String> {
        if self.waits().is_some_and(|waits| same(waits, name)) {
            return Some("...".into());
        }
        let bind = self.list.iter().find(|bind| same(&bind.name, name))?;
        Some(bind.keys.first().map_or_else(|| "-".into(), Clone::clone))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Controls;
    use thrust_core::math::Vec2;

    fn dash() -> Binds {
        Binds::new(&[
            Bind {
                name: "Dash".into(),
                keys: vec!["Q".into()],
            },
            Bind {
                name: "Jump".into(),
                keys: vec!["J".into()],
            },
        ])
    }

    #[test]
    fn own_actions_are_asked_by_name() {
        let binds = dash();
        let mut controls = Controls::default();
        controls.name(binds.names());
        controls.feed(binds.mask(&["Q", "J"]), Vec2::ZERO);
        assert!(controls.does("dash") && controls.did(" Dash ") && controls.held(Button::Jump));
        assert!(!controls.does("Fire") && !controls.does("nothing"));
        controls.feed(binds.mask(&["Space", "Left Mouse"]), Vec2::ZERO);
        assert!(!controls.held(Button::Jump) && controls.held(Button::Fire));
        assert!(controls.held(Button::Click) && !controls.does(""));
    }

    #[test]
    fn a_scene_keeps_the_keys_of_the_player_and_a_copy_knows_them() {
        let mut binds = dash();
        binds.recall(&[Bind {
            name: "Dash".into(),
            keys: vec!["T".into()],
        }]);
        binds.patch(&Binds::adapt(None).unwrap().show()).unwrap();
        let mut bytes = Vec::new();
        binds.encode(&mut bytes);
        let copy = Binds::decode(&mut bytes.as_slice()).unwrap();
        assert_eq!(copy.shown("Dash").unwrap(), "T");
        assert_eq!((&copy.list, &copy.own), (&binds.list, &binds.own));
    }

    #[test]
    fn a_player_changes_a_key_and_the_other_action_takes_the_old_one() {
        let mut binds = dash();
        binds.wait_for("Dash");
        assert_eq!((binds.take(&["Left Mouse"]), binds.waits()), (0, None));
        assert_eq!(binds.shown("dash").unwrap(), "Left Mouse");
        assert_eq!(binds.shown("Fire").unwrap(), "Q");
        assert_eq!(binds.take(&["Left Mouse"]), 0);
        assert_eq!(binds.take(&[]), 0);
        assert_ne!(binds.take(&["Left Mouse"]), 0);
        let mut again = dash();
        again.recall(&binds.changed());
        assert_eq!(again.list, binds.list);
        again.wait_for(ALL_BACK);
        assert!(again.changed().is_empty() && again.fresh);
        again.recall(&binds.changed());
        again.wait_for("Jump");
        again.renew();
        assert!(again.changed().is_empty() && again.waits().is_none() && !again.fresh);
    }
}
