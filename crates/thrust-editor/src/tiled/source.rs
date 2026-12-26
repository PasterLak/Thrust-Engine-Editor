use serde_json::{Map, Value, json};
use std::io::Read;
use std::path::Path;
use thrust_core::{Error, Result};

const DEEPEST: usize = 40;
const LARGEST: u64 = 64 << 20;

#[derive(Default, Debug)]
struct Node {
    name: String,
    marks: Vec<(String, String)>,
    text: String,
    inner: Vec<Node>,
}

pub fn wrong(text: impl Into<String>) -> Error {
    Error::new("editor.tiled", text.into())
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = rest.find(';').filter(|end| *end < 12);
        let letter = known.and_then(|end| match &rest[1..end] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            code => {
                let code = code.strip_prefix('#')?;
                let code = match code.strip_prefix('x') {
                    Some(code) => u32::from_str_radix(code, 16),
                    None => code.parse(),
                };
                char::from_u32(code.ok()?)
            }
        });
        let skipped = letter.and(known).map_or(1, |end| end + 1);
        out.push(letter.unwrap_or('&'));
        rest = &rest[skipped..];
    }
    out + rest
}

fn marks(mut text: &str) -> Option<Vec<(String, String)>> {
    let mut found = Vec::new();
    loop {
        text = text.trim_start();
        if text.is_empty() {
            return Some(found);
        }
        let (name, rest) = text.split_once('=')?;
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|letter| "\"'".contains(*letter))?;
        let (value, rest) = rest[1..].split_once(quote)?;
        found.push((name.trim().to_owned(), plain(value)));
        text = rest;
    }
}

fn end_of(tag: &str) -> Option<usize> {
    let mut quote = None;
    tag.char_indices()
        .find(|(_, letter)| {
            match quote {
                Some(open) if open == *letter => quote = None,
                None if "\"'".contains(*letter) => quote = Some(*letter),
                None => return *letter == '>',
                _ => {}
            }
            false
        })
        .map(|(at, _)| at)
}

fn nodes(text: &str) -> Option<Node> {
    let mut open = vec![Node::default()];
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let top = open.last_mut()?;
        top.text.push_str(&plain(&rest[..at]));
        rest = &rest[at..];
        let skipped = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>"), ("<!", ">")];
        if let Some((from, to)) = skipped.iter().find(|(from, _)| rest.starts_with(from)) {
            let (inside, after) = rest[from.len()..].split_once(to)?;
            if *from == "<![CDATA[" {
                top.text.push_str(inside);
            }
            rest = after;
            continue;
        }
        let end = end_of(rest)?;
        let (tag, after) = (&rest[1..end], &rest[end + 1..]);
        rest = after;
        if let Some(name) = tag.strip_prefix('/') {
            let done = open.pop()?;
            if done.name != name.trim() {
                return None;
            }
            open.last_mut()?.inner.push(done);
            continue;
        }
        let single = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let (name, own) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let node = Node {
            name: name.to_owned(),
            marks: marks(own)?,
            ..Node::default()
        };
        if single {
            open.last_mut()?.inner.push(node);
        } else if open.len() < DEEPEST {
            open.push(node);
        } else {
            return None;
        }
    }
    let mut root = open.pop().filter(|_| open.is_empty())?;
    (root.inner.len() == 1).then(|| root.inner.remove(0))
}

fn points(text: &str) -> Value {
    let pairs = text.split_whitespace().filter_map(|pair| pair.split_once(','));
    pairs.map(|(x, y)| json!({ "x": x, "y": y })).collect()
}

fn add(out: &mut Map<String, Value>, list: &str, value: Value) {
    let list = out.entry(list).or_insert_with(|| json!([]));
    if let Some(list) = list.as_array_mut() {
        list.push(value);
    }
}

fn data(node: Node, out: &mut Map<String, Value>) {
    let kept = |node: Node| {
        if node.inner.is_empty() {
            return Value::String(node.text.trim().to_owned());
        }
        let tiles = node.inner.iter().map(|tile| {
            let gid = tile.marks.iter().find(|(name, _)| name == "gid");
            json!(gid.and_then(|(_, gid)| gid.parse::<u32>().ok()).unwrap_or(0))
        });
        tiles.collect()
    };
    for (name, value) in &node.marks {
        out.insert(name.clone(), value.clone().into());
    }
    if node.inner.iter().any(|inner| inner.name == "chunk") {
        for chunk in node.inner {
            let marks = chunk.marks.iter();
            let mut own: Map<_, _> = marks
                .map(|(name, value)| (name.clone(), value.clone().into()))
                .collect();
            own.insert("data".into(), kept(chunk));
            add(out, "chunks", own.into());
        }
    } else {
        out.insert("data".into(), kept(node));
    }
}

fn shape(node: Node) -> Value {
    let marks = node.marks.into_iter();
    let mut out: Map<_, _> = marks.map(|(name, value)| (name, value.into())).collect();
    let within_tile = node.name == "tile";
    if node.name == "property" && !out.contains_key("value") {
        out.insert("value".into(), node.text.trim().into());
    }
    if node.name == "text" {
        out.insert("text".into(), node.text.into());
    }
    for inner in node.inner {
        let name = inner.name.clone();
        match name.as_str() {
            "data" => data(inner, &mut out),
            "tileset" => add(&mut out, "tilesets", shape(inner)),
            "tile" => add(&mut out, "tiles", shape(inner)),
            "object" => add(&mut out, "objects", shape(inner)),
            "frame" => add(&mut out, "frames", shape(inner)),
            "property" => add(&mut out, "list", shape(inner)),
            "objectgroup" if within_tile => {
                out.insert(name, shape(inner));
            }
            "layer" | "objectgroup" | "imagelayer" | "group" => {
                let mut layer = shape(inner);
                let kind = if name == "layer" { "tilelayer" } else { &name };
                layer["type"] = kind.into();
                add(&mut out, "layers", layer);
            }
            "properties" | "animation" => {
                let list = if name == "animation" { "frames" } else { "list" };
                let own = shape(inner).get(list).cloned();
                out.insert(name, own.unwrap_or_else(|| json!([])));
            }
            "image" => {
                let image = shape(inner);
                for (from, to) in [
                    ("source", "image"),
                    ("width", "imagewidth"),
                    ("height", "imageheight"),
                    ("trans", "transparentcolor"),
                ] {
                    if let Some(value) = image.get(from) {
                        out.insert(to.into(), value.clone());
                    }
                }
            }
            "polygon" | "polyline" => {
                let own = shape(inner);
                out.insert(name, points(word(&own, "points")));
            }
            "ellipse" | "point" => {
                out.insert(name, true.into());
            }
            "text" => {
                out.insert(name, shape(inner));
            }
            _ => {}
        }
    }
    out.into()
}

pub fn word<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

pub fn number(value: &Value, name: &str) -> Option<f64> {
    let own = value.get(name)?;
    let read = || own.as_str()?.trim().parse().ok();
    own.as_f64().or_else(read).filter(|own: &f64| own.is_finite())
}

pub fn yes(value: &Value, name: &str, usual: bool) -> bool {
    match value.get(name) {
        Some(Value::Bool(own)) => *own,
        Some(Value::String(own)) => own == "1" || own == "true",
        _ => usual,
    }
}

pub fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub fn read(file: &Path) -> Result<Value> {
    let bytes = std::fs::read(file).map_err(Error::wrap("editor.tiled", file.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let found = if text.starts_with('<') {
        nodes(text).map(shape)
    } else {
        serde_json::from_str(text).ok()
    };
    let found = found.filter(Value::is_object);
    found.ok_or_else(|| wrong(format!("{}: this is not a Tiled file", file.display())))
}

fn unfold(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0);
    let letters = text.bytes().filter(|letter| !letter.is_ascii_whitespace());
    for letter in letters.take_while(|letter| *letter != b'=') {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = held << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

pub fn numbers(data: &Value, encoding: &str, packing: &str) -> Result<Vec<u32>> {
    if let Some(list) = data.as_array() {
        let list = list.iter().map(|gid| gid.as_u64().unwrap_or(0) as u32);
        return Ok(list.collect());
    }
    let text = data.as_str().unwrap_or_default();
    if encoding != "base64" {
        let list = text.split(',').map(|gid| gid.trim().parse().unwrap_or(0));
        return Ok(list.collect());
    }
    let broken = || wrong("the tiles of a layer are damaged");
    let packed = unfold(text).ok_or_else(broken)?;
    let mut bytes = Vec::new();
    match packing {
        "" => bytes = packed,
        "zlib" | "gzip" => {
            let source: Box<dyn Read> = if packing == "zlib" {
                Box::new(flate2::read::ZlibDecoder::new(packed.as_slice()))
            } else {
                Box::new(flate2::read::GzDecoder::new(packed.as_slice()))
            };
            let mut source = source.take(LARGEST);
            source.read_to_end(&mut bytes).map_err(|_| broken())?;
        }
        other => {
            let text = format!("{other} is not supported: choose zlib as Tile Layer Format in Tiled");
            return Err(wrong(text));
        }
    }
    let words = bytes.as_chunks::<4>().0.iter();
    Ok(words.map(|word| u32::from_le_bytes(*word)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_takes_the_shape_of_json() {
        let text = r#"<?xml version="1.0"?><!-- a > b --><map width="2"><layer name="a &amp; &#x41;>"><data encoding="csv">
1,2</data></layer><objectgroup name="o"><object id="1" x="3"><polygon points="0,0 4,-2.5"/></object></objectgroup></map>"#;
        let map = shape(nodes(text).unwrap());
        assert_eq!(number(&map, "width"), Some(2.0));
        let layers = list(&map, "layers");
        assert_eq!(word(&layers[0], "name"), "a & A>");
        assert_eq!(numbers(&layers[0]["data"], "csv", "").unwrap(), [1, 2]);
        assert_eq!(word(&layers[1], "type"), "objectgroup");
        let object = &list(&layers[1], "objects")[0];
        assert_eq!(number(&list(object, "polygon")[1], "y"), Some(-2.5));
        for broken in ["<map>", "<map></a>", "<map a=1/>", "</map>", "<", "<a/><b/>", ""] {
            assert!(nodes(broken).is_none(), "{broken}");
        }
    }

    #[test]
    fn packed_tiles_are_read() {
        let read = |text: &str, packing| numbers(&json!(text), "base64", packing);
        assert_eq!(read("AQAAAAIAAIA=", "").unwrap(), [1, 0x8000_0002]);
        assert_eq!(read("eJxjZ4AAJgaGBgAA6ACK", "zlib").unwrap(), [7, 0, 0x8000_0002]);
        assert!(read("eJxjZGBgYGJgaAAAAIoAhA==", "zlib").is_err());
        assert!(read("AQAA", "zstd").is_err());
        assert!(read("?", "").is_err());
    }
}
