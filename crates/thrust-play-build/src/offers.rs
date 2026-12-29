use crate::script::lexer::{Sort, Token, tokens};
use crate::script::thrust::Asked;
use crate::sharp::Trouble;
use std::collections::BTreeMap;

const WAY: &str = "write function common.mix(self, one, two)";

#[derive(Debug, Default, PartialEq)]
pub struct Offers {
    pub asked: Vec<Asked>,
    pub gives: Vec<(String, usize)>,
}

struct Page<'t> {
    text: &'t str,
    all: Vec<Token>,
}

impl<'t> Page<'t> {
    fn word(&self, at: usize) -> &'t str {
        self.all.get(at).map_or("", |own| &self.text[own.from..own.to])
    }

    fn reads(&self, from: usize, wanted: &[&str]) -> bool {
        let mut words = wanted.iter().enumerate();
        words.all(|(more, word)| match self.all.get(from + more) {
            Some(own) if own.sort == Sort::Text => false,
            _ => self.word(from + more) == *word,
        })
    }

    fn is_name(&self, at: usize) -> bool {
        self.all.get(at).is_some_and(|own| own.sort == Sort::Name)
    }

    fn line(&self, at: usize) -> usize {
        self.all.get(at).map_or(1, |own| own.line)
    }

    fn part(&self, at: usize) -> Option<(String, usize)> {
        let before = at.checked_sub(1).map_or("", |before| self.word(before));
        if self.word(at) != "common" || !self.is_name(at) || matches!(before, "." | ":" | "function") {
            return None;
        }
        let opened = usize::from(self.reads(at + 1, &["("]));
        let own = self.all.get(at + 1 + opened)?;
        let closed = opened == 0 || self.reads(at + 3, &[")"]);
        (own.sort == Sort::Text && closed).then(|| (own.given.clone(), at + 2 + opened * 2))
    }

    fn given(&self, open: usize) -> Option<Vec<usize>> {
        let (mut depth, mut places) = (0_usize, vec![open + 1]);
        for at in open..self.all.len() {
            if self.all[at].sort == Sort::Text {
                continue;
            }
            match self.word(at) {
                "(" | "{" | "[" | "function" | "do" | "then" | "repeat" => depth += 1,
                ")" if depth == 1 => {
                    let empty = places.len() == 1 && at == open + 1;
                    return Some(if empty { Vec::new() } else { places });
                }
                ")" | "}" | "]" | "end" | "until" | "elseif" => depth = depth.saturating_sub(1),
                "," if depth == 1 => places.push(at + 1),
                "..." if depth == 1 => return None,
                _ => {}
            }
        }
        None
    }

    fn call(&self, part: &str, at: usize) -> Result<Option<Asked>, Trouble> {
        if !self.reads(at, &["."]) || !self.is_name(at + 1) || !self.reads(at + 2, &["("]) {
            return Ok(None);
        }
        let (name, line) = (self.word(at + 1), self.line(at + 1));
        let Some(given) = self.given(at + 2) else {
            return Ok(None);
        };
        if given.is_empty() {
            let text = format!("the first value is the thing: common(\"{part}\").{name}(self)");
            return Err(Trouble { line, text });
        }
        Ok(Some(Asked {
            given: Vec::new(),
            part: part.to_owned(),
            name: name.to_owned(),
            count: given.len() - 1,
            line,
        }))
    }

    fn offer(&self, at: usize) -> Result<Option<(String, usize)>, Trouble> {
        let starts = self.reads(at, &["function", "common", "."]);
        if !starts || !self.is_name(at + 3) || !self.reads(at + 4, &["("]) {
            return Ok(None);
        }
        let given = self.given(at + 4);
        let given = given.filter(|given| given.first().is_some_and(|first| self.word(*first) == "self"));
        let given = given.ok_or_else(|| Trouble {
            line: self.line(at),
            text: WAY.to_owned(),
        })?;
        Ok(Some((self.word(at + 3).to_owned(), given.len() - 1)))
    }
}

pub fn read(text: &str) -> Result<Offers, Trouble> {
    let mut found = Offers::default();
    if !text.contains("common") {
        return Ok(found);
    }
    let Ok((all, _)) = tokens(text) else {
        return Ok(found);
    };
    let page = Page { text, all };
    let mut hands: BTreeMap<&str, String> = BTreeMap::new();
    for at in 0..page.all.len() {
        if let Some(offer) = page.offer(at)? {
            found.gives.push(offer);
        } else if let Some((part, after)) = page.part(at) {
            found.asked.extend(page.call(&part, after)?);
            if at >= 3
                && page.reads(at - 3, &["local"])
                && page.reads(at - 1, &["="])
                && !page.reads(after, &["."])
            {
                hands.insert(page.word(at - 2), part);
            }
        } else if page.is_name(at)
            && !page.reads(at.saturating_sub(1), &["."])
            && let Some(part) = hands.get(page.word(at))
        {
            found.asked.extend(page.call(part, at + 1)?);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_and_offers_are_read_from_lua() {
        let text = "local far = common(\"Far Tools\")\n\
                    function common.mix(self, one, two)\n return (one + two) / 2\nend\n\
                    function common.none(self) end\n\
                    -- common(\"Note\").mix(self)\n\
                    local a = common(\"Tools\").half(self, { 1, 2 }, max(1, 2), function(a, b) return a, b end)\n\
                    far.away(self)\nfar.many(self, ...)\nlocal b = other.common(\"No\").x()\n";
        let found = read(text).unwrap();
        assert_eq!(found.gives, [("mix".to_owned(), 2), ("none".to_owned(), 0)]);
        let asked: Vec<_> = found
            .asked
            .iter()
            .map(|own| (own.part.as_str(), own.name.as_str(), own.count, own.line))
            .collect();
        assert_eq!(asked, [("Tools", "half", 3, 7), ("Far Tools", "away", 0, 8)]);
    }

    #[test]
    fn the_thing_comes_first() {
        let wrong = |text: &str| read(text).unwrap_err();
        assert_eq!(wrong("\nfunction common.mix(one, two) end").line, 2);
        assert!(
            wrong("function common.mix(self, ...) end")
                .text
                .contains("common.mix(self")
        );
        assert!(wrong("common(\"Tools\").mix()").text.contains("(self)"));
    }
}
