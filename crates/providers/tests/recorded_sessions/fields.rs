use serde_json::Value;
use std::collections::BTreeSet;

pub fn fields(recording: &str) -> BTreeSet<String> {
    let mut fields = BTreeSet::new();
    for line in recording.lines() {
        let line: Value = serde_json::from_str(line).expect("recordings are JSON lines");
        let kinds = [
            "/type",
            "/subtype",
            "/request/subtype",
            "/event/type",
            "/event/delta/type",
        ];
        let kind: Vec<_> = kinds
            .into_iter()
            .filter_map(|name| line.pointer(name)?.as_str())
            .collect();
        add(&line, &kind.join(" "), &mut fields);
    }
    fields
}

fn add(value: &Value, path: &str, fields: &mut BTreeSet<String>) {
    let kind = match value {
        Value::Null => return,
        Value::Object(inner) => {
            for (name, value) in inner {
                add(value, &format!("{path}/{name}"), fields);
            }
            return;
        }
        Value::Array(items) => {
            items
                .iter()
                .for_each(|item| add(item, &format!("{path}/*"), fields));
            "list"
        }
        Value::Bool(_) => "true or false",
        Value::Number(_) => "number",
        Value::String(_) => "text",
    };
    fields.insert(format!("{path} ({kind})"));
}

#[test]
fn each_kind_of_line_has_its_own_fields() {
    let recording = r#"{"type":"system","subtype":"init","tools":["a"],"cwd":null}
{"type":"user","message":{"is_error":true}}"#;
    let found: Vec<_> = fields(recording).into_iter().collect();
    assert_eq!(
        found,
        [
            "system init/subtype (text)",
            "system init/tools (list)",
            "system init/tools/* (text)",
            "system init/type (text)",
            "user/message/is_error (true or false)",
            "user/type (text)",
        ]
    );
}
