use super::super::Type;
use super::super::make::{decimal_of, field};
use super::super::model::Variable;
use crate::script::lexer::{Sort, is_word, tokens};
use crate::script::print::quoted;
use crate::script::tree::{What, read_expr};

pub fn latin(letter: char) -> String {
    const FROM: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюяіїєґäöüß";
    const TO: [&str; 41] = [
        "a", "b", "v", "g", "d", "e", "e", "zh", "z", "i", "i", "k", "l", "m", "n", "o", "p", "r", "s", "t",
        "u", "f", "h", "c", "ch", "sh", "sch", "", "y", "", "e", "yu", "ya", "i", "yi", "ye", "g", "ae",
        "oe", "ue", "ss",
    ];
    if letter.is_ascii_alphanumeric() {
        return letter.to_string();
    }
    let found = FROM.chars().position(|own| own == letter);
    found.map_or("_", |place| TO[place]).to_owned()
}

pub fn plain(name: &str) -> String {
    let mut word: String = field(name).chars().map(latin).collect();
    if !word.starts_with(|letter: char| letter.is_ascii_alphabetic()) {
        word.insert(0, 'v');
    }
    if is_word(&word) || matches!(word.as_str(), "self" | "shared" | "blocks" | "wait" | "stop") {
        word.push('_');
    }
    word
}

pub fn exchanged(text: &str, from: &str, to: &str) -> String {
    let Ok((list, _)) = tokens(text) else {
        return text.to_owned();
    };
    let (mut out, mut at, mut open) = (String::new(), 0, Vec::new());
    let word = |index: usize| list.get(index).map_or("", |token| &text[token.from..token.to]);
    for (index, token) in list.iter().enumerate() {
        let before = index.checked_sub(1).map_or("", word);
        match (token.sort, word(index)) {
            (Sort::Text, _) => {}
            (_, sign @ ("{" | "(" | "[")) => open.push(sign),
            (_, "}" | ")" | "]") => {
                open.pop();
            }
            _ => {}
        }
        let key = open.last() == Some(&"{") && matches!(before, "{" | "," | ";") && word(index + 1) == "=";
        if token.sort == Sort::Name && word(index) == from && !matches!(before, "." | ":") && !key {
            out.push_str(&text[at..token.from]);
            out.push_str(to);
            at = token.to;
        }
    }
    out + &text[at..]
}

pub fn wrapped(code: &str) -> String {
    match read_expr(code).map(|expr| expr.what) {
        Ok(What::Two(..) | What::One(..) | What::Function(_)) => format!("({code})"),
        _ => code.to_owned(),
    }
}

pub fn decimal(value: f32) -> String {
    (value + 0.0).to_string()
}

pub fn turned(from: Type, to: Type, code: String) -> String {
    match (from, to) {
        (Type::List, Type::Text) => format!("table.concat({code}, \", \")"),
        (Type::List, Type::Number) => format!("#{code}"),
        (Type::List, Type::Flag) => format!("#{code} > 0"),
        (Type::Text, Type::List) => format!("blocks.list({code})"),
        (Type::Number | Type::Flag, Type::List) => format!("{{ blocks.text({code}) }}"),
        (Type::Number | Type::Flag, Type::Text) => format!("blocks.text({code})"),
        (Type::Text | Type::Flag, Type::Number) => format!("blocks.number({code})"),
        (Type::Number, Type::Flag) => format!("{} ~= 0", wrapped(&code)),
        (Type::Text, Type::Flag) => format!("blocks.flag({code})"),
        _ => code,
    }
}

pub fn start(variable: &Variable) -> String {
    match variable.kind {
        Type::Number => decimal(decimal_of(&variable.start)),
        Type::Flag => matches!(variable.start.as_str(), "yes" | "true").to_string(),
        Type::Text => quoted(&variable.start),
        Type::List => list_of(&variable.start),
    }
}

pub fn list_of(text: &str) -> String {
    let items = text.split(',').map(str::trim).filter(|item| !item.is_empty());
    let items: Vec<_> = items.map(quoted).collect();
    if items.is_empty() {
        "{}".into()
    } else {
        format!("{{ {} }}", items.join(", "))
    }
}

pub fn literal(text: &str, wanted: Type) -> String {
    match wanted {
        Type::Number => decimal(decimal_of(text)),
        Type::Text => quoted(text),
        Type::Flag => matches!(text, "yes" | "true").to_string(),
        Type::List => list_of(text),
    }
}

pub fn is_number(text: &str) -> bool {
    text.parse::<f32>().is_ok_and(|value| decimal(value) == text)
}
