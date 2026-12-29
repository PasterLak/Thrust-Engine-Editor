use super::super::flows::weave;
use super::super::tree::read;
use super::known::commands;
use super::{friendly, speak};

fn lua(text: &str) -> String {
    let spoken = speak(text).unwrap_or_else(|wrong| panic!("{}: {}", wrong.line, wrong.text));
    let woven =
        weave(&spoken.lua).unwrap_or_else(|wrong| panic!("{}: {}\n{}", wrong.line, wrong.text, spoken.lua));
    read(&woven.text).unwrap_or_else(|wrong| panic!("{}: {}\n{}", wrong.line, wrong.text, woven.text));
    spoken.lua
}

fn has(text: &str, wanted: &str) {
    let found = lua(text);
    assert!(found.contains(wanted), "{wanted}\n{found}");
}

fn wrong(text: &str, line: usize, words: &str) {
    match speak(text) {
        Ok(spoken) => panic!("nothing is wrong in {text}\n{}", spoken.lua),
        Err(found) => {
            assert_eq!(found.line, line, "{text}: {}", found.text);
            assert!(found.text.contains(words), "{text}: {}", found.text);
        }
    }
}

fn wrong_line(body: &str, words: &str) {
    let head = "health = 3\nspeed = 5\nbag = [\"key\"]\ntitle = \"\"\nshared coins = 0\n";
    wrong(&format!("{head}when touch {{\n{body}\n}}"), 7, words);
}

#[test]
fn every_line_stays_on_its_line() {
    let text = "speed = 5\n\nshared coins = 0\n\nwhen start {\n    if speed > 3 {\n        coins += 1\n    } else {\n        turn(90)\n    }\n}\n";
    let found = lua(text);
    let lines: Vec<_> = found.lines().collect();
    assert!(lines[0].contains("[\"speed\"] = 5") && lines[0].contains("shared { [\"coins\"] = 0 }"));
    assert!(lines[4].contains("Own:when(\"start\""));
    assert!(lines[5].contains("if (self.speed > 3) then"));
    assert!(lines[6].contains("shared.coins = shared.coins + (1)"));
    assert!(lines[8].contains("self:turn(90)"));
}

#[test]
fn commands_take_their_values_by_place_or_by_name() {
    has(
        "when start { glide(x: 5, y: 3, seconds: 2) }",
        "self:glide(2, 5, 3)",
    );
    has(
        "when start { turn_slowly(90, axis: \"y\", seconds: 1) }",
        "self:turn_slowly(90, \"y\", 1)",
    );
    has("when start { say(\"a\", seconds: 2) }", "self:say(\"a\", 2)");
    wrong(
        "when start {\n glide(x: 5, y: 3) }",
        2,
        "`seconds` is missing, write glide(seconds, x, y)",
    );
    wrong(
        "when start {\n glide(x: 5, z: 3, seconds: 1) }",
        2,
        "`glide` has no `z`, write glide(seconds, x, y)",
    );
    wrong(
        "when start {\n turn(1, 2) }",
        2,
        "too many values, write turn(degrees)",
    );
    wrong(
        "when start {\n turn(\"a\") }",
        2,
        "`degrees` has to be a number, not a text",
    );
}

#[test]
fn mistakes_say_what_to_write() {
    wrong_line("healt -= 1", "there is no value `healt`, maybe you mean `health`");
    wrong_line(
        "coints = 5",
        "`coints` is used nowhere else, maybe you mean `coins`",
    );
    wrong_line(
        "count += 1",
        "`count` has no value yet, write count = 0 at the top",
    );
    wrong_line(
        "if other = \"Spikes\" or \"Fire\" { }",
        "Write: other in [\"Spikes\", \"Fire\"]",
    );
    wrong_line("if speed > 1 and health > 1 or true { }", "add brackets");
    wrong_line("remove", "A command needs brackets: remove()");
    wrong_line("say \"hello\"", "a command needs brackets: say(\"hello\")");
    wrong_line("say(\"coins: \" + coins)", "+ adds numbers. To join texts write");
    wrong_line("if coins { }", "a number, not a question");
    wrong_line("if title = 5 { }", "never equal");
    wrong_line(
        "speed = \"fast\"",
        "`speed` holds a number, it cannot become a text",
    );
    wrong_line("speed == 5", "one = is enough");
    wrong_line("coins++", "write coins += 1");
    wrong_line("trun(5)", "there is no command `trun`, maybe you mean `turn`");
    wrong_line("y += 3 per second", "happens only once here");
    wrong_line("break", "To end the event write stop");
    wrong_line("return", "an event ends with stop");
    wrong_line("delta = 1", "`delta` cannot be changed");
    wrong_line("bag.push(\"a\")", "a list has no command `push`");
    wrong_line("if a && b { }", "write `and`, not `&&`");
    wrong_line("fi speed > 1 { }", "`fi` is not known, maybe you mean `if`");
    wrong_line("grounded()", "answers a question");
    wrong_line("speed = turn(5)", "gives no value back");
    wrong_line("say(\"a\") say(\"b\")", "put `say` on a new line");
    wrong_line("say(\"a)", "no closing \"");
    wrong_line("say('a')", "double quotes");
    wrong_line("speed =", "a value is missing at the end of this line");
    wrong_line("other.jump(1)", "a thing has no command `jump`");
    wrong_line("for coins in bag { }", "`coins` is known already");
    wrong_line("for n in 1 to 3 { n = 2 }", "the loop counts `n` itself");
    wrong_line("name = \"a\"", "`name` cannot be changed");
}

#[test]
fn mistakes_outside_of_events_are_found_too() {
    wrong(
        "when click {\n  if flat {\n    say(\"a\")\n}\n",
        2,
        "no closing }",
    );
    wrong(
        "when click {\n  if flat {\n    say(\"a\")\n}\nwhen start {\n}\n",
        2,
        "no closing }",
    );
    wrong("when start {\n}\n}\n", 3, "closes nothing");
    wrong("say(\"a\")", 1, "when start { }");
    wrong("size = 3", 1, "change it inside when start");
    wrong("a = 1\na = 2", 2, "written twice");
    wrong("a = random(1, 2)", 1, "needs a plain value here");
    wrong("a = nothing", 1, "needs a value to begin with");
    wrong(
        "when mouse(\"pressed\") { }",
        1,
        "is not one of \"clicked\", \"pointed at\"",
    );
    wrong("when key(\"e\", \"relased\") { }", 1, "\"relased\" is not one of");
    wrong(
        "when sart { }",
        1,
        "there is no event `sart`, maybe you mean `start`",
    );
    wrong("wen start { }", 1, "`wen` is not known, maybe you mean `when`");
    wrong("function turn(a) { }", 1, "there is a command `turn` already");
    wrong("function f() {\n stop }", 2, "a function ends with return");
    wrong("every step {\n forever { } }", 2, "forever is not needed");
    has("function f() {\n wait(1)\n return 5 }", "kit.give(5)");
    wrong(
        "function f() { wait(1) }\nwhen start {\n a = f() }",
        3,
        "`f` gives no value back",
    );
    wrong("move = 1", 1, "is taken");
    wrong("a = 1 / \"b\"", 1, "/ works with numbers, not a text");
}

#[test]
fn waiting_events_are_cut_into_states() {
    has(
        "when start { forever { wait(1) } }",
        "while true do wait(1) end end)",
    );
    has(
        "when start { forever { turn(1) } }",
        "while true do self:turn(1) wait() end",
    );
    has(
        "when start { wait_until(grounded()) }",
        "while not self:grounded() do wait() end",
    );
    has(
        "every 3 { copy(\"Robot\") }",
        "while true do wait(3) self:copy(\"Robot\") end",
    );
    has(
        "bag = [\"a\"]\nwhen start { for item in bag { say(item) wait(1) } }"
            .replace(") wait", ")\nwait")
            .as_str(),
        "list1 = kit.all_of(self.bag) place1 = 0 while place1 < #list1 do",
    );
    has(
        "every step { turn(90 per second) }",
        "function Own:update() self:turn((90 * self.delta)) end",
    );
}

#[test]
fn facts_mix_words_and_values() {
    has(
        "when click { if known(can_open(player, me)) { } }",
        "self:is_true(\"can_open(player, me)\")",
    );
    has(
        "when touch { know(met(other, me)) }",
        "self:know(\"met(\" .. kit.word(_other) .. \", me)\")",
    );
}

#[test]
fn names_may_use_any_letters() {
    has(
        "function greet(name) { say(\"{name}\") }",
        "function Own:greet(_name) self:say(kit.text(_name))",
    );
    has(
        "скорость = 5\nwhen start { скорость += 1 }",
        "self[\"скорость\"] = self[\"скорость\"] + (1)",
    );
    has("when start {\n end = 5\n say(end) }", "_end = 5");
}

#[test]
fn every_command_is_known_to_the_prelude() {
    let prelude = include_str!("../prelude.lua");
    let words: Vec<_> = prelude
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .collect();
    let kit = [include_str!("../kit.lua"), include_str!("../records.lua")].concat();
    for command in commands().filter(|command| !matches!(command.name, "wait" | "wait_until" | "vec")) {
        let found = match command.lua.split_once('.') {
            Some(("kit", name)) => kit.contains(&format!("function kit.{name}(")),
            Some(_) => true,
            None => words.contains(&command.lua),
        };
        assert!(found, "{}", command.name);
    }
    for name in super::known::OF_THINGS.keys() {
        assert!(words.contains(name) || *name == "go_to", "{name}");
    }
}

#[test]
fn mistakes_of_the_running_game_are_said_simply() {
    let said = |text: &str| friendly("scripts/a.thrust", text);
    let found = said("scripts/a.thrust:7: attempt to index a nil value (local '_robot')");
    assert_eq!(
        found,
        "scripts/a.thrust:7: `robot` is nothing here. Ask first: if robot != nothing { }"
    );
    assert!(said("oops").starts_with("scripts/a.thrust:1: oops"));
}

#[test]
fn broken_texts_never_crash() {
    let text = "a = [1, \"b {c(1)}\"]\nshared d\nwhen touch(\"x\") {\n for i in 1 to 3 { a.add(i) }\n if not a[1] = 2 and (i < 3) { stop }\n other.x += 1 per second\n}\nfunction f(q) { return q }";
    let letters: Vec<_> = text.char_indices().map(|(at, _)| at).collect();
    for from in &letters {
        for length in [1, 2, 5, 17] {
            let to = (from + length).min(text.len());
            let _ = speak(&format!("{}{}", &text[..*from], &text[to..]));
            let _ = speak(&text[*from..]);
            let _ = speak(&text[..*from]);
        }
    }
}

#[test]
fn a_talk_offers_answers_and_a_waiting_function_gives_a_value_back() {
    let body = "talk {\n \"Hello\" { tell(\"Hi\") }\n \"Liar\" once if known(lies(me)) {\n  choose {\n   \"Yes\" { n = asked() }\n   \"No\" { break }\n  }\n }\n}";
    let more =
        "function asked() {\n answer = ask([\"a\", \"b\"])\n if answer = \"a\" { return 1 }\n return 2\n}";
    let text = format!("n = 0\nwhen start {{\n{body}\n}}\n{more}");
    has(&text, "while not self:tell(\"Hi\") do wait() end");
    has(&text, "self:asked() self.n = kit.gave()");
    has(&text, "not kit.has(once1, 2)");
    has(&text, "kit.give(1) do return end");
    has(
        "when start { tell(\"Go\", until: grounded()) }",
        "self:tell(\"Go\", nil, nil, self:grounded())",
    );
    has("talk = 3\nwhen start { talk = 4 }", "self.talk = 4");
    wrong(
        "when start {\n choose {\n  \"a\" once { }\n }\n}",
        3,
        "belongs into talk",
    );
    wrong(
        "when start {\n talk {\n  hello { }\n }\n}",
        3,
        "an answer is expected",
    );
    wrong("when start {\n talk { }\n}", 2, "at least one answer");
    wrong("when start {\n say(ask([\"a\"]))\n}", 2, "answer = ask(");
    wrong("when start {\n ask([\"a\"])\n}", 2, "nobody uses the answer");
}

#[test]
fn own_names_win_over_later_commands() {
    has(
        "sees = false\nevery step {\n if sees { hide() }\n}",
        "if self.sees then",
    );
    has("known = 1\nwhen start { known = 2 }", "self.known = 2");
    has(
        "function sees(a) { return a }\nwhen start { print(sees(1)) }",
        "self:sees(1)",
    );
    has(
        "ask = 1\nwhen start {\n choose {\n  \"Yes\" { ask = 2 }\n }\n}",
        "kit.pick(self",
    );
    let script = "sees = 1\nwhen start {\n if sees(\"Player\") { hide() }\n}";
    wrong(script, 3, "`sees` is a value of this script");
    let script = "is_true = 1\nwhen start {\n if known(open(me)) { hide() }\n}";
    wrong(script, 3, "`is_true` is a value of this script");
    let script = "function is_true() { return 1 }\nwhen start {\n if known(open(me)) { hide() }\n}";
    wrong(script, 3, "`is_true` is a function of this script");
    wrong("turn = 1", 1, "`turn` is a command");
    wrong("function tell(a) { }", 1, "there is a command `tell` already");
}

#[test]
fn ways_through_a_graph_take_names_things_and_costs() {
    has(
        "when start { say(\"{way_cost(\"road\", \"me\", \"Gate\")}\") }",
        "self:way_cost(\"road\", \"me\", \"Gate\")",
    );
    has(
        "stops = [\"\"]\nwhen start { stops = way(\"road\", \"me\", nearest(\"Gate\")) }",
        "self:way(\"road\", \"me\", kit.who(",
    );
    has(
        "when start { link(\"path\", \"a\", \"b\") }",
        "self:link(\"path\", \"a\", \"b\")",
    );
    has("reach = 3\nwhen start { reach += 1 }", "self.reach");
}

#[test]
fn new_commands_leave_the_names_of_old_games_alone() {
    use super::known::{LATER, OF_THINGS, is_reserved};
    let reserved = commands().filter(|command| is_reserved(command.name)).count();
    assert_eq!(
        reserved, 108,
        "add a new command to LATER in known.rs and to `late` in prelude.lua"
    );
    let prelude = include_str!("../prelude.lua");
    let late = prelude.split("local late = {}").nth(1).unwrap();
    let late: Vec<_> = late.split("]]").next().unwrap().split_whitespace().collect();
    for name in LATER.iter().filter(|name| OF_THINGS.contains_key(*name)) {
        assert!(late.contains(name), "{name} is missing in `late` of prelude.lua");
    }
}
