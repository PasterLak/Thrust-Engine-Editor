use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub const TOOLS: [&str; 4] = ["thrust-cc", "thrust-cxx", "thrust-ar", "thrust-link"];
const TARGET: &str = "x86_64-linux-gnu.2.28";
const UNKNOWN: [&str; 8] = [
    "-Wl,-O1",
    "-no-pie",
    "-lgcc",
    "-lgcc_s",
    "-lgcc_eh",
    "-m64",
    "-Wl,-z,nostart-stop-gc",
    "-Wl,--fix-cortex-a53-843419",
];

fn plain(words: impl Iterator<Item = String>) -> Vec<String> {
    let mut kept = Vec::new();
    let mut skip = false;
    for word in words {
        if std::mem::take(&mut skip) || UNKNOWN.contains(&word.as_str()) {
            continue;
        }
        match word.as_str() {
            "-target" => skip = true,
            own if own.starts_with("--target=") || own.starts_with("-fuse-ld=") => {}
            _ => kept.push(word),
        }
    }
    kept
}

pub fn words(tool: &str, given: impl Iterator<Item = String>) -> Option<Vec<String>> {
    let head = |name: &str| vec![name.to_owned(), "-target".to_owned(), TARGET.to_owned()];
    Some(match tool {
        "thrust-ar" => std::iter::once("ar".to_owned()).chain(given).collect(),
        "thrust-cc" => [head("cc"), plain(given)].concat(),
        "thrust-cxx" => [head("c++"), plain(given)].concat(),
        "thrust-link" => [head("cc"), plain(given), vec!["-lunwind".to_owned()]].concat(),
        _ => return None,
    })
}

fn spread(word: String) -> Vec<String> {
    let text = word
        .strip_prefix('@')
        .and_then(|file| std::fs::read_to_string(file).ok());
    let Some(text) = text else { return vec![word] };
    let mut words = vec![String::new()];
    let (mut quoted, mut skip) = (false, false);
    for letter in text.chars() {
        let Some(last) = words.last_mut() else { continue };
        match letter {
            letter if skip => {
                last.push(letter);
                skip = false;
            }
            '\\' => skip = true,
            '"' => quoted = !quoted,
            letter if letter.is_whitespace() && !quoted => words.push(String::new()),
            letter => last.push(letter),
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

fn quoted(word: &str) -> String {
    format!("\"{}\"\n", word.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn compiler(own: &Path) -> Option<PathBuf> {
    Some(own.parent()?.parent()?.join("zig.exe"))
}

pub fn run() -> Option<ExitCode> {
    let own = std::env::current_exe().ok()?;
    let tool = own.file_stem()?.to_str()?;
    if !TOOLS.contains(&tool) {
        return None;
    }
    let given: Vec<_> = std::env::args().skip(1).collect();
    let filed = given.iter().any(|word| word.starts_with('@'));
    let mut words = words(tool, given.into_iter().flat_map(spread))?;
    let file = std::env::temp_dir().join(format!("thrust-{tool}-{}", std::process::id()));
    if filed {
        let rest = words.split_off(1);
        std::fs::write(&file, rest.iter().map(|word| quoted(word)).collect::<String>()).ok()?;
        words.push(format!("@{}", file.display()));
    }
    let status = Command::new(compiler(&own)?).args(words).status();
    let _ = std::fs::remove_file(&file);
    let code = status.ok().and_then(|status| status.code());
    Some(ExitCode::from(u8::try_from(code.unwrap_or(1)).unwrap_or(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_speak_to_the_compiler_in_its_words() {
        let given = [
            "--target=x86_64-unknown-linux-gnu",
            "-m64",
            "a.o",
            "-lgcc_s",
            "-lc",
        ];
        let given = given.into_iter().map(str::to_owned);
        let found = words("thrust-link", given).unwrap();
        assert_eq!(found, ["cc", "-target", TARGET, "a.o", "-lc", "-lunwind"]);
        assert!(words("thrust-editor", std::iter::empty()).is_none());
    }

    #[test]
    fn long_calls_come_in_a_file() {
        let path = std::env::temp_dir().join(format!("thrust-words-{}", std::process::id()));
        std::fs::write(&path, "\"C:\\\\My Game\\\\a.o\"\n-lc\n").unwrap();
        assert_eq!(
            spread(format!("@{}", path.display())),
            ["C:\\My Game\\a.o", "-lc"]
        );
        std::fs::write(&path, ["C:\\My Game\\a.o", "a\"b"].map(quoted).concat()).unwrap();
        assert_eq!(
            spread(format!("@{}", path.display())),
            ["C:\\My Game\\a.o", "a\"b"]
        );
        std::fs::remove_file(path).unwrap();
    }
}
