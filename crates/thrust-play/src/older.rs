use crate::signals::STAY;
use thrust_reflect::Value;

const PRESS: &str = "Press";
const SIGNALS: &str = "Signals";
const NAMED: [(&str, &str); 3] = [("saves", "Save"), ("loads", "Load"), ("rebinds", "Rebind")];

fn connection(does: &str, to: &str, what: &str) -> Value {
    let words = [
        ("when", "Click"),
        ("of", ""),
        ("does", does),
        ("to", to),
        ("what", what),
    ];
    let words = words.map(|(name, word)| (name.to_owned(), Value::from(word)));
    let rest = [
        ("wait".to_owned(), Value::from(0.0)),
        ("once".to_owned(), false.into()),
    ];
    words.into_iter().chain(rest).collect()
}

fn wishes(press: &mut Value) -> Vec<Value> {
    let Some(press) = press.as_object_mut() else {
        return Vec::new();
    };
    let mut take = |field: &str| press.remove(field).unwrap_or_default();
    let named = |value: Value| value.as_str().filter(|name| !name.is_empty()).map(str::to_owned);
    let mut found = Vec::new();
    for (field, does) in NAMED {
        found.extend(named(take(field)).map(|name| connection(does, "", &name)));
    }
    if take("closes") == true {
        found.push(connection("Close", "", ""));
    }
    found.extend(named(take("opens")).map(|menu| connection("Open", &menu, STAY)));
    found.extend(named(take("scene")).map(|scene| connection("Scene", "", &scene)));
    if take("quits") == true {
        found.push(connection("Quit", "", ""));
    }
    found
}

pub fn renew(parts: &mut Value) {
    let found = parts.get_mut(PRESS).map(wishes).unwrap_or_default();
    if found.is_empty() {
        return;
    }
    let old = parts[SIGNALS]["list"].take();
    let old = old.as_array().cloned().unwrap_or_default();
    parts[SIGNALS]["list"] = old.into_iter().chain(found).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(pairs: &[(&str, Value)]) -> Value {
        let pairs = pairs.iter();
        pairs
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    fn deeds(parts: &Value) -> Vec<[String; 3]> {
        let signals = parts[SIGNALS]["list"].as_array().into_iter().flatten();
        signals
            .map(|signal| ["does", "to", "what"].map(|field| signal[field].as_str().unwrap().to_owned()))
            .collect()
    }

    #[test]
    fn what_a_button_once_did_becomes_connections() {
        let press = list(&[
            ("scene", "Cave".into()),
            ("message", "go".into()),
            ("opens", "Options#4".into()),
            ("closes", true.into()),
            ("quits", true.into()),
            ("saves", "game".into()),
            ("loads", "old".into()),
            ("rebinds", "Jump".into()),
            ("grow", 0.2.into()),
        ]);
        let known = list(&[("list", vec![connection("Hide", "", "")].into())]);
        let mut parts = list(&[(PRESS, press), (SIGNALS, known)]);
        renew(&mut parts);
        let wanted = [
            ["Hide", "", ""],
            ["Save", "", "game"],
            ["Load", "", "old"],
            ["Rebind", "", "Jump"],
            ["Close", "", ""],
            ["Open", "Options#4", "open"],
            ["Scene", "", "Cave"],
            ["Quit", "", ""],
        ];
        assert_eq!(deeds(&parts), wanted);
        assert_eq!(
            parts[PRESS],
            list(&[("message", "go".into()), ("grow", 0.2.into())])
        );
        let once = parts.clone();
        renew(&mut parts);
        assert_eq!(parts, once);
    }

    #[test]
    fn a_button_that_did_nothing_gets_no_connections() {
        let press = list(&[
            ("scene", "".into()),
            ("quits", false.into()),
            ("grow", 0.1.into()),
        ]);
        let mut parts = list(&[(PRESS, press)]);
        renew(&mut parts);
        assert_eq!(parts, list(&[(PRESS, list(&[("grow", 0.1.into())]))]));
        let mut none = Value::Null;
        renew(&mut none);
        assert_eq!(none, Value::Null);
    }
}
