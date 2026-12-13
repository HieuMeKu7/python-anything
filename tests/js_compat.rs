//! `crates/js-compat` ships the `src/js.rs` that `bridge` writes as its `json` module: a change to
//! the generated file without the crate's copy (or the other way round) fails here.

#[test]
fn js_compat_json_module_is_the_generated_js_rs() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/crates/js-compat/src/json.rs");
    if std::env::var_os("UPDATE_JS_COMPAT").is_some() {
        std::fs::write(path, python_anything::codegen::JS_RS).unwrap();
    }
    let shipped = std::fs::read_to_string(path).unwrap();
    assert!(
        shipped == python_anything::codegen::JS_RS,
        "{path} differs from codegen::JS_RS: rerun with UPDATE_JS_COMPAT=1"
    );
}
