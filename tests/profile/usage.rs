//! Real Node V8 coverage. Keep all workload files and evidence in disposable repositories.
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::{TempDir, common};

fn run(root: &Path, args: &[&str]) -> Value {
    let output = common::cli()
        .arg("profile")
        .arg(root)
        .args(["--json", "--", "node"])
        .args(args)
        .env("PYTHON_ANYTHING_MODE", "new")
        .env("NODE_V8_COVERAGE", root.join("unrelated"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn the_workload_changes_the_scope_not_the_recording_or_readiness_order() {
    if !common::have("node") {
        return;
    }
    let repo = TempDir::new("usage ranking");
    let root = repo.path();
    fs::create_dir_all(root.join("src/text")).unwrap();
    fs::write(root.join("src/text/a.mjs"), "export const a = n => n + 1").unwrap();
    fs::write(
        root.join("src/text/b.mjs"),
        "export function b(n) {return n - 1}",
    )
    .unwrap();
    fs::write(
        root.join("src/slow #1.mjs"),
        r#"
        export function slow(n) {
            let x = 0
            for (let i = 0; i < n; i++) x += i
            return x
        }
    "#,
    )
    .unwrap();
    fs::write(root.join("src/never.mjs"), "export const never = () => 0").unwrap();
    fs::write(
        root.join("workload.test.mjs"),
        r#"
        import {a} from './src/text/a.mjs'
        import {b} from './src/text/b.mjs'
        import {slow} from './src/slow%20%231.mjs?run=1'
        if (process.env.PYTHON_ANYTHING_MODE !== 'old') throw new Error('wrong mode')
        function testOnly() { return a(1) + b(1) }
        for (let i = 0; i < Number(process.argv[2]); i++) testOnly()
        for (let i = 0; i < 2; i++) console.log(slow(100000))
    "#,
    )
    .unwrap();
    fs::write(root.join("cases.jsonl"), "unchanged\n").unwrap();
    let first = run(root, &["workload.test.mjs", "9"]);
    assert_eq!(first["schema"], "python-anything/profile@2");
    assert_eq!(first["schema"], python_anything::state::schema("profile"));
    assert_eq!(first["total_calls"], 20, "{first}");
    assert_eq!(first["units"][0]["id"], "src/text/");
    assert_eq!(first["units"][0]["calls"], 18);
    assert_eq!(first["units"][0]["functions"][0]["calls"], 9);
    assert_eq!(first["units"][0]["functions"][1]["calls"], 9);
    assert_eq!(first["units"][1]["id"], "src/slow #1.mjs");
    assert_eq!(first["units"][1]["calls"], 2);
    assert_eq!(first["unobserved_units"], json!(["src/never.mjs"]));
    assert_eq!(first["unmapped_files"], json!(["workload.test.mjs"]));
    let tie = run(root, &["workload.test.mjs", "1"]);
    assert_eq!(tie["total_calls"], 4);
    assert_eq!(tie["units"][0]["id"], "src/slow #1.mjs");
    let second = run(root, &["workload.test.mjs", "0"]);
    assert_eq!(second["total_calls"], 2);
    assert_eq!(second["units"].as_array().unwrap().len(), 1);

    let reply = python_anything::mcp::handle(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "profile", "arguments": {"root": root, "command": ["node","workload.test.mjs","9"]}
        }
    })).unwrap();
    assert_eq!(reply["result"]["structuredContent"], first);
    assert_eq!(
        fs::read_to_string(root.join("cases.jsonl")).unwrap(),
        "unchanged\n"
    );
    assert!(!root.join("unrelated").exists());
}

#[test]
fn child_processes_and_coverage_chunks_count_once_not_once_per_module_load() {
    if !common::have("node") {
        return;
    }
    let repo = TempDir::new("usage child");
    let root = repo.path();
    fs::write(
        root.join("lib.cjs"),
        "function one() {return 1}; module.exports = one",
    )
    .unwrap();
    fs::write(
        root.join("parent.test.cjs"),
        r#"
        const one = require('./lib.cjs')
        one()
        require('node:v8').takeCoverage()
        one(); one()
        require('node:child_process').execFileSync(process.execPath,['-e',"require('./lib.cjs')()"])
    "#,
    )
    .unwrap();
    let result = run(root, &["parent.test.cjs"]);
    assert_eq!(result["total_calls"], 4, "{result}");
    assert_eq!(result["units"][0]["functions"][0]["name"], "one");
    assert_eq!(result["units"][0]["functions"][0]["calls"], 4);
}

#[test]
fn no_calls_no_counters_failed_workloads_or_bad_data_do_not_rank() {
    if !common::have("node") {
        return;
    }
    let repo = TempDir::new("usage invalid");
    fs::write(repo.path().join("lib.cjs"), "module.exports = () => 1").unwrap();
    for (script, reason) in [
        ("require('./lib.cjs')", "no function calls observed"),
        ("require('./lib.cjs')(); process.exit(7)", "workload failed"),
        ("require('node:v8').stopCoverage()", "no V8 coverage"),
        (
            "require('./lib.cjs')(); require('node:fs').writeFileSync(process.env.NODE_V8_COVERAGE + '/bad.json','{')",
            "invalid Node V8 coverage",
        ),
    ] {
        let output = common::cli()
            .arg("profile")
            .arg(repo.path())
            .args(["--json", "--", "node", "-e", script])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{output:?}");
        let details = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(details.contains(reason), "{details}");
        assert!(!details.contains("python-anything/profile@2"), "{details}");
    }
}

#[test]
fn non_node_call_counts_are_refused_before_running_the_workload() {
    let repo = TempDir::new("usage wrong language");
    let output = common::cli()
        .arg("profile")
        .arg(repo.path())
        .args([
            "--lang",
            "go",
            "--",
            "node",
            "-e",
            "require('fs').writeFileSync('ran','1')",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("call counts require a Node TS/JS workload"),
        "{output:?}"
    );
    assert!(!repo.path().join("ran").exists());
}

#[test]
fn typescript_counts_helpers_and_callbacks_but_not_class_field_initializers() {
    if !super::node_24_plus() {
        return;
    }
    let repo = TempDir::new("usage typed");
    let root = repo.path();
    fs::write(
        root.join("items.mts"),
        r#"
        class Item {
            static enabled = true
            n = 1
            constructor(publicNumber: number) { this.n = publicNumber }
        }
        function wrapped(n: number): number { return new Item(n).n }
        export function sum(a: number[]): number {
            return a.map(n => wrapped(n)).reduce((x, y) => x + y, 0)
        }
    "#,
    )
    .unwrap();
    fs::write(
        root.join("items.test.mjs"),
        r#"
        import {sum} from './items.mts'
        if (sum([1,2,3]) !== 6) throw Error('bad sum')
    "#,
    )
    .unwrap();
    let calls = run(root, &["items.test.mjs"]);
    // sum once; three entries each for map callback, wrapped, Item and reducer.
    assert_eq!(calls["total_calls"], 13, "{calls}");
    let functions = calls["units"][0]["functions"].as_array().unwrap();
    assert_eq!(functions.len(), 5);
    assert_eq!(functions.iter().filter(|f| f["name"] == "").count(), 2);
}

#[test]
fn help_and_machine_schema_show_the_usage_report_but_not_rust_hotpath() {
    let help = common::cli().arg("--help").output().unwrap();
    assert!(
        String::from_utf8_lossy(&help.stdout)
            .contains("Rank TS/JS units by observed function calls")
    );
    let flags = common::cli().args(["profile", "--help"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&flags.stdout).contains("--hotpath"));
    let version = common::cli()
        .args(["--version", "--json"])
        .output()
        .unwrap();
    let value: Value = serde_json::from_slice(&version.stdout).unwrap();
    assert_eq!(value["schemas"]["profile"], "python-anything/profile@2");
}
