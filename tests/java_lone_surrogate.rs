mod common;

use std::{path::Path, process::Command};

use python_anything::{
    codegen_java::{DRIVER_JAVA, ERROR_JAVA, JSON_JAVA, WIRE_JAVA},
    harness::DiffOutcome,
};
use serde_json::{Value, json};

#[test]
fn java_record_and_diff_keep_a_lone_surrogate_readable() {
    if !common::have("java") || !common::have("javac") {
        return;
    }

    let root = std::env::temp_dir().join(format!(
        "python-anything-java-surrogate-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let result = record_and_diff(&root);
    let _ = std::fs::remove_dir_all(&root);
    result.unwrap();
}

fn record_and_diff(root: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(root.join("acme"))?;
    std::fs::write(
        root.join("acme/Quoted.java"),
        r#"package acme;
public class Quoted {
    public static String unquote(String name) {
        return name.substring(1, name.length() - 1).replace("\"\"", "\"");
    }
    public static int length(String s) {
        return s.length();
    }
    public static String fail(String s) {
        throw new IllegalArgumentException("bad:" + s.substring(0, 2));
    }
    public static java.util.List<String> halves(String s) {
        return java.util.Arrays.asList(s.substring(1), s.substring(0, 1));
    }
    public static java.util.Map<String, Integer> keyed(String s) {
        return java.util.Collections.singletonMap(s.substring(0, 1), 1);
    }
}
"#,
    )?;
    std::fs::write(root.join("PythonAnythingDriver.java"), DRIVER_JAVA)?;
    std::fs::write(root.join("PythonAnythingJson.java"), JSON_JAVA)?;
    std::fs::write(root.join("PythonAnythingWire.java"), WIRE_JAVA)?;
    std::fs::write(root.join("PythonAnythingError.java"), ERROR_JAVA)?;
    std::fs::write(
        root.join("targets.json"),
        r#"{"unquote":["acme.Quoted","unquote"],"length":["acme.Quoted","length"],"fail":["acme.Quoted","fail"],"halves":["acme.Quoted","halves"],"keyed":["acme.Quoted","keyed"]}"#,
    )?;
    // The first case cuts the surrogate pair of the emoji in two, so the result ends in a lone high
    // surrogate; the second hands such a string in; the third keeps the pair whole.
    std::fs::write(
        root.join("inputs.json"),
        r#"[{"fn":"unquote","args":["abc😀"]},
            {"fn":"length","args":[{"$utf16":[97,55357]}]},
            {"fn":"unquote","args":["\"a😀\""]},
            {"fn":"fail","args":["a😀"]},
            {"fn":"halves","args":["😀"]},
            {"fn":"keyed","args":["😀"]},
            {"fn":"length","args":[{"$utf16":[97],"extra":1}]},
            {"fn":"length","args":[{"$utf16":[97.5]}]}]"#,
    )?;
    run(Command::new("javac").current_dir(root).args([
        "-d",
        ".",
        "PythonAnythingDriver.java",
        "PythonAnythingJson.java",
        "PythonAnythingWire.java",
        "PythonAnythingError.java",
        "acme/Quoted.java",
    ]))?;

    run(Command::new("java").current_dir(root).args([
        "-cp",
        ".",
        "pythonanything.PythonAnythingDriver",
        "record",
        "targets.json",
        "inputs.json",
        "cases.jsonl",
    ]))?;

    // Rust reads every recorded line as strict JSON, and a lone half must not break that.
    let text = std::fs::read_to_string(root.join("cases.jsonl"))?;
    let lines: Vec<Value> = text
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    // The two malformed markers are refused as invalid arguments, so they are not recorded.
    assert_eq!(lines.len(), 6, "{text}");
    assert_eq!(
        lines[0]["ok"],
        json!({"$utf16": [98, 99, 0xd83d]}),
        "{text}"
    );
    assert_eq!(lines[1]["ok"], json!(2), "{text}");
    assert_eq!(lines[2]["ok"], json!("a\u{1f600}"), "{text}");
    // An error message stays text, with the lone half replaced.
    assert_eq!(lines[3]["error"], json!("bad:a\u{fffd}"), "{text}");
    // The two halves of a pair, each alone, in a list.
    assert_eq!(
        lines[4]["ok"],
        json!([{"$utf16": [0xde00]}, {"$utf16": [0xd83d]}]),
        "{text}"
    );
    // A map key stays a string, with the lone half replaced.
    assert_eq!(lines[5]["ok"], json!({"\u{fffd}": 1}), "{text}");

    run(Command::new("java").current_dir(root).args([
        "-cp",
        ".",
        "pythonanything.PythonAnythingDriver",
        "diff",
        "targets.json",
        "cases.jsonl",
        "diff.json",
    ]))?;
    let diff: DiffOutcome = serde_json::from_slice(&std::fs::read(root.join("diff.json"))?)?;
    assert_eq!((diff.passed, diff.failed), (6, 0), "{diff:?}");
    Ok(())
}

fn run(cmd: &mut Command) -> anyhow::Result<()> {
    let output = cmd.output()?;
    anyhow::ensure!(
        output.status.success(),
        "{cmd:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
