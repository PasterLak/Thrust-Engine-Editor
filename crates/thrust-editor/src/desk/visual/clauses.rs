use super::read::{Is, Item};
use super::tokens::{COMPARES, Sort, Span, Token, line_start};

fn said<'t>(text: &'t str, token: Option<&Token>) -> &'t str {
    token.map_or("", |token| &text[token.at[0]..token.at[1]])
}

fn span(tokens: &[Token], near: usize) -> Span {
    match (tokens.first(), tokens.last()) {
        (Some(first), Some(last)) => [first.at[0], last.at[1]],
        _ => [near; 2],
    }
}

fn is_name(text: &str, token: Option<&Token>) -> bool {
    let word = token.is_some_and(|token| token.sort == Sort::Word);
    word && !said(text, token).starts_with(|first: char| first == '_' || first.is_uppercase())
}

fn is_term(token: Option<&Token>) -> bool {
    token.is_some_and(|token| matches!(token.sort, Sort::Word | Sort::Number | Sort::Quoted))
}

fn is_atom(text: &str, tokens: &[Token]) -> bool {
    if !is_name(text, tokens.first()) {
        return false;
    }
    let count = tokens.len();
    if count < 4 || !count.is_multiple_of(2) {
        return count == 1;
    }
    let mut inner = tokens[2..count - 1].iter().enumerate();
    let ends = said(text, tokens.get(1)) == "(" && said(text, tokens.last()) == ")";
    ends && inner.all(|(index, token)| match index % 2 {
        0 => is_term(Some(token)),
        _ => said(text, Some(token)) == ",",
    })
}

fn sort_of(text: &str, tokens: &[Token]) -> Is {
    if COMPARES.contains(&said(text, tokens.get(1))) {
        Is::Compares
    } else if said(text, tokens.first()) == "not"
        && tokens.get(1).is_some_and(|token| token.sort == Sort::Word)
    {
        Is::Fails
    } else {
        Is::Holds
    }
}

fn fits(text: &str, is: Is, tokens: &[Token]) -> bool {
    match is {
        Is::Compares => tokens.len() == 3 && is_term(tokens.first()) && is_term(tokens.last()),
        Is::Fails => is_atom(text, &tokens[1..]),
        _ => is_atom(text, tokens),
    }
}

fn literal(text: &str, tokens: &[Token], near: usize) -> Item {
    let is = sort_of(text, tokens);
    let whole = span(tokens, near);
    let mut own = Item::new(is, whole);
    own.words.push(whole);
    if fits(text, is, tokens) {
        own
    } else {
        own.faulty("visual.wrong.condition")
    }
}

fn clause(text: &str, tokens: &[Token], ended: bool) -> Item {
    let body = if ended {
        &tokens[..tokens.len() - 1]
    } else {
        tokens
    };
    let start = tokens.first().map_or(0, |token| token.at[0]);
    let arrow = body.iter().position(|token| said(text, Some(token)) == ":-");
    let law = matches!(said(text, body.first()), "never" | "always")
        && !matches!(said(text, body.get(1)), "" | "(" | ":-");
    let never = law && said(text, body.first()) == "never";
    let arrow = if never { Some(0) } else { arrow };
    let head = if never {
        &body[..1]
    } else {
        &body[..arrow.unwrap_or(body.len())]
    };
    let mut own = Item::new(Is::Rule, span(tokens, start));
    own.words.push(span(head, start));
    if !never && !is_atom(text, &head[usize::from(law)..]) {
        own = own.faulty("visual.wrong.head");
    }
    if let Some(arrow) = arrow {
        let rest = &body[arrow + 1..];
        let mut near = body[arrow].at[1];
        let end = if ended {
            tokens.last().map(|token| token.at[0])
        } else {
            body.last().map(|token| token.at[1])
        };
        own.inside = Some([near, end.unwrap_or(near)]);
        let (mut depth, mut from) = (0, 0);
        for (index, token) in rest.iter().enumerate() {
            match said(text, Some(token)) {
                "(" => depth += 1,
                ")" => depth -= 1,
                "," if depth <= 0 => {
                    own.kids.push(literal(text, &rest[from..index], near));
                    (from, near) = (index + 1, token.at[1]);
                }
                _ => {}
            }
        }
        own.kids.push(literal(text, &rest[from..], near));
    }
    if ended {
        own
    } else {
        own.faulty("visual.wrong.dot")
    }
}

pub fn read(text: &str, tokens: &[Token]) -> Vec<Item> {
    let (mut items, mut from) = (Vec::new(), 0);
    for (index, token) in tokens.iter().enumerate() {
        if index > from {
            let before = said(text, tokens.get(index - 1));
            let fresh = token.at[0] == line_start(text, token.at[0]);
            if fresh && is_name(text, Some(token)) && !matches!(before, "," | ":-" | "(") {
                items.push(clause(text, &tokens[from..index], false));
                from = index;
            }
        }
        if said(text, Some(token)) == "." {
            items.push(clause(text, &tokens[from..=index], true));
            from = index + 1;
        }
    }
    if from < tokens.len() {
        items.push(clause(text, &tokens[from..], false));
    }
    items
}
