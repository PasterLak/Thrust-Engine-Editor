use super::read::{Is, Item, Sheet, Trail};
use super::tokens::{Dialect, Span, differ, flat, line_end, line_start, tokens};

const WIDEST: usize = 100;
const STEP: &str = "    ";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Done {
    pub text: String,
    pub trail: Trail,
}

pub type Outcome = Result<Done, &'static str>;

const BREAKS: &str = "visual.breaks";

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

fn put(text: &str, [from, to]: Span, new: &str) -> String {
    format!("{}{new}{}", &text[..from], &text[to..])
}

fn cut(text: &str, [mut from, mut to]: Span) -> String {
    let (start, end) = (line_start(text, from), line_end(text, to));
    let (before, after) = (blank(&text[start..from]), blank(&text[to..end]));
    if before && after {
        if end < text.len() {
            (from, to) = (start, end + 1);
        } else {
            (from, to) = (start.saturating_sub(1), end);
        }
    } else if before {
        to += text[to..end].len() - text[to..end].trim_start().len();
    } else {
        from = start + text[start..from].trim_end().len();
    }
    put(text, [from, to], "")
}

fn indent_at(text: &str, at: usize) -> &str {
    let start = line_start(text, at);
    let own = &text[start..line_end(text, start)];
    &own[..own.len() - own.trim_start().len()]
}

fn apart(all: &[Span], [from, to]: Span) -> [&[Span]; 3] {
    let first = all.partition_point(|own| own[1] <= from);
    let last = all.partition_point(|own| own[0] < to).max(first);
    [&all[..first], &all[first..last], &all[last..]]
}

fn keeps_others(sheet: &Sheet, next: &Sheet, [from, to]: Span, end: usize) -> bool {
    let shifted = |one: &[Span], two: &[Span]| {
        let moved = |(one, two): (&Span, &Span)| one.map(|at| at + end - to) == *two;
        one.len() == two.len() && one.iter().zip(two).all(moved)
    };
    let spans = |sheet: &Sheet| sheet.tokens.iter().map(|token| token.at).collect::<Vec<_>>();
    let (old, new) = (spans(sheet), spans(next));
    let (old, new) = (apart(&old, [from, to]), apart(&new, [from, end]));
    let notes = (apart(&sheet.notes, [from, to]), apart(&next.notes, [from, end]));
    old[0] == new[0]
        && shifted(old[2], new[2])
        && new[1].iter().all(|own| own[1] <= end)
        && notes.0[0] == notes.1[0]
        && notes.0[1].len() == notes.1[1].len()
        && shifted(notes.0[2], notes.1[2])
}

fn covers(items: &[Item], [from, to]: Span) -> bool {
    items.iter().any(|item| item.whole[0] == from) && items.iter().any(|item| item.whole[1] == to)
}

pub fn shown(sheet: &Sheet, item: &Item, slot: usize) -> String {
    let words = item.words.get(slot);
    words.map_or_else(String::new, |words| flat(&sheet.text, *words, &sheet.notes).text)
}

pub fn change(sheet: &Sheet, trail: &[usize], slot: usize, text: &str) -> Outcome {
    let item = sheet.at(trail).ok_or(BREAKS)?;
    let own = *item.words.get(slot).ok_or(BREAKS)?;
    let text = text.trim();
    let same = Done {
        text: sheet.text.clone(),
        trail: trail.to_vec(),
    };
    if text.is_empty() {
        return match item.is {
            Is::Deed | Is::Wait | Is::Broken | Is::Holds | Is::Fails | Is::Compares => delete(sheet, trail),
            Is::When if slot == 1 => {
                let word = sheet.token_before(own[0]).ok_or(BREAKS)?;
                let text = cut(&sheet.text, [word.at[0], own[1]]);
                Ok(Done { text, ..same })
            }
            _ => Ok(same),
        };
    }
    if own[0] == own[1] {
        let next = sheet.text[own[0]..].starts_with(char::is_whitespace);
        let new = format!(" {text}{}", if next { "" } else { " " });
        let place = [own[0] + 1, own[0] + 1 + text.len()];
        return check(sheet, own, &new, place, (trail, slot));
    }
    let flat = flat(&sheet.text, own, &sheet.notes);
    let Some((place, new)) = flat.change(text) else {
        return Ok(same);
    };
    let holds_note = |note: &Span| note[0] < place[1] && note[1] > place[0];
    if sheet.notes.iter().any(holds_note) {
        return Err("visual.note.inside");
    }
    let end = own[1] - (place[1] - place[0]) + new.len();
    check(sheet, place, &new, [own[0], end], (trail, slot))
}

fn check(sheet: &Sheet, place: Span, new: &str, words: Span, (trail, slot): (&[usize], usize)) -> Outcome {
    let item = sheet.at(trail).ok_or(BREAKS)?;
    let text = put(&sheet.text, place, new);
    let next = Sheet::read(&text, sheet.dialect);
    let found = next.at(trail);
    let same = found.is_some_and(|item| item.words.get(slot) == Some(&words));
    let rows = matches!(
        item.is,
        Is::Deed | Is::Wait | Is::Broken | Is::Holds | Is::Fails | Is::Compares
    );
    let several = rows && covers(next.siblings(trail), words);
    let own = item.words[slot];
    let end = own[1] + new.len() - (place[1] - place[0]);
    if (same || several) && keeps_others(sheet, &next, own, end) {
        let trail = trail.to_vec();
        Ok(Done { text, trail })
    } else {
        Err(BREAKS)
    }
}

fn first_of(trail: &[usize], index: usize) -> Trail {
    let mut next = trail.to_vec();
    if let Some(last) = next.last_mut() {
        *last = index;
    }
    next
}

pub fn delete(sheet: &Sheet, trail: &[usize]) -> Outcome {
    let item = sheet.at(trail).ok_or(BREAKS)?;
    let index = *trail.last().ok_or(BREAKS)?;
    let above = first_of(trail, index.saturating_sub(1));
    let text = match item.is {
        Is::If => return delete(sheet, &trail[..trail.len() - 1]),
        Is::Holds | Is::Fails | Is::Compares => {
            let sign = if index + 1 < sheet.siblings(trail).len() {
                sheet.tokens.iter().find(|token| token.at[0] >= item.whole[1])
            } else {
                sheet.tokens.iter().rfind(|token| token.at[1] <= item.whole[0])
            };
            let sign = sign.ok_or(BREAKS)?.at;
            let [first, last] = if sign[0] < item.whole[0] {
                [sign, item.whole]
            } else {
                [item.whole, sign]
            };
            if blank(&sheet.text[first[1]..last[0]]) {
                cut(&sheet.text, [first[0], last[1]])
            } else {
                cut(&cut(&sheet.text, last), first)
            }
        }
        _ => cut(&sheet.text, item.whole),
    };
    Ok(Done { text, trail: above })
}

fn unit(sheet: &Sheet, item: &Item) -> Option<Span> {
    let text = &sheet.text;
    let [from, to] = item.whole;
    let start = line_start(text, from);
    let end = sheet.note_after(to).map_or(to, |note| note[1]);
    if !blank(&text[start..from]) || !blank(&text[end..line_end(text, end)]) {
        return None;
    }
    let above = sheet.notes_above(from);
    let first = above.first().filter(|_| sheet.dialect == Dialect::Minds);
    Some([first.map_or(start, |note| line_start(text, note[0])), end])
}

pub fn swap(sheet: &Sheet, trail: &[usize], other: usize) -> Outcome {
    let index = *trail.last().ok_or(BREAKS)?;
    let all = sheet.siblings(trail);
    let [low, high] = [index.min(other), index.max(other)];
    let (Some(one), Some(two)) = (all.get(low), all.get(high).filter(|_| low < high)) else {
        return Err(BREAKS);
    };
    let arms = |item: &Item| matches!(item.is, Is::If | Is::ElseIf);
    let [first, second] = if arms(one) || one.is == Is::Else || two.is == Is::Else {
        if !(arms(one) && arms(two)) {
            return Err(BREAKS);
        }
        [one, two].map(|item| [item.words[0][0], item.whole[1]])
    } else {
        match (unit(sheet, one), unit(sheet, two)) {
            (Some(one), Some(two)) if one[1] <= two[0] => [one, two],
            _ => [one.whole, two.whole],
        }
    };
    let text = &sheet.text;
    let (above, below) = (sheet.said(first), sheet.said(second));
    let between = &text[first[1]..second[0]];
    let text = format!(
        "{}{below}{between}{above}{}",
        &text[..first[0]],
        &text[second[1]..]
    );
    let trail = first_of(trail, other);
    Ok(Done { text, trail })
}

fn long(text: &str, at: usize, new: &str) -> bool {
    let line = &text[line_start(text, at)..line_end(text, at)];
    line.chars().count() + new.chars().count() > WIDEST
}

fn spread(sheet: &Sheet, kids: &[Item], inside: Span, new: &str) -> String {
    let outer = indent_at(&sheet.text, inside[0]);
    let own = kids.iter().map(|kid| sheet.said(kid.whole)).chain([new]);
    let lines: String = own.map(|own| format!("\n{outer}{STEP}{own}")).collect();
    put(&sheet.text, inside, &format!("{lines}\n{outer}"))
}

pub fn add(sheet: &Sheet, above: &[usize], index: usize, new: &str) -> Outcome {
    let new = new.trim();
    if new.is_empty() {
        return Err(BREAKS);
    }
    let text = &sheet.text;
    let mut trail = above.to_vec();
    trail.push(index);
    let done = |text: String| finish(sheet, text, new, trail.clone());
    if above.is_empty() {
        return done(top(sheet, index, new));
    }
    let item = sheet.at(above).ok_or(BREAKS)?;
    if item.is == Is::Rule {
        return done(condition(sheet, item, index, new));
    }
    let inside = item.inside.ok_or(BREAKS)?;
    let single = !sheet.said(inside).contains('\n');
    let Some(last) = index.checked_sub(1).and_then(|last| item.kids.get(last)) else {
        if single && new.contains('{') || !single && blank(sheet.said(inside)) {
            return done(spread(sheet, &[], inside, new));
        }
        if single {
            return done(put(text, inside, &format!(" {new} ")));
        }
        let end = inside[0] + sheet.said(inside).trim_end().len();
        let outer = indent_at(text, inside[0]);
        return done(put(text, [end; 2], &format!("\n{outer}{STEP}{new}")));
    };
    let bodied = new.contains('{') || long(text, last.whole[0], new);
    if single && bodied && last.whole[1] <= inside[1] && index == item.kids.len() {
        return done(spread(sheet, &item.kids, inside, new));
    }
    let end = sheet.note_after(last.whole[1]);
    let place = end.map_or(last.whole[1], |note| note[1]);
    let ends_line = blank(&text[place..line_end(text, place)]);
    if end.is_none() && !ends_line {
        return done(put(text, [place; 2], &format!(" {new}")));
    }
    let start = line_start(text, last.whole[0]);
    let opened = text[start..last.whole[0]].contains('{');
    let indent = format!(
        "{}{}",
        indent_at(text, last.whole[0]),
        if opened { STEP } else { "" }
    );
    done(put(text, [place; 2], &format!("\n{indent}{new}")))
}

fn finish(sheet: &Sheet, text: String, new: &str, trail: Trail) -> Outcome {
    let next = Sheet::read(&text, sheet.dialect);
    let placed = next.at(&trail).map(|item| item.whole);
    let holds = placed.is_some_and(|[from, _]| {
        text[from..].starts_with(new) && covers(next.siblings(&trail), [from, from + new.len()])
    });
    let (own, _) = tokens(new, sheet.dialect);
    let last = |sheet: &Sheet| sheet.siblings(&trail).len();
    if holds && next.tokens.len() >= sheet.tokens.len() + own.len() && last(&next) > last(sheet) {
        Ok(Done { text, trail })
    } else {
        Err(BREAKS)
    }
}

fn top(sheet: &Sheet, index: usize, new: &str) -> String {
    let text = &sheet.text;
    let after = index.checked_sub(1).and_then(|last| sheet.items.get(last));
    if let Some(last) = after.filter(|last| {
        let kin = sheet.relation(last).is_some_and(|name| new.starts_with(name));
        sheet.dialect == Dialect::Rules && (index < sheet.items.len() || kin)
    }) {
        let end = sheet
            .note_after(last.whole[1])
            .map_or(last.whole[1], |note| note[1]);
        return put(text, [end; 2], &format!("\n{new}"));
    }
    let body = text.trim_end();
    let gap = if body.is_empty() { "" } else { "\n\n" };
    format!(
        "{body}{gap}{new}\n{}",
        text[body.len()..].trim_start_matches('\n')
    )
}

fn condition(sheet: &Sheet, item: &Item, index: usize, new: &str) -> String {
    let text = &sheet.text;
    let Some(last) = index.checked_sub(1).and_then(|last| item.kids.get(last)) else {
        let end = item.words[0][1];
        return put(text, [end; 2], &format!(" :- {new}"));
    };
    let end = last.whole[1];
    let gap = if long(text, end, new) {
        format!("\n{STEP}")
    } else {
        " ".to_owned()
    };
    put(text, [end; 2], &format!(",{gap}{new}"))
}

pub fn until(sheet: &Sheet, trail: &[usize], new: &str) -> Outcome {
    let item = sheet.at(trail).filter(|item| item.words.len() == 1);
    let end = item.ok_or(BREAKS)?.words[0][1];
    let text = put(&sheet.text, [end; 2], &format!(" until {}", new.trim()));
    let words = [end + 7, end + 7 + new.trim().len()];
    let next = Sheet::read(&text, sheet.dialect);
    let same = next
        .at(trail)
        .is_some_and(|item| item.words.get(1) == Some(&words));
    if same && keeps_others(sheet, &next, [end; 2], words[1]) {
        let trail = trail.to_vec();
        Ok(Done { text, trail })
    } else {
        Err(BREAKS)
    }
}

pub fn arm(sheet: &Sheet, trail: &[usize], ask: Option<&str>) -> Outcome {
    let all = sheet.siblings(trail);
    let last = all.last().ok_or(BREAKS)?;
    let index = if last.is == Is::Else {
        all.len() - 1
    } else {
        all.len()
    };
    let before = index
        .checked_sub(1)
        .and_then(|last| all.get(last))
        .ok_or(BREAKS)?;
    let new = match ask {
        Some(ask) => format!("else if {} {{ }}", ask.trim()),
        None if index == all.len() => "else { }".to_owned(),
        None => return Err(BREAKS),
    };
    let text = put(&sheet.text, [before.whole[1]; 2], &format!(" {new}"));
    finish(sheet, text, &new, first_of(trail, index))
}

pub fn smallest(old: &str, new: &str) -> Option<(Span, String)> {
    differ(old, new).map(|(span, middle)| (span, middle.to_owned()))
}
