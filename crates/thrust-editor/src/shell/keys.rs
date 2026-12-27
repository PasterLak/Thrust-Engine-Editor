use thrust_ui::{Modifiers, Stroke, Typed};

fn moved(letter: char, modifiers: Modifiers, own: bool) -> String {
    let code = 1 + u8::from(modifiers.shift) + 2 * u8::from(modifiers.alt) + 4 * u8::from(modifiers.control);
    match (code, own) {
        (1, true) => format!("\u{1b}O{letter}"),
        (1, false) => format!("\u{1b}[{letter}"),
        _ => format!("\u{1b}[1;{code}{letter}"),
    }
}

pub fn bytes(stroke: &Stroke, own: bool) -> Vec<u8> {
    let modifiers = stroke.modifiers;
    let text = match stroke.typed {
        Typed::Text(letter) if modifiers.alt && letter.is_ascii() => format!("\u{1b}{letter}"),
        Typed::Text(letter) => letter.to_string(),
        Typed::Shortcut(letter) if modifiers.control => match letter.to_ascii_lowercase() {
            letter @ 'a'..='z' => char::from(letter as u8 - b'a' + 1).to_string(),
            '[' => "\u{1b}".into(),
            '\\' => "\u{1c}".into(),
            ']' => "\u{1d}".into(),
            _ => String::new(),
        },
        Typed::Shortcut(letter) => format!("\u{1b}{letter}"),
        Typed::Enter => "\r".into(),
        Typed::Escape => "\u{1b}".into(),
        Typed::Backspace if modifiers.control => "\u{17}".into(),
        Typed::Backspace if modifiers.alt => "\u{1b}\u{7f}".into(),
        Typed::Backspace => "\u{7f}".into(),
        Typed::Delete => "\u{1b}[3~".into(),
        Typed::Tab if modifiers.shift => "\u{1b}[Z".into(),
        Typed::Tab => "\t".into(),
        Typed::Up => moved('A', modifiers, own),
        Typed::Down => moved('B', modifiers, own),
        Typed::Right => moved('C', modifiers, own),
        Typed::Left => moved('D', modifiers, own),
        Typed::Home => moved('H', modifiers, own),
        Typed::End => moved('F', modifiers, own),
        Typed::PageUp => "\u{1b}[5~".into(),
        Typed::PageDown => "\u{1b}[6~".into(),
        Typed::Function(_) => String::new(),
    };
    text.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_become_what_programs_expect() {
        let key = |typed, control, own| {
            let modifiers = Modifiers {
                control,
                ..Modifiers::default()
            };
            bytes(&Stroke { typed, modifiers }, own)
        };
        assert_eq!(key(Typed::Shortcut('c'), true, false), [3]);
        assert_eq!(key(Typed::Up, false, false), b"\x1b[A");
        assert_eq!(key(Typed::Up, false, true), b"\x1bOA");
        assert_eq!(key(Typed::Left, true, true), b"\x1b[1;5D");
        assert_eq!(key(Typed::Text('я'), false, false), "я".as_bytes());
    }
}
