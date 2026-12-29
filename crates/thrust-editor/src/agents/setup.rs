use crate::home::write;
use serde_json::{Map, Value, json};
use std::path::Path;
use thrust_core::{Error, Result};

const GUIDE: &str = include_str!("../../../../templates/agents/AGENTS.md");
const BEGIN: &str = "<!-- thrust tools: begin, written by ThrustEditor -->";
const END: &str = "<!-- thrust tools: end -->";
const POINTER: &str = "@AGENTS.md";
const SERVERS: &str = "mcpServers";
const NAME: &str = "thrust";
pub const SERVER_FILE: &str = ".mcp.json";

fn read(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::wrap("editor.agent", path.display())(error)),
    }
}

fn put(path: &Path, old: Option<&str>, new: &str) -> Result<()> {
    if old == Some(new) {
        return Ok(());
    }
    write(path, new.as_bytes())
}

fn guided(old: &str) -> String {
    let own = format!("{BEGIN}\n{}\n{END}", GUIDE.replace("\r\n", "\n").trim_end());
    let begin = old.find(BEGIN);
    let end = begin.and_then(|begin| Some(begin + old[begin..].find(END)? + END.len()));
    if let Some((begin, end)) = begin.zip(end) {
        return format!("{}{own}{}", &old[..begin], &old[end..]);
    }
    if old.trim().is_empty() {
        return format!("{own}\n");
    }
    format!("{}\n\n{own}\n", old.trim_end())
}

fn servers(text: Option<&str>) -> Result<Map<String, Value>> {
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
        return Ok(Map::new());
    };
    let broken = || {
        Error::new(
            "editor.agent",
            format!("{SERVER_FILE} cannot be read, it stays as it is"),
        )
    };
    let all: Value = serde_json::from_str(text).map_err(|_| broken())?;
    let Value::Object(all) = all else {
        return Err(broken());
    };
    let fits = all.get(SERVERS).is_none_or(Value::is_object);
    fits.then_some(all).ok_or_else(broken)
}

fn connect(root: &Path, program: &str, only_known: bool) -> Result<()> {
    let path = root.join(SERVER_FILE);
    let old = read(&path)?;
    let mut all = servers(old.as_deref())?;
    let known = all.get(SERVERS).and_then(|own| own.get(NAME)?.get("command"));
    let known = known.and_then(Value::as_str);
    if known == Some(program) || (only_known && known.is_none()) {
        return Ok(());
    }
    let own = all.entry(SERVERS).or_insert_with(|| json!({}));
    own[NAME] = json!({ "command": program, "args": ["--mcp", "."] });
    let text = format!("{:#}\n", Value::Object(all));
    put(&path, old.as_deref(), &text)
}

fn program() -> Result<String> {
    let own = std::env::current_exe().map_err(Error::wrap("editor.agent", "program"))?;
    Ok(own.to_string_lossy().replace('\\', "/"))
}

pub fn prepare(root: &Path) -> Result<()> {
    if !root.join("scenes").is_dir() {
        let text = format!("{} has no folder scenes", root.display());
        return Err(Error::new("editor.agent", text));
    }
    connect(root, &program()?, false)?;
    let guide = root.join("AGENTS.md");
    let old = read(&guide)?;
    put(
        &guide,
        old.as_deref(),
        &guided(old.as_deref().unwrap_or_default()),
    )?;
    let pointer = root.join("CLAUDE.md");
    let old = read(&pointer)?;
    let own = old.as_deref().unwrap_or_default();
    if own.contains(POINTER) {
        return Ok(());
    }
    let text = format!("{}\n\n{POINTER}\n", own.trim_end());
    put(&pointer, old.as_deref(), text.trim_start())
}

pub fn renew(root: &Path) -> Result<()> {
    connect(root, &program()?, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("thrust-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        root
    }

    #[test]
    fn words_and_servers_of_others_stay() {
        let root = folder("others");
        let text = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
        std::fs::write(root.join("AGENTS.md"), "# Mine\n").unwrap();
        std::fs::write(root.join("CLAUDE.md"), "Speak Russian.\n").unwrap();
        let other = r#"{ "mcpServers": { "other": { "command": "x" } }, "more": 1 }"#;
        std::fs::write(root.join(SERVER_FILE), other).unwrap();
        prepare(&root).unwrap();
        let first = [text("AGENTS.md"), text("CLAUDE.md"), text(SERVER_FILE)];
        assert!(first[0].starts_with("# Mine\n\n") && first[0].contains("call `check`"));
        assert_eq!(first[1], "Speak Russian.\n\n@AGENTS.md\n");
        let own: Value = serde_json::from_str(&first[2]).unwrap();
        assert_eq!(
            (&own["more"], &own[SERVERS]["other"]["command"]),
            (&json!(1), &json!("x"))
        );
        assert_eq!(own[SERVERS][NAME]["args"], json!(["--mcp", "."]));
        std::fs::write(
            root.join("AGENTS.md"),
            first[0].replace("`check`", "nothing") + "Last.\n",
        )
        .unwrap();
        prepare(&root).unwrap();
        assert_eq!(text("AGENTS.md"), format!("{}Last.\n", first[0]));
        assert_eq!([text("CLAUDE.md"), text(SERVER_FILE)], first[1..]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_moved_editor_is_found_again_and_nothing_is_forced() {
        let root = folder("moved");
        renew(&root).unwrap();
        assert!(!root.join(SERVER_FILE).exists());
        connect(&root, "old", false).unwrap();
        renew(&root).unwrap();
        let text = std::fs::read_to_string(root.join(SERVER_FILE)).unwrap();
        assert!(text.contains(&program().unwrap()) && !text.contains("\"old\""));
        std::fs::write(root.join(SERVER_FILE), "{ broken").unwrap();
        assert!(prepare(&root).is_err());
        assert_eq!(
            std::fs::read_to_string(root.join(SERVER_FILE)).unwrap(),
            "{ broken"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
