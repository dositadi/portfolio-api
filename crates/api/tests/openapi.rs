use crate::common::spectest::spec;

mod common;

#[test]
fn spec_is_openapi_3_1() {
    let spec = spec();
    assert!(
        spec["openapi"]
            .as_str()
            .is_some_and(|v| v.starts_with("3.1"))
    );
}

#[test]
fn every_operation_is_fully_documented() {
    let spec = spec();
    let paths = spec["paths"].as_object().expect("paths object");
    assert!(!paths.is_empty(), "spec has no paths");

    for (path, item) in paths {
        for (method, op) in item.as_object().expect("path item") {
            let at = format!("{method} {path}");
            for field in ["operationId", "summary", "description"] {
                assert!(
                    op[field].as_str().is_some_and(|s| !s.is_empty()),
                    "{at}: missing {field}"
                );
            }
            assert!(
                op["tags"].as_array().is_some_and(|t| !t.is_empty()),
                "{at}: missing tag"
            );
            assert!(
                op["responses"].as_object().is_some_and(|r| !r.is_empty()),
                "{at}: no responses"
            );
        }
    }
}
