//! Check real responses against the OpenAPI document utoipa generates.

use api::openapi::ApiDoc;
use serde_json::{Value, json};
use utoipa::OpenApi;

/// The spec as JSON.
pub fn spec() -> Value {
    serde_json::to_value(ApiDoc::openapi()).expect("spec serializes")
}

/// Panic unless `body` matches the schema the spec documents for
/// `method path` → `status` (`application/json`).
pub fn check_response(method: &str, path: &str, status: u16, body: &Value) {
    // JSON Pointer to the schema; `/` inside a key is escaped as `~1`.
    let pointer = format!(
        "/paths/{}/{method}/responses/{status}/content/application~1json/schema",
        path.replace('/', "~1")
    );
    check_against(&pointer, body, &format!("{method} {path} {status}"));
}

/// Panic unless `body` matches the component schema `name`. For responses
/// that no single operation documents, like the 404 and 405 fallbacks.
pub fn check_component(name: &str, body: &Value) {
    check_against(&format!("/components/schemas/{name}"), body, name);
}

fn check_against(pointer: &str, body: &Value, what: &str) {
    let mut root = spec();
    assert!(
        root.pointer(pointer).is_some(),
        "the spec has nothing at {pointer} ({what})"
    );

    // Validate with the whole spec as the root document, so the
    // `#/components/schemas/...` references inside it resolve.
    root["$ref"] = json!(format!("#{pointer}"));
    let validator = jsonschema::validator_for(&root).expect("schema compiles");
    let errors: Vec<String> = validator.iter_errors(body).map(|e| e.to_string()).collect();

    assert!(
        errors.is_empty(),
        "{what} doesn't match the spec: {errors:?}\nbody: {body}"
    );
}
