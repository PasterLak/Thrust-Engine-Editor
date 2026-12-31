use super::{Me, number};
use crate::{Rulebook, Sound};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_reflect::Value;

const APART: &str = "\u{1f}";

struct Given<'g> {
    words: &'g [&'g str],
    numbers: &'g [f32],
}

enum Answer {
    Number(f32),
    Flag(bool),
    Spot(Vec3),
    Words(String),
}

impl Answer {
    fn text(self) -> String {
        match self {
            Self::Number(value) => said(value),
            Self::Flag(yes) => flag(yes),
            Self::Spot(place) => place.to_array().map(said).join(APART),
            Self::Words(text) => text,
        }
    }

    fn numbers(self) -> Option<[f32; 3]> {
        match self {
            Self::Number(value) => Some([sure(value), 0.0, 0.0]),
            Self::Flag(yes) => Some([f32::from(u8::from(yes)), 0.0, 0.0]),
            Self::Spot(place) => Some(place.to_array().map(sure)),
            Self::Words(_) => None,
        }
    }
}

impl Given<'_> {
    fn has(&self, place: usize) -> bool {
        self.numbers.len() > place || self.words.get(place).is_some_and(|word| !word.is_empty())
    }

    fn text(&self, place: usize) -> &str {
        self.words.get(place).copied().unwrap_or_default()
    }

    fn number(&self, place: usize) -> f32 {
        match self.numbers.get(place) {
            Some(value) => sure(*value),
            None => number(self.text(place)),
        }
    }

    fn id(&self, place: usize) -> u32 {
        self.text(place).parse().unwrap_or_default()
    }

    fn yes(&self, place: usize) -> bool {
        self.text(place) == "1"
    }

    fn spot(&self, from: usize) -> Vec3 {
        Vec3::new(self.number(from), self.number(from + 1), self.number(from + 2))
    }

    fn words(&self, from: usize) -> Vec<String> {
        let rest = self.words.iter().skip(from);
        rest.map(|word| (*word).to_owned()).collect()
    }
}

fn flag(yes: bool) -> String {
    if yes { "1" } else { "" }.to_owned()
}

fn sure(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn said(value: f32) -> String {
    sure(value).to_string()
}

pub(super) fn exact(value: &Value) -> String {
    match value {
        Value::Number(number) => number.to_string(),
        other => crate::seek::plain(other),
    }
}

fn ids(entities: &[Entity]) -> String {
    let all = entities.iter().map(|entity| entity.to_bits().to_string());
    all.collect::<Vec<_>>().join(APART)
}

pub fn order(world: &mut World, own: Entity, name: &str, given: &[&str]) -> Result<String> {
    let (words, numbers) = (given, &[][..]);
    let given = Given { words, numbers };
    let mut me = Me::outside(world, own);
    if let Some(answer) = answered(&me, name, &given) {
        return Ok(answer.text());
    }
    if let Some(answer) = decided(&mut me, name, &given)? {
        return Ok(answer);
    }
    if moved(&mut me, name, &given) || shown(&mut me, name, &given) || played(&mut me, name, &given) {
        return Ok(String::new());
    }
    Err(unknown(name))
}

fn unknown(name: &str) -> Error {
    Error::new("script.order", format!("`{name}` is not known"))
}

pub fn brief(world: &mut World, own: Entity, name: &str, text: &str, numbers: &[f32]) -> Option<[f32; 3]> {
    if name == "copied" || !world.contains(own) {
        return None;
    }
    let words = &[text];
    let given = Given { words, numbers };
    let mut me = Me::fresh(world, own);
    if name == "random" {
        return Answer::Number(me.random(given.number(0), given.number(1))).numbers();
    }
    answered(&me, name, &given)?.numbers()
}

pub fn brief_order(world: &mut World, own: Entity, name: &str, text: &str, numbers: &[f32]) -> Result<()> {
    let words = &[text];
    let given = Given { words, numbers };
    let mut me = Me::outside(world, own);
    if moved(&mut me, name, &given) || shown(&mut me, name, &given) || played(&mut me, name, &given) {
        return Ok(());
    }
    Err(unknown(name))
}

fn answered(me: &Me, name: &str, given: &Given) -> Option<Answer> {
    let text = |place: usize| given.text(place);
    let number = |place: usize| given.number(place);
    Some(match name {
        "x" => Answer::Number(me.position().x),
        "y" => Answer::Number(me.position().y),
        "z" => Answer::Number(me.position().z),
        "direction" => Answer::Number(me.direction()),
        "size" => Answer::Number(me.size()),
        "words" => Answer::Words(me.words()),
        "value" => Answer::Number(me.value()),
        "name" => Answer::Words(me.name()),
        "time" => Answer::Number(me.time),
        "delta" => Answer::Number(me.delta),
        "flat" => Answer::Flag(me.flat),
        "copied" => Answer::Flag(me.copied),
        "messages" => Answer::Words(me.messages().join(APART)),
        "letters" => Answer::Words(me.letters(text(0)).join(APART)),
        "position" => Answer::Spot(me.position()),
        "velocity" => Answer::Spot(me.speed()),
        "grounded" => Answer::Flag(me.grounded()),
        "steer" => Answer::Spot(me.steer()),
        "has_arrived" => Answer::Flag(me.has_arrived()),
        "has_acted" => Answer::Flag(me.has_acted()),
        "film_time" => Answer::Number(me.film_time()),
        "touches" => Answer::Flag(me.touches(text(0))),
        "distance_to" => Answer::Number(me.distance(text(0))),
        "sees" => Answer::Flag(me.sees(text(0), number(1), number(2))),
        "count_of" => Answer::Number(me.count(text(0))),
        "mouse_at" => Answer::Spot(me.mouse().extend(0.0)),
        "clicked" => Answer::Flag(me.clicked()),
        "holds" => Answer::Flag(me.holds(text(0))),
        "pressed" => Answer::Flag(me.pressed(text(0))),
        "released" => Answer::Flag(me.released(text(0))),
        "mouse_on" => Answer::Flag(me.mouse_on(text(0))),
        "keys_way" => Answer::Number(me.keys_way(text(0))),
        "heard" => Answer::Flag(me.heard(text(0))),
        "rotation_of" => Answer::Number(me.rotation(me.axis(text(0)))),
        "way_to" => Answer::Number(me.way_to(text(0))),
        "has_save" => Answer::Flag(me.has_save(text(0))),
        "recall" => Answer::Number(me.recall(text(0))),
        "scene_data" => Answer::Words(me.scene_data()),
        "recall_text" => Answer::Words(me.recall_text(text(0))),
        "thing_ahead" => Answer::Words(me.thing_ahead(number(0))),
        "free_ahead" => Answer::Number(me.free_ahead(number(0))),
        "nearest_body" => Answer::Words(me.nearest_body(number(0), text(1)).to_string()),
        "body_ahead" => Answer::Words(me.body_ahead(number(0), text(1)).to_string()),
        "body_position" => match me.body_position(given.id(0)) {
            Some(place) => Answer::Spot(place),
            None => Answer::Words(String::new()),
        },
        "from_own" => Answer::Spot(me.from_own(given.spot(0))),
        "into_own" => Answer::Spot(me.into_own(given.spot(0))),
        "doing" => Answer::Words(me.doing()),
        "is_doing" => Answer::Flag(me.is_doing(text(0))),
        "deed_word" => Answer::Words(me.deed_word(number(0))),
        "talking" => Answer::Flag(me.talking()),
        "get" => Answer::Words(me.data_at(text(0)).as_ref().map(exact).unwrap_or_default()),
        "get_list" => Answer::Words(me.list_at(text(0)).join(APART)),
        "is_on" => Answer::Flag(me.is_on(text(0))),
        "nearest" => Answer::Words(ids(me.nearest(text(0)).as_slice())),
        "all" => Answer::Words(ids(&me.all(text(0)))),
        _ => return None,
    })
}

fn decided(me: &mut Me, name: &str, given: &Given) -> Result<Option<String>> {
    let (one, two, three) = (given.text(0), given.text(1), given.text(2));
    let done = |()| String::new();
    let list = |found: Vec<String>| found.join(APART);
    Ok(Some(match name {
        "known" => me.book(|book, own| book.is_true_as(own, one)).map(flag)?,
        "know" => me.book(|book, own| book.know_as(own, one)).map(done)?,
        "forget" => me.book(|book, own| book.forget_as(own, one)).map(done)?,
        "change_fact" => me.book(|book, own| book.change_as(own, one)).map(done)?,
        "find_fact" => me.book(|book, own| book.first_as(own, one))?,
        "find_facts" => list(me.book(|book, own| book.find_as(own, one))?),
        "nearest_fact" => {
            let found = me.book(|book: &mut Rulebook, own| book.find_as(own, one))?;
            me.nearest_of(found)
        }
        "count_facts" => me.book(|book, own| book.count_as(own, one))?.to_string(),
        "why" => me.book(|book, own| book.why_as(own, one))?,
        "way" => list(me.try_way(one, two, three)?),
        "way_cost" => said(me.try_way_cost(one, two, three)?),
        "next_on_way" => me.try_next_on_way(one, two, three)?,
        "reach" => list(me.try_reach(one, two, given.number(2))?),
        "link" => me.try_link(one, two, three, given.number(3)).map(done)?,
        "random" => said(me.random(given.number(0), given.number(1))),
        "pull_body" => flag(me.pull_body(given.id(0), given.spot(1), given.number(4))),
        "throw_body" => flag(me.throw_body(given.id(0), given.spot(1))),
        "pull_ahead" => flag(me.pull_ahead(given.number(0), given.number(1))),
        "throw_ahead" => flag(me.throw_ahead(given.number(0), given.number(1))),
        _ => return Ok(None),
    }))
}

fn moved(me: &mut Me, name: &str, given: &Given) -> bool {
    let text = |place: usize| given.text(place);
    let number = |place: usize| given.number(place);
    match name {
        "set_x" => me.set_x(number(0)),
        "set_y" => me.set_y(number(0)),
        "set_z" => me.set_z(number(0)),
        "set_direction" => me.set_direction(number(0)),
        "set_size" => me.set_size(number(0)),
        "move" => me.shift(number(0), number(1), number(2)),
        "put" => me.put(given.spot(0)),
        "go_to" => me.go_to(text(0)),
        "forward" => me.forward(number(0)),
        "turn" => me.turn(number(0)),
        "face" => me.face(text(0)),
        "follow" => me.follow(text(0), number(1)),
        "walk_to" => me.walk_to(text(0)),
        "stop_walking" => me.stop_walking(),
        "trail" => me.trail(text(0), number(1)),
        "walk" => me.walk(number(0)),
        "run_and_jump" => me.run_and_jump(number(0), number(1)),
        "push" => {
            me.push(number(0), number(1));
            me.push_deep(number(2));
        }
        "set_velocity" => {
            let deep = if given.has(2) { number(2) } else { me.speed().z };
            me.set_velocity(Vec3::new(number(0), number(1), deep));
        }
        "jump_up" => me.jump(number(0)),
        "hold_still" => me.hold_still(given.yes(0)),
        "bounce" => me.bounce(),
        "stay_on_screen" => me.stay_on_screen(),
        "rotate" => me.rotate(number(0), me.axis(text(1))),
        "set_turn" => me.set_rotation(number(1), me.axis(text(0))),
        "turn_all" => me.rotate_to(number(0), number(1), number(2)),
        "look_at" => me.look_at(text(0)),
        "turn_towards" => me.turn_towards(text(0), number(1)),
        "spin_body" => me.spin_body(number(0), me.axis(text(1))),
        "glide" => me.glide(number(0), [number(1), number(2), me.position().z]),
        "turn_slowly" => me.swing(number(2), me.axis(text(1)), number(0) / number(2).max(1e-3)),
        _ => return false,
    }
    true
}

fn shown(me: &mut Me, name: &str, given: &Given) -> bool {
    let text = |place: usize| given.text(place);
    let number = |place: usize| given.number(place);
    match name {
        "paint" => me.color(number(0), number(1), number(2)),
        "see_through" => me.see_through(number(0)),
        "grow" => me.grow(number(0)),
        "hide" => me.hide(true),
        "show" => me.hide(false),
        "set_picture" => me.picture(text(0)),
        "set_figure" => me.figure(text(0)),
        "set_frame" => me.frame(number(0)),
        "next_frame" => me.next_frame(),
        "animate" => me.animate(number(0), number(1), number(2)),
        "mirror" => me.mirror(given.yes(0)),
        "set_layer" => me.layer(number(0)),
        "set_sparks" => me.sparks(number(0)),
        "burst" => me.burst(number(0)),
        "write" | "set_words" => me.write(text(0)),
        "set_value" => me.set_value(number(0)),
        "camera_height" => me.camera_height(number(0)),
        "act" => me.act(text(0)),
        "act_once" => me.act_once(text(0)),
        "act_over" => me.act_over(text(0)),
        "act_over_once" => me.act_over_once(text(0)),
        "start_track" => me.start_track(),
        "stop_track" => me.stop_track(),
        "start_film" => me.film_to(number(0)),
        "stop_film" => me.stop_film(),
        "grow_map" => me.grow_map(text(0), number(1), number(2), number(3)),
        _ => return false,
    }
    true
}

fn played(me: &mut Me, name: &str, given: &Given) -> bool {
    let text = |place: usize| given.text(place);
    let number = |place: usize| given.number(place);
    match name {
        "play_sound" if given.has(0) => me.sound(text(0)),
        "play_sound" => {
            me.change::<Sound>(Sound::start);
        }
        "stop_sounds" => me.quiet(),
        "set_volume" => me.volume(number(0)),
        "send" if !text(2).is_empty() => me.send_to(text(2), text(0), text(1)),
        "send" if !text(1).is_empty() => me.send_with(text(0), text(1)),
        "send" => me.send(text(0)),
        "print" => me.log(text(0)),
        "go_to_scene" | "load_scene" if !text(1).is_empty() => me.load_scene_with(text(0), text(1)),
        "go_to_scene" | "load_scene" => me.scene(text(0)),
        "restart" => me.restart(),
        "copy" => me.copy(text(0)),
        "remove" => me.remove(),
        "open_menu" => me.open_menu(text(0), true),
        "close_menu" => me.open_menu(text(0), false),
        "tune" => me.tune(text(0), number(1)),
        "save_game" => me.save_game(text(0)),
        "load_game" => me.load_game(text(0)),
        "remember" => me.remember(text(0), number(1)),
        "remember_text" => me.remember_text(text(0), text(1)),
        "make" if given.has(1) => me.make(text(0), Some(given.spot(1))),
        "make" => me.make(text(0), None),
        "game_speed" => me.game_speed(number(0)),
        "shake_camera" => me.shake_camera(number(0), number(1)),
        "shake_pad" => me.shake_pad(number(0), number(1)),
        "quit" => me.quit(),
        "think" => me.think(text(0)),
        "deed_done" | "deed_failed" => me.end_deed(name == "deed_done"),
        "unlink" => me.unlink(text(0), text(1), text(2)),
        "set" => me.put_value(text(0), text(1)),
        "set_list" => me.put_list(text(0), &given.words(1)),
        _ => return false,
    }
    true
}
