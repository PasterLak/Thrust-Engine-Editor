const PLACES: usize = 8;
pub const GRAPH: &str = "//graph ";
const TAKEN: [&str; 15] = [
    "place",
    "view",
    "uv",
    "time",
    "away",
    "normal",
    "color",
    "glow",
    "roughness",
    "metal",
    "shade",
    "dress",
    "Dress",
    "surface",
    "main",
];

pub fn is_taken(name: &str) -> bool {
    TAKEN.contains(&name)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Dial {
    pub name: String,
    pub usual: Vec<f32>,
    first: usize,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shade {
    pub dials: Vec<Dial>,
    pub source: String,
    pub moves: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Flaw {
    pub line: u32,
    pub text: String,
}

fn values(text: &str, count: usize) -> Option<Vec<f32>> {
    let text = text.trim();
    let inner = match text.split_once('(') {
        Some((_, rest)) => rest.strip_suffix(')')?,
        None => text,
    };
    let numbers: Option<Vec<f32>> = inner
        .split(',')
        .map(|number| number.trim().trim_end_matches('f').parse().ok())
        .collect();
    let mut numbers = numbers?;
    if numbers.len() == 1 {
        numbers.resize(count, numbers[0]);
    }
    (numbers.len() == count).then_some(numbers)
}

fn room(used: &mut [bool; PLACES], count: usize) -> Option<usize> {
    let first = [0, 4].into_iter().find_map(|half| {
        let mut starts = half..=half + 4 - count;
        starts.find(|start| used[*start..start + count].iter().all(|used| !used))
    })?;
    used[first..first + count].fill(true);
    Some(first)
}

fn dial(line: &str, used: &mut [bool; PLACES]) -> Result<Dial, String> {
    let (inner, _) = line.split_once(';').ok_or("a semicolon is missing")?;
    let (head, usual) = match inner.split_once('=') {
        Some((head, usual)) => (head, Some(usual)),
        None => (inner, None),
    };
    let words: Vec<_> = head.split_whitespace().skip(1).collect();
    let [kind, name] = words[..] else {
        return Err("write it like this: uniform float speed = 1.0;".into());
    };
    let count = match kind {
        "float" => 1,
        "vec2" => 2,
        "vec3" => 3,
        "vec4" => 4,
        _ => return Err(format!("{kind}: a value is a float, vec2, vec3 or vec4")),
    };
    let fits = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    if name.is_empty() || !name.chars().all(fits) || name.starts_with(|first: char| first.is_ascii_digit()) {
        return Err(format!("{name}: not a name"));
    }
    if TAKEN.contains(&name) {
        return Err(format!("{name}: the engine uses this name, pick another one"));
    }
    let usual = match usual {
        Some(usual) => {
            values(usual, count).ok_or_else(|| format!("{name}: the usual value must be plain numbers"))?
        }
        None => vec![0.0; count],
    };
    let first = room(used, count).ok_or("a shader has room for eight numbers")?;
    Ok(Dial {
        name: name.to_owned(),
        usual,
        first,
    })
}

impl Dial {
    fn place(&self) -> String {
        let (half, from) = (self.first / 4, self.first % 4);
        let letters = &"xyzw"[from..from + self.usual.len()];
        format!("surface.values[{half}].{letters}")
    }
}

impl Shade {
    pub fn read(text: &str) -> Result<Self, Flaw> {
        let mut shade = Self::default();
        let mut used = [false; PLACES];
        for (index, line) in text.lines().enumerate() {
            if line.starts_with(GRAPH) {
                shade.source.push('\n');
            } else if line.split_whitespace().next() == Some("uniform") {
                let flaw = |text| Flaw {
                    line: index as u32 + 1,
                    text,
                };
                let dial = dial(line, &mut used).map_err(flaw)?;
                if shade.dials.iter().any(|known| known.name == dial.name) {
                    return Err(flaw(format!("{}: there are two of them", dial.name)));
                }
                let place = dial.place();
                shade.source.push_str(&format!("#define {} {place}\n", dial.name));
                shade.dials.push(dial);
            } else {
                let code = line.split("//").next().unwrap_or_default();
                shade.moves |= code.contains(".time");
                shade.source.push_str(line);
                shade.source.push('\n');
            }
        }
        if !text.contains("dressSurface") {
            return Err(Flaw {
                line: 1,
                text: "void dressSurface(inout Dress dress) is missing".into(),
            });
        }
        for dial in &shade.dials {
            shade.source.push_str(&format!("#undef {}\n", dial.name));
        }
        Ok(shade)
    }

    pub fn numbers(&self, own: impl Fn(&str, usize) -> Option<f32>) -> [f32; PLACES] {
        let mut all = [0.0; PLACES];
        for dial in &self.dials {
            for (index, usual) in dial.usual.iter().enumerate() {
                all[dial.first + index] = own(&dial.name, index).unwrap_or(*usual);
            }
        }
        all
    }
}

pub fn flaws(report: &str) -> Vec<Flaw> {
    let numbers = |line: &str| -> Vec<(usize, u32)> {
        let mut found = Vec::new();
        let mut at = 0;
        for piece in line.split(|letter: char| !letter.is_ascii_digit()) {
            if let Ok(number) = piece.parse() {
                found.push((at + piece.len(), number));
            }
            at += piece.len() + 1;
        }
        found
    };
    let mut all: Vec<Flaw> = Vec::new();
    for line in report.lines() {
        let low = line.to_lowercase();
        let Some(word) = low.find("error") else { continue };
        let numbers = numbers(line);
        let near: Vec<_> = match numbers.iter().filter(|(end, _)| *end <= word).count() {
            0 => numbers.iter().filter(|(end, _)| *end > word).take(2).collect(),
            _ => numbers.iter().filter(|(end, _)| *end <= word).take(2).collect(),
        };
        let [_, (end, number)] = near[..] else { continue };
        let text = line[(*end).max(word)..].trim_start_matches(|letter: char| !letter.is_alphabetic());
        let text = text.strip_prefix("error").unwrap_or(text);
        let text = text.trim_start_matches([':', ' ']);
        if !all.iter().any(|flaw| flaw.line == *number) {
            all.push(Flaw {
                line: *number,
                text: text.to_owned(),
            });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAVA: &str = "uniform float speed = 0.5;
uniform vec3 hot = vec3(1.0, 0.4, 0.1);
uniform vec2 size = vec2(3.0);
void dressSurface(inout Dress dress) {
    dress.glow = hot * sin(dress.time * speed);
}";

    #[test]
    fn values_get_places_and_lines_stay_where_they_are() {
        let shade = Shade::read(LAVA).unwrap();
        let lines: Vec<_> = shade.source.lines().collect();
        assert_eq!(lines[0], "#define speed surface.values[0].x");
        assert_eq!(lines[1], "#define hot surface.values[0].yzw");
        assert_eq!(lines[2], "#define size surface.values[1].xy");
        assert_eq!(lines[3], "void dressSurface(inout Dress dress) {");
        assert!(shade.moves);
        let numbers = shade.numbers(|name, index| match name {
            "speed" => Some(2.0),
            "size" => Some([4.0, 5.0][index]),
            _ => None,
        });
        assert_eq!(numbers, [2.0, 1.0, 0.4, 0.1, 4.0, 5.0, 0.0, 0.0]);
    }

    #[test]
    fn mistakes_name_their_line() {
        let line =
            |text: &str| Shade::read(&format!("\n{text}\nvoid dressSurface")).map_err(|flaw| flaw.line);
        assert_eq!(line("uniform float time = 1.0;"), Err(2));
        assert_eq!(line("uniform mat4 turn;"), Err(2));
        assert_eq!(line("uniform float speed = 1.0"), Err(2));
        assert!(line("uniform float speed;").is_ok());
        assert_eq!(Shade::read("").map_err(|flaw| flaw.line), Err(1));
    }

    #[test]
    fn the_words_of_every_driver_are_understood() {
        let line = |text: &str| flaws(text).first().map(|flaw| (flaw.line, flaw.text.clone()));
        let nvidia = "0(12) : error C1503: undefined variable \"foo\"";
        assert_eq!(line(nvidia).unwrap().0, 12);
        assert!(line(nvidia).unwrap().1.contains("undefined variable"));
        let mesa = "0:7(9): error: `foo' undeclared";
        assert_eq!(line(mesa).unwrap(), (7, "`foo' undeclared".into()));
        let intel = "ERROR: 0:5: 'foo' : undeclared identifier";
        assert_eq!(line(intel).unwrap(), (5, "foo' : undeclared identifier".into()));
        assert!(flaws("all is well").is_empty());
    }
}
