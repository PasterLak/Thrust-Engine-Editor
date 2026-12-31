use super::{Spoken, Tale, Trouble};
use std::fmt::Write;

pub const TALE: Tale = Tale {
    speak,
    friendly: |show, text| format!("{show}: {text}"),
};

fn speak(text: &str, _: bool) -> Result<Spoken, Trouble> {
    let (mut fields, mut deeds) = (String::new(), String::new());
    for (index, line) in text.lines().enumerate() {
        let words: Vec<_> = line.split_whitespace().collect();
        let _ = match words[..] {
            [] => Ok(()),
            ["have", name, value] => write!(fields, "{name} = {value}, "),
            ["add", value, "to", name] => write!(deeds, "self.{name} = self.{name} + {value} "),
            _ => {
                return Err(Trouble {
                    line: index + 1,
                    text: format!("`{line}` is not known"),
                });
            }
        };
    }
    Ok(Spoken {
        lua: format!("local Own = part {{ {fields}}}\nfunction Own:update() {deeds}end"),
        ..Spoken::default()
    })
}
