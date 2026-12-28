use super::value::{Held, words};
use super::{Done, Lua, Table};
use mlua::{Function, MultiValue, Value};
use std::fmt::Write;

const WIDEST: usize = 100;

pub trait Rows {
    fn give(&self, lua: &Lua, row: &Table) -> Done<()>;
    fn take(&mut self, row: &Table) -> Done<()>;
    fn widths() -> Vec<(&'static str, usize)>;
    fn push(&self, lua: &Lua, out: &mut Vec<Value>) -> Done<()>;
    fn pull(&mut self, values: &mut std::vec::IntoIter<Value>) -> Option<()>;
}

#[macro_export]
macro_rules! rows {
    ($name:ident { $($field:ident),* $(,)? }) => {
        #[allow(unused_variables)]
        impl $crate::lua::Rows for $name {
            fn give(&self, lua: &$crate::lua::Lua, row: &$crate::lua::Table) -> $crate::lua::Done<()> {
                $($crate::lua::give(lua, row, stringify!($field), &self.$field)?;)*
                Ok(())
            }

            fn take(&mut self, row: &$crate::lua::Table) -> $crate::lua::Done<()> {
                $($crate::lua::take(row, stringify!($field), &mut self.$field)?;)*
                Ok(())
            }

            fn widths() -> Vec<(&'static str, usize)> {
                let own = Self::default();
                vec![$((stringify!($field), $crate::lua::width(&own.$field))),*]
            }

            fn push(&self, lua: &$crate::lua::Lua, out: &mut Vec<$crate::lua::Value>) -> $crate::lua::Done<()> {
                $($crate::lua::push(lua, &self.$field, out)?;)*
                Ok(())
            }

            fn pull(&mut self, values: &mut std::vec::IntoIter<$crate::lua::Value>) -> Option<()> {
                $($crate::lua::pull(&mut self.$field, values)?;)*
                Some(())
            }
        }
    };
}

pub fn give<T: Held>(lua: &Lua, row: &Table, name: &str, value: &T) -> Done<()> {
    row.raw_set(name, value.give(lua)?)
}

pub fn take<T: Held>(row: &Table, name: &str, value: &mut T) -> Done<()> {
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

pub fn width<T: Held>(_: &T) -> usize {
    T::WIDTH
}

pub fn push<T: Held>(lua: &Lua, value: &T, out: &mut Vec<Value>) -> Done<()> {
    value.lay(lua, out)
}

pub fn pull<T: Held>(value: &mut T, values: &mut std::vec::IntoIter<Value>) -> Option<()> {
    value.lift(values)
}

pub struct Bridge {
    ways: Option<(Function, Function)>,
    values: Vec<Value>,
}

impl Bridge {
    pub fn of<T: Rows>(tools: &Table, name: &str) -> Done<Self> {
        let mut list = String::new();
        let mut whole = 0;
        for (field, width) in T::widths() {
            let _ = write!(list, "{field}:{width} ");
            whole += width;
        }
        let ways = if (1..=WIDEST).contains(&whole) {
            Some(tools.get::<Function>("bridge")?.call((name, list))?)
        } else {
            None
        };
        Ok(Self {
            ways,
            values: Vec::new(),
        })
    }

    pub fn give<T: Rows>(&mut self, part: &T, lua: &Lua, row: &Table) -> Done<()> {
        let Some((fill, _)) = &self.ways else {
            return part.give(lua, row);
        };
        self.values.clear();
        self.values.push(Value::Table(row.clone()));
        part.push(lua, &mut self.values)?;
        fill.call(self.values.drain(..).collect::<MultiValue>())
    }

    pub fn take<T: Rows>(&self, part: &mut T, row: &Table) -> Done<()> {
        let found = self
            .ways
            .as_ref()
            .and_then(|(_, read)| read.call::<MultiValue>(row).ok());
        let pulled = found.and_then(|found| part.pull(&mut found.into_vec().into_iter()));
        pulled.map_or_else(|| part.take(row), Ok)
    }
}
