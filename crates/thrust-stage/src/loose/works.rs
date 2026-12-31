use super::play::{Home, Stand};
use Worth::{Flag, Nothing, Number, Text};
use thrust_play::blocks;
use thrust_play::lua::slots::Cell;
use thrust_play_build::blocks::Type;

#[derive(Clone, Debug, PartialEq)]
pub enum Worth<'k> {
    Nothing,
    Said(&'k str),
    Number(f32),
    Text(String),
    Flag(bool),
    List(Vec<String>),
    Spot(Home),
}

pub type Work = fn(&mut Stand, &[Worth]) -> Worth<'static>;

impl Worth<'_> {
    pub fn lent(&self) -> Worth<'_> {
        match self {
            Nothing => Nothing,
            Self::Said(text) => Worth::Said(text),
            Text(text) => Worth::Said(text),
            Number(value) => Number(*value),
            Flag(flag) => Flag(*flag),
            Self::List(list) => Worth::List(list.clone()),
            Self::Spot(home) => Worth::Spot(*home),
        }
    }

    pub fn into_type(self, wanted: Type) -> Self {
        match (self, wanted) {
            (Self::Said(text), Type::List) => Self::List(blocks::list(text)),
            (Self::Said(text), Type::Number) => Number(blocks::number(text)),
            (Self::Said(text), Type::Flag) => Flag(matches!(text, "yes" | "true" | "1")),
            (Self::List(list), Type::Text) => Text(blocks::line(&list)),
            (Self::List(list), Type::Number) => Number(list.len() as f32),
            (Self::List(list), Type::Flag) => Flag(!list.is_empty()),
            (Text(text), Type::List) => Self::List(blocks::list(&text)),
            (Text(text), Type::Number) => Number(blocks::number(&text)),
            (Text(text), Type::Flag) => Flag(matches!(text.as_str(), "yes" | "true" | "1")),
            (Number(value), Type::Text) => Text(blocks::text(value)),
            (Number(value), Type::Flag) => Flag(value != 0.0),
            (Number(value), Type::List) => Self::List(vec![blocks::text(value)]),
            (Flag(flag), Type::Number) => Number(f32::from(u8::from(flag))),
            (Flag(flag), Type::Text) => Text(if flag { "yes" } else { "no" }.to_owned()),
            (Flag(flag), Type::List) => Self::List(vec![if flag { "yes" } else { "no" }.to_owned()]),
            (same, _) => same,
        }
    }
}

pub fn number(given: &[Worth], place: usize) -> f32 {
    match given.get(place) {
        Some(Number(value)) => *value,
        _ => 0.0,
    }
}

pub fn text<'a>(given: &'a [Worth], place: usize) -> &'a str {
    match given.get(place) {
        Some(Text(text)) => text,
        Some(Worth::Said(text)) => text,
        _ => "",
    }
}

fn flag(given: &[Worth], place: usize) -> bool {
    matches!(given.get(place), Some(Flag(true)))
}

fn home(given: &[Worth], place: usize) -> Option<Home> {
    match given.get(place) {
        Some(Worth::Spot(home)) => Some(*home),
        _ => None,
    }
}

fn list<'a>(stand: &'a Stand, given: &[Worth], place: usize) -> &'a [String] {
    match home(given, place).and_then(|home| stand.cell(home)) {
        Some(Cell::List(list)) => list,
        _ => &[],
    }
}

fn on_list(
    stand: &mut Stand,
    given: &[Worth],
    place: usize,
    work: impl FnOnce(&mut Vec<String>),
) -> Worth<'static> {
    if let Some(Cell::List(list)) = home(given, place).and_then(|home| stand.cell_mut(home)) {
        work(list);
    }
    Nothing
}

pub fn function(name: &str) -> Work {
    match name {
        "sine" => |_, given| Number(number(given, 0).to_radians().sin()),
        "cosine" => |_, given| Number(number(given, 0).to_radians().cos()),
        "round" => |_, given| Number(number(given, 0).round()),
        "round up" => |_, given| Number(number(given, 0).ceil()),
        "round down" => |_, given| Number(number(given, 0).floor()),
        "without sign" => |_, given| Number(number(given, 0).abs()),
        _ => |_, given| Number(blocks::root(number(given, 0))),
    }
}

pub fn work(id: &str) -> Option<Work> {
    Some(match id {
        "when_start" => |stand, _| Flag(stand.me.made),
        "when_key" => |stand, given| {
            let now = stand.me.key(text(given, 0), text(given, 1));
            Flag(stand.flow.eager(now, text(given, 1)))
        },
        "when_clicked" => |stand, given| {
            let now = stand.me.mouse_on(text(given, 0));
            Flag(stand.flow.mouse(now, text(given, 0)))
        },
        "when_touch" => |stand, given| Flag(stand.flow.turned(stand.me.touches(text(given, 0)))),
        "when_hear" => |stand, given| Flag(stand.me.heard(text(given, 0))),
        "when_true" => |stand, given| Flag(stand.flow.turned(flag(given, 0))),
        "when_step" => |_, _| Flag(true),
        "when_copied" => |stand, _| Flag(stand.me.copied),
        "send" => |stand, given| {
            stand.me.send(text(given, 0));
            Nothing
        },
        "turn_around" => |stand, given| {
            let axis = stand.me.axis(text(given, 1));
            stand.me.rotate(number(given, 0), axis);
            Nothing
        },
        "spin" => |stand, given| {
            let axis = stand.me.axis(text(given, 1));
            stand.me.rotate(number(given, 0) * stand.me.delta, axis);
            Nothing
        },
        "set_turn" => |stand, given| {
            let axis = stand.me.axis(text(given, 0));
            stand.me.set_rotation(number(given, 1), axis);
            Nothing
        },
        "turn_to" => |stand, given| {
            stand
                .me
                .rotate_to(number(given, 0), number(given, 1), number(given, 2));
            Nothing
        },
        "turn_towards" => |stand, given| {
            stand.me.turn_towards(text(given, 0), number(given, 1));
            Nothing
        },
        "look_at" => |stand, given| {
            stand.me.look_at(text(given, 0));
            Nothing
        },
        "spin_body" => |stand, given| {
            let axis = stand.me.axis(text(given, 1));
            stand.me.spin_body(number(given, 0), axis);
            Nothing
        },
        "turned" => |stand, given| Number(stand.me.rotation(stand.me.axis(text(given, 0)))),
        "way_to" => |stand, given| Number(stand.me.way_to(text(given, 0))),
        "talking" => |stand, _| Flag(stand.me.talking()),
        "mouse_on" => |stand, given| Flag(stand.me.mouse_on(text(given, 0))),
        "keys_way" => |stand, given| Number(stand.me.keys_way(text(given, 0))),
        "compare" => |_, given| {
            Flag(blocks::compare(
                number(given, 0),
                text(given, 1),
                number(given, 2),
            ))
        },
        "within" => |_, given| {
            Flag(blocks::within(
                number(given, 0),
                number(given, 1),
                number(given, 2),
            ))
        },
        "either" => |_, given| Flag(flag(given, 0) != flag(given, 1)),
        "when_apart" => |stand, given| Flag(stand.flow.turned(!stand.me.touches(text(given, 0)))),
        "forward" => |stand, given| {
            stand.me.forward(number(given, 0));
            Nothing
        },
        "turn_right" => |stand, given| {
            stand.me.turn(number(given, 0));
            Nothing
        },
        "turn_left" => |stand, given| {
            stand.me.turn(-number(given, 0));
            Nothing
        },
        "face" => |stand, given| {
            stand.me.face(text(given, 0));
            Nothing
        },
        "set_direction" => |stand, given| {
            stand.me.set_direction(number(given, 0));
            Nothing
        },
        "go" => |stand, given| {
            let z = stand.me.position().z;
            let spot = [number(given, 0), number(given, 1), z];
            stand.me.put(spot.into());
            Nothing
        },
        "go_to" => |stand, given| {
            stand.me.go_to(text(given, 0));
            Nothing
        },
        "change_x" => |stand, given| {
            stand.me.shift(number(given, 0), 0.0, 0.0);
            Nothing
        },
        "change_y" => |stand, given| {
            stand.me.shift(0.0, number(given, 0), 0.0);
            Nothing
        },
        "change_z" => |stand, given| {
            stand.me.shift(0.0, 0.0, number(given, 0));
            Nothing
        },
        "set_x" => |stand, given| {
            stand.me.set_x(number(given, 0));
            Nothing
        },
        "set_y" => |stand, given| {
            stand.me.set_y(number(given, 0));
            Nothing
        },
        "set_z" => |stand, given| {
            stand.me.set_z(number(given, 0));
            Nothing
        },
        "walk" => |stand, given| {
            stand.me.walk(number(given, 0));
            Nothing
        },
        "run_jump" => |stand, given| {
            stand.me.run_and_jump(number(given, 0), number(given, 1));
            Nothing
        },
        "walk_to" => |stand, given| {
            stand.me.walk_to(text(given, 0));
            Nothing
        },
        "stop_walking" => |stand, _| {
            stand.me.stop_walking();
            Nothing
        },
        "arrived" => |stand, _| Flag(stand.me.has_arrived()),
        "follow" => |stand, given| {
            stand.me.follow(text(given, 0), number(given, 1));
            Nothing
        },
        "trail" => |stand, given| {
            stand.me.trail(text(given, 0), number(given, 1));
            Nothing
        },
        "bounce" => |stand, _| {
            stand.me.bounce();
            Nothing
        },
        "stay" => |stand, _| {
            stand.me.stay_on_screen();
            Nothing
        },
        "x" => |stand, _| Number(stand.me.position().x),
        "y" => |stand, _| Number(stand.me.position().y),
        "z" => |stand, _| Number(stand.me.position().z),
        "direction" => |stand, _| Number(stand.me.direction()),
        "push" => |stand, given| {
            stand.me.push(number(given, 0), number(given, 1));
            Nothing
        },
        "set_speed" => |stand, given| {
            stand.me.set_speed(number(given, 0), number(given, 1));
            Nothing
        },
        "jump" => |stand, given| {
            stand.me.jump(number(given, 0));
            Nothing
        },
        "freeze" => |stand, _| {
            stand.me.hold_still(true);
            Nothing
        },
        "release" => |stand, _| {
            stand.me.hold_still(false);
            Nothing
        },
        "grounded" => |stand, _| Flag(stand.me.grounded()),
        "speed_x" => |stand, _| Number(stand.me.speed().x),
        "speed_y" => |stand, _| Number(stand.me.speed().y),
        "say_for" => |stand, given| {
            stand.me.say(text(given, 0), Some(number(given, 1)));
            Nothing
        },
        "say" => |stand, given| {
            stand.me.say(text(given, 0), None);
            Nothing
        },
        "act" => |stand, given| {
            stand.me.act(text(given, 0));
            Nothing
        },
        "act_once" => |stand, given| {
            stand.me.act_once(text(given, 0));
            Nothing
        },
        "act_over" => |stand, given| {
            stand.me.act_over_once(text(given, 0));
            Nothing
        },
        "acted" => |stand, _| Flag(stand.me.has_acted()),
        "write" => |stand, given| {
            stand.me.write(text(given, 0));
            Nothing
        },
        "color" => |stand, given| {
            stand
                .me
                .color(number(given, 0), number(given, 1), number(given, 2));
            Nothing
        },
        "figure" => |stand, given| {
            stand.me.figure(text(given, 0));
            Nothing
        },
        "picture" => |stand, given| {
            stand.me.picture(text(given, 0));
            Nothing
        },
        "next_frame" => |stand, _| {
            stand.me.next_frame();
            Nothing
        },
        "frame" => |stand, given| {
            stand.me.frame(number(given, 0));
            Nothing
        },
        "animate" => |stand, given| {
            stand
                .me
                .animate(number(given, 0), number(given, 1), number(given, 2));
            Nothing
        },
        "look_side" => |stand, given| {
            stand.me.mirror(text(given, 0) == "left");
            Nothing
        },
        "grow" => |stand, given| {
            stand.me.grow(number(given, 0));
            Nothing
        },
        "set_size" => |stand, given| {
            stand.me.set_size(number(given, 0));
            Nothing
        },
        "show" => |stand, _| {
            stand.me.hide(false);
            Nothing
        },
        "hide" => |stand, _| {
            stand.me.hide(true);
            Nothing
        },
        "ghost" => |stand, given| {
            stand.me.see_through(number(given, 0));
            Nothing
        },
        "layer" => |stand, given| {
            stand.me.layer(number(given, 0));
            Nothing
        },
        "burst" => |stand, given| {
            stand.me.burst(number(given, 0));
            Nothing
        },
        "sparks" => |stand, given| {
            stand.me.sparks(number(given, 0));
            Nothing
        },
        "start_track" => |stand, _| {
            stand.me.start_track();
            Nothing
        },
        "stop_track" => |stand, _| {
            stand.me.stop_track();
            Nothing
        },
        "zoom" => |stand, given| {
            stand.me.camera_height(number(given, 0));
            Nothing
        },
        "size" => |stand, _| Number(stand.me.size()),
        "set_value" => |stand, given| {
            stand.me.set_value(number(given, 0));
            Nothing
        },
        "value" => |stand, _| Number(stand.me.value()),
        "words" => |stand, _| Text(stand.me.words()),
        "open_menu" => |stand, given| {
            stand.me.open_menu(text(given, 0), true);
            Nothing
        },
        "close_menu" => |stand, given| {
            stand.me.open_menu(text(given, 0), false);
            Nothing
        },
        "play_sound" => |stand, given| {
            stand.me.sound(text(given, 0));
            Nothing
        },
        "stop_sound" => |stand, _| {
            stand.me.quiet();
            Nothing
        },
        "volume" => |stand, given| {
            stand.me.volume(number(given, 0));
            Nothing
        },
        "start_film" => |stand, _| {
            stand.me.start_film();
            Nothing
        },
        "stop_film" => |stand, _| {
            stand.me.stop_film();
            Nothing
        },
        "film_to" => |stand, given| {
            stand.me.film_to(number(given, 0));
            Nothing
        },
        "film_time" => |stand, _| Number(stand.me.film_time()),
        "tune" => |stand, given| {
            stand.me.tune(text(given, 0), number(given, 1));
            Nothing
        },
        "copy_me" => |stand, _| {
            stand.me.copy("");
            Nothing
        },
        "make" => |stand, given| {
            stand.me.make(text(given, 0), None);
            Nothing
        },
        "make_at" => |stand, given| {
            let [x, y, z] = [1, 2, 3].map(|place| number(given, place));
            stand.me.make_at(text(given, 0), x, y, z);
            Nothing
        },
        "game_speed" => |stand, given| {
            stand.me.game_speed(number(given, 0));
            Nothing
        },
        "shake_pad" => |stand, given| {
            stand.me.shake_pad(number(given, 0), number(given, 1));
            Nothing
        },
        "shake_camera" => |stand, given| {
            stand.me.shake_camera(number(given, 0), number(given, 1));
            Nothing
        },
        "remember_text" => |stand, given| {
            stand.me.remember_text(text(given, 1), text(given, 0));
            Nothing
        },
        "recall_text" => |stand, given| Text(stand.me.recall_text(text(given, 0))),
        "thing_ahead" => |stand, given| Text(stand.me.thing_ahead(number(given, 0))),
        "free_ahead" => |stand, given| Number(stand.me.free_ahead(number(given, 0))),
        "copy" => |stand, given| {
            stand.me.copy(text(given, 0));
            Nothing
        },
        "load_scene_with" => |stand, given| {
            let [name, key, value] = [0, 1, 2].map(|place| text(given, place));
            stand.me.load_scene_one(name, key, value);
            Nothing
        },
        "scene_data" => |stand, given| Text(stand.me.scene_value(text(given, 0))),
        "scene" => |stand, given| {
            stand.me.scene(text(given, 0));
            Nothing
        },
        "restart" => |stand, _| {
            stand.me.restart();
            Nothing
        },
        "save_game" => |stand, given| {
            stand.me.save_game(text(given, 0));
            Nothing
        },
        "load_game" => |stand, given| {
            stand.me.load_game(text(given, 0));
            Nothing
        },
        "remember" => |stand, given| {
            stand.me.remember(text(given, 1), number(given, 0));
            Nothing
        },
        "quit" => |stand, _| {
            stand.me.quit();
            Nothing
        },
        "touching" => |stand, given| Flag(stand.me.touches(text(given, 0))),
        "key_down" => |stand, given| Flag(stand.me.key(text(given, 0), text(given, 1))),
        "distance" => |stand, given| Number(stand.me.distance(text(given, 0))),
        "sees" => |stand, given| Flag(stand.me.sees(text(given, 0), number(given, 1), number(given, 2))),
        "has_save" => |stand, given| Flag(stand.me.has_save(text(given, 0))),
        "recall" => |stand, given| Number(stand.me.recall(text(given, 0))),
        "count" => |stand, given| Number(stand.me.count(text(given, 0))),
        "is_true" => |stand, given| Flag(stand.me.is_true(text(given, 0))),
        "know" => |stand, given| {
            stand.me.know(text(given, 0));
            Nothing
        },
        "forget" => |stand, given| {
            stand.me.forget(text(given, 0));
            Nothing
        },
        "change_fact" => |stand, given| {
            stand.me.change_fact(text(given, 0));
            Nothing
        },
        "find_fact" => |stand, given| Text(stand.me.find_fact(text(given, 0))),
        "nearest_fact" => |stand, given| Text(stand.me.nearest_fact(text(given, 0))),
        "count_facts" => |stand, given| Number(stand.me.count_facts(text(given, 0))),
        "why" => |stand, given| Text(stand.me.why(text(given, 0))),
        "think" => |stand, given| {
            stand.me.think(text(given, 0));
            Nothing
        },
        "is_doing" => |stand, given| Flag(stand.me.is_doing(text(given, 0))),
        "deed_word" => |stand, given| Text(stand.me.deed_word(number(given, 0))),
        "deed_done" => |stand, _| {
            stand.me.end_deed(true);
            Nothing
        },
        "deed_failed" => |stand, _| {
            stand.me.end_deed(false);
            Nothing
        },
        "grow_map" => |stand, given| {
            let [columns, rows, seed] = [1, 2, 3].map(|place| number(given, place));
            stand.me.grow_map(text(given, 0), columns, rows, seed);
            Nothing
        },
        "mouse_x" => |stand, _| Number(stand.me.mouse().x),
        "mouse_y" => |stand, _| Number(stand.me.mouse().y),
        "time" => |stand, _| Number(stand.me.time),
        "delta" => |stand, _| Number(stand.me.delta),
        "log" => |stand, given| {
            stand.me.log(text(given, 0));
            Nothing
        },
        "limit" => |_, given| {
            Number(blocks::limit(
                number(given, 0),
                number(given, 1),
                number(given, 2),
            ))
        },
        "mix" => |_, given| Number(blocks::mix(number(given, 0), number(given, 1), number(given, 2))),
        "closer" => |_, given| {
            Number(blocks::closer(
                number(given, 0),
                number(given, 1),
                number(given, 2),
            ))
        },
        "remainder" => |_, given| Number(blocks::remainder(number(given, 0), number(given, 1))),
        "random" => |stand, given| Number(stand.me.random(number(given, 0), number(given, 1))),
        "join" => |_, given| Text([text(given, 0), text(given, 1)].concat()),
        "letters" => |_, given| Number(blocks::letters(text(given, 0))),
        "letter" => |_, given| Text(blocks::letter(number(given, 0), text(given, 1))),
        "list_add" => |stand, given| on_list(stand, given, 1, |list| blocks::add(list, text(given, 0))),
        "list_remove" => {
            |stand, given| on_list(stand, given, 1, |list| blocks::remove(list, number(given, 0)))
        }
        "list_replace" => |stand, given| {
            on_list(stand, given, 1, |list| {
                blocks::replace(list, number(given, 0), text(given, 2))
            })
        },
        "list_clear" => |stand, given| on_list(stand, given, 0, Vec::clear),
        "list_item" => |stand, given| Text(blocks::item(list(stand, given, 1), number(given, 0))),
        "list_count" => |stand, given| Number(list(stand, given, 0).len() as f32),
        "list_has" => |stand, given| Flag(blocks::holds(list(stand, given, 0), text(given, 1))),
        "value_at" => |stand, given| Text(stand.cells.lent(stand.me, |me| me.value_at(text(given, 0)))),
        "is_on" => |stand, given| Flag(stand.cells.lent(stand.me, |me| me.is_on(text(given, 0)))),
        "put_value" => |stand, given| {
            stand
                .cells
                .lent(stand.me, |me| me.put_value(text(given, 0), text(given, 1)));
            Nothing
        },
        "heard" => |stand, given| Flag(stand.me.heard(text(given, 0))),
        "speed_z" => |stand, _| Number(stand.me.speed().z),
        "push_deep" => |stand, given| {
            stand.me.push_deep(number(given, 0));
            Nothing
        },
        "body_near" => |stand, given| Number(stand.me.nearest_body(number(given, 0), "") as f32),
        "body_ahead" => |stand, given| Number(stand.me.body_ahead(number(given, 0), "") as f32),
        "pull_ahead" => |stand, given| {
            stand.me.pull_ahead(number(given, 0), number(given, 1));
            Nothing
        },
        "throw_ahead" => |stand, given| {
            stand.me.throw_ahead(number(given, 0), number(given, 1));
            Nothing
        },
        "act_loop" => |stand, given| {
            stand.me.act_over(text(given, 0));
            Nothing
        },
        "list_facts" => |stand, given| {
            let found = stand.me.find_facts(text(given, 1));
            on_list(stand, given, 0, |list| *list = found)
        },
        "way" => |stand, given| {
            let found = stand.me.way(text(given, 1), text(given, 2), text(given, 3));
            on_list(stand, given, 0, |list| *list = found)
        },
        "way_cost" => |stand, given| {
            let [graph, from, to] = [0, 1, 2].map(|place| text(given, place));
            Number(stand.me.way_cost(graph, from, to))
        },
        "next_on_way" => |stand, given| {
            let [graph, from, to] = [0, 1, 2].map(|place| text(given, place));
            Text(stand.me.next_on_way(graph, from, to))
        },
        "reach" => |stand, given| {
            let found = stand.me.reach(text(given, 1), text(given, 2), number(given, 3));
            on_list(stand, given, 0, |list| *list = found)
        },
        "link" => |stand, given| {
            let [graph, from, to] = [0, 1, 2].map(|place| text(given, place));
            stand.me.link(graph, from, to, number(given, 3));
            Nothing
        },
        "unlink" => |stand, given| {
            let [graph, from, to] = [0, 1, 2].map(|place| text(given, place));
            stand.me.unlink(graph, from, to);
            Nothing
        },
        "doing" => |stand, _| Text(stand.me.doing()),
        "smaller" => |_, given| Number(number(given, 0).min(number(given, 1))),
        "larger" => |_, given| Number(number(given, 0).max(number(given, 1))),
        "given" => |stand, given| Number(stand.flow.given(number(given, 0) as usize)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loose::play::MOST;
    use thrust_play_build::blocks::{KINDS, Slot};

    #[test]
    fn every_block_with_code_has_its_work() {
        for kind in KINDS {
            let own = !kind.code.is_empty() && !kind.id.starts_with("lua");
            let known = work(kind.id).is_some() || super::super::play::QUICK.contains(&kind.id);
            assert_eq!(known, own, "{}", kind.id);
            let places = kind.slots.iter().map(|slot| match slot {
                Slot::Color(_) => 3,
                _ => 1,
            });
            assert!(places.sum::<usize>() <= MOST, "{}", kind.id);
        }
    }
}
