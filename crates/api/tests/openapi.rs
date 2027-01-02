//! The generated OpenAPI document: valid, complete, and in step with the router.

mod common;

use std::collections::BTreeSet;

use api::routes::routes::routes;
use common::spectest::spec;
use serde_json::Value;

/// Every `(method, operation)` pair in the spec.
fn operations(spec: &Value) -> Vec<(String, String, &Value)> {
    let paths = spec["paths"].as_object().expect("paths is an object");
    paths
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .expect("path item is an object")
                .iter()
                .map(move |(method, op)| (path.clone(), method.clone(), op))
        })
        .collect()
}

#[test]
fn spec_is_openapi_3_1() {
    let spec = spec();

    let version = spec["openapi"].as_str().expect("openapi version");
    assert!(version.starts_with("3.1"), "got {version}");
}

#[test]
fn spec_paths_match_the_router() {
    let in_router: BTreeSet<String> = routes().iter().map(|r| r.path.to_owned()).collect();
    let spec = spec();
    let in_spec: BTreeSet<String> = spec["paths"]
        .as_object()
        .expect("paths")
        .keys()
        .cloned()
        .collect();

    assert_eq!(
        in_router, in_spec,
        "every route must be documented, and nothing else"
    );
}

#[test]
fn every_operation_is_fully_described() {
    let spec = spec();

    for (path, method, op) in operations(&spec) {
        for field in ["operationId", "summary", "description"] {
            assert!(op[field].is_string(), "{method} {path} has no {field}");
        }
        assert!(
            op["tags"].as_array().is_some_and(|t| !t.is_empty()),
            "{method} {path} has no tag"
        );
    }
}

#[test]
fn operation_ids_are_unique() {
    let spec = spec();
    let mut seen = BTreeSet::new();

    for (path, method, op) in operations(&spec) {
        let id = op["operationId"].as_str().expect("operationId");
        assert!(seen.insert(id.to_owned()), "{method} {path} reuses {id}");
    }
}

#[test]
fn every_operation_documents_what_middleware_can_return() {
    // Any route can time out (408), be rate limited (429) or fail unexpectedly (500), whatever its handler does.
    let spec = spec();

    for (path, method, op) in operations(&spec) {
        for status in ["408", "429", "500"] {
            assert!(
                op["responses"][status].is_object(),
                "{method} {path} doesn't document {status}"
            );
        }
    }
}

/// Every `"$ref": "#/..."` in the document.
fn references(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(target) = map.get("$ref").and_then(Value::as_str) {
                found.insert(target.to_owned());
            }
            map.values().for_each(|v| references(v, found));
        }
        Value::Array(items) => items.iter().for_each(|v| references(v, found)),
        _ => {}
    }
}

#[test]
fn every_reference_points_at_something() {
    let spec = spec();
    let mut found = BTreeSet::new();
    references(&spec, &mut found);

    assert!(!found.is_empty(), "the spec should use shared schemas");
    for target in found {
        let pointer = target.strip_prefix('#').expect("a local reference");
        assert!(spec.pointer(pointer).is_some(), "{target} doesn't exist");
    }
}
