use crate::blocks::Me;
use crate::lua::slots::find_part;
use crate::{Binds, Name, Saves, is_exactly, resource};
use std::sync::{LazyLock, OnceLock};
use thrust_ecs::{Entity, World};
use thrust_reflect::{Registry, Value};

type Types = fn(&mut Registry);
static LEARNT: OnceLock<Types> = OnceLock::new();
static KNOWN: LazyLock<Registry> = LazyLock::new(|| {
    let mut registry = Registry::default();
    let types = LEARNT.get().copied().unwrap_or(crate::engine_types);
    types(&mut registry);
    registry
});

pub fn learn(types: Types) {
    let _ = LEARNT.set(types);
}

pub fn known_types() -> &'static Registry {
    &KNOWN
}

const EVERYONE: &str = "Everyone";
const SIGNS: [&str; 7] = [">=", "<=", "!=", "==", "=", ">", "<"];

#[derive(Clone, PartialEq, Debug)]
pub struct Values {
    pub names: Vec<String>,
    pub words: Vec<String>,
}
resource!(Values {
    names: Vec::new(),
    words: Vec::new(),
});

impl Values {
    pub fn get(&self, name: &str) -> Option<&str> {
        let place = self.names.iter().position(|own| own == name)?;
        self.words.get(place).map(String::as_str)
    }

    pub fn set(&mut self, name: &str, word: &str) {
        match self.names.iter().position(|own| own == name) {
            Some(place) if place < self.words.len() => word.clone_into(&mut self.words[place]),
            _ => {
                self.words.resize(self.names.len(), String::new());
                self.names.push(name.to_owned());
                self.words.push(word.to_owned());
            }
        }
    }
}

pub fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => {
            let rounded = (number.as_f64().unwrap_or(0.0) * 100.0).round() / 100.0;
            format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn value_of(words: &str) -> Value {
    let words = words.trim();
    match words {
        "true" | "yes" | "on" => true.into(),
        "false" | "no" | "off" => false.into(),
        _ => match words.replace(',', ".").parse::<f64>() {
            Ok(number) if number.is_finite() => number.into(),
            _ => words.into(),
        },
    }
}

pub fn is_yes(value: &Value) -> bool {
    match value {
        Value::Bool(yes) => *yes,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => match value_of(text) {
            Value::String(text) => !text.is_empty(),
            other => is_yes(&other),
        },
        Value::Array(list) => !list.is_empty(),
        Value::Null => false,
        Value::Object(_) => true,
    }
}

pub fn variable(name: &str) -> String {
    name.trim().to_lowercase().replace(' ', "_")
}

fn thing_named(world: &World, name: &str) -> Option<Entity> {
    let same = |entity: &Entity| {
        world
            .get::<Name>(*entity)
            .is_some_and(|own| own.text.eq_ignore_ascii_case(name))
            || is_exactly(world, *entity, name)
    };
    world.entities().find(same)
}

fn shared(world: &World, registry: &Registry, name: &str) -> Option<Value> {
    let kind = registry.find_resource(EVERYONE).ok();
    let own = kind.and_then(|kind| (kind.pick)(world, &[name]));
    own.or_else(|| Some(value_of(world.resource::<Values>()?.get(name)?)))
}

pub fn look_up(world: &World, registry: &Registry, name: &str) -> Option<Value> {
    let mut path = name.split('.').map(str::trim);
    let first = path.next()?;
    let rest: Vec<_> = path.collect();
    if first == "Keys" {
        return world.resource::<Binds>()?.shown(rest.first()?).map(Value::from);
    }
    if rest.is_empty() {
        return shared(world, registry, &variable(first));
    }
    if let Some(entity) = thing_named(world, first)
        && let Some(value) = find_part(registry, rest[0])
            .ok()
            .and_then(|kind| (kind.pick)(world, entity, &rest[1..]))
    {
        return Some(value);
    }
    (registry.find_resource(first).ok()?.pick)(world, &rest)
}

pub fn recalled(world: &World, name: &str) -> Option<Value> {
    Some(value_of(world.resource::<Saves>()?.recall(name)?))
}

pub fn alike(old: Option<&Value>, new: &Value) -> Value {
    match old {
        Some(Value::Bool(_)) => is_yes(new).into(),
        Some(Value::String(_)) => plain(new).into(),
        Some(Value::Number(old)) => {
            let number = match value_of(&plain(new)) {
                Value::Bool(yes) => f64::from(u8::from(yes)),
                Value::Number(number) => number.as_f64().unwrap_or(0.0),
                _ => return new.clone(),
            };
            let number = new.as_f64().unwrap_or(number);
            if old.is_f64() {
                number.into()
            } else {
                (number.round() as i64).into()
            }
        }
        _ => new.clone(),
    }
}

fn place_of(step: &str) -> Option<usize> {
    let known = ["x", "y", "z", "w"].iter().position(|own| *own == step);
    known.or_else(|| step.parse().ok())
}

fn put_deep(value: &mut Value, rest: &[&str], new: &Value) -> Option<()> {
    let Some((step, rest)) = rest.split_first() else {
        *value = alike(Some(value), new);
        return Some(());
    };
    let next = match value {
        Value::Object(fields) => fields.get_mut(*step)?,
        Value::Array(list) => list.get_mut(place_of(step)?)?,
        _ => return None,
    };
    put_deep(next, rest, new)
}

fn set_part(
    world: &mut World,
    registry: &Registry,
    (entity, part, path): (Entity, &str, &[&str]),
    new: &Value,
) -> Option<()> {
    let kind = find_part(registry, part).ok()?;
    let (field, rest) = path.split_first()?;
    let mut value = (kind.pick)(world, entity, &[field])?;
    put_deep(&mut value, rest, new)?;
    let value = Value::Object([((*field).to_owned(), value)].into_iter().collect());
    (kind.patch)(world, entity, &value).ok()
}

pub fn own_value(world: &World, registry: &Registry, own: Entity, path: &str) -> Option<Value> {
    let path = path.trim();
    let mut path = path.strip_prefix("my.").unwrap_or(path).split('.').map(str::trim);
    let kind = find_part(registry, path.next()?).ok()?;
    let rest: Vec<_> = path.collect();
    (!rest.is_empty())
        .then(|| (kind.pick)(world, own, &rest))
        .flatten()
}

pub fn set_own(
    world: &mut World,
    registry: &Registry,
    (own, path): (Entity, &str),
    new: &Value,
) -> Option<()> {
    let path = path.trim();
    let path = path.strip_prefix("my.").unwrap_or(path).split('.').map(str::trim);
    let path: Vec<_> = path.collect();
    let (part, rest) = path.split_first()?;
    set_part(world, registry, (own, part, rest), new)
}

pub fn write_back(world: &mut World, registry: &Registry, name: &str, value: &Value) -> Option<()> {
    let old = look_up(world, registry, name);
    let value = alike(old.as_ref(), value);
    let path: Vec<_> = name.split('.').map(str::trim).collect();
    let field = |field: &str| Value::Object([(field.to_owned(), value.clone())].into_iter().collect());
    match path[..] {
        [""] => None,
        [own] => {
            let own = variable(own);
            if let Ok(kind) = registry.find_resource(EVERYONE)
                && (kind.pick)(world, &[own.as_str()]).is_some()
            {
                return (kind.patch)(world, &field(&own)).ok();
            }
            let word = match &value {
                Value::Number(number) => number.to_string(),
                other => plain(other),
            };
            world.resource_mut::<Values>()?.set(&own, &word);
            Some(())
        }
        [thing, part, ref rest @ ..] if !rest.is_empty() => {
            let entity = thing_named(world, thing)?;
            set_part(world, registry, (entity, part, rest), &value)
        }
        [resource, own] => (registry.find_resource(resource).ok()?.patch)(world, &field(own)).ok(),
        _ => None,
    }
}

fn is_name(word: &str) -> bool {
    let fits = |letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '.' | ' ' | '#');
    word.chars().next().is_some_and(char::is_alphabetic) && word.chars().all(fits)
}

fn side(world: &World, registry: &Registry, own: Entity, word: &str) -> Value {
    let word = word.trim();
    if word.starts_with("my.") {
        return own_value(world, registry, own, word).unwrap_or(Value::Null);
    }
    let known = is_name(word).then(|| look_up(world, registry, word).or_else(|| recalled(world, word)));
    known
        .flatten()
        .unwrap_or_else(|| value_of(word.trim_matches('"')))
}

fn compare(one: &Value, sign: &str, two: &Value) -> bool {
    let number = |value: &Value| match value {
        Value::Bool(yes) => Some(f64::from(u8::from(*yes))),
        Value::Null => Some(0.0),
        other => match value_of(&plain(other)) {
            Value::Number(number) => number.as_f64(),
            _ => None,
        },
    };
    let same = match (number(one), number(two)) {
        (Some(one), Some(two)) => (one - two).abs() < 1e-6,
        _ => plain(one).eq_ignore_ascii_case(&plain(two)),
    };
    match sign {
        "=" | "==" => same,
        "!=" => !same,
        _ => {
            let (Some(one), Some(two)) = (number(one), number(two)) else {
                return false;
            };
            match sign {
                ">" => one > two && !same,
                "<" => one < two && !same,
                ">=" => one > two || same,
                _ => one < two || same,
            }
        }
    }
}

fn one_holds(world: &mut World, registry: &Registry, own: Entity, words: &str) -> bool {
    let words = words.trim();
    if let Some(rest) = words.strip_prefix("not ") {
        return !one_holds(world, registry, own, rest);
    }
    let sign = SIGNS
        .into_iter()
        .filter_map(|sign| Some((words.find(sign)?, sign)))
        .min_by_key(|(place, sign)| (*place, 2 - sign.len()));
    if words.contains('(') && sign.is_none() {
        return Me::new(world, own, &[], [false; 2]).is_true(words);
    }
    let Some((place, sign)) = sign else {
        let word = words.trim();
        let value = if is_name(word) && !word.starts_with("my.") {
            look_up(world, registry, word)
                .or_else(|| recalled(world, word))
                .unwrap_or_else(|| match value_of(word) {
                    Value::Bool(yes) => yes.into(),
                    _ => false.into(),
                })
        } else {
            side(world, registry, own, word)
        };
        return is_yes(&value);
    };
    let missing = |word: &str| {
        let word = word.trim();
        let known = is_name(word) && !word.starts_with("my.");
        known && look_up(world, registry, word).is_none() && recalled(world, word).is_none()
    };
    let left = if missing(&words[..place]) {
        Value::Null
    } else {
        side(world, registry, own, &words[..place])
    };
    compare(
        &left,
        sign,
        &side(world, registry, own, &words[place + sign.len()..]),
    )
}

pub fn holds(world: &mut World, registry: &Registry, own: Entity, words: &str) -> bool {
    words
        .split(" or ")
        .any(|any| any.split(" and ").all(|one| one_holds(world, registry, own, one)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bar, engine_types};

    #[test]
    fn values_need_no_script_and_conditions_read_them() {
        let mut registry = Registry::default();
        engine_types(&mut registry);
        let mut world = World::default();
        crate::begin(&mut world).unwrap();
        let bar = Bar {
            value: 3.0,
            ..Bar::default()
        };
        let own = world
            .spawn((
                Name {
                    text: "Health".into(),
                },
                bar,
            ))
            .unwrap();
        let mut is = |words: &str| holds(&mut world, &registry, own, words);
        assert!(is("coins = 0") && is("coins < 1") && !is("coins") && !is("coins > 0"));
        write_back(&mut world, &registry, "coins", &12.0.into()).unwrap();
        write_back(&mut world, &registry, "Hero Name", &"Ada".into()).unwrap();
        write_back(&mut world, &registry, "Health.Bar.value", &0.5.into()).unwrap();
        let mut is = |words: &str| holds(&mut world, &registry, own, words);
        for yes in [
            "coins >= 10",
            "coins > 10 and hero name = ada",
            "coins = 3 or coins = 12",
            "Health.Bar.value < 1",
            "my.Bar.value = 0.5",
            "not my.Bar.slides",
            "coins != 3",
            "coins > my.Bar.value",
        ] {
            assert!(is(yes), "{yes}");
        }
        for no in [
            "coins < 12",
            "hero_name = Bob",
            "my.Bar.slides",
            "nothing",
            "coins >= Ada",
        ] {
            assert!(!is(no), "{no}");
        }
        assert_eq!(look_up(&world, &registry, "Coins"), Some(12.0.into()));
    }

    #[test]
    fn a_new_value_keeps_the_kind_of_the_old_one() {
        assert_eq!(alike(Some(&true.into()), &"0".into()), Value::from(false));
        assert_eq!(alike(Some(&3.into()), &2.6.into()), Value::from(3));
        assert_eq!(alike(Some(&1.5.into()), &true.into()), Value::from(1.0));
        assert_eq!(alike(Some(&"a".into()), &7.0.into()), Value::from("7"));
        assert_eq!(alike(None, &"new".into()), Value::from("new"));
    }
}
