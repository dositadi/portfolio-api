use serde_json::{Value, json};

pub fn spec() -> Value {
    let spec = api::openapi::api_router().into_openapi();

    serde_json::to_value(spec).expect("spec serializes")
}

/// Panic unless `body` matches the schema the spec documents for
/// `method path` → `status` (`application/json`).
pub fn check_response(
    method: impl Into<String>,
    path: impl Into<String>,
    status: u16,
    body: &Value,
) {
    let spec = spec();

    let path = path.into();
    let method = method.into();

    let pointer = format!(
        "/paths/{}/{}/responses/{status}/content/application~1json/schema",
        &path.replace('/', "~1"),
        method
    );

    assert!(
        spec.pointer(&pointer).is_some(),
        "spec documents no {status} JSON response for {} {}",
        &method,
        &path
    );

    let mut root = spec;
    root["$ref"] = json!(format!(
        "#{pointer}"
    ));
    let validator = jsonschema::validator_for(&root).expect("schema compiles");
    let errors = validator.iter_errors(body).map(|e| e.to_string()).collect::<Vec<String>>();

    assert!(
        errors.is_empty(),
        "{} {} {status} doesn't match the spec: {errors:?}\nbody: {body}",
        method,path,
    )
}


