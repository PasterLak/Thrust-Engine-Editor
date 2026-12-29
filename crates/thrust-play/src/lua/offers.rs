use super::value::{axes, float, number, spot, words};
use crate::blocks::Me;
use mlua::{IntoLua, Lua, Value};
use std::sync::OnceLock;
use thrust_core::math::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Nothing,
    Number(f32),
    Flag(bool),
    Text(String),
    Spot(Vec3),
    List(Vec<String>),
}

macro_rules! said {
    ($($kind:ty => $value:ident $said:expr;)*) => {
        $(impl From<$kind> for Said {
            fn from($value: $kind) -> Self {
                $said
            }
        })*
    };
}

said! {
    () => _value Self::Nothing;
    f32 => value Self::Number(value);
    f64 => value Self::Number(value as f32);
    i32 => value Self::Number(value as f32);
    u32 => value Self::Number(value as f32);
    usize => value Self::Number(value as f32);
    bool => value Self::Flag(value);
    String => value Self::Text(value);
    &str => value Self::Text(value.to_owned());
    Vec3 => value Self::Spot(value);
    Vec<String> => value Self::List(value);
}

type Done<T> = std::result::Result<T, String>;

pub struct Handed(Vec<Said>);

impl Handed {
    fn wrong<T>(&self, place: usize, wanted: &str) -> Done<T> {
        let which = place + 1;
        Err(match self.0.get(place) {
            None | Some(Said::Nothing) => format!("value {which} is missing, it should be {wanted}"),
            _ => format!("value {which} should be {wanted}"),
        })
    }

    pub fn all(&self) -> &[Said] {
        &self.0
    }

    pub fn number(&self, place: usize) -> Done<f32> {
        match self.0.get(place) {
            Some(Said::Number(value)) => Ok(*value),
            _ => self.wrong(place, "a number"),
        }
    }

    pub fn flag(&self, place: usize) -> Done<bool> {
        match self.0.get(place) {
            Some(Said::Flag(value)) => Ok(*value),
            _ => self.wrong(place, "true or false"),
        }
    }

    pub fn text(&self, place: usize) -> Done<String> {
        match self.0.get(place) {
            Some(Said::Text(value)) => Ok(value.clone()),
            Some(Said::Number(value)) => Ok(crate::blocks::text(*value)),
            _ => self.wrong(place, "a text"),
        }
    }

    pub fn spot(&self, place: usize) -> Done<Vec3> {
        match self.0.get(place) {
            Some(Said::Spot(value)) => Ok(*value),
            _ => self.wrong(place, "vec(x, y, z)"),
        }
    }

    pub fn list(&self, place: usize) -> Done<Vec<String>> {
        match self.0.get(place) {
            Some(Said::List(value)) => Ok(value.clone()),
            _ => self.wrong(place, "a list"),
        }
    }
}

pub struct Offer {
    pub part: &'static str,
    pub name: &'static str,
    pub run: fn(&mut Me, &Handed) -> Done<Said>,
}

static OFFERS: OnceLock<&'static [Offer]> = OnceLock::new();

pub fn offer(all: &'static [Offer]) {
    let _ = OFFERS.set(all);
}

pub fn has(part: &str, name: &str) -> bool {
    let all = OFFERS.get().copied().unwrap_or_default();
    all.iter().any(|own| own.part == part && own.name == name)
}

fn taken(value: &Value) -> Said {
    match value {
        Value::Integer(_) | Value::Number(_) => float(value).map_or(Said::Nothing, Said::Number),
        Value::Boolean(flag) => Said::Flag(*flag),
        Value::String(_) => Said::Text(words(value)),
        Value::Table(table) => match axes(value) {
            Some(own) => Said::Spot(Vec3::new(own[0], own[1], own.get(2).copied().unwrap_or(0.0))),
            None => Said::List(table.sequence_values().flatten().map(|own| words(&own)).collect()),
        },
        _ => Said::Nothing,
    }
}

pub fn call(lua: &Lua, me: &mut Me, given: &[Value]) -> Done<Value> {
    let named = |place: usize| given.get(place).map(words).unwrap_or_default();
    let (part, name) = (named(0), named(1));
    let all = OFFERS.get().copied().unwrap_or_default();
    let own = all.iter().find(|own| own.part == part && own.name == name);
    let own = own.ok_or_else(|| format!("no script has this function `{name}`"))?;
    let handed = Handed(given.iter().skip(2).map(taken).collect());
    let made = match (own.run)(me, &handed).map_err(|text| format!("{name}: {text}"))? {
        Said::Nothing => Ok(Value::Nil),
        Said::Number(value) => Ok(number(value)),
        Said::Flag(flag) => Ok(Value::Boolean(flag)),
        Said::Text(text) => text.into_lua(lua),
        Said::Spot(place) => spot(lua, place),
        Said::List(list) => list.into_lua(lua),
    };
    made.map_err(|error| error.to_string())
}
