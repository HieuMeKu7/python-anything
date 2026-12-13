//! `profile --hotpath` on a small crate laid out as `bridge` makes them: the recorded cases replay
//! through an instrumented copy and every function of `port.rs` gets a row.

use std::path::PathBuf;

use serde_json::Value;

mod common;

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn demo_crate(tag: &str) -> TempDir {
    let dir = std::env::temp_dir().join(format!(
        "python-anything hotpath {tag} {}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"hotpath-{tag}-{}-rs\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n\n\
             [dependencies]\nserde = \"1\"\nserde_json = \"1\"\n",
            std::process::id()
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        "pub mod port;\n\n#[unsafe(no_mangle)]\npub extern \"C\" fn glue() {}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/port.rs"),
        r#"use serde_json::Value;

/// Port of `wordCount`
pub fn word_count(text: String, options: Value) -> Result<f64, String> {
    if options.get("fail").is_some() {
        return Err("fail".into());
    }
    Ok(words(&text).len() as f64)
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(norm).collect()
}

fn norm(w: &str) -> String {
    w.to_lowercase()
}

pub fn scale(x: f64, by: Option<f64>) -> f64 {
    if x.is_infinite() {
        panic!("infinite");
    }
    x * by.unwrap_or(1.0)
}

pub fn joined(parts: &[String]) -> String {
    parts.join("-")
}

pub struct Opaque(u8);

pub fn opaque(o: Opaque) -> u8 {
    o.0
}

pub async fn later(x: f64) -> f64 {
    x
}

/// Port of class `Counter`
pub struct Counter {
    n: f64,
}

impl Counter {
    pub fn new(start: f64) -> Self {
        Self { n: start }
    }

    pub fn add(&mut self, by: f64) -> f64 {
        self.n += by;
        self.n
    }
}
"#,
    )
    .unwrap();
    let mut cases: Vec<String> = (0..50)
        .map(|i| format!(r#"{{"fn":"wordCount","args":["Hello World {i}",{{}}],"ok":3}}"#))
        .collect();
    cases.extend(
        [
            r#"{"fn":"wordCount","args":["x",{"fail":true}],"error":"fail"}"#,
            r#"{"fn":"scale","args":[2.0,3.0],"ok":6}"#,
            r#"{"fn":"scale","args":[2.0],"ok":2}"#,
            r#"{"fn":"scale","args":[{"$num":"Infinity"},{"$undefined":true}],"error":"x"}"#,
            r#"{"fn":"scale","args":["two"],"error":"x"}"#,
            r#"{"fn":"joined","args":[["a","b"]],"ok":"a-b"}"#,
            r#"{"fn":"opaque","args":[1],"ok":1}"#,
            r#"{"fn":"later","args":[1],"ok":1}"#,
            r#"{"fn":"gone","args":[1],"ok":1}"#,
            r#"{"class":"Counter","ctor":[1],"calls":[{"method":"add","args":[2]},{"method":"add","args":[3]}]}"#,
        ]
        .map(String::from),
    );
    std::fs::write(dir.join("cases.jsonl"), cases.join("\n") + "\n").unwrap();
    TempDir(dir)
}

fn row<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["functions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no row for {name}: {report:#}"))
}

#[test]
fn every_port_function_gets_a_row_from_the_replayed_cases() {
    if !common::have("cargo") {
        eprintln!("skipped: no cargo");
        return;
    }
    let dir = demo_crate("rows");
    let port_before = std::fs::read_to_string(dir.0.join("src/port.rs")).unwrap();
    let toml_before = std::fs::read_to_string(dir.0.join("Cargo.toml")).unwrap();
    let out = common::cli()
        .args(["profile", "--hotpath", "--json"])
        .arg(&dir.0)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["schema"], "python-anything/profile-hotpath@1");
    assert_eq!(report["replay"]["replayed"], 55, "{report:#}");
    assert_eq!(row(&report, "port::word_count")["calls"], 51);
    assert_eq!(row(&report, "port::words")["calls"], 50);
    assert_eq!(row(&report, "port::norm")["calls"], 150);
    assert_eq!(row(&report, "port::scale")["calls"], 3);
    assert_eq!(row(&report, "port::joined")["calls"], 1);
    assert_eq!(row(&report, "port::Counter::add")["calls"], 2);
    let words = row(&report, "port::words");
    assert!(words["p95"].as_str().is_some_and(|p| !p.is_empty()));
    assert!(words["alloc_total"].as_str().is_some(), "{words:#}");
    assert_eq!(words["at"], "src/port.rs:11");
    assert!(
        !report["functions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"].as_str().unwrap().ends_with("main")),
        "{report:#}"
    );
    assert_eq!(report["replay"]["undecoded"]["scale"], 1);
    assert_eq!(report["replay"]["panicked"]["scale"], 1);
    for name in ["gone", "later", "opaque"] {
        assert_eq!(report["replay"]["unknown"][name], 1, "{report:#}");
    }
    let left: Vec<&str> = report["not_replayed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(left, ["later", "opaque"], "{report:#}");
    assert_eq!(
        std::fs::read_to_string(dir.0.join("src/port.rs")).unwrap(),
        port_before
    );
    assert_eq!(
        std::fs::read_to_string(dir.0.join("Cargo.toml")).unwrap(),
        toml_before
    );
    let copy = std::fs::read_to_string(dir.0.join("target/hotpath/src/port.rs")).unwrap();
    assert!(copy.contains("#[hotpath::measure] fn norm("), "{copy}");
}

#[test]
fn a_folder_without_cases_is_refused_before_building() {
    let dir = demo_crate("refused");
    std::fs::remove_file(dir.0.join("cases.jsonl")).unwrap();
    let out = common::cli()
        .args(["profile", "--hotpath"])
        .arg(&dir.0)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("no cases.jsonl"), "{stderr}");
    assert!(stderr.contains("python-anything record"), "{stderr}");
    assert!(!dir.0.join("target/hotpath").exists());
}
