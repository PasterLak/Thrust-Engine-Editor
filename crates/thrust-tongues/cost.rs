const COST: &[(&str, &str)] = &[
    ("cost_change", r#"{"is":"change","slots":["a","1"]}"#),
    ("cost_math", r#"{"is":"set","slots":["a",{"is":"add","slots":[{"is":"multiply","slots":[{"is":"variable","slots":["b"]},"2"]},"1"]}]}"#),
    ("cost_less", r#"{"is":"if","slots":[{"is":"less","slots":[{"is":"variable","slots":["b"]},"0"]}],"arms":[[{"is":"change","slots":["a","1"]}]]}"#),
    ("cost_same", r#"{"is":"if","slots":[{"is":"same","slots":[{"is":"variable","slots":["b"]},"3"]}],"arms":[[{"is":"change","slots":["a","1"]}]]}"#),
    ("cost_same_two", r#"{"is":"if","slots":[{"is":"same","slots":[{"is":"variable","slots":["a"]},{"is":"variable","slots":["b"]}]}],"arms":[[{"is":"change","slots":["a","1"]}]]}"#),
    ("cost_same_text", r#"{"is":"if","slots":[{"is":"same","slots":[{"is":"variable","slots":["t"]},"a longer word than most"]}],"arms":[[{"is":"change","slots":["a","1"]}]]}"#),
    ("cost_set_text", r#"{"is":"set","slots":["u",{"is":"variable","slots":["t"]}]}"#),
    ("cost_join", r#"{"is":"set","slots":["u",{"is":"join","slots":["Score: ",{"is":"variable","slots":["b"]}]}]}"#),
    ("cost_write", r#"{"is":"write","slots":[{"is":"variable","slots":["t"]}]}"#),
    ("cost_item", r#"{"is":"if","slots":[{"is":"list_has","slots":["l",{"is":"variable","slots":["t"]}]}],"arms":[[{"is":"change","slots":["a","1"]}]]}"#),
    ("cost_turn", r#"{"is":"turn_right","slots":["1"]}"#),
    ("cost_around", r#"{"is":"spin","slots":["90","around y"]}"#),
    ("cost_shift", r#"{"is":"change_x","slots":["0.1"]}"#),
    ("cost_distance", r#"{"is":"set","slots":["a",{"is":"distance","slots":["Ball"]}]}"#),
    ("cost_random", r#"{"is":"set","slots":["a",{"is":"random","slots":["1","6"]}]}"#),
    ("cost_key", r#"{"is":"if","slots":[{"is":"key_down","slots":["space","held down"]}],"arms":[[{"is":"change","slots":["a","1"]}]]}"#),
    ("cost_value", r#"{"is":"set","slots":["a",{"is":"value_at","slots":["my.Bar.value"]}]}"#),
    ("cost_put", r#"{"is":"put_value","slots":["my.Bar.value","2"]}"#),
];

fn cost_script(line: &str) -> String {
    let own = |name: &str, kind: &str, start: &str| {
        format!(r#"{{"name":"{name}","kind":"{kind}","start":"{start}","shared":false}}"#)
    };
    let variables = [
        own("a", "number", "0"),
        own("b", "number", "2.5"),
        own("t", "text", "a longer word than many"),
        own("u", "text", ""),
        own("l", "list", "one, two, three"),
    ];
    let blocks = std::iter::once(r#"{"is":"when_step"}"#).chain([line; 10]);
    format!(
        r#"{{"version":1,"variables":[{}],"stacks":[{{"at":[0,0],"blocks":[{}]}}]}}"#,
        variables.join(","),
        blocks.collect::<Vec<_>>().join(",")
    )
}
