use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Any,
    Nothing,
    Number,
    Flag,
    Text,
    List,
    Things,
    Vector,
    Thing,
    Record,
}

impl Kind {
    pub fn called(self) -> &'static str {
        match self {
            Self::Any => "a value",
            Self::Nothing => "nothing",
            Self::Number => "a number",
            Self::Flag => "true or false",
            Self::Text => "a text",
            Self::List | Self::Things => "a list",
            Self::Vector => "vec(x, y, z)",
            Self::Thing => "a thing",
            Self::Record => "a record",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    Number,
    Flag,
    Text,
    Who,
    Any,
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub name: &'static str,
    pub wants: Wants,
    pub needed: bool,
}

#[derive(Debug)]
pub struct Command {
    pub name: &'static str,
    pub lua: &'static str,
    pub inputs: Vec<Input>,
    pub gives: Kind,
}

impl Command {
    pub fn shown(&self) -> String {
        let inputs = self.inputs.iter().map(|input| {
            let more = if input.needed { "" } else { "?" };
            format!("{}{more}", input.name)
        });
        let inputs: Vec<_> = inputs.collect();
        format!("{}({})", self.name, inputs.join(", "))
    }
}

const ACTIONS: &str = "
move x y z?
put x:any y? z?
go_to who:who = put
forward steps
turn degrees
face who:who
follow who:who speed
walk_to who:who
stop_walking
has_arrived > flag
trail who:who softness?
walk speed
steer > vector
run_and_jump speed jump
push x y z?
set_velocity x y z?
velocity > vector
position > vector
jump_up speed
hold_still still:flag?
bounce
stay_on_screen
grounded > flag
paint red green blue
see_through percent
grow percent
hide
show
set_picture file:text
set_figure name:text
set_frame frame
next_frame
animate first last pace
mirror on:flag?
set_layer layer
set_sparks rate
burst count
write text:text
say text:text seconds?
tell words:text who:text? seconds? until:flag?
ask choices:any > text
talking > flag
play_sound file:text?
stop_sounds
set_volume percent
act clip:text
act_once clip:text
act_over clip:text?
act_over_once clip:text
has_acted > flag
start_track
stop_track
start_film seconds?
stop_film
film_time > number
send message:text with:any? to:who?
random low high > number
load_scene name:text with:any?
go_to_scene name:text with:any?
scene_data > record
restart
copy who:who?
remove
camera_height height
touches who:who > flag
distance_to who:who > number
sees who:who reach? angle? > flag
count_of name:who > number
mouse_at > vector
clicked > flag
holds key:text > flag
pressed key:text > flag
released key:text > flag
mouse_on what:text > flag
keys_way side:text > number
heard message:text > flag
rotate degrees axis:text
set_turn axis:text degrees
turn_all x y z
rotation_of axis:text > number
look_at who:who
turn_towards who:who degrees
way_to who:who > number
spin_body degrees axis:text
glide seconds x y
turn_slowly degrees axis:text seconds
open_menu name:text
close_menu name:text
tune what:text percent
save_game name:text
load_game name:text
has_save name:text > flag
remember name:text number
recall name:text > number
quit
nearest_body reach but:who? > number
body_ahead reach but:who? > number
body_position id > vector
pull_body id to:any strength? > flag
throw_body id way:any > flag
pull_ahead id away > flag
throw_ahead id speed > flag
from_own x:any y? z? > vector
into_own x:any y? z? > vector
think mind:text
doing > text
is_doing deed:text > flag
deed_word place > text
deed_done
deed_failed
grow_map sample:text columns rows number
way graph:text from:who to:who > list
way_cost graph:text from:who to:who > number
next_on_way graph:text from:who to:who > text
reach graph:text from:who cost > list
link graph:text from:who to:who cost?
unlink graph:text from:who to:who
make prefab:text x? y? z?
thing_ahead reach > text
free_ahead reach > number
shake_camera strength seconds?
shake_pad percent seconds?
game_speed percent
remember_text name:text words:text
recall_text name:text > text
get path:text > any
is_on path:text > flag
set path:text value:any
";

const FACTS: &str = "
known fact:any > flag = is_true
know fact:any = know
forget fact:any = forget
change_fact fact:any = change_fact
find_fact fact:any > text = find_fact
find_facts fact:any > list = find_facts
nearest_fact fact:any > text = nearest_fact
count_facts fact:any > number = count_facts
why fact:any > text = why
";

const TOOLS: &str = "
thing name:who > thing = kit.thing
nearest name:who > thing = kit.nearest
all name:who > things = kit.all
vec x y z? > vector = vec
print value:any = kit.print
length of:any > number = kit.length
text of:any > text = kit.text
number of:any > number = kit.number
round value > number = kit.round
floor value > number = math.floor
ceil value > number = math.ceil
abs value > number = math.abs
sqrt value > number = kit.sqrt
min one other > number = math.min
max one other > number = math.max
limit value low high > number = blocks.limit
mix one other share > number = blocks.mix
closer now goal step > number = blocks.closer
pick list:any > any = blocks.pick
to_json value:any > text = blocks.to_json
from_json words:text > any = blocks.from_json
sin degrees > number = kit.sin
cos degrees > number = kit.cos
asin share > number = kit.asin
atan2 up along > number = kit.atan2
";

const TIMES: &str = "
wait seconds?
wait_until ready:any
";

const METHODS: &str = "
add item:any
remove item:any?
remove_at place
clear
length > number
distance to:any > number
unit > vector
";

pub const PROPERTIES: [(&str, Kind, bool); 11] = [
    ("x", Kind::Number, true),
    ("y", Kind::Number, true),
    ("z", Kind::Number, true),
    ("direction", Kind::Number, true),
    ("size", Kind::Number, true),
    ("words", Kind::Text, true),
    ("value", Kind::Number, true),
    ("name", Kind::Text, false),
    ("time", Kind::Number, false),
    ("delta", Kind::Number, false),
    ("flat", Kind::Flag, false),
];

pub const LATER: [&str; 57] = [
    "asin",
    "atan2",
    "is_on",
    "pull_ahead",
    "throw_ahead",
    "set_turn",
    "turn_all",
    "rotation_of",
    "way_to",
    "spin_body",
    "mouse_on",
    "keys_way",
    "glide",
    "turn_slowly",
    "know",
    "forget",
    "change_fact",
    "is_true",
    "find_fact",
    "find_facts",
    "nearest_fact",
    "count_facts",
    "why",
    "think",
    "doing",
    "is_doing",
    "deed_word",
    "deed_done",
    "deed_failed",
    "grow_map",
    "way",
    "way_cost",
    "next_on_way",
    "reach",
    "link",
    "unlink",
    "sees",
    "tell",
    "ask",
    "talking",
    "known",
    "make",
    "thing_ahead",
    "free_ahead",
    "shake_camera",
    "shake_pad",
    "game_speed",
    "remember_text",
    "recall_text",
    "load_scene",
    "scene_data",
    "limit",
    "mix",
    "closer",
    "pick",
    "to_json",
    "from_json",
];

pub const PAUSES: [&str; 6] = ["wait", "wait_until", "glide", "turn_slowly", "tell", "ask"];

pub const MOUSE: [&str; 6] = [
    "clicked",
    "pointed at",
    "held down",
    "released",
    "clicked with the right button",
    "left by the mouse",
];
pub const KEYS: [&str; 4] = ["pressed", "held down", "released", "not held"];

pub const EVENTS: [&str; 10] = [
    "changes", "start", "copied", "touch", "apart", "key", "click", "mouse", "hear", "step",
];

pub const TAKEN: [&str; 40] = [
    "as", "async", "await", "box", "const", "continue", "crate", "dyn", "enum", "extern", "fn", "gen",
    "impl", "let", "loop", "match", "memory", "mod", "move", "mut", "pub", "ref", "self", "static", "struct",
    "super", "trait", "try", "type", "typeof", "unsafe", "unsized", "use", "virtual", "where", "yield",
    "macro", "priv", "abstract", "override",
];

fn kind(word: &str) -> Kind {
    match word {
        "number" => Kind::Number,
        "flag" => Kind::Flag,
        "text" => Kind::Text,
        "list" => Kind::List,
        "things" => Kind::Things,
        "vector" => Kind::Vector,
        "thing" => Kind::Thing,
        "any" => Kind::Any,
        "record" => Kind::Record,
        _ => Kind::Nothing,
    }
}

fn input(word: &'static str) -> Input {
    let bare = word.trim_end_matches('?');
    let (name, wants) = bare.split_once(':').unwrap_or((bare, "number"));
    Input {
        name,
        wants: match wants {
            "flag" => Wants::Flag,
            "text" => Wants::Text,
            "who" => Wants::Who,
            "any" => Wants::Any,
            _ => Wants::Number,
        },
        needed: bare == word,
    }
}

fn read(lines: &'static str) -> BTreeMap<&'static str, Command> {
    let lines = lines.lines().filter(|line| !line.is_empty());
    let commands = lines.map(|line| {
        let (line, lua) = line.split_once(" = ").unwrap_or((line, ""));
        let (line, gives) = line.split_once(" > ").unwrap_or((line, ""));
        let mut words = line.split(' ');
        let name = words.next().unwrap_or_default();
        let command = Command {
            name,
            lua: if lua.is_empty() { name } else { lua },
            inputs: words.map(input).collect(),
            gives: kind(gives),
        };
        (name, command)
    });
    commands.collect()
}

type Commands = LazyLock<BTreeMap<&'static str, Command>>;

pub static OF_THINGS: Commands = LazyLock::new(|| read(ACTIONS));
pub static OF_FACTS: Commands = LazyLock::new(|| read(FACTS));
pub static OF_TOOLS: Commands = LazyLock::new(|| read(TOOLS));
pub static OF_TIME: Commands = LazyLock::new(|| read(TIMES));
pub static OF_VALUES: Commands = LazyLock::new(|| read(METHODS));

pub fn commands() -> impl Iterator<Item = &'static Command> {
    let all = [&OF_THINGS, &OF_FACTS, &OF_TOOLS, &OF_TIME];
    all.into_iter().flat_map(|own| own.values())
}

pub fn find(name: &str) -> Option<&'static Command> {
    let all = [&OF_THINGS, &OF_FACTS, &OF_TOOLS, &OF_TIME];
    all.into_iter().find_map(|own| own.get(name))
}

pub fn is_reserved(name: &str) -> bool {
    find(name).is_some() && !LATER.contains(&name)
}

pub fn property(name: &str) -> Option<(Kind, bool)> {
    let found = PROPERTIES.iter().find(|(known, ..)| *known == name);
    found.map(|(_, kind, changes)| (*kind, *changes))
}
