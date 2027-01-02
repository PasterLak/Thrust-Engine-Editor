use crate::signals::{MORE, Row, pick};
use crate::work::Work;
use serde_json::{Value, json};
use thrust_play::ANY_MOVE;
use thrust_wire::text;

pub const PART: &str = "MoveRules";
pub const FIELDS: [&str; 7] = ["from", "press", "only", "ended", "to", "repeat", "fade"];

pub fn rows(work: &Work, value: &Value) -> Vec<(String, Row, Value)> {
    let look = work.part(work.selection, "Look");
    let model = look.as_ref().map(|look| text(look, "model")).unwrap_or_default();
    let moves = || work.moves.get(model).cloned().unwrap_or_default();
    let list = value.get("list").and_then(Value::as_array);
    let mut rows = Vec::new();
    for (index, rule) in list.into_iter().flatten().enumerate() {
        for field in FIELDS {
            let row = match field {
                "from" => pick(&["", ANY_MOVE], moves()),
                "to" => pick(&[""], moves()),
                "press" => pick(&[""], work.actions()),
                "only" => Row::Words,
                "fade" => Row::Number,
                "repeat" if text(rule, "to").is_empty() => continue,
                _ => Row::Switch,
            };
            let own = rule.get(field).cloned().unwrap_or_default();
            rows.push((format!("{index}.{field}"), row, own));
        }
    }
    rows.push((MORE.into(), Row::Words, Value::Null));
    rows
}

pub fn title(work: &Work, field: &str) -> String {
    let field = field.rsplit('.').next().unwrap_or(field);
    work.word("moving", field)
}

pub fn shown(work: &Work, field: &str, choice: &str) -> String {
    match (field.rsplit('.').next().unwrap_or(field), choice) {
        ("press", "") => "—".into(),
        (_, "") => work.t("moving.walks").into(),
        (_, ANY_MOVE) => work.t("moving.any").into(),
        _ => choice.to_owned(),
    }
}

pub fn blank() -> Value {
    json!({
        "from": "", "press": "", "only": "", "ended": false, "to": "", "repeat": false, "fade": 0.2,
    })
}
