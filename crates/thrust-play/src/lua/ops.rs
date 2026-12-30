use super::value::{Given, from_data, number, spot, to_data, words};
use crate::blocks::Me;
use crate::goal::{Goal, Road};
use crate::{Body, Controls, Name, Radio, Sound};
use mlua::{IntoLua, Lua, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::math::Vec3;
use thrust_reflect::{Registry, Value as Data};

const ROADS: usize = 1024;
const SHORT: usize = 16;

pub type Roads = RefCell<HashMap<String, Arc<Road>>>;

pub struct Desk<'r> {
    pub roads: &'r Roads,
    pub cache: &'r RefCell<crate::minds::Cache>,
    pub registry: &'r Registry,
    pub own: &'static str,
}

fn words_of<'p, 's>(rest: &'p [String], short: &'s mut [&'p str; SHORT]) -> &'s [&'p str] {
    let count = rest.len().min(SHORT);
    for (place, name) in short.iter_mut().zip(rest) {
        *place = name;
    }
    &short[..count]
}

fn packed(lua: &Lua, value: &Value) -> Result<Option<String>, String> {
    match value {
        Value::Nil => Ok(None),
        Value::Table(own) if let Ok(Some(text)) = own.raw_get::<Option<String>>("=text") => Ok(Some(text)),
        Value::Table(own) => {
            let pack = lua.globals().raw_get::<mlua::Function>("record");
            let own = pack.and_then(|pack| pack.call::<mlua::Table>(own.clone()));
            let text = own.and_then(|own| own.raw_get::<String>("=text"));
            text.map(Some).map_err(|error| error.to_string())
        }
        _ => Err("the second value is a record: { power: 5 }".into()),
    }
}

impl<'r> Desk<'r> {
    fn road(&self, path: &str) -> Arc<Road> {
        let mut roads = self.roads.borrow_mut();
        if let Some(road) = roads.get(path) {
            return road.clone();
        }
        if roads.len() >= ROADS {
            roads.clear();
        }
        let road = Arc::new(Road::new(self.registry, path));
        roads.insert(path.to_owned(), road.clone());
        road
    }

    fn goal<'p>(&self, road: &'p Road, me: &Me, path: &str) -> Result<(Goal<'r>, &'p [String]), String> {
        let (first, rest) = path
            .split_once('.')
            .ok_or_else(|| format!("write `Part.value` or `Thing.Part.value`, not `{path}`"))?;
        if first.trim() == self.own {
            return Err(format!("write self.{} for a value of this script", rest.trim()));
        }
        road.goal(self.registry, me)
            .ok_or_else(|| format!("there is nothing at `{path}`"))
    }

    pub fn get(&self, lua: &Lua, me: &Me, path: &str) -> Result<Value, String> {
        let road = self.road(path);
        let (goal, rest) = self.goal(&road, me, path)?;
        let mut short = [""; SHORT];
        let data = goal.pick(me.world, words_of(rest, &mut short));
        let data = data.ok_or_else(|| format!("there is nothing at `{path}`"))?;
        from_data(lua, &data).map_err(|error| error.to_string())
    }

    pub fn set(&self, me: &mut Me, path: &str, value: &Value) -> Result<(), String> {
        if path.ends_with("text") {
            me.forget_names();
        }
        let road = self.road(path);
        let (goal, rest) = self.goal(&road, me, path)?;
        let mut short = [""; SHORT];
        let rest = words_of(rest, &mut short);
        let old = goal.pick(me.world, rest);
        let old = old.ok_or_else(|| format!("there is nothing at `{path}`"))?;
        let new = to_data(value, &old);
        let new = new.ok_or_else(|| format!("`{path}` cannot be a {}", value.type_name()))?;
        let done = goal.set(me.world, rest, new);
        let done = done.ok_or_else(|| format!("`{path}` cannot be changed"))?;
        done.map_err(|error| error.to_string())
    }

    pub fn answer(&self, lua: &Lua, me: &mut Me, name: &str, given: &Given) -> Result<Value, String> {
        let done = Ok(Value::Nil);
        let flag = |flag: bool| Ok(Value::Boolean(flag));
        let text = |text: &str| text.into_lua(lua).map_err(|error| error.to_string());
        let place = |own: Vec3| spot(lua, own).map_err(|error| error.to_string());
        let any = |place: usize| given.number(place);
        match name {
            "=offer" => return super::offers::call(lua, me, &given.all()),
            "=broken" => {
                if let Some(mut log) = me.world.resource_mut::<thrust_core::EventLog>() {
                    log.push(super::BROKEN, given.text(0)?);
                }
            }
            "=has" => return flag(super::offers::has(&given.text(0)?, &given.text(1)?)),
            "get" => return self.get(lua, me, &given.text(0)?),
            "set" => self.set(me, &given.text(0)?, given.any(1))?,
            "is_on" => return flag(me.is_on(&given.text(0)?)),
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
        let text = |text: &str| text.into_lua(lua).map_err(|error| error.to_string());
        match name {
            "nearest_body" => Ok(number(me.nearest_body(given.number(0)?, &given.text_or(1)) as f32)),
            "body_ahead" => Ok(number(me.body_ahead(given.number(0)?, &given.text_or(1)) as f32)),
            "body_position" => me.body_position(id()?).map_or(Ok(Value::Nil), place),
            "pull_body" => flag(me.pull_body(id()?, given.way(1)?, given.number_or(2, 12.0)?)),
            "throw_ahead" => flag(me.throw_ahead(given.number(0)?, given.number(1)?)),
            "pull_ahead" => flag(me.pull_ahead(given.number(0)?, given.number(1)?)),
            "throw_body" => flag(me.throw_body(id()?, given.way(1)?)),
            "from_own" => place(me.from_own(given.spot()?)),
            "into_own" => place(me.into_own(given.spot()?)),
            "think" => {
                me.think(&given.text(0)?);
                Ok(Value::Nil)
            }
            "doing" => text(&me.doing()),
            "is_doing" => flag(me.is_doing(&given.text(0)?)),
            "deed_word" => text(&me.deed_word(given.number(0)?)),
            "deed_done" | "deed_failed" => {
                me.end_deed(name == "deed_done");
                Ok(Value::Nil)
            }
            "grow_map" => {
                me.grow_map(
                    &given.text(0)?,
                    given.number(1)?,
                    given.number(2)?,
                    given.number(3)?,
                );
                Ok(Value::Nil)
            }
            "know" | "forget" | "change_fact" | "is_true" | "count_facts" | "find_fact" | "find_facts"
            | "why" => Self::rule(lua, me, name, &given.fact()?),
            "nearest_fact" => {
                let fact = given.fact()?;
                let found = me.book(|book, own| book.find_as(own, &fact));
                let found = found.map_err(|error| error.message.to_string())?;
                text(&me.nearest_of(found))
            }
            "way" | "way_cost" | "next_on_way" | "reach" | "link" | "unlink" => {
                Self::graph(lua, me, name, given)
            }
            _ => match self.known(lua, me, name, given) {
                Some(answer) => answer,
                None => self.show(lua, me, name, given),
            },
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

    fn graph(lua: &Lua, me: &mut Me, name: &str, given: &Given) -> Result<Value, String> {
        let (graph, from) = (&given.text(0)?, &given.text(1)?);
        let to = || given.text(2);
        let data = match name {
            "way" => me.try_way(graph, from, &to()?).map(Data::from),
            "way_cost" => {
                let cost = me.try_way_cost(graph, from, &to()?);
                return cost.map(number).map_err(|error| error.message.to_string());
            }
            "next_on_way" => me.try_next_on_way(graph, from, &to()?).map(Data::from),
            "reach" => me.try_reach(graph, from, given.number(2)?).map(Data::from),
            "link" => {
                let done = me.try_link(graph, from, &to()?, given.number_or(3, 1.0)?);
                done.map(|()| Data::Null)
            }
            _ => {
                me.unlink(graph, from, &to()?);
                Ok(Data::Null)
            }
        };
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
            "tell" => {
                let who = (!given.any(1).is_nil()).then(|| given.text(1)).transpose()?;
                let until = (!given.any(3).is_nil()).then(|| given.flag_or(3, false));
                let seconds = given.number_or(2, 0.0)?;
                return flag(me.tell(&given.text(0)?, who.as_deref(), seconds, until));
            }
            "ask" => {
                let Value::Table(list) = given.any(0) else {
                    return Err("write ask({ \"yes\", \"no\" })".into());
                };
                let list = list.sequence_values::<Value>().filter_map(Result::ok);
                let place = me.ask(list.map(|own| words(&own)).collect());
                return Ok(place.map_or(Value::Nil, |place| number(place as f32)));
            }
            "talking" => return flag(me.talking()),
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
            "send" => {
                let message = given.text(0)?;
                let data = packed(lua, given.any(1))?;
                match (data, given.any(2).is_nil()) {
                    (None, true) => me.send(&message),
                    (Some(data), true) => me.send_with(&message, &data),
                    (data, false) => me.send_to(&given.text(2)?, &message, &data.unwrap_or("{}".into())),
                }
            }
            "luck" => {
                let luck = me.world.resource_mut::<Radio>().map(|mut radio| radio.luck());
                return Ok(number(luck.unwrap_or(0.5)));
            }
            "random" => {
                let value = me.random(any(0)?, any(1)?);
                return Ok(number(value));
            }
            "go_to_scene" | "load_scene" => {
                let data = packed(lua, given.any(1))?;
                me.load_scene_with(&given.text(0)?, &data.unwrap_or_default());
            }
            "scene_data" => {
                let found = me.scene_data();
                return found.into_lua(lua).map_err(|error| error.to_string());
            }
            "extend" => {
                let part = self.registry.find_component(&given.text(0)?);
                let part = part.map_err(|error| error.to_string())?;
                if !(part.has)(me.world, me.own) {
                    let blank = serde_json::json!({});
                    (part.patch)(me.world, me.own, &blank).map_err(|error| error.to_string())?;
                }
            }
            "restart" => me.restart(),
            "copy" => me.copy(&given.text_or(0)),
            "remove" => me.gone = true,
            "camera_height" => me.camera_height(any(0)?),
            "touches" => return flag(me.touches(&given.text(0)?)),
            "sees" => {
                let reach = given.number_or(1, f32::MAX)?;
                return flag(me.sees(&given.text(0)?, reach, given.number_or(2, 360.0)?));
            }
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
            "remember_text" => me.remember_text(&given.text(0)?, &given.text(1)?),
            "recall_text" => {
                let found = me.recall_text(&given.text(0)?);
                return found.into_lua(lua).map_err(|error| error.to_string());
            }
            "thing_ahead" => {
                let found = me.thing_ahead(any(0)?);
                return found.into_lua(lua).map_err(|error| error.to_string());
            }
            "free_ahead" => return Ok(number(me.free_ahead(any(0)?))),
            "make" if given.any(1).is_nil() => me.make(&given.text(0)?, None),
            "make" => {
                let spot = Vec3::new(any(1)?, any(2)?, given.number_or(3, me.position().z)?);
                me.make(&given.text(0)?, Some(spot));
            }
            "game_speed" => me.game_speed(any(0)?),
            "shake_camera" => me.shake_camera(any(0)?, given.number_or(1, 0.3)?),
            "shake_pad" => me.shake_pad(any(0)?, given.number_or(1, 0.2)?),
            "recall" => return Ok(number(me.recall(&given.text(0)?))),
            "quit" => me.quit(),
            name => return Err(format!("`{name}` is not known")),
        }
        Ok(Value::Nil)
    }
}
