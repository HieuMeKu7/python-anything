mod common;

use python_anything::{bridge, harness};

#[test]
fn a_ruby_port_returns_u64_above_i64_max_as_an_integer() {
    if !common::have_ruby_3() {
        return;
    }
    let root = std::env::temp_dir().join(format!(
        "python-anything-ruby-unsigned-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let lib = root.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(root.join("textkit.gemspec"), "").unwrap();
    std::fs::write(
        lib.join("textkit.rb"),
        "module Textkit\n  def self.big(_s)\n    18446744073709551615\n  end\nend\n",
    )
    .unwrap();
    let port = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "lib/textkit.rb",
        kind: None,
        out: Some(port.clone()),
        name: None,
        force: false,
        keep: Vec::new(),
        lang: Some(python_anything::lang::Lang::Ruby),
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    let recorded = harness::record(&harness::RecordOptions {
        crate_dir: &port,
        count: 3,
        inputs: None,
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    assert!(recorded.cases > 0);
    let stub = std::fs::read_to_string(port.join("src/port.rs")).unwrap();
    let start = stub.find("pub fn big(").unwrap();
    let end = start + stub[start..].find("\n}\n").unwrap() + 3;
    std::fs::write(
        port.join("src/port.rs"),
        format!(
            "{}pub fn big(_s: serde_json::Value) -> Result<u64, String> {{\n    Ok(u64::MAX)\n}}\n{}",
            &stub[..start],
            &stub[end..]
        ),
    )
    .unwrap();
    harness::build(&port).unwrap();
    let diff = harness::diff(&harness::DiffOptions {
        crate_dir: &port,
        module: None,
        ignore_key_order: false,
        float_tolerance: None,
        node_args: &[],
    })
    .unwrap();
    assert_eq!(diff.passed, diff.total, "{diff:?}");
    assert_eq!(diff.total, recorded.cases);
    let _ = std::fs::remove_dir_all(&root);
}
