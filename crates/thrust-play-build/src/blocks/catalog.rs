#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Events,
    Motion,
    Physics,
    Looks,
    Sound,
    Control,
    Sensing,
    Math,
    Data,
    Rules,
    Own,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Type {
    Number,
    Text,
    Flag,
    List,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Event,
    Action,
    End,
    Wrap(&'static [&'static str]),
    Value(Type),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Number(&'static str),
    Text(&'static str),
    Flag,
    Color(&'static str),
    Pick(&'static [&'static str]),
    Thing(&'static str),
    Message(&'static str),
    Picture,
    Sound,
    Scene,
    Variable,
    List,
    Own(&'static str),
    Inputs,
    Input,
}

#[derive(Debug)]
pub struct Kind {
    pub id: &'static str,
    pub group: Group,
    pub form: Form,
    pub words: &'static str,
    pub slots: &'static [Slot],
    pub code: &'static str,
}

impl Group {
    pub const ALL: [Self; 11] = [
        Self::Events,
        Self::Motion,
        Self::Physics,
        Self::Looks,
        Self::Sound,
        Self::Control,
        Self::Sensing,
        Self::Math,
        Self::Data,
        Self::Rules,
        Self::Own,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Events => "Events",
            Self::Motion => "Motion",
            Self::Physics => "Physics",
            Self::Looks => "Looks",
            Self::Sound => "Sound",
            Self::Control => "Control",
            Self::Sensing => "Sensing",
            Self::Math => "Math",
            Self::Data => "Variables",
            Self::Rules => "Rules",
            Self::Own => "My blocks",
        }
    }
}

impl Slot {
    pub fn usual(self) -> &'static str {
        match self {
            Self::Number(text)
            | Self::Text(text)
            | Self::Color(text)
            | Self::Thing(text)
            | Self::Message(text)
            | Self::Own(text) => text,
            Self::Pick(choices) => choices.first().copied().unwrap_or_default(),
            Self::Flag | Self::Picture | Self::Sound | Self::Scene | Self::Variable | Self::List => "",
            Self::Inputs | Self::Input => "",
        }
    }

    pub fn wants(self) -> Type {
        match self {
            Self::Number(_) => Type::Number,
            Self::Flag => Type::Flag,
            _ => Type::Text,
        }
    }

    pub fn takes_blocks(self) -> bool {
        !matches!(
            self,
            Self::Pick(_)
                | Self::Variable
                | Self::List
                | Self::Own(_)
                | Self::Color(_)
                | Self::Inputs
                | Self::Input
        )
    }
}

pub const KEYS: &[&str] = &[
    "space",
    "up",
    "down",
    "left",
    "right",
    "enter",
    "shift",
    "E",
    "mouse",
    "right mouse",
    "any key",
    "A",
    "B",
    "C",
    "D",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "Middle Mouse",
    "Escape",
    "Tab",
    "Backspace",
    "Left Shift",
    "Right Shift",
    "Left Ctrl",
    "Right Ctrl",
    "Left Alt",
    "Right Alt",
    ",",
    ".",
    "/",
    ";",
    "'",
    "-",
    "=",
    "[",
    "]",
    "`",
    "Page Up",
    "Page Down",
    "Delete",
    "Insert",
    "Home",
    "End",
    "Num Enter",
    "Num +",
    "Num -",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Pause",
    "South",
    "East",
    "West",
    "North",
    "Left Shoulder",
    "Right Shoulder",
    "Left Trigger",
    "Right Trigger",
    "Select",
    "Start",
    "Left Stick",
    "Right Stick",
    "Pad Up",
    "Pad Down",
    "Pad Left",
    "Pad Right",
    "Stick Up",
    "Stick Down",
    "Stick Left",
    "Stick Right",
];
const STROKES: &[&str] = &["pressed", "released", "held down", "not held"];
const STATES: &[&str] = &["held down", "pressed", "released", "not held"];
const CLICKS: &[&str] = &[
    "clicked",
    "clicked with the right button",
    "held down",
    "released",
    "pointed at",
    "left by the mouse",
];
const POINTS: &[&str] = &[
    "pointed at",
    "clicked",
    "clicked with the right button",
    "held down",
    "released",
];
const AXES: &[&str] = &["around y", "around x", "around z"];
const WAYS: &[&str] = &["sideways", "forwards"];
const SIGNS: &[&str] = &["≥", "≤", "≠"];
const FUNCTIONS: &[&str] = &[
    "square root",
    "sine",
    "cosine",
    "round",
    "round down",
    "round up",
    "without sign",
];
const FIGURES: &[&str] = &["square", "circle", "triangle", "rounded square"];
const TUNES: &[&str] = &["volume", "music", "effects"];
const SIDES: &[&str] = &["right", "left"];

use Form::{Action, End, Event, Value, Wrap};
use Group::{Control, Data, Events, Looks, Math, Motion, Own, Physics, Rules, Sensing};
use Slot::{Color, Flag, List, Message, Number, Pick, Picture, Scene, Text, Thing, Variable};

macro_rules! kinds {
    ($($id:literal $group:ident $form:expr, $words:literal, [$($slot:expr),*], $code:literal;)+) => {
        pub const KINDS: &[Kind] = &[$(Kind {
            id: $id,
            group: $group,
            form: $form,
            words: $words,
            slots: &[$($slot),*],
            code: $code,
        }),+];
    };
}

const SOUND: Group = Group::Sound;
const NUMBER: Form = Value(Type::Number);
const WORDS: Form = Value(Type::Text);
const YES: Form = Value(Type::Flag);

kinds! {
    "when_start" Events Event, "when the game starts", [], "me.made";
    "when_key" Events Event, "when key % is %", [Pick(KEYS), Pick(STROKES)], "flow.eager(me.key({0}, {1}), {1})";
    "when_clicked" Events Event, "when I am %", [Pick(CLICKS)], "flow.mouse(me.mouse_on({0}), {0})";
    "when_touch" Events Event, "when I touch %", [Thing("")], "flow.turned(me.touches({0}))";
    "when_apart" Events Event, "when I stop touching %", [Thing("")], "flow.turned(!me.touches({0}))";
    "when_hear" Events Event, "when I hear %", [Message("go")], "me.heard({0})";
    "when_true" Events Event, "when % becomes true", [Flag], "flow.turned({0})";
    "when_step" Events Event, "every step of the game", [], "true";
    "when_copied" Events Event, "when I start as a copy", [], "me.copied";
    "send" Events Action, "tell everyone %", [Message("go")], "me.send({0});";

    "forward" Motion Action, "move % forward", [Number("0.1")], "me.forward({0});";
    "turn_right" Motion Action, "turn right % degrees", [Number("15")], "me.turn({0});";
    "turn_left" Motion Action, "turn left % degrees", [Number("15")], "me.turn(-({0}));";
    "face" Motion Action, "point towards %", [Thing("mouse")], "me.face({0});";
    "set_direction" Motion Action, "point in direction %", [Number("90")], "me.set_direction({0});";
    "turn_around" Motion Action, "turn % degrees %", [Number("15"), Pick(AXES)], "me.rotate({0}, me.axis({1}));";
    "turn_slowly" Motion Action, "turn % degrees % in % seconds", [Number("90"), Pick(AXES), Number("1")], "";
    "spin" Motion Action, "keep turning % degrees a second %", [Number("90"), Pick(AXES)], "me.rotate({0} * me.delta, me.axis({1}));";
    "set_turn" Motion Action, "set my turn % to % degrees", [Pick(AXES), Number("0")], "me.set_rotation({1}, me.axis({0}));";
    "turn_to" Motion Action, "turn to x % y % z %", [Number("0"), Number("0"), Number("0")], "me.rotate_to({0}, {1}, {2});";
    "turn_towards" Motion Action, "turn towards % by at most % degrees", [Thing("mouse"), Number("5")], "me.turn_towards({0}, {1});";
    "look_at" Motion Action, "look at %, also up and down", [Thing("")], "me.look_at({0});";
    "go" Motion Action, "go to x % y %", [Number("0"), Number("0")], "{ let z = me.position().z; me.put([{0}, {1}, z].into()); }";
    "go_to" Motion Action, "go to %", [Thing("mouse")], "me.go_to({0});";
    "glide" Motion Action, "glide % seconds to x % y %", [Number("1"), Number("0"), Number("0")], "";
    "change_x" Motion Action, "change x by %", [Number("0.1")], "me.shift({0}, 0.0, 0.0);";
    "change_y" Motion Action, "change y by %", [Number("0.1")], "me.shift(0.0, {0}, 0.0);";
    "change_z" Motion Action, "change z by %", [Number("0.1")], "me.shift(0.0, 0.0, {0});";
    "set_x" Motion Action, "set x to %", [Number("0")], "me.set_x({0});";
    "set_y" Motion Action, "set y to %", [Number("0")], "me.set_y({0});";
    "set_z" Motion Action, "set z to %", [Number("0")], "me.set_z({0});";
    "walk" Motion Action, "walk with the keys at speed %", [Number("4")], "me.walk({0});";
    "run_jump" Motion Action, "run and jump with the keys, speed % jump %", [Number("5"), Number("8")], "me.run_and_jump({0}, {1});";
    "walk_to" Motion Action, "walk around things to %", [Thing("")], "me.walk_to({0});";
    "stop_walking" Motion Action, "stop walking", [], "me.stop_walking();";
    "arrived" Motion YES, "have I arrived?", [], "me.has_arrived()";
    "follow" Motion Action, "follow % at speed %", [Thing(""), Number("2")], "me.follow({0}, {1});";
    "trail" Motion Action, "drift to % softly, % seconds", [Thing(""), Number("0.2")], "me.trail({0}, {1});";
    "bounce" Motion Action, "bounce off the edge", [], "me.bounce();";
    "stay" Motion Action, "stay on the screen", [], "me.stay_on_screen();";
    "x" Motion NUMBER, "my x", [], "me.position().x";
    "y" Motion NUMBER, "my y", [], "me.position().y";
    "z" Motion NUMBER, "my z", [], "me.position().z";
    "direction" Motion NUMBER, "my direction", [], "me.direction()";

    "turned" Motion NUMBER, "my turn %", [Pick(AXES)], "me.rotation(me.axis({0}))";
    "way_to" Motion NUMBER, "direction to %", [Thing("mouse")], "me.way_to({0})";

    "push" Physics Action, "push me by x % y %", [Number("0"), Number("5")], "me.push({0}, {1});";
    "set_speed" Physics Action, "set my speed to x % y %", [Number("3"), Number("0")], "me.set_speed({0}, {1});";
    "spin_body" Physics Action, "spin my body % degrees a second %", [Number("180"), Pick(AXES)], "me.spin_body({0}, me.axis({1}));";
    "jump" Physics Action, "jump with speed %", [Number("8")], "me.jump({0});";
    "freeze" Physics Action, "stop falling and moving", [], "me.hold_still(true);";
    "release" Physics Action, "fall and move again", [], "me.hold_still(false);";
    "grounded" Physics YES, "am I on the ground?", [], "me.grounded()";
    "speed_x" Physics NUMBER, "my speed x", [], "me.speed().x";
    "speed_y" Physics NUMBER, "my speed y", [], "me.speed().y";

    "say_for" Looks Action, "say % for % seconds", [Text("Hello!"), Number("2")], "me.say({0}, Some({1}));";
    "say" Looks Action, "say %", [Text("Hello!")], "me.say({0}, None);";
    "act" Looks Action, "play the move %", [Text("Walk")], "me.act({0});";
    "act_once" Looks Action, "play the move % once", [Text("Wave")], "me.act_once({0});";
    "act_over" Looks Action, "play the move % on top", [Text("Wave")], "me.act_over_once({0});";
    "acted" Looks YES, "is my move over?", [], "me.has_acted()";
    "write" Looks Action, "write %", [Text("Score: 0")], "me.write({0});";
    "color" Looks Action, "set color to %", [Color("#ff7a30")], "me.color({0});";
    "figure" Looks Action, "become a %", [Pick(FIGURES)], "me.figure({0});";
    "picture" Looks Action, "set picture to %", [Picture], "me.picture({0});";
    "next_frame" Looks Action, "next frame", [], "me.next_frame();";
    "frame" Looks Action, "show frame %", [Number("0")], "me.frame({0});";
    "animate" Looks Action, "play frames % to %, % a second", [Number("0"), Number("3"), Number("8")], "me.animate({0}, {1}, {2});";
    "look_side" Looks Action, "look to the %", [Pick(SIDES)], "me.mirror({0} == \"left\");";
    "grow" Looks Action, "grow by % percent", [Number("10")], "me.grow({0});";
    "set_size" Looks Action, "set size to %", [Number("1")], "me.set_size({0});";
    "show" Looks Action, "show", [], "me.hide(false);";
    "hide" Looks Action, "hide", [], "me.hide(true);";
    "ghost" Looks Action, "see through me % percent", [Number("50")], "me.see_through({0});";
    "layer" Looks Action, "go to layer %", [Number("1")], "me.layer({0});";
    "burst" Looks Action, "burst into % sparks", [Number("30")], "me.burst({0});";
    "sparks" Looks Action, "throw % sparks a second", [Number("30")], "me.sparks({0});";
    "start_track" Looks Action, "start my animation", [], "me.start_track();";
    "stop_track" Looks Action, "stop my animation", [], "me.stop_track();";
    "zoom" Looks Action, "camera: see % units high", [Number("10")], "me.camera_height({0});";
    "shake_camera" Looks Action, "shake the camera by % for % seconds", [Number("0.3"), Number("0.3")], "me.shake_camera({0}, {1});";
    "size" Looks NUMBER, "my size", [], "me.size()";

    "set_value" Looks Action, "set my bar to %", [Number("1")], "me.set_value({0});";
    "value" Looks NUMBER, "my bar", [], "me.value()";
    "words" Looks WORDS, "my text", [], "me.words()";
    "open_menu" Looks Action, "open menu %", [Thing("")], "me.open_menu({0}, true);";
    "close_menu" Looks Action, "close menu %", [Thing("")], "me.open_menu({0}, false);";

    "play_sound" SOUND Action, "play sound %", [Slot::Sound], "me.sound({0});";
    "stop_sound" SOUND Action, "stop my sound", [], "me.quiet();";
    "volume" SOUND Action, "set volume to % percent", [Number("100")], "me.volume({0});";

    "start_film" SOUND Action, "play my film from the start", [], "me.start_film();";
    "stop_film" SOUND Action, "stop my film", [], "me.stop_film();";
    "film_to" SOUND Action, "play my film from % seconds", [Number("0")], "me.film_to({0});";
    "film_time" SOUND NUMBER, "seconds of my film", [], "me.film_time()";

    "tune" SOUND Action, "set the % of the game to % percent", [Pick(TUNES), Number("50")], "me.tune({0}, {1});";

    "wait" Control Action, "wait % seconds", [Number("1")], "";
    "repeat" Control Wrap(&[""]), "repeat % times", [Number("10")], "";
    "forever" Control Wrap(&[""]), "forever", [], "";
    "if" Control Wrap(&[""]), "if %", [Flag], "";
    "if_else" Control Wrap(&["", "else"]), "if %", [Flag], "";
    "wait_until" Control Action, "wait until %", [Flag], "";
    "repeat_until" Control Wrap(&[""]), "repeat until %", [Flag], "";
    "at_once" Control Wrap(&[""]), "at once, % times", [Number("10")], "";
    "stop" Control End, "stop this stack", [], "";
    "copy_me" Control Action, "make a copy of me", [], "me.copy(\"\");";
    "copy" Control Action, "make a copy of %", [Thing("")], "me.copy({0});";
    "make" Control Action, "make the prefab % here", [Text("Spark")], "me.make({0}, None);";
    "make_at" Control Action, "make the prefab % at x % y % z %", [Text("Spark"), Number("0"), Number("0"), Number("0")], "me.make_at({0}, {1}, {2}, {3});";
    "game_speed" Control Action, "let time pass at % percent", [Number("50")], "me.game_speed({0});";
    "shake_pad" Control Action, "shake the gamepad at % percent for % seconds", [Number("50"), Number("0.2")], "me.shake_pad({0}, {1});";
    "remove" Control End, "remove me", [], "";
    "scene" Control Action, "go to scene %", [Scene], "me.scene({0});";
    "load_scene_with" Control Action, "load scene % with % = %", [Scene, Text("door"), Text("left")], "me.load_scene_one({0}, {1}, {2});";
    "restart" Control Action, "start the scene again", [], "me.restart();";

    "save_game" Control Action, "save the game as %", [Text("game")], "me.save_game({0});";
    "load_game" Control Action, "load the game %", [Text("game")], "me.load_game({0});";
    "remember" Control Action, "remember % as %", [Number("1"), Text("best")], "me.remember({1}, {0});";
    "remember_text" Control Action, "remember the text % as %", [Text("Ada"), Text("name")], "me.remember_text({1}, {0});";
    "quit" Control Action, "end the game", [], "me.quit();";

    "touching" Sensing YES, "touching %?", [Thing("edge")], "me.touches({0})";
    "key_down" Sensing YES, "key % is %?", [Pick(KEYS), Pick(STATES)], "me.key({0}, {1})";
    "talking" Sensing YES, "is a talk open?", [], "me.talking()";
    "mouse_on" Sensing YES, "am I %?", [Pick(POINTS)], "me.mouse_on({0})";
    "keys_way" Sensing NUMBER, "walking keys: % from -1 to 1", [Pick(WAYS)], "me.keys_way({0})";
    "distance" Sensing NUMBER, "distance to %", [Thing("mouse")], "me.distance({0})";
    "sees" Sensing YES, "do I see % within % at an angle of %?", [Thing("Player"), Number("8"), Number("360")], "me.sees({0}, {1}, {2})";
    "has_save" Sensing YES, "is there a saved game %?", [Text("game")], "me.has_save({0})";
    "recall" Sensing NUMBER, "remembered %", [Text("best")], "me.recall({0})";
    "recall_text" Sensing WORDS, "remembered text %", [Text("name")], "me.recall_text({0})";
    "scene_data" Sensing WORDS, "what came along as %", [Text("door")], "me.scene_value({0})";
    "thing_ahead" Sensing WORDS, "what is ahead within %", [Number("10")], "me.thing_ahead({0})";
    "free_ahead" Sensing NUMBER, "free way ahead, at most %", [Number("10")], "me.free_ahead({0})";
    "count" Sensing NUMBER, "how many %", [Thing("")], "me.count({0})";
    "mouse_x" Sensing NUMBER, "mouse x", [], "me.mouse().x";
    "mouse_y" Sensing NUMBER, "mouse y", [], "me.mouse().y";
    "time" Sensing NUMBER, "seconds since the start", [], "me.time";
    "delta" Sensing NUMBER, "seconds of one step", [], "me.delta";
    "log" Sensing Action, "note % in the events", [Text("here")], "me.log({0});";

    "add" Math NUMBER, "% + %", [Number("1"), Number("1")], "({0} + {1})";
    "subtract" Math NUMBER, "% - %", [Number("1"), Number("1")], "({0} - {1})";
    "multiply" Math NUMBER, "% × %", [Number("2"), Number("2")], "({0} * {1})";
    "divide" Math NUMBER, "% ÷ %", [Number("4"), Number("2")], "blocks::divide({0}, {1})";
    "remainder" Math NUMBER, "remainder of % ÷ %", [Number("7"), Number("3")], "blocks::remainder({0}, {1})";
    "limit" Math NUMBER, "% kept between % and %", [Number("7"), Number("0"), Number("5")], "blocks::limit({0}, {1}, {2})";
    "mix" Math NUMBER, "between % and %, share %", [Number("0"), Number("10"), Number("0.5")], "blocks::mix({0}, {1}, {2})";
    "closer" Math NUMBER, "from % closer to % by %", [Number("0"), Number("10"), Number("1")], "blocks::closer({0}, {1}, {2})";
    "random" Math NUMBER, "random % to %", [Number("1"), Number("6")], "me.random({0}, {1})";
    "function" Math NUMBER, "% of %", [Pick(FUNCTIONS), Number("9")], "";
    "less" Math YES, "% < %", [Number("1"), Number("2")], "({0} < {1})";
    "same" Math YES, "% = %", [Text("1"), Text("1")], "(*{0} == *{1})";
    "more" Math YES, "% > %", [Number("2"), Number("1")], "({0} > {1})";
    "compare" Math YES, "% % %", [Number("1"), Pick(SIGNS), Number("2")], "blocks::compare({0}, {1}, {2})";
    "within" Math YES, "% is between % and %", [Number("5"), Number("1"), Number("10")], "blocks::within({0}, {1}, {2})";
    "and" Math YES, "% and %", [Flag, Flag], "({0} && {1})";
    "or" Math YES, "% or %", [Flag, Flag], "({0} || {1})";
    "either" Math YES, "either % or %, not both", [Flag, Flag], "({0} != {1})";
    "not" Math YES, "not %", [Flag], "!{0}";
    "join" Math WORDS, "join % %", [Text("Score: "), Text("1")], "[{0}, {1}].concat()";
    "letters" Math NUMBER, "letters in %", [Text("hello")], "blocks::letters({0})";
    "letter" Math WORDS, "letter % of %", [Number("1"), Text("hello")], "blocks::letter({0}, {1})";

    "set" Data Action, "set % to %", [Variable, Text("0")], "";
    "change" Data Action, "change % by %", [Variable, Number("1")], "";
    "variable" Data WORDS, "%", [Variable], "";
    "list_add" Data Action, "add % to %", [Text("thing"), List], "blocks::add(&mut {1}, {0});";
    "list_remove" Data Action, "remove number % of %", [Number("1"), List], "blocks::remove(&mut {1}, {0});";
    "list_replace" Data Action, "replace number % of % with %", [Number("1"), List, Text("thing")], "blocks::replace(&mut {1}, {0}, {2});";
    "list_clear" Data Action, "empty %", [List], "{0}.clear();";
    "list_item" Data WORDS, "number % of %", [Number("1"), List], "blocks::item(&{1}, {0})";
    "list_count" Data NUMBER, "how long is %", [List], "({0}.len() as f32)";
    "list_has" Data YES, "% has %?", [List, Text("thing")], "blocks::holds(&{0}, {1})";

    "is_true" Rules YES, "is it true: %?", [Text("can_open(me, red_door)")], "me.is_true({0})";
    "know" Rules Action, "from now on it is true: %", [Text("has_key(me, red_key)")], "me.know({0});";
    "forget" Rules Action, "it is no longer true: %", [Text("has_key(me, red_key)")], "me.forget({0});";
    "change_fact" Rules Action, "change the last value: %", [Text("stage(quest, 2)")], "me.change_fact({0});";
    "find_fact" Rules WORDS, "who fits: %", [Text("can_open(Who, red_door)")], "me.find_fact({0})";
    "nearest_fact" Rules WORDS, "the nearest that fits: %", [Text("wants(me, What)")], "me.nearest_fact({0})";
    "count_facts" Rules NUMBER, "how many fit: %", [Text("can_open(Who, red_door)")], "me.count_facts({0})";
    "why" Rules WORDS, "why is it true: %", [Text("can_open(me, red_door)")], "me.why({0})";

    "think" Rules Action, "think like %", [Text("guard")], "me.think({0});";
    "is_doing" Rules YES, "am I doing %?", [Text("flee")], "me.is_doing({0})";
    "deed_word" Rules WORDS, "word % of what I do", [Number("1")], "me.deed_word({0})";
    "deed_done" Rules Action, "what I do is done", [], "me.end_deed(true);";
    "deed_failed" Rules Action, "what I do has failed", [], "me.end_deed(false);";
    "grow_map" Looks Action, "map like % with % columns, % rows, number %", [Thing(""), Number("32"), Number("18"), Number("1")], "me.grow_map({0}, {1}, {2}, {3});";
    "value_at" Sensing WORDS, "value of %", [Text("Bar.value")], "blocks::lent(self, all, me, |me| me.value_at({0}))";
    "is_on" Sensing YES, "is % on?", [Text("Music.Toggle.on")], "blocks::lent(self, all, me, |me| me.is_on({0}))";
    "put_value" Looks Action, "change % to %", [Text("Bar.value"), Text("1")], "blocks::lent(self, all, me, |me| me.put_value({0}, {1}));";
    "heard" Sensing YES, "did I just hear %?", [Message("go")], "me.heard({0})";
    "speed_z" Physics NUMBER, "my speed z", [], "me.speed().z";
    "push_deep" Physics Action, "push me by z %", [Number("5")], "me.push_deep({0});";
    "body_near" Physics NUMBER, "number of the nearest loose thing within %", [Number("3")], "(me.nearest_body({0}, \"\") as f32)";
    "body_ahead" Physics NUMBER, "number of the loose thing ahead within %", [Number("3")], "(me.body_ahead({0}, \"\") as f32)";
    "pull_ahead" Physics Action, "hold thing number % in front of me, % away", [Number("0"), Number("2")], "me.pull_ahead({0}, {1});";
    "throw_ahead" Physics Action, "throw thing number % forward with speed %", [Number("0"), Number("10")], "me.throw_ahead({0}, {1});";
    "act_loop" Looks Action, "keep playing the move % on top", [Text("Wave")], "me.act_over({0});";
    "list_facts" Rules Action, "fill % with all who fit %", [List, Text("can_open(Who, red_door)")], "{0} = me.find_facts({1});";
    "way" Rules Action, "fill % with the way in % from % to %", [List, Text("road"), Text("me"), Text("castle")], "{0} = me.way({1}, {2}, {3});";
    "way_cost" Rules NUMBER, "cost of the way in % from % to %", [Text("road"), Text("me"), Text("castle")], "me.way_cost({0}, {1}, {2})";
    "next_on_way" Rules WORDS, "next place in % from % to %", [Text("road"), Text("me"), Text("castle")], "me.next_on_way({0}, {1}, {2})";
    "reach" Rules Action, "fill % with all that % reaches from % for at most %", [List, Text("road"), Text("me"), Number("10")], "{0} = me.reach({1}, {2}, {3});";
    "link" Rules Action, "link in % from % to % with cost %", [Text("path"), Text("me"), Text("castle"), Number("1")], "me.link({0}, {1}, {2}, {3});";
    "unlink" Rules Action, "unlink in % from % to %", [Text("path"), Text("me"), Text("castle")], "me.unlink({0}, {1}, {2});";
    "doing" Rules WORDS, "what I am doing", [], "me.doing()";
    "smaller" Math NUMBER, "the smaller of % and %", [Number("1"), Number("2")], "f32::min({0}, {1})";
    "larger" Math NUMBER, "the larger of % and %", [Number("1"), Number("2")], "f32::max({0}, {1})";
    "tell" Looks Action, "tell % and wait until it is read", [Text("Hello!")], "";
    "ask_two" Looks Wrap(&["", "the second answer"]), "let the player choose: % or %", [Text("Yes."), Text("No.")], "";
    "ask_three" Looks Wrap(&["", "the second answer", "the third answer"]), "let the player choose: % or % or %", [Text("Yes."), Text("No."), Text("Goodbye.")], "";

    "define" Own Event, "my block % with %", [Slot::Own("dance"), Slot::Inputs], "";
    "do" Own Action, "do %", [Slot::Own("dance")], "";
    "given" Own NUMBER, "%", [Slot::Input], "flow.given({0})";
    "lua" Own Action, "Lua: %", [Text("")], "";
    "lua_number" Own NUMBER, "Lua number %", [Text("0")], "0.0f32";
    "lua_text" Own WORDS, "Lua text %", [Text("\"\"")], "String::new()";
    "lua_flag" Own YES, "Lua yes or no %", [Text("true")], "false";
    "lua_file" Own Event, "Lua for the whole script: %", [Text("")], "";
    "back" Own End, "finish my block", [], "";
}

pub fn find(id: &str) -> Option<&'static Kind> {
    let known = KINDS.iter().find(|kind| kind.id == id);
    known.or_else(|| super::packs::find(id))
}

pub fn all() -> impl Iterator<Item = &'static Kind> {
    let packs = super::packs::known().into_iter().map(|pack| &pack.kind);
    KINDS.iter().chain(packs)
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn blocks_saved_before_they_got_more_choices_do_what_they_did() {
        let old = |id: &str, given: &[&str]| {
            let mut block = super::super::Block::new(find(id).expect("a known block"));
            for (slot, text) in block.slots.iter_mut().zip(given) {
                *slot = super::super::Fill::Plain((*text).into());
            }
            block
                .slots
                .iter()
                .map(|slot| format!("{slot:?}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert!(old("when_key", &["up"]).ends_with("Plain(\"pressed\")"));
        assert!(old("key_down", &["up"]).ends_with("Plain(\"held down\")"));
        assert!(old("when_clicked", &[]).ends_with("Plain(\"clicked\")"));
    }

    #[test]
    fn every_block_has_a_place_for_every_slot() {
        for (index, kind) in KINDS.iter().enumerate() {
            assert_eq!(kind.words.matches('%').count(), kind.slots.len(), "{}", kind.id);
            assert!(
                KINDS[..index].iter().all(|known| known.id != kind.id),
                "{}",
                kind.id
            );
            for slot in kind.code.split('{').skip(1) {
                let Some(number) = slot.split('}').next().and_then(|text| text.parse::<usize>().ok()) else {
                    continue;
                };
                assert!(number < kind.slots.len(), "{}", kind.id);
            }
        }
        for group in Group::ALL {
            assert!(KINDS.iter().any(|kind| kind.group == group));
        }
    }
}
