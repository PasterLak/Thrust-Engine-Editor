use crate::gives::{Give, of_sharp};
use crate::shapes::{Choice, Field, Kind, Part, Value, pieces, snake, value};

#[derive(Clone, PartialEq, Debug)]
pub enum Input {
    Own { part: String, writes: bool },
    All { part: String },
    Entity,
    Game,
    Touches,
    Controls,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Run {
    pub call: String,
    pub inputs: Vec<Input>,
    pub with: Vec<String>,
    pub without: Vec<String>,
    pub line: usize,
}

#[derive(Debug)]
pub struct Trouble {
    pub line: usize,
    pub text: String,
}

#[derive(Default, Debug)]
pub struct Sheet {
    pub parts: Vec<Part>,
    pub choices: Vec<Choice>,
    pub runs: Vec<Run>,
    pub gives: Vec<Give>,
}

const TAKEN: &[&str] = &[
    "as", "async", "await", "box", "break", "const", "continue", "crate", "do", "dyn", "else", "enum",
    "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro", "match",
    "mod", "move", "mut", "override", "priv", "pub", "ref", "return", "self", "static", "struct", "super",
    "trait", "true", "try", "type", "unsafe", "use", "virtual", "where", "while", "yield",
];

fn mask(text: &str) -> String {
    #[derive(PartialEq)]
    enum In {
        Code,
        Line,
        Block,
        Words(u8),
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut state = In::Code;
    let mut index = 0;
    while index < bytes.len() {
        let (letter, next) = (bytes[index], bytes.get(index + 1).copied().unwrap_or(0));
        let mut step = 1;
        let mut shown = b' ';
        match state {
            In::Code => match (letter, next) {
                (b'/', b'/') => state = In::Line,
                (b'/', b'*') => state = In::Block,
                (b'"' | b'\'', _) => (state, shown) = (In::Words(letter), letter),
                _ => shown = letter,
            },
            In::Line if letter == b'\n' => state = In::Code,
            In::Block if (letter, next) == (b'*', b'/') => (state, step) = (In::Code, 2),
            In::Words(_) if letter == b'\\' => step = 2,
            In::Words(end) if letter == end || letter == b'\n' => (state, shown) = (In::Code, letter),
            _ => {}
        }
        if letter == b'\n' {
            shown = letter;
        }
        for place in 0..step.min(bytes.len() - index) {
            let own = bytes[index + place];
            out.push(if place == 0 {
                shown
            } else if own == b'\n' {
                own
            } else {
                b' '
            });
        }
        index += step;
    }
    let clean = out
        .into_iter()
        .map(|byte| if byte.is_ascii() { byte } else { b'_' });
    String::from_utf8(clean.collect()).unwrap_or_default()
}

struct Reader<'a> {
    text: &'a str,
    mask: String,
}

fn words(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut from = None;
    for (index, letter) in text.char_indices() {
        if letter.is_alphanumeric() || letter == '_' {
            from.get_or_insert(index);
            continue;
        }
        if let Some(from) = from.take() {
            found.push((from, &text[from..index]));
        }
        if !letter.is_whitespace() {
            found.push((index, &text[index..=index]));
        }
    }
    if let Some(from) = from {
        found.push((from, &text[from..]));
    }
    found
}

impl Reader<'_> {
    fn line(&self, at: usize) -> usize {
        self.mask[..at.min(self.mask.len())].matches('\n').count() + 1
    }

    fn trouble(&self, at: usize, text: impl Into<String>) -> Trouble {
        Trouble {
            line: self.line(at),
            text: text.into(),
        }
    }

    fn close(&self, open: usize) -> usize {
        let mut depth = 0i32;
        for (index, letter) in self.mask[open..].char_indices() {
            match letter {
                '(' | '{' | '[' => depth += 1,
                ')' | '}' | ']' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return open + index;
            }
        }
        self.mask.len()
    }

    fn scope(&self, at: usize) -> Vec<String> {
        let tokens = words(&self.mask[..at]);
        let mut open: Vec<Option<String>> = Vec::new();
        let mut whole = None;
        let mut named = None;
        for (index, (_, word)) in tokens.iter().enumerate() {
            match *word {
                "class" | "namespace" | "struct" | "record" => {
                    let rest = tokens[index + 1..].iter().map(|(_, word)| *word);
                    let rest =
                        rest.take_while(|word| !matches!(*word, "{" | ";" | ":" | "<" | "(" | "where"));
                    named = Some(rest.collect::<String>());
                }
                ";" => whole = named.take().or(whole),
                "{" => open.push(named.take()),
                "}" => {
                    open.pop();
                }
                _ => {}
            }
        }
        whole.into_iter().chain(open.into_iter().flatten()).collect()
    }

    fn full(&self, at: usize, name: &str) -> String {
        let mut scope = self.scope(at);
        scope.push(name.to_owned());
        format!("global::{}", scope.join("."))
    }

    fn marks(&self) -> Vec<(usize, usize, String)> {
        let mut found: Vec<(usize, usize, String)> = Vec::new();
        for (at, _) in self.mask.match_indices('[') {
            if found.last().is_some_and(|(_, end, _)| at < *end) {
                continue;
            }
            let inside = self.mask[at + 1..].trim_start();
            let known = ["Part", "Shared", "Run", "With<", "Without<"];
            if known.iter().any(|name| inside.starts_with(name)) {
                let end = self.close(at) + 1;
                let own = self.mask[at + 1..end - 1].to_owned();
                match found.last_mut() {
                    Some((_, last, list)) if self.mask[*last..at].trim().is_empty() => {
                        (*last, *list) = (end, format!("{list}, {own}"));
                    }
                    _ => found.push((at, end, own)),
                }
            }
        }
        found
    }

    fn part(&self, from: usize, shared: bool, choices: &[Choice]) -> Result<Part, Trouble> {
        let wrong = || {
            self.trouble(
                from,
                "write `public partial struct Name { ... }` after [Part] or [Shared]",
            )
        };
        let open = from + self.mask[from..].find(['{', ';']).ok_or_else(wrong)?;
        let head = words(&self.mask[from..open]);
        let place = head
            .iter()
            .position(|(_, word)| *word == "struct")
            .ok_or_else(wrong)?;
        let name = head.get(place + 1).ok_or_else(wrong)?.1.to_owned();
        if !head[..place].iter().any(|(_, word)| *word == "partial") {
            return Err(wrong());
        }
        let end = self.close(open);
        let mut fields = Vec::new();
        let mut built = false;
        let mut at = open + 1;
        while at < end {
            let rest = &self.mask[at..end];
            let Some(stop) = rest.find(['{', ';', '=', '(']) else {
                break;
            };
            let line = &rest[..stop];
            let own = at + line.len() - line.trim_start().len();
            match &rest[stop..=stop] {
                "{" => {
                    let after = self.close(at + stop) + 1;
                    let inside: String = self.mask[at + stop..after].split_whitespace().collect();
                    if inside.starts_with("{get;") && !line.contains("static") {
                        return Err(self.trouble(own, "write a plain field without `{ get; set; }`"));
                    }
                    at = after;
                    continue;
                }
                "(" => {
                    built |= line.trim_end().ends_with(&format!(" {name}")) && {
                        let inner = self.close(at + stop);
                        self.mask[at + stop + 1..inner].trim().is_empty()
                    };
                    let after = self.close(at + stop) + 1;
                    let next = self.mask[after..end]
                        .find(['{', ';'])
                        .map_or(end, |next| after + next);
                    at = if self.mask[next..].starts_with('{') {
                        self.close(next)
                    } else {
                        next
                    } + 1;
                    continue;
                }
                _ => {}
            }
            let mut finish = at + stop;
            while finish < end && !self.mask[finish..].starts_with(';') {
                let inner = self.mask[finish..].starts_with(['(', '{', '[']);
                finish = if inner { self.close(finish) } else { finish } + 1;
            }
            at = finish + 1;
            let mut head: Vec<_> = line.split_whitespace().collect();
            let skipped = ["static", "const"].iter().any(|word| head.contains(word));
            let shown = self.mask[own + line.trim().len()..]
                .trim_start()
                .starts_with("=>");
            if skipped || shown || head.is_empty() {
                continue;
            }
            if head.first() != Some(&"public") {
                return Err(self.trouble(own, "a part holds only `public` fields"));
            }
            head.retain(|word| !matches!(*word, "public" | "required" | "readonly"));
            let Some(kind) = head.first().copied() else {
                continue;
            };
            let from = own + self.mask[own..].find(kind).unwrap_or(0) + kind.len();
            let kind = self.kind(own, kind, choices)?;
            for piece in pieces(&self.text[from..finish.min(end)]) {
                let (sharp, given) = piece.split_once('=').unwrap_or((piece, ""));
                let sharp = sharp.trim().to_owned();
                let value = value(&kind, given).ok_or_else(|| {
                    let text = format!(
                        "the start value of `{sharp}` must be plain, such as 1.5f, \"word\" or new(0, 1, 0)"
                    );
                    self.trouble(own, text)
                })?;
                let value = match (&kind, value) {
                    (Kind::Choice(name), Value::Plain) => {
                        let choice = choices.iter().find(|choice| choice.name == *name);
                        let first = choice.and_then(|choice| choice.options.first());
                        Value::Choice(first.cloned().unwrap_or_default())
                    }
                    (_, value) => value,
                };
                let name = snake(&sharp);
                if TAKEN.contains(&name.as_str()) {
                    return Err(self.trouble(own, format!("`{sharp}` is taken, choose another name")));
                }
                fields.push(Field {
                    name,
                    sharp,
                    kind: kind.clone(),
                    value,
                });
            }
        }
        Ok(Part {
            rust: String::new(),
            sharp: self.full(from, &name),
            name,
            shared,
            foreign: false,
            built,
            fields,
        })
    }

    fn kind(&self, at: usize, text: &str, choices: &[Choice]) -> Result<Kind, Trouble> {
        Ok(match text {
            "float" => Kind::Float,
            "int" => Kind::Int,
            "uint" => Kind::Uint,
            "bool" => Kind::Bool,
            "string" => Kind::Text,
            "Vector2" => Kind::Vector(2),
            "Vector3" => Kind::Vector(3),
            "Vector4" => Kind::Vector(4),
            "Quaternion" => Kind::Turn,
            "Entity" => Kind::Entity { always: false },
            name if choices.iter().any(|choice| choice.name == name) => Kind::Choice(name.to_owned()),
            name => {
                let text = format!(
                    "a part cannot hold `{name}`; it can hold float, int, uint, bool, string, Vector2, Vector3, Vector4, Quaternion, Entity and enums"
                );
                return Err(self.trouble(at, text));
            }
        })
    }

    fn is_method(&self, from: usize) -> bool {
        let stop = self.mask[from..].find(['(', '{', ';', '=']);
        stop.is_some_and(|stop| self.mask[from + stop..].starts_with('('))
    }

    fn give(&self, at: usize, from: usize) -> Result<Give, Trouble> {
        let wrong = || {
            let text = "write `public static float Name(Me me, float value)` after [Shared]; it takes and gives float, int, bool, string, Vector3 and string[]";
            self.trouble(at, text)
        };
        let open = from + self.mask[from..].find('(').ok_or_else(wrong)?;
        let head: Vec<_> = self.mask[from..open].split_whitespace().collect();
        let [.., output, name] = head[..] else {
            return Err(wrong());
        };
        if !head.contains(&"static") || !head.contains(&"public") {
            return Err(wrong());
        }
        let list = pieces(&self.mask[open + 1..self.close(open)]);
        let kinds: Vec<_> = list
            .iter()
            .filter_map(|own| own.split_whitespace().next())
            .collect();
        let me = kinds.first() == Some(&"Me");
        let inputs = kinds[usize::from(me)..].iter().map(|kind| of_sharp(kind));
        let inputs: Option<Vec<_>> = inputs.collect();
        let output = if output == "void" {
            None
        } else {
            Some(of_sharp(output).ok_or_else(wrong)?)
        };
        Ok(Give {
            name: snake(name),
            call: self.full(at, name),
            me,
            names: list
                .iter()
                .skip(usize::from(me))
                .filter_map(|own| Some(snake(own.split_whitespace().nth(1)?)))
                .collect(),
            inputs: inputs.ok_or_else(wrong)?,
            output,
            line: self.line(from + self.mask[from..].len() - self.mask[from..].trim_start().len()),
        })
    }

    fn choices(&self) -> Result<Vec<Choice>, Trouble> {
        let mut found = Vec::new();
        for (at, _) in self.mask.match_indices("public enum ") {
            let from = at + "public enum ".len();
            let Some(open) = self.mask[from..].find('{').map(|open| from + open) else {
                continue;
            };
            let name = self.mask[from..open].trim().to_owned();
            let options: Vec<_> = pieces(&self.mask[open + 1..self.close(open)])
                .into_iter()
                .map(str::to_owned)
                .collect();
            if name.contains(':') || options.iter().any(|option| option.contains('=')) {
                return Err(self.trouble(at, "an enum of a part takes plain names without numbers"));
            }
            found.push(Choice {
                rust: name.clone(),
                sharp: self.full(at, &name),
                name,
                foreign: false,
                options,
            });
        }
        Ok(found)
    }

    fn run(&self, at: usize, from: usize, marks: &str) -> Result<Run, Trouble> {
        let wrong = || self.trouble(at, "write `public static void Name(...)` after [Run]");
        let open = from + self.mask[from..].find(['(', '{', ';']).ok_or_else(wrong)?;
        let head: Vec<_> = self.mask[from..open].split_whitespace().collect();
        let good = self.mask[open..].starts_with('(') && head.contains(&"static") && head.contains(&"void");
        let name = head.last().filter(|_| good).ok_or_else(wrong)?;
        let mut inputs = Vec::new();
        for piece in pieces(&self.mask[open + 1..self.close(open)]) {
            let mut list: Vec<_> = piece.split_whitespace().collect();
            let writes = list.first() == Some(&"ref");
            list.retain(|word| !matches!(*word, "ref" | "in" | "readonly"));
            let kind = *list.first().ok_or_else(wrong)?;
            let all = kind.strip_prefix("All<").and_then(|kind| kind.strip_suffix('>'));
            inputs.push(match (kind, all) {
                (_, Some(part)) => Input::All {
                    part: part.to_owned(),
                },
                ("Entity", _) => Input::Entity,
                ("Game", _) => Input::Game,
                ("Touches", _) => Input::Touches,
                ("Controls", _) => Input::Controls,
                (part, _) => Input::Own {
                    part: part.to_owned(),
                    writes,
                },
            });
            let special = !matches!(inputs.last(), Some(Input::Own { .. }));
            if special && writes {
                return Err(self.trouble(from, format!("`{kind}` is taken without `ref`")));
            }
        }
        let list = |name: &str| -> Vec<String> {
            let own = pieces(marks).into_iter();
            let own = own.filter_map(|mark| mark.strip_prefix(name)?.trim().strip_suffix('>'));
            own.map(|part| part.trim().to_owned()).collect()
        };
        Ok(Run {
            call: self.full(at, name),
            inputs,
            with: list("With<"),
            without: list("Without<"),
            line: self.line(from + self.mask[from..].len() - self.mask[from..].trim_start().len()),
        })
    }
}

pub fn choices(text: &str) -> Result<Vec<Choice>, Trouble> {
    let mask = mask(text);
    Reader { text, mask }.choices()
}

pub fn gives(text: &str) -> Result<Vec<Give>, Trouble> {
    let reader = Reader {
        text,
        mask: mask(text),
    };
    let mut found = Vec::new();
    for (at, end, marks) in reader.marks() {
        if pieces(&marks).contains(&"Shared") && reader.is_method(end) {
            found.push(reader.give(at, end)?);
        }
    }
    Ok(found)
}

pub fn read(text: &str, choices: &[Choice]) -> Result<Sheet, Trouble> {
    let reader = Reader {
        text,
        mask: mask(text),
    };
    let mut sheet = Sheet {
        choices: reader.choices()?,
        ..Sheet::default()
    };
    for (at, end, marks) in reader.marks() {
        let list = pieces(&marks);
        if list.contains(&"Run") {
            sheet.runs.push(reader.run(at, end, &marks)?);
        } else if list.contains(&"Shared") && reader.is_method(end) {
            sheet.gives.push(reader.give(at, end)?);
        } else if list.contains(&"Part") || list.contains(&"Shared") {
            let part = reader.part(end, list.contains(&"Shared"), choices)?;
            sheet.parts.push(part);
        }
    }
    Ok(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"using Thrust;
namespace Fun;
// [Part] public partial struct No { }
public enum Mood { Calm, Angry }

[Part]
public partial struct Hover
{
    public float Height = 0.5f, MaxSpeed; // [Run]
    public Vector3 Way = new(0, 1, 0);
    public string Word = "a; b { [Part]";
    public Mood Mood = Mood.Angry;
    public static int Count = 3;
    public float Twice => Height * 2;
    public float Half() { return Height / 2; }
}

public static class Floating
{
    static void Helper() { }

    [Run, With<Lamp>]
    [Without<Camera>]
    public static void Float(in Clock clock, ref Place place, in Hover hover, All<Place> all, Entity self, Game game)
    {
    }
}
"#;

    #[test]
    fn parts_and_runs_are_found_with_their_places() {
        let known = choices(TEXT).unwrap();
        let sheet = read(TEXT, &known).unwrap();
        assert_eq!((sheet.parts.len(), sheet.choices.len()), (1, 1));
        let part = &sheet.parts[0];
        let names: Vec<_> = part.fields.iter().map(|field| field.name.as_str()).collect();
        assert_eq!(names, ["height", "max_speed", "way", "word", "mood"]);
        assert_eq!(part.sharp, "global::Fun.Hover");
        assert_eq!(part.fields[3].rust_value(), "\"a; b { [Part]\".to_owned()");
        assert!(
            part.rust_text()
                .contains("::thrust_play::part!(Hover { height: 0.5, ")
        );
        let [run] = sheet.runs.as_slice() else {
            panic!("{:?}", sheet.runs)
        };
        assert_eq!((run.call.as_str(), run.line), ("global::Fun.Floating.Float", 24));
        assert_eq!(
            (run.with.as_slice(), run.without.as_slice()),
            (&["Lamp".to_owned()][..], &["Camera".to_owned()][..])
        );
        assert_eq!(run.inputs.len(), 6);
        assert_eq!(
            run.inputs[1],
            Input::Own {
                part: "Place".into(),
                writes: true
            }
        );
        assert_eq!(run.inputs[3], Input::All { part: "Place".into() });
    }

    #[test]
    fn mistakes_name_their_line() {
        let wrong = |text: &str| read(text, &[]).unwrap_err();
        assert_eq!(wrong("\n[Part]\npublic struct A { }").line, 2);
        let found =
            wrong("[Part]\npublic partial struct A\n{\n    public int A;\n    public List<int> B;\n}");
        assert_eq!(found.line, 5);
        assert!(found.text.contains("List<int>"));
        assert_eq!(
            wrong("[Part] public partial struct A {\n public float A = Go(); }").line,
            2
        );
        assert_eq!(
            wrong("[Part] public partial struct A {\n public float Type; }").line,
            2
        );
    }
}
