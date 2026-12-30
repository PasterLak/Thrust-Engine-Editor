use super::ops::Desk;
use super::thrust::known::{self, Wants};
use super::value::{Given, from_data, to_data};
use crate::Name;
use crate::blocks::Me;
use crate::rules::{plain, word};
use mlua::{IntoLua, Lua, MultiValue, Value};
use thrust_ecs::Entity;

const READ: [&str; 8] = ["x", "y", "z", "direction", "size", "words", "value", "name"];

pub fn id_of(entity: Entity) -> Value {
    Value::Integer(entity.to_bits() as i64)
}

pub fn of_id(id: i64) -> Option<Entity> {
    Entity::from_bits(id as u64)
}

fn held(value: &Value) -> Option<i64> {
    let table = value.as_table()?;
    table.metatable()?;
    table.raw_get::<Option<i64>>("id").ok()?
}

pub fn settled(lua: &Lua, me: &Me, name: &str, mut given: MultiValue) -> mlua::Result<MultiValue> {
    for (place, value) in given.iter_mut().enumerate() {
        let Some(id) = held(value) else { continue };
        let input = known::find(name).and_then(|command| command.inputs.get(place));
        *value = if input.is_some_and(|input| input.wants == Wants::Who) {
            format!("\u{1}{id}").into_lua(lua)?
        } else {
            let name = of_id(id).and_then(|entity| me.world.get::<Name>(entity));
            name.map_or("nothing", |name| &name.text).into_lua(lua)?
        };
    }
    Ok(given)
}

impl Desk<'_> {
    fn read(&self, lua: &Lua, me: &mut Me, key: &str) -> Result<Value, String> {
        if READ.contains(&key) {
            return self.answer(lua, me, &format!("get_{key}"), &Given::new(Vec::new().into()));
        }
        let goal = self.cache.borrow_mut().field(self.registry, me, key);
        let data = goal.and_then(|goal| goal.pick(me.world, &[key]));
        let data = data.ok_or_else(|| format!("{} has no value `{key}`", me.shown()))?;
        from_data(lua, &data).map_err(|error| error.to_string())
    }

    fn write(&self, lua: &Lua, me: &mut Me, given: &Given) -> Result<(), String> {
        let (key, value) = (given.text(0)?, given.any(1));
        if READ.contains(&key.as_str()) {
            let values = vec![value.clone()].into();
            return self
                .answer(lua, me, &format!("set_{key}"), &Given::new(values))
                .map(|_| ());
        }
        if key == "text" {
            me.forget_names();
        }
        let goal = self.cache.borrow_mut().field(self.registry, me, &key);
        let found = goal.and_then(|goal| Some((goal.pick(me.world, &[&key])?, goal)));
        let (old, goal) = found.ok_or_else(|| format!("{} has no value `{key}`", me.shown()))?;
        let new = to_data(value, &old);
        let new = new.ok_or_else(|| format!("`{key}` cannot be a {}", value.type_name()))?;
        let done = goal.set(me.world, &[&key], new);
        let done = done.ok_or_else(|| format!("`{key}` cannot be changed"))?;
        done.map_err(|error| error.to_string())
    }

    pub fn own_field(&self, given: &Given) -> Option<String> {
        let path = given.text(0).ok()?;
        let (part, field) = path.split_once('.')?;
        (part == self.own && !field.contains('.')).then(|| field.to_owned())
    }

    pub fn other(
        &self,
        lua: &Lua,
        me: &mut Me,
        (id, name): (i64, &str),
        given: &Given,
    ) -> Result<Value, String> {
        let entity = of_id(id).filter(|entity| me.world.contains(*entity));
        let entity = entity.ok_or("this thing is not in the scene any more")?;
        let (own, gone, twins) = (me.own, me.gone, me.twins.len());
        (me.own, me.gone) = (entity, false);
        let answer = match name {
            "=own" if self.own_field(given).is_some() => {
                let field = self.own_field(given).unwrap_or_default();
                self.read(lua, me, &field)
            }
            "=put" if self.own_field(given).is_some() => {
                let field = self.own_field(given).unwrap_or_default();
                let put = vec![
                    field.into_lua(lua).map_err(|error| error.to_string())?,
                    given.any(1).clone(),
                ];
                self.write(lua, me, &Given::new(put.into())).map(|()| Value::Nil)
            }
            "=own" if given.text(0).is_ok_and(|key| key.contains('.')) => {
                given.text(0).and_then(|path| self.get(lua, me, &path))
            }
            "=put" if given.text(0).is_ok_and(|key| key.contains('.')) => {
                let path = given.text(0)?;
                self.set(me, &path, given.any(1)).map(|()| Value::Nil)
            }
            "=get" | "=own" => given.text(0).and_then(|key| self.read(lua, me, &key)),
            "=set" | "=put" => self.write(lua, me, given).map(|()| Value::Nil),
            name => self.answer(lua, me, name, given),
        };
        let removed = me.gone;
        (me.own, me.gone) = (own, gone);
        me.twins.truncate(twins);
        if removed {
            me.world.despawn(entity);
        }
        answer
    }

    pub fn known(&self, lua: &Lua, me: &Me, name: &str, given: &Given) -> Option<Result<Value, String>> {
        let text = || given.text(0);
        Some(match name {
            "own_id" => Ok(id_of(me.own)),
            "nearest_id" => text().map(|name| {
                me.find(&name)
                    .or_else(|| me.itself(&name))
                    .map_or(Value::Nil, id_of)
            }),
            "all_ids" => text().and_then(|name| {
                let ids = me.itself(&name).into_iter().chain(me.named(&name)).map(id_of);
                let list = lua.create_sequence_from(ids).map(Value::Table);
                list.map_err(|error| error.to_string())
            }),
            "fact_word" => text().and_then(|name| {
                let own = if name.parse::<f64>().is_ok() {
                    name
                } else {
                    word(&plain(&name))
                };
                own.into_lua(lua).map_err(|error| error.to_string())
            }),
            _ => return None,
        })
    }
}
