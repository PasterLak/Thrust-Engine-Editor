use super::slots::part_name;
use super::value::{Given, from_data, number, spot, to_data};
use crate::blocks::Me;
use crate::{Body, Controls, Name, Radio, Sound};
use mlua::{IntoLua, Lua, Value};
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_reflect::{ComponentType, Registry, ResourceType, Value as Data};

enum Goal<'r> {
    Part(&'r ComponentType, Entity),
    World(&'r ResourceType),
}

impl Goal<'_> {
    fn pick(&self, world: &World, path: &[&str]) -> Option<Data> {
        match self {
            Self::Part(kind, entity) => (kind.pick)(world, *entity, path),
            Self::World(kind) => (kind.pick)(world, path),
        }
    }

    fn patch(&self, world: &mut World, change: &Data) -> thrust_core::Result<()> {
        match self {
            Self::Part(kind, entity) => (kind.patch)(world, *entity, change),
            Self::World(kind) => (kind.patch)(world, change),
        }
    }
}

pub struct Desk<'r> {
    pub registry: &'r Registry,
    pub own: &'static str,
}

impl<'r> Desk<'r> {
    fn goal<'p>(&self, me: &Me, path: &'p str) -> Result<(Goal<'r>, Vec<&'p str>), String> {
        let words: Vec<_> = path.split('.').map(str::trim).collect();
        let part = |entity: Entity, name: &str| {
            let kinds = self.registry.components().iter();
            let mut kinds = kinds.filter(|kind| part_name(kind) == name);
            kinds.find(|kind| (kind.has)(me.world, entity))
        };
        let missing = || format!("there is nothing at `{path}`");
        if words.len() < 2 {
            return Err(format!("write `Part.value` or `Thing.Part.value`, not `{path}`"));
        }
        if words[0] == self.own {
            return Err(format!("write self.{} for a value of this script", words[1]));
        }
        if let Some(kind) = part(me.own, words[0]) {
            return Ok((Goal::Part(kind, me.own), words[1..].to_vec()));
        }
        if words.len() > 2
            && let Some(entity) = me.find(words[0])
        {
            let kind = part(entity, words[1]).ok_or_else(missing)?;
            return Ok((Goal::Part(kind, entity), words[2..].to_vec()));
        }
        let mut kinds = self.registry.resources().iter();
        let kind = kinds.find(|kind| kind.name == words[0]).ok_or_else(missing)?;
        Ok((Goal::World(kind), words[1..].to_vec()))
    }

    fn get(&self, lua: &Lua, me: &Me, path: &str) -> Result<Value, String> {
        let (goal, rest) = self.goal(me, path)?;
        let data = goal.pick(me.world, &rest);
        let data = data.ok_or_else(|| format!("there is nothing at `{path}`"))?;
        from_data(lua, &data).map_err(|error| error.to_string())
    }

    fn set(&self, me: &mut Me, path: &str, value: &Value) -> Result<(), String> {
        let (goal, rest) = self.goal(me, path)?;
        let old = goal.pick(me.world, &rest);
        let old = old.ok_or_else(|| format!("there is nothing at `{path}`"))?;
        let new = to_data(value, &old);
        let mut new = new.ok_or_else(|| format!("`{path}` cannot be a {}", value.type_name()))?;
        for (place, name) in rest.iter().enumerate().skip(1).rev() {
            let Some(mut whole) = goal.pick(me.world, &rest[..place]) else {
                break;
            };
            match (&mut whole, name.parse::<usize>()) {
                (Data::Array(list), Ok(index)) if index < list.len() => list[index] = new,
                (Data::Object(fields), _) => {
                    fields.insert((*name).to_owned(), new);
                }
                _ => return Err(format!("`{path}` cannot be changed")),
            }
            new = whole;
        }
        let change = Data::Object([(rest[0].to_owned(), new)].into_iter().collect());
        goal.patch(me.world, &change).map_err(|error| error.to_string())
    }

    pub fn answer(&self, lua: &Lua, me: &mut Me, name: &str, given: &Given) -> Result<Value, String> {
        let done = Ok(Value::Nil);
        let flag = |flag: bool| Ok(Value::Boolean(flag));
        let text = |text: &str| text.into_lua(lua).map_err(|error| error.to_string());
        let place = |own: Vec3| spot(lua, own).map_err(|error| error.to_string());
        let any = |place: usize| given.number(place);
        match name {
            "get" => return self.get(lua, me, &given.text(0)?),
            "set" => self.set(me, &given.text(0)?, given.any(1))?,
            "get_x" => return Ok(number(me.position().x)),
            "get_y" => return Ok(number(me.position().y)),
            "get_z" => return Ok(number(me.position().z)),
            "set_x" => me.set_x(any(0)?),
            "set_y" => me.set_y(any(0)?),
            "set_z" => me.set_z(any(0)?),
            "get_direction" => return Ok(number(me.direction())),
            "set_direction" => me.set_direction(any(0)?),
            "get_size" => return Ok(number(me.size())),
            "set_size" => me.set_size(any(0)?),
            "get_words" => return text(&me.words()),
            "set_words" | "write" => me.write(&given.text(0)?),
            "get_value" => return Ok(number(me.value())),
            "set_value" => me.set_value(any(0)?),
            "get_name" => return text(me.world.get::<Name>(me.own).map_or("", |name| &name.text)),
            "get_time" => return Ok(number(me.time)),
            "get_delta" => return Ok(number(me.delta)),
            "get_flat" => return flag(me.flat),
            "position" => return place(me.position()),
            "move" => {
                let way = given.spot()?;
                me.shift(way.x, way.y, way.z);
            }
            "put" if given.any(0).is_string() => me.go_to(&given.text(0)?),
            "put" => me.put(given.spot()?),
            "forward" => me.forward(any(0)?),
            "turn" => me.turn(any(0)?),
            "face" => me.face(&given.text(0)?),
            "follow" => me.follow(&given.text(0)?, any(1)?),
            "walk_to" => me.walk_to(&given.text(0)?),
            "stop_walking" => me.stop_walking(),
            "has_arrived" => return flag(me.has_arrived()),
            "trail" => me.trail(&given.text(0)?, given.number_or(1, 0.2)?),
            "walk" => me.walk(any(0)?),
            "steer" => {
                let way = me.world.resource::<Controls>().map(|controls| controls.walk());
                return place(way.unwrap_or_default());
            }
            "run_and_jump" => me.run_and_jump(any(0)?, any(1)?),
            "push" => {
                me.push(any(0)?, any(1)?);
                let more = given.number_or(2, 0.0)?;
                me.change::<Body>(|body| body.velocity.z += more);
            }
            "set_velocity" => {
                me.set_speed(any(0)?, any(1)?);
                if !given.any(2).is_nil() {
                    let more = any(2)?;
                    me.change::<Body>(|body| body.velocity.z = more);
                }
            }
            "velocity" => return place(me.speed()),
            "jump_up" => me.jump(any(0)?),
            "grounded" => return flag(me.grounded()),
            "hold_still" => me.hold_still(given.flag_or(0, true)),
            "bounce" => me.bounce(),
            "stay_on_screen" => me.stay_on_screen(),
            _ => return self.handle(lua, me, name, given),
        }
        done
    }

    fn handle(&self, lua: &Lua, me: &mut Me, name: &str, given: &Given) -> Result<Value, String> {
        let flag = |flag: bool| Ok(Value::Boolean(flag));
        let place = |own: Vec3| spot(lua, own).map_err(|error| error.to_string());
        let id = || given.number(0).map(|id| id.max(0.0) as u32);
        match name {
            "nearest_body" => Ok(number(me.nearest_body(given.number(0)?, &given.text_or(1)) as f32)),
            "body_ahead" => Ok(number(me.body_ahead(given.number(0)?, &given.text_or(1)) as f32)),
            "body_position" => me.body_position(id()?).map_or(Ok(Value::Nil), place),
            "pull_body" => flag(me.pull_body(id()?, given.way(1)?, given.number_or(2, 12.0)?)),
            "throw_body" => flag(me.throw_body(id()?, given.way(1)?)),
            "from_own" => place(me.from_own(given.spot()?)),
            "into_own" => place(me.into_own(given.spot()?)),
            "know" | "forget" | "change_fact" | "is_true" | "count_facts" | "find_fact" | "find_facts"
            | "why" => Self::rule(lua, me, name, &given.fact()?),
            _ => self.show(lua, me, name, given),
        }
    }

    fn rule(lua: &Lua, me: &mut Me, name: &str, fact: &str) -> Result<Value, String> {
        let data = me.book(|book, own| {
            Ok(match name {
                "know" => {
                    book.know_as(own, fact)?;
                    Data::Null
                }
                "forget" => {
                    book.forget_as(own, fact)?;
                    Data::Null
                }
                "change_fact" => {
                    book.change_as(own, fact)?;
                    Data::Null
                }
                "is_true" => book.is_true_as(own, fact)?.into(),
                "count_facts" => book.count_as(own, fact)?.into(),
                "find_facts" => book.find_as(own, fact)?.into(),
                "find_fact" => book.first_as(own, fact)?.into(),
                _ => book.why_as(own, fact)?.into(),
            })
        });
        let data = data.map_err(|error| error.message.to_string())?;
        from_data(lua, &data).map_err(|error| error.to_string())
    }

    fn show(&self, lua: &Lua, me: &mut Me, name: &str, given: &Given) -> Result<Value, String> {
        let flag = |flag: bool| Ok(Value::Boolean(flag));
        let any = |place: usize| given.number(place);
        match name {
            "paint" => me.color(any(0)?, any(1)?, any(2)?),
            "see_through" => me.see_through(any(0)?),
            "grow" => me.grow(any(0)?),
            "hide" => me.hide(true),
            "show" => me.hide(false),
            "set_picture" => me.picture(&given.text(0)?),
            "set_figure" => me.figure(&given.text(0)?),
            "set_frame" => me.frame(any(0)?),
            "next_frame" => me.next_frame(),
            "animate" => me.animate(any(0)?, any(1)?, any(2)?),
            "mirror" => me.mirror(given.flag_or(0, true)),
            "set_layer" => me.layer(any(0)?),
            "set_sparks" => me.sparks(any(0)?),
            "burst" => me.burst(any(0)?),
            "say" => {
                let seconds = given.number_or(1, 0.0)?;
                me.say(&given.text(0)?, (seconds > 0.0).then_some(seconds));
            }
            "log" => me.log(&given.all_words()),
            "play_sound" if given.any(0).is_nil() => {
                me.change::<Sound>(Sound::start);
            }
            "play_sound" => me.sound(&given.text(0)?),
            "act" => me.act(&given.text(0)?),
            "act_once" => me.act_once(&given.text(0)?),
            "act_over" => me.act_over(&given.text_or(0)),
            "act_over_once" => me.act_over_once(&given.text(0)?),
            "has_acted" => return flag(me.has_acted()),
            "start_track" => me.start_track(),
            "stop_track" => me.stop_track(),
            "stop_sounds" => me.quiet(),
            "start_film" => me.film_to(given.number_or(0, 0.0)?),
            "stop_film" => me.stop_film(),
            "film_time" => return Ok(number(me.film_time())),
            "set_volume" => me.volume(any(0)?),
            "send" => me.send(&given.text(0)?),
            "luck" => {
                let luck = me.world.resource_mut::<Radio>().map(|mut radio| radio.luck());
                return Ok(number(luck.unwrap_or(0.5)));
            }
            "random" => {
                let value = me.random(any(0)?, any(1)?);
                return Ok(number(value));
            }
            "go_to_scene" => me.scene(&given.text(0)?),
            "restart" => me.restart(),
            "copy" => me.copy(&given.text_or(0)),
            "remove" => me.gone = true,
            "camera_height" => me.camera_height(any(0)?),
            "touches" => return flag(me.touches(&given.text(0)?)),
            "distance_to" => return Ok(number(me.distance(&given.text(0)?))),
            "count_of" => return Ok(number(me.count(&given.text(0)?))),
            "mouse_at" => {
                let place = spot(lua, me.mouse().extend(0.0));
                return place.map_err(|error| error.to_string());
            }
            "clicked" => return flag(me.clicked()),
            "holds" => return flag(me.holds(&given.text(0)?)),
            "released" => return flag(me.released(&given.text(0)?)),
            "rotate" => me.rotate(any(0)?, me.axis(&given.text(1)?)),
            "set_turn" => me.set_rotation(any(1)?, me.axis(&given.text(0)?)),
            "turn_all" => me.rotate_to(any(0)?, any(1)?, any(2)?),
            "rotation_of" => return Ok(number(me.rotation(me.axis(&given.text(0)?)))),
            "way_to" => return Ok(number(me.way_to(&given.text(0)?))),
            "spin_body" => me.spin_body(any(0)?, me.axis(&given.text(1)?)),
            "mouse_on" => return flag(me.mouse_on(&given.text(0)?)),
            "keys_way" => return Ok(number(me.keys_way(&given.text(0)?))),
            "look_at" => me.look_at(&given.text(0)?),
            "turn_towards" => me.turn_towards(&given.text(0)?, any(1)?),
            "pressed" => return flag(me.pressed(&given.text(0)?)),
            "heard" => return flag(me.heard(&given.text(0)?)),
            "open_menu" => me.open_menu(&given.text(0)?, true),
            "close_menu" => me.open_menu(&given.text(0)?, false),
            "tune" => me.tune(&given.text(0)?, any(1)?),
            "save_game" => me.save_game(&given.text(0)?),
            "load_game" => me.load_game(&given.text(0)?),
            "has_save" => return flag(me.has_save(&given.text(0)?)),
            "remember" => me.remember(&given.text(0)?, any(1)?),
            "recall" => return Ok(number(me.recall(&given.text(0)?))),
            "quit" => me.quit(),
            name => return Err(format!("`{name}` is not known")),
        }
        Ok(Value::Nil)
    }
}
