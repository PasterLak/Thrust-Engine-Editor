use mlua::{Function, IntoLua, Lua, MultiValue, Table, Value};
use thrust_core::math::{Vec2, Vec3};
use thrust_reflect::Value as Data;

pub fn number(value: f32) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e9 {
        return Value::Integer(value as i64);
    }
    let near = value.to_string().parse();
    Value::Number(near.unwrap_or_else(|_| f64::from(value)))
}

pub fn float(value: &Value) -> Option<f32> {
    let value = match value {
        Value::Integer(value) => *value as f32,
        Value::Number(value) => *value as f32,
        _ => return None,
    };
    value.is_finite().then_some(value)
}

fn axes(value: &Value) -> Option<Vec<f32>> {
    let table = value.as_table()?;
    let mut found = Vec::new();
    for key in ["x", "y", "z", "w"] {
        match table.raw_get::<Value>(key).ok()? {
            Value::Nil => break,
            value => found.push(float(&value)?),
        }
    }
    (found.len() >= 2).then_some(found)
}

fn vector(lua: &Lua, axes: &[f32]) -> mlua::Result<Value> {
    let make: Function = lua.globals().raw_get("vec")?;
    make.call(axes.iter().copied().map(number).collect::<MultiValue>())
}

pub fn words(value: &Value) -> String {
    match value {
        Value::Integer(value) => value.to_string(),
        Value::Number(value) => crate::blocks::text(*value as f32),
        value => value.to_string().unwrap_or_default(),
    }
}

pub fn from_data(lua: &Lua, data: &Data) -> mlua::Result<Value> {
    match data {
        Data::Null => Ok(Value::Nil),
        Data::Bool(flag) => Ok(Value::Boolean(*flag)),
        Data::Number(value) => Ok(number(value.as_f64().unwrap_or(0.0) as f32)),
        Data::String(text) => text.as_str().into_lua(lua),
        Data::Array(list) => {
            let plain: Option<Vec<_>> = list
                .iter()
                .map(|item| item.as_f64().map(|value| value as f32))
                .collect();
            if let Some(axes) = plain.filter(|axes| (2..=4).contains(&axes.len())) {
                return vector(lua, &axes);
            }
            let table = lua.create_table()?;
            for item in list {
                table.raw_push(from_data(lua, item)?)?;
            }
            Ok(Value::Table(table))
        }
        Data::Object(fields) => {
            let table = lua.create_table()?;
            for (name, item) in fields {
                table.raw_set(name.as_str(), from_data(lua, item)?)?;
            }
            Ok(Value::Table(table))
        }
    }
}

pub fn to_data(value: &Value, like: &Data) -> Option<Data> {
    match (value, like) {
        (Value::Boolean(flag), Data::Bool(_)) => Some((*flag).into()),
        (Value::String(text), Data::String(_)) => Some(text.to_string_lossy().into()),
        (Value::Integer(_) | Value::Number(_), Data::String(_)) => Some(words(value).into()),
        (Value::Integer(_) | Value::Number(_), Data::Number(_)) => crate::shaped(&[float(value)?], like),
        (Value::Table(_), Data::Array(_)) => crate::shaped(&axes(value)?, like),
        _ => None,
    }
}

pub trait Held {
    const KIND: &'static str;
    fn give(&self, lua: &Lua) -> mlua::Result<Value>;
    fn take(&mut self, value: &Value) -> Option<()>;
}

impl Held for f32 {
    const KIND: &'static str = "a number";

    fn give(&self, _: &Lua) -> mlua::Result<Value> {
        Ok(number(*self))
    }

    fn take(&mut self, value: &Value) -> Option<()> {
        *self = float(value)?;
        Some(())
    }
}

impl Held for bool {
    const KIND: &'static str = "true or false";

    fn give(&self, _: &Lua) -> mlua::Result<Value> {
        Ok(Value::Boolean(*self))
    }

    fn take(&mut self, value: &Value) -> Option<()> {
        *self = value.as_boolean()?;
        Some(())
    }
}

impl Held for String {
    const KIND: &'static str = "a text";

    fn give(&self, lua: &Lua) -> mlua::Result<Value> {
        self.as_str().into_lua(lua)
    }

    fn take(&mut self, value: &Value) -> Option<()> {
        match value {
            Value::String(text) if *text.as_bytes() == *self.as_bytes() => {}
            Value::String(text) => *self = text.to_string_lossy(),
            Value::Integer(_) | Value::Number(_) => *self = words(value),
            _ => return None,
        }
        Some(())
    }
}

impl Held for Vec2 {
    const KIND: &'static str = "vec(x, y)";

    fn give(&self, lua: &Lua) -> mlua::Result<Value> {
        vector(lua, &self.to_array())
    }

    fn take(&mut self, value: &Value) -> Option<()> {
        *self = Self::from_array(axes(value)?.try_into().ok()?);
        Some(())
    }
}

impl Held for Vec3 {
    const KIND: &'static str = "vec(x, y, z)";

    fn give(&self, lua: &Lua) -> mlua::Result<Value> {
        vector(lua, &self.to_array())
    }

    fn take(&mut self, value: &Value) -> Option<()> {
        *self = Self::from_array(axes(value)?.try_into().ok()?);
        Some(())
    }
}

impl Held for Vec<String> {
    const KIND: &'static str = "a list of texts";

    fn give(&self, lua: &Lua) -> mlua::Result<Value> {
        Ok(Value::Table(
            lua.create_sequence_from(self.iter().map(String::as_str))?,
        ))
    }

    fn take(&mut self, value: &Value) -> Option<()> {
        let table = value.as_table()?;
        let items = table.sequence_values::<Value>().map(|item| item.ok());
        *self = items
            .map(|item| item.map(|item| words(&item)))
            .collect::<Option<_>>()?;
        Some(())
    }
}

pub fn give<T: Held>(lua: &Lua, row: &Table, name: &str, value: &T) -> mlua::Result<()> {
    row.raw_set(name, value.give(lua)?)
}

pub fn take<T: Held>(row: &Table, name: &str, value: &mut T) -> mlua::Result<()> {
    let found = row.raw_get::<Value>(name)?;
    value.take(&found).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "`{name}` has to be {}, not {}",
            T::KIND,
            match &found {
                Value::Integer(_) | Value::Number(_) => words(&found),
                found => found.type_name().to_owned(),
            }
        ))
    })
}

pub struct Given {
    values: MultiValue,
}

impl Given {
    pub fn new(values: MultiValue) -> Self {
        Self { values }
    }

    pub fn any(&self, place: usize) -> &Value {
        self.values.get(place).unwrap_or(&Value::Nil)
    }

    fn wrong(&self, place: usize, wanted: &str) -> String {
        let found = self.any(place).type_name();
        format!("value {} has to be {wanted}, not {found}", place + 1)
    }

    pub fn number(&self, place: usize) -> Result<f32, String> {
        float(self.any(place)).ok_or_else(|| self.wrong(place, "a number"))
    }

    pub fn number_or(&self, place: usize, usual: f32) -> Result<f32, String> {
        if self.any(place).is_nil() {
            return Ok(usual);
        }
        self.number(place)
    }

    pub fn flag_or(&self, place: usize, usual: bool) -> bool {
        self.any(place).as_boolean().unwrap_or(usual)
    }

    pub fn text(&self, place: usize) -> Result<String, String> {
        match self.any(place) {
            Value::Nil => Err(self.wrong(place, "a text")),
            value => Ok(words(value)),
        }
    }

    pub fn text_or(&self, place: usize) -> String {
        self.text(place).unwrap_or_default()
    }

    pub fn fact(&self) -> Result<String, String> {
        let first = self.text(0)?;
        if self.values.len() < 2 {
            return Ok(first);
        }
        let given = self.values.iter().skip(1).map(|value| match value {
            Value::String(text) => crate::rules::word(&crate::rules::plain(&text.to_string_lossy())),
            Value::Boolean(flag) => if *flag { "yes" } else { "no" }.to_owned(),
            value => words(value),
        });
        let given: Vec<_> = given.collect();
        Ok(format!("{first}({})", given.join(", ")))
    }

    pub fn all_words(&self) -> String {
        let all: Vec<_> = self.values.iter().map(words).collect();
        all.join(" ")
    }

    pub fn way(&self, place: usize) -> Result<Vec3, String> {
        let axes = axes(self.any(place));
        let axes = axes.ok_or_else(|| format!("value {} has to be vec(x, y, z)", place + 1))?;
        Ok(Vec3::new(axes[0], axes[1], axes.get(2).copied().unwrap_or(0.0)))
    }

    pub fn spot(&self) -> Result<Vec3, String> {
        if let Some(axes) = axes(self.any(0)) {
            return Ok(Vec3::new(axes[0], axes[1], axes.get(2).copied().unwrap_or(0.0)));
        }
        Ok(Vec3::new(
            self.number(0)?,
            self.number(1)?,
            self.number_or(2, 0.0)?,
        ))
    }
}

pub fn spot(lua: &Lua, spot: Vec3) -> mlua::Result<Value> {
    vector(lua, &spot.to_array())
}
