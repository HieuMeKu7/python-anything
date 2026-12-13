//! `record` resolves a class of the project the unit calls, as `diff` does: PHP finds a class
//! through an autoloader only, so without one every case records "Class not found" as if it were
//! the original's behavior.

mod common;

use python_anything::bridge;
use python_anything::harness;
use python_anything::harness::RecordOptions;

#[test]
fn a_recorded_unit_resolves_a_sibling_class_without_composers_autoloader() {
    if !common::have_with("php", &["-r", "exit(0);"], "was not found") {
        return;
    }
    let root = std::env::temp_dir().join(format!(
        "python-anything-php-record-autoload-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let src = root.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("Helpers.php"),
        "<?php\n\nnamespace Fx;\n\nfinal class Helpers\n{\n    \
         public static function shout(string $s): string\n    {\n        return strtoupper($s) . \"!\";\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        src.join("Text.php"),
        "<?php\n\nnamespace Fx;\n\nfinal class Text\n{\n    \
         public static function greet(string $s): string\n    {\n        return Helpers::shout($s);\n    }\n}\n",
    )
    .unwrap();
    let crate_dir = root.join("rust/text-rs");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/Text.php",
        kind: None,
        out: Some(crate_dir.clone()),
        name: Some("text-rs".into()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    let inputs = root.join("inputs.jsonl");
    std::fs::write(&inputs, "{\"fn\": \"greet\", \"args\": [\"hi\"]}\n").unwrap();
    harness::record(&RecordOptions {
        crate_dir: &crate_dir,
        count: 1,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    let cases = std::fs::read_to_string(crate_dir.join("cases.jsonl")).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    // The original calls `Helpers::shout`, a class of another file: the recording holds its
    // answer, not the failure to load it.
    assert!(
        cases.contains(r#""ok":"HI!""#),
        "the recording holds no answer of the original:\n{cases}"
    );
    assert!(
        !cases.contains("not found"),
        "the recording holds the failure to load the project:\n{cases}"
    );
}
