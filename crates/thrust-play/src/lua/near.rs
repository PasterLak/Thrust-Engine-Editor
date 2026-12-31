use super::others::{id_of, of_id};
use super::value::{float, number};
use crate::blocks::Me;
use crate::{Place, Radio};
use mlua::Value;

const LUCK: u8 = 4;
const OWN: u8 = 5;

pub fn see(me: &mut Me, id: i64, what: u8) -> Value {
    match what {
        LUCK => {
            let luck = me.world.resource_mut::<Radio>().map(|mut radio| radio.luck());
            return luck.map_or(Value::Nil, number);
        }
        OWN => return id_of(me.own),
        _ => {}
    }
    let entity = if id == 0 { Some(me.own) } else { of_id(id) };
    let place = entity.and_then(|entity| me.world.get::<Place>(entity));
    place.map_or(Value::Nil, |place| match what {
        1 => number(place.position.x),
        2 => number(place.position.y),
        _ => number(place.position.z),
    })
}

pub fn lay(me: &mut Me, id: i64, what: u8, value: &Value) -> bool {
    let entity = if id == 0 { Some(me.own) } else { of_id(id) };
    let (Some(entity), Some(value)) = (entity, float(value)) else {
        return false;
    };
    if me.world.get::<Place>(entity).is_none() {
        return false;
    }
    let own = std::mem::replace(&mut me.own, entity);
    match what {
        1 => me.set_x(value),
        2 => me.set_y(value),
        _ => me.set_z(value),
    }
    me.own = own;
    true
}

pub fn quick(me: &mut Me, word: u8, first: &Value, second: &Value) -> Value {
    let done = |done: Option<()>| done.map_or(Value::Nil, |()| Value::Boolean(true));
    let named = |work: &dyn Fn(&str) -> Value| match first {
        Value::String(text) => text.to_str().map_or(Value::Nil, |text| work(&text)),
        _ => Value::Nil,
    };
    match word {
        1 => done(float(first).map(|degrees| me.turn(degrees))),
        2 => done(float(first).map(|steps| me.forward(steps))),
        3 => match (float(first), float(second)) {
            (Some(low), Some(high)) => number(me.random(low, high)),
            _ => Value::Nil,
        },
        4 => named(&|name| number(me.distance(name))),
        5 => named(&|deed| Value::Boolean(me.is_doing(deed))),
        6 => named(&|key| Value::Boolean(me.holds(key))),
        7 => named(&|key| Value::Boolean(me.pressed(key))),
        8 => Value::Boolean(me.grounded()),
        9 => named(&|name| number(me.count(name))),
        _ => Value::Nil,
    }
}

pub fn seek(me: &Me, name: &str) -> Value {
    let found = me.find(name).or_else(|| me.itself(name));
    found.map_or(Value::Nil, id_of)
}
