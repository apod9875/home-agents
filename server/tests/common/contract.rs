//! Compares every call the tests make with `api/openapi.json`.

use std::sync::LazyLock;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

static API: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../api/openapi.json")).unwrap());

/// The described operation for an address. Fixed parts win over `{id}`.
fn find(method: &Method, path: &str) -> Option<&'static Value> {
    let path = path.split('?').next().unwrap();
    let parts: Vec<&str> = path.split('/').collect();
    let fits = |template: &str| {
        let template: Vec<&str> = template.split('/').collect();
        template.len() == parts.len() && template.iter().zip(&parts).all(|(t, p)| t.starts_with('{') || t == p)
    };
    let mut found: Vec<_> = API["paths"].as_object()?.iter().filter(|(template, _)| fits(template)).collect();
    found.sort_by_key(|(template, _)| template.matches('{').count());
    found.into_iter().find_map(|(_, item)| item.get(method.as_str().to_lowercase()))
}

fn check(content: &Value, value: &Value, what: &str) {
    let mut schema = content["application/json"]["schema"].clone();
    schema["components"] = json!({"schemas": API["components"]["schemas"]});
    let validator = jsonschema::validator_for(&schema).unwrap();
    let problems: Vec<String> = validator.iter_errors(value).map(|e| format!("{}: {e}", e.instance_path())).collect();
    assert!(problems.is_empty(), "{what} isn't what api/openapi.json says\n{}\n{value}", problems.join("\n"));
}

pub fn verify(method: &Method, path: &str, sent: Option<&Value>, status: StatusCode, answer: &Value) {
    let what = format!("{method} {path}, {status}");
    let responses = match find(method, path) {
        Some(operation) if status.is_success() => {
            if let (Some(sent), body @ Value::Object(_)) = (sent, &operation["requestBody"]["content"]) {
                check(body, sent, &format!("The request of {what}"));
            }
            &operation["responses"][status.as_str()]
        }
        _ => {
            assert!(!status.is_success(), "{what} isn't in api/openapi.json");
            &API["components"]["responses"]["Error"]
        }
    };
    assert!(responses.is_object(), "{what} isn't in api/openapi.json");
    match &responses["content"] {
        Value::Null => assert!(answer.is_null(), "{what} has an answer that isn't in api/openapi.json"),
        content => check(content, answer, &format!("The answer to {what}")),
    }
}
