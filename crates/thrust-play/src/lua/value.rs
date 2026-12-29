use mlua::{Function, IntoLua, Lua, MultiValue, Value};
use thrust_core::math::{Vec2, Vec3};
use thrust_reflect::Value as Data;

pub fn number(value: f32) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e9 {
        return Value::Integer(value as i64);
    }
    Value::Number(shortest(value))
}

fn shortest(value: f32) -> f64 {
    let whole = f64::from(value);
    if (1e-3..1e6).contains(&value.abs()) {
        let mut scale = 10.0;
        while scale < 1e13 {
            let near = (whole * scale).round() / scale;
            if near as f32 == value {
                return near;
            }
            scale *= 10.0;
        }
    }
    value.to_string().parse().unwrap_or(whole)
}

pub fn float(value: &Value) -> Option<f32> {
    let value = match value {
        Value::Integer(value) => *value as f32,
        Value::Number(value) => *value as f32,
        _ => return None,
    };
    value.is_finite().then_some(value)
}

pub fn axes(value: &Value) -> Option<Vec<f32>> {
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
    const WIDTH: usize = 1;
    fn give(&self, lua: &Lua) -> mlua::Result<Value>;
    fn take(&mut self, value: &Value) -> Option<()>;

    fn lay(&self, lua: &Lua, out: &mut Vec<Value>) -> mlua::Result<()> {
        out.push(self.give(lua)?);
        Ok(())
    }

    fn lift(&mut self, values: &mut impl Iterator<Item = Value>) -> Option<()> {
        self.take(&values.next()?)
    }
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
    const WIDTH: usize = 2;

    fn lay(&self, _: &Lua, out: &mut Vec<Value>) -> mlua::Result<()> {
        out.extend(self.to_array().map(number));
        Ok(())
    }

    fn lift(&mut self, values: &mut impl Iterator<Item = Value>) -> Option<()> {
        let mut found = [0.0; 2];
        for axis in &mut found {
            *axis = float(&values.next()?)?;
        }
        *self = Self::from_array(found);
        Some(())
    }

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
    const WIDTH: usize = 3;

    fn lay(&self, _: &Lua, out: &mut Vec<Value>) -> mlua::Result<()> {
        out.extend(self.to_array().map(number));
        Ok(())
    }

    fn lift(&mut self, values: &mut impl Iterator<Item = Value>) -> Option<()> {
        let mut found = [0.0; 3];
        for axis in &mut found {
            *axis = float(&values.next()?)?;
        }
        *self = Self::from_array(found);
        Some(())
    }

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

pub struct Given {
    values: MultiValue,
}

impl Given {
    pub fn new(values: MultiValue) -> Self {
        Self { values }
    }

    pub fn all(&self) -> Vec<Value> {
        self.values.iter().cloned().collect()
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

#[cfg(test)]
mod tests {
    use super::shortest;

    #[test]
    fn a_number_reaches_lua_as_it_is_written() {
        let mut bits = 1_u32;
        for _ in 0..300_000 {
            bits = bits.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let small = (f64::from(bits) / f64::from(u32::MAX) * 4.0 - 2.0) as f32;
            for value in [f32::from_bits(bits), small, small * 700.0, small * 0.01] {
                if value.is_finite() {
                    assert_eq!(Ok(shortest(value)), value.to_string().parse(), "{value}");
                }
            }
        }
    }
}
