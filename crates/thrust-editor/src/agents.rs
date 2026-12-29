pub mod setup;

use crate::checks::{self, ask::Project, show};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
use thrust_wire::text;

const PROTOCOL: &str = "2025-06-18";
const UNKNOWN_METHOD: i32 = -32601;
const BAD_MESSAGE: i32 = -32700;
const ABOUT: &str = "Reads a ThrustEditor project from its files and changes nothing. \
Call facts first to learn the words, then ask. After each change of scenes, scripts or rules call check, after changes of the play itself try.";

fn tools() -> Value {
    let tool = |name: &str, about: &str, fields: Value, needed: &[&str]| {
        json!({
            "name": name, "description": about, "annotations": { "readOnlyHint": true },
            "inputSchema": { "type": "object", "properties": fields, "required": needed },
        })
    };
    let word = |about: &str| json!({ "type": "string", "description": about });
    json!([
        tool(
            "check",
            "Run all checks of the project: levels that cannot be won, missing and unused files, names that no thing has. Each finding comes with its reason and the line of the rule.",
            json!({}),
            &[],
        ),
        tool(
            "ask",
            "Ask the project a question in Datalog and get the answers with the reason, also why something is not so. Words that start with a capital letter are wanted. Examples: uses(X, 'assets/pictures/tiles.png') | gate(X), not can_reach(X) | can_reach(treasure)",
            json!({
                "question": word("What stands behind :- in a rule. A thing is written small with _ for spaces: Red Door is red_door."),
                "scene": word("Only this scene. Without it all scenes are asked."),
            }),
            &["question"],
        ),
        tool(
            "facts",
            "Without a word: all kinds of facts and rules that ask can use. With a word: everything known about a thing, a file or a kind of fact, so also who would miss it.",
            json!({
                "word": word("For example Blue Gate, assets/pictures/tiles.png or knight_house."),
                "scene": word("Only this scene."),
            }),
            &[],
        ),
        tool(
            "show",
            "Short outline of the scenes, one line for each thing with its parts. Much shorter than the scene file. With the name of a thing all its values.",
            json!({ "name": word("A scene, a thing, or #12 for the thing with this number.") }),
            &[],
        ),
        tool(
            "try",
            "Play the game many times with random keys and clicks, without a window. Finds errors of scripts and broken promises (needs, gives, limits, laws in rules) and tells the short way to each mistake. Takes as long as asked, changes no saves of the player.",
            json!({
                "scene": word("The scene to start in. Without it the first scene of the game."),
                "seconds": { "type": "integer", "description": "How long to look, 20 by default." },
                "seed": { "type": "integer", "description": "The same number plays the same way again." },
            }),
            &[],
        ),
    ])
}

fn answer(root: &Path, name: &str, given: &Value) -> Result<String> {
    let word = |key: &str| Some(text(given, key)).filter(|word| !word.is_empty());
    match name {
        "check" => Ok(checks::report(root).0),
        "ask" => Project::read(root, word("scene"))?.ask(word("question").unwrap_or_default()),
        "facts" => Project::read(root, word("scene"))?.facts(word("word")),
        "show" => show::show(root, word("name")),
        "try" => {
            let count = |key: &str| {
                let own = given.get(key)?;
                own.as_u64().or_else(|| own.as_str()?.parse().ok())
            };
            crate::tries::report(root, word("scene"), count("seconds"), count("seed"))
        }
        _ => Err(Error::new("editor.agent", format!("no tool is called {name}"))),
    }
}

fn reply(root: &Path, line: &str) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        let error = json!({ "code": BAD_MESSAGE, "message": "this is no JSON" });
        return Some(json!({ "jsonrpc": "2.0", "id": null, "error": error }));
    };
    let id = message.get("id")?.clone();
    let blank = Value::Null;
    let given = message.get("params").unwrap_or(&blank);
    let result = match text(&message, "method") {
        "initialize" => {
            let wanted = text(given, "protocolVersion");
            let version = if wanted.is_empty() { PROTOCOL } else { wanted };
            json!({
                "protocolVersion": version, "capabilities": { "tools": {} }, "instructions": ABOUT,
                "serverInfo": { "name": "thrust-editor", "version": env!("CARGO_PKG_VERSION") },
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let own = given.get("arguments").unwrap_or(&blank);
            let said = answer(root, text(given, "name"), own);
            let failed = said.is_err();
            let words = said.unwrap_or_else(|error| error.to_string());
            json!({ "content": [{ "type": "text", "text": words }], "isError": failed })
        }
        method => {
            let error = json!({ "code": UNKNOWN_METHOD, "message": format!("unknown method {method}") });
            return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn serve(root: &Path) -> Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(Error::wrap("editor.agent", "input"))?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = reply(root, &line) {
            let sent = writeln!(out, "{reply}").and_then(|()| out.flush());
            sent.map_err(Error::wrap("editor.agent", "output"))?;
        }
    }
    Ok(())
}

pub const ORDERS: [&str; 7] = [
    "--try", "--check", "--ask", "--facts", "--show", "--mcp", "--agents",
];

pub fn run() -> Option<Result<()>> {
    let words: Vec<_> = std::env::args().skip(1).collect();
    let order = words.first().filter(|word| ORDERS.contains(&word.as_str()))?;
    Some(obey(order, &words[1..]))
}

fn obey(order: &str, words: &[String]) -> Result<()> {
    let Some(root) = words.first() else {
        return Err(Error::new("editor.agent", "the folder of a project is missing"));
    };
    let root = PathBuf::from(root);
    let word = words.get(1).filter(|word| !word.starts_with("--"));
    let after = |key: &str| words.iter().skip_while(|word| *word != key).nth(1);
    let scene = after("--scene");
    if order == "--mcp" {
        return serve(&root);
    }
    if order == "--agents" {
        setup::prepare(&root)?;
        println!("AGENTS.md, CLAUDE.md and {} are ready", setup::SERVER_FILE);
        return Ok(());
    }
    if order == "--check" {
        let (said, clean) = checks::report(&root);
        print!("{said}");
        let failed = || Error::new("editor.check", "the checks found mistakes");
        return clean.then_some(()).ok_or_else(failed);
    }
    let given = json!({ "question": word, "word": word, "name": word, "scene": scene, "seconds": after("--seconds"), "seed": after("--seed") });
    print!("{}", answer(&root, &order[2..], &given)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(message: &Value) -> Value {
        let root = crate::project::templates().join("castle");
        reply(&root, &message.to_string()).unwrap_or_default()
    }

    fn called(name: &str, given: &Value) -> (String, bool) {
        let params = json!({ "name": name, "arguments": given });
        let own = asked(&json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": params }));
        assert_eq!(own["id"], 7);
        let result = &own["result"];
        let words = text(&result["content"][0], "text").to_owned();
        (words, result["isError"] == true)
    }

    #[test]
    fn a_client_is_greeted_and_learns_the_tools() {
        let params = json!({ "protocolVersion": "2025-03-26" });
        let own = asked(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": params }));
        assert_eq!(own["result"]["protocolVersion"], "2025-03-26");
        let own = asked(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        assert_eq!(own, Value::Null);
        let own = asked(&json!({ "jsonrpc": "2.0", "id": "a", "method": "tools/list" }));
        assert_eq!(own["result"]["tools"].as_array().unwrap().len(), 5);
        let own = asked(&json!({ "jsonrpc": "2.0", "id": 2, "method": "other" }));
        assert_eq!(own["error"]["code"], UNKNOWN_METHOD);
        let own = reply(Path::new("."), "{").unwrap();
        assert_eq!(own["error"]["code"], BAD_MESSAGE);
    }

    #[test]
    fn questions_are_answered_with_reasons() {
        let (words, failed) = called(
            "ask",
            &json!({ "question": "uses(X, 'assets/pictures/tiles.png')" }),
        );
        assert!(!failed && words.starts_with("2 answers"), "{words}");
        assert!(
            words.contains("X = floor") && words.contains("X = walls"),
            "{words}"
        );
        let (words, _) = called("ask", &json!({ "question": "can_reach(treasure)" }));
        assert!(
            words.starts_with("yes\n") && words.contains("area(treasure"),
            "{words}"
        );
        let (words, _) = called("ask", &json!({ "question": "knight_guards(X, red_cloak)." }));
        assert!(words.starts_with("no\n") && !words.contains("note"), "{words}");
    }

    #[test]
    fn a_misspelt_or_broken_question_is_told_from_a_no() {
        let (words, _) = called("ask", &json!({ "question": "can_reech(blue_clok)" }));
        assert!(
            words.contains("no fact or rule is called can_reech, but there is can_"),
            "{words}"
        );
        assert!(words.contains("no thing or word is called blue_clok"), "{words}");
        let (words, failed) = called("ask", &json!({ "question": "gate(X" }));
        assert!(failed && words.contains("in the question"), "{words}");
        let (words, failed) = called("ask", &json!({ "question": "gate(X)", "scene": "cave" }));
        assert!(failed && words.contains("there are: main"), "{words}");
    }

    #[test]
    fn facts_and_outlines_are_short() {
        let (words, _) = called("facts", &json!({}));
        assert!(
            words.contains("knight_house(red_knight, red)") && words.contains("can_take(X)"),
            "{words}"
        );
        let (words, _) = called("facts", &json!({ "word": "Blue Gate" }));
        assert!(words.contains("knight_guards(blue_knight, blue_gate)"), "{words}");
        assert!(
            called("facts", &json!({ "word": "blue_gat" }))
                .0
                .contains("there is blue_gate")
        );
        let (words, _) = called("show", &json!({}));
        assert!(
            words.contains("Blue Cloak  at 21 -3 0") && words.contains("house=blue"),
            "{words}"
        );
        let whole = crate::project::templates().join("castle/scenes/main.scene.json");
        assert!(
            words.len() * 2 < std::fs::read(whole).unwrap().len(),
            "{}",
            words.len()
        );
        assert!(
            called("show", &json!({ "name": "Blue Cloak" }))
                .0
                .contains("\"Cloak\"")
        );
        assert!(called("show", &json!({ "name": "Nobody" })).1);
        assert!(called("check", &json!({})).0.starts_with("0 findings"));
    }
}
