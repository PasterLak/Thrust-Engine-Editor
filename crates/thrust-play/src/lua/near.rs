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

pub fn seek(me: &Me, name: &str) -> Value {
    let found = me.find(name).or_else(|| me.itself(name));
    found.map_or(Value::Nil, id_of)
}
