use crate::script::tree::{Do, Stat};
use crate::script::tree::{Expr, Key, What, read, read_expr};
use std::sync::LazyLock;

pub struct Saying {
    pub id: &'static str,
    pub lua: &'static str,
    pub fixed: &'static [(usize, &'static str)],
}

pub enum Form {
    Value(Expr),
    Action(Stat),
}

macro_rules! sayings {
    ($($id:literal $lua:literal $([$($place:literal = $text:literal),+])?;)+) => {
        pub const SAYINGS: &[Saying] = &[$(Saying {
            id: $id,
            lua: $lua,
            fixed: &[$($(($place, $text)),+)?],
        }),+];
    };
}

sayings! {
    "send" "self:send({0})";
    "forward" "self:forward({0})";
    "turn_left" "self:turn(-{0})";
    "turn_right" "self:turn({0})";
    "face" "self:face({0})";
    "set_direction" "self.direction = {0}";
    "spin" "self:rotate({0} * self.delta, {1})";
    "turn_around" "self:rotate({0}, {1})";
    "turn_slowly" "self:turn_slowly({0}, {1}, {2})";
    "set_turn" "self:set_turn({0}, {1})";
    "turn_to" "self:turn_all({0}, {1}, {2})";
    "turn_towards" "self:turn_towards({0}, {1})";
    "look_at" "self:look_at({0})";
    "go" "self:put({0}, {1}, self.z)";
    "go_to" "self:put({0})";
    "glide" "self:glide({0}, {1}, {2})";
    "change_x" "self:move({0}, 0, 0)";
    "change_x" "self.x = self.x + {0}";
    "change_y" "self:move(0, {0}, 0)";
    "change_y" "self.y = self.y + {0}";
    "change_z" "self:move(0, 0, {0})";
    "change_z" "self.z = self.z + {0}";
    "set_x" "self.x = {0}";
    "set_y" "self.y = {0}";
    "set_z" "self.z = {0}";
    "walk" "self:walk({0})";
    "run_jump" "self:run_and_jump({0}, {1})";
    "walk_to" "self:walk_to({0})";
    "stop_walking" "self:stop_walking()";
    "arrived" "self:has_arrived()";
    "follow" "self:follow({0}, {1})";
    "trail" "self:trail({0}, {1})";
    "bounce" "self:bounce()";
    "stay" "self:stay_on_screen()";
    "x" "self.x";
    "y" "self.y";
    "z" "self.z";
    "x" "self:position().x";
    "y" "self:position().y";
    "z" "self:position().z";
    "direction" "self.direction";
    "turned" "self:rotation_of({0})";
    "way_to" "self:way_to({0})";
    "push" "self:push({0}, {1})";
    "set_speed" "self:set_velocity({0}, {1})";
    "spin_body" "self:spin_body({0}, {1})";
    "jump" "self:jump_up({0})";
    "freeze" "self:hold_still(true)";
    "freeze" "self:hold_still()";
    "release" "self:hold_still(false)";
    "grounded" "self:grounded()";
    "speed_x" "self:velocity().x";
    "speed_y" "self:velocity().y";
    "say" "self:say({0})";
    "talking" "self:talking()";
    "act" "self:act({0})";
    "act_once" "self:act_once({0})";
    "act_over" "self:act_over_once({0})";
    "acted" "self:has_acted()";
    "write" "self:write({0})";
    "write" "self.words = {0}";
    "figure" "self:set_figure({0})";
    "picture" "self:set_picture({0})";
    "next_frame" "self:next_frame()";
    "frame" "self:set_frame({0})";
    "animate" "self:animate({0}, {1}, {2})";
    "look_side" "self:mirror(false)" [0 = "right"];
    "look_side" "self:mirror(true)" [0 = "left"];
    "look_side" "self:mirror()" [0 = "left"];
    "grow" "self:grow({0})";
    "set_size" "self.size = {0}";
    "show" "self:show()";
    "hide" "self:hide()";
    "ghost" "self:see_through({0})";
    "layer" "self:set_layer({0})";
    "burst" "self:burst({0})";
    "sparks" "self:set_sparks({0})";
    "start_track" "self:start_track()";
    "stop_track" "self:stop_track()";
    "zoom" "self:camera_height({0})";
    "size" "self.size";
    "set_value" "self.value = {0}";
    "value" "self.value";
    "words" "self.words";
    "open_menu" "self:open_menu({0})";
    "close_menu" "self:close_menu({0})";
    "play_sound" "self:play_sound({0})";
    "stop_sound" "self:stop_sounds()";
    "volume" "self:set_volume({0})";
    "start_film" "self:start_film()";
    "film_to" "self:start_film({0})";
    "stop_film" "self:stop_film()";
    "film_time" "self:film_time()";
    "tune" "self:tune({0}, {1})";
    "wait" "wait({0})";
    "copy_me" "self:copy()";
    "make" "self:make({0})";
    "make_at" "self:make({0}, {1}, {2}, {3})";
    "game_speed" "self:game_speed({0})";
    "shake_pad" "self:shake_pad({0}, {1})";
    "shake_camera" "self:shake_camera({0}, {1})";
    "remember_text" "self:remember_text({1}, {0})";
    "recall_text" "self:recall_text({0})";
    "thing_ahead" "self:thing_ahead({0})";
    "free_ahead" "self:free_ahead({0})";
    "copy" "self:copy({0})";
    "scene" "self:load_scene({0})";
    "scene" "self:go_to_scene({0})";
    "load_scene_with" "self:load_scene({0}, blocks.pair({1}, {2}))";
    "scene_data" "tostring(self:scene_data()[{0}] or \"\")";
    "restart" "self:restart()";
    "save_game" "self:save_game({0})";
    "load_game" "self:load_game({0})";
    "remember" "self:remember({1}, {0})";
    "quit" "self:quit()";
    "touching" "self:touches({0})";
    "key_down" "self:holds({0})" [1 = "held down"];
    "key_down" "self:pressed({0})" [1 = "pressed"];
    "key_down" "self:released({0})" [1 = "released"];
    "key_down" "not self:holds({0})" [1 = "not held"];
    "mouse_on" "self:clicked()" [0 = "clicked"];
    "mouse_on" "self:mouse_on({0})";
    "keys_way" "self:keys_way({0})";
    "keys_way" "self:steer().x" [0 = "sideways"];
    "keys_way" "-self:steer().z" [0 = "forwards"];
    "distance" "self:distance_to({0})";
    "sees" "self:sees({0}, {1}, {2})";
    "has_save" "self:has_save({0})";
    "recall" "self:recall({0})";
    "count" "self:count_of({0})";
    "mouse_x" "self:mouse_at().x";
    "mouse_y" "self:mouse_at().y";
    "is_true" "self:is_true({0})";
    "know" "self:know({0})";
    "forget" "self:forget({0})";
    "change_fact" "self:change_fact({0})";
    "find_fact" "self:find_fact({0})";
    "nearest_fact" "self:nearest_fact({0})";
    "count_facts" "self:count_facts({0})";
    "why" "self:why({0})";
    "think" "self:think({0})";
    "is_doing" "self:is_doing({0})";
    "deed_word" "self:deed_word({0})";
    "deed_done" "self:deed_done()";
    "deed_failed" "self:deed_failed()";
    "grow_map" "self:grow_map({0}, {1}, {2}, {3})";
    "value_at" "self:get({0})";
    "is_on" "self:is_on({0})";
    "put_value" "self:set({0}, {1})";
    "heard" "self:heard({0})";
    "speed_z" "self:velocity().z";
    "push_deep" "self:push(0, 0, {0})";
    "body_near" "self:nearest_body({0})";
    "body_ahead" "self:body_ahead({0})";
    "pull_ahead" "self:pull_ahead({0}, {1})";
    "throw_ahead" "self:throw_ahead({0}, {1})";
    "act_loop" "self:act_over({0})";
    "list_facts" "{0} = self:find_facts({1})";
    "way" "{0} = self:way({1}, {2}, {3})";
    "way_cost" "self:way_cost({0}, {1}, {2})";
    "next_on_way" "self:next_on_way({0}, {1}, {2})";
    "reach" "{0} = self:reach({1}, {2}, {3})";
    "link" "self:link({0}, {1}, {2}, {3})";
    "unlink" "self:unlink({0}, {1}, {2})";
    "doing" "self:doing()";
    "smaller" "math.min({0}, {1})";
    "larger" "math.max({0}, {1})";
    "time" "self.time";
    "delta" "self.delta";
    "log" "print({0})";
    "function" "blocks.round({1})" [0 = "round"];
    "function" "math.floor({1} + 0.5)" [0 = "round"];
    "function" "math.floor({1})" [0 = "round down"];
    "function" "math.ceil({1})" [0 = "round up"];
    "function" "math.abs({1})" [0 = "without sign"];
    "function" "math.sin(math.rad({1}))" [0 = "sine"];
    "function" "math.cos(math.rad({1}))" [0 = "cosine"];
    "function" "math.sqrt(math.max({1}, 0))" [0 = "square root"];
    "function" "math.sqrt({1})" [0 = "square root"];
    "compare" "math.abs({0} - {2}) > 1e-6" [1 = "≠"];
    "compare" "{0} >= {2}" [1 = "≥"];
    "compare" "{0} <= {2}" [1 = "≤"];
    "compare" "{0} ~= {2}" [1 = "≠"];
    "add" "{0} + {1}";
    "subtract" "{0} - {1}";
    "multiply" "{0} * {1}";
    "divide" "blocks.divide({0}, {1})";
    "divide" "{0} / {1}";
    "limit" "blocks.limit({0}, {1}, {2})";
    "mix" "blocks.mix({0}, {1}, {2})";
    "closer" "blocks.closer({0}, {1}, {2})";
    "remainder" "blocks.remainder({0}, {1})";
    "remainder" "{0} % {1}";
    "random" "math.random({0}, {1})";
    "random" "self:random({0}, {1})";
    "random" "math.random({1})" [0 = "1"];
    "less" "{0} < {1}";
    "more" "{0} > {1}";
    "same" "blocks.same({0}, {1})";
    "same" "{0} == {1}";
    "within" "blocks.within({0}, {1}, {2})";
    "and" "{0} and {1}";
    "or" "{0} or {1}";
    "either" "{0} ~= {1}";
    "not" "not {0}";
    "join" "{0} .. {1}";
    "letters" "utf8.len({0})";
    "letter" "blocks.letter({0}, {1})";
    "list_add" "table.insert({1}, {0})";
    "list_remove" "blocks.remove({1}, {0})";
    "list_replace" "blocks.replace({1}, {0}, {2})";
    "list_clear" "{0} = {}";
    "list_item" "blocks.item({1}, {0})";
    "list_item" "{1}[{0}]";
    "list_count" "#{0}";
    "list_has" "blocks.has({0}, {1})";
}

fn holed(lua: &str) -> String {
    let mut text = lua.to_owned();
    for place in 0..4 {
        text = text.replace(&format!("{{{place}}}"), &format!("__{place}"));
    }
    text
}

pub static FORMS: LazyLock<Vec<(usize, Form)>> = LazyLock::new(|| {
    let forms = SAYINGS.iter().enumerate().filter_map(|(index, saying)| {
        let text = holed(saying.lua);
        if let Ok(expr) = read_expr(&text)
            && !text.starts_with("print")
            && !is_action(saying.id)
        {
            return Some((index, Form::Value(expr)));
        }
        let stat = read(&text).ok()?.list.pop()?;
        Some((index, Form::Action(stat)))
    });
    forms.collect()
});

fn is_action(id: &str) -> bool {
    super::find(id).is_some_and(|kind| !matches!(kind.form, super::Form::Value(_)))
}

pub type Holes<'e> = [Option<&'e Expr>; 4];

fn hole(own: &Expr) -> Option<usize> {
    match &own.what {
        What::Name(name) => name.strip_prefix("__")?.parse().ok(),
        _ => None,
    }
}

fn all<'e>(form: &[Expr], own: &'e [Expr], holes: &mut Holes<'e>) -> bool {
    form.len() == own.len() && form.iter().zip(own).all(|(form, own)| fits(form, own, holes))
}

pub fn fits<'e>(form: &Expr, own: &'e Expr, holes: &mut Holes<'e>) -> bool {
    if let Some(place) = hole(form) {
        holes[place] = Some(own);
        return true;
    }
    if let What::Inner(inner) = &own.what {
        return fits(form, inner, holes);
    }
    match (&form.what, &own.what) {
        (What::Table(form), What::Table(own)) => form.is_empty() && own.is_empty(),
        (What::Index(form, key), What::Index(own, name)) => fits(form, own, holes) && fits(key, name, holes),
        (What::Call(form, given), What::Call(own, more)) => fits(form, own, holes) && all(given, more, holes),
        (What::Method(form, name, given), What::Method(own, other, more)) => {
            name == other && fits(form, own, holes) && all(given, more, holes)
        }
        (What::Two(sign, a, b), What::Two(other, c, d)) => {
            sign == other && fits(a, c, holes) && fits(b, d, holes)
        }
        (What::One(sign, form), What::One(other, own)) => sign == other && fits(form, own, holes),
        (What::Number(form), What::Number(own)) => form.parse::<f64>().ok() == own.parse::<f64>().ok(),
        (form, own) => form == own,
    }
}

pub fn fits_stat<'e>(form: &Stat, own: &'e Stat, holes: &mut Holes<'e>) -> bool {
    match (&form.what, &own.what) {
        (Do::Call(form), Do::Call(own)) => fits(form, own, holes),
        (Do::Set(form, value), Do::Set(own, given)) => all(form, own, holes) && all(value, given, holes),
        _ => false,
    }
}

pub fn said(own: &Expr) -> Option<f64> {
    match &own.what {
        What::Number(text) => match text.strip_prefix("0x").or(text.strip_prefix("0X")) {
            Some(code) => i64::from_str_radix(code, 16).ok().map(|value| value as f64),
            None => text.parse().ok(),
        },
        What::One("-", inner) => said(inner).map(|value| -value),
        What::Inner(inner) => said(inner),
        _ => None,
    }
}

pub fn texts(own: &Expr) -> Option<Vec<&str>> {
    let What::Table(fields) = &own.what else {
        return None;
    };
    let text = |(key, value): &'_ (Key, Expr)| match (key, &value.what) {
        (Key::Next, What::Text(_)) => Some(()),
        _ => None,
    };
    fields.iter().try_for_each(text)?;
    Some(
        fields
            .iter()
            .filter_map(|(_, value)| match &value.what {
                What::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::blocks::{Form as Shape, KINDS, find};

    #[test]
    fn every_block_can_be_said_in_lua() {
        assert_eq!(FORMS.len(), SAYINGS.len());
        for saying in SAYINGS {
            assert!(find(saying.id).is_some(), "{}", saying.id);
        }
        let own = [
            "say_for",
            "tell",
            "ask_two",
            "ask_three",
            "color",
            "repeat",
            "forever",
            "if",
            "if_else",
            "wait_until",
            "repeat_until",
            "at_once",
            "stop",
            "remove",
            "set",
            "change",
            "variable",
            "do",
            "given",
            "back",
            "lua",
            "lua_number",
            "lua_text",
            "lua_flag",
        ];
        for kind in KINDS.iter().filter(|kind| kind.form != Shape::Event) {
            let known = SAYINGS.iter().any(|saying| saying.id == kind.id);
            assert!(known != own.contains(&kind.id), "{}", kind.id);
        }
    }

    #[test]
    fn blocks_say_everything_that_the_script_language_can() {
        const OTHERWISE: &[&str] = &[
            "ask",
            "tell",
            "paint",
            "print",
            "wait_until",
            "round",
            "sin",
            "cos",
            "asin",
            "atan2",
            "sqrt",
            "number",
            "text",
            "length",
        ];
        const ONLY_IN_TEXT: &[&str] = &[
            "vec",
            "thing",
            "nearest",
            "all",
            "body_position",
            "from_own",
            "into_own",
            "pull_body",
            "throw_body",
            "pick",
            "to_json",
            "from_json",
        ];
        let said = |name: &str| {
            let call = format!("{name}(");
            SAYINGS.iter().any(|saying| {
                saying.lua.match_indices(&call).any(|(at, _)| {
                    !saying.lua[..at].ends_with(|letter: char| letter.is_alphanumeric() || letter == '_')
                })
            })
        };
        let commands = crate::script::thrust::known::commands();
        let missing: Vec<_> = commands
            .filter(|command| !said(command.lua))
            .filter(|command| !OTHERWISE.contains(&command.name) && !ONLY_IN_TEXT.contains(&command.name))
            .map(|command| command.name)
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
