//! A generated Python HTTP front door against a real server and recorded requests.

use crate::common::{self, Scratch};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const SERVER: &str = r#"
const http = require('node:http');
const port = process.env.PORT;
if (process.argv[2] !== port || process.argv[3] !== port) process.exit(3);
http.createServer((req, res) => {
  if (req.url === '/ready') { res.writeHead(204); res.end(); return; }
  const chunks = [];
  req.on('data', part => chunks.push(part));
  req.on('end', () => {
    const path = req.url.split('?')[0];
    const text = decodeURIComponent(path.slice(path.indexOf('/', 1) + 1));
    const status = path === '/redirect' ? 307 : 207;
    if (status === 307) res.setHeader('Location', '/entry/other');
    res.setHeader('Content-Type', 'application/octet-stream');
    res.setHeader('X-From-Request', req.headers['x-token'] || 'none');
    res.writeHead(status);
    res.end(Buffer.concat([Buffer.from(req.method + ':' + req.url + ':' + text + ':'), ...chunks]));
  });
}).listen(Number(port), '127.0.0.1');
"#;

const GLUE: &str = r#"def handle(port, route, params, request):
    method = request["method"]
    path = request["path"]
    headers = {"Content-Type": "application/octet-stream",
               "X-From-Request": request["headers"].get("x-token", "none")}
    if route == "GET /entry/{id}":
        value = params["id"]
    elif route == "/files/{*tail}":
        value = params["tail"]
    else:
        raise AssertionError(route)
    return 207, headers, (method + ":" + path + ":" + port.echo(value) + ":").encode() + request["body"]
"#;

fn run(repo: &Path, args: &[&str]) -> Value {
    let result = common::cli().current_dir(repo).args(args).output().unwrap();
    assert!(result.status.success(), "{args:?}: {result:?}");
    if args.contains(&"--json") {
        serde_json::from_slice(&result.stdout).unwrap()
    } else {
        Value::Null
    }
}

#[test]
fn python_http_routes_preserve_recorded_behavior_and_count_only_real_fallbacks() {
    let Some(py) = common::python() else {
        return;
    };
    if !common::have("node") {
        return;
    }
    let repo = Scratch::new(
        std::env::temp_dir().join(format!("python-anything-door-http-{}", std::process::id())),
    );
    fs::write(repo.join("server.cjs"), SERVER).unwrap();
    fs::write(repo.join("package.json"), r#"{"name":"example"}"#).unwrap();
    fs::write(
        repo.join("api.ts"),
        "export function echo(value: string): string { return value; }\n",
    )
    .unwrap();
    fs::write(
        repo.join("inputs.jsonl"),
        r#"{"name":"encoded","path":"/entry/a%2Fb?x=%20","headers":{"X-Token":"abc"}}
{"name":"files","method":"PATCH","path":"/files/a/b%20c","body_base64":"/wA="}
{"name":"head","method":"HEAD","path":"/entry/head"}
{"name":"method","method":"POST","path":"/entry/other","body_base64":"/wA="}
{"name":"redirect","path":"/redirect"}
"#,
    )
    .unwrap();
    run(
        &repo,
        &[
            "app",
            "record",
            ".",
            "--http",
            "--inputs",
            "inputs.jsonl",
            "--no-traps",
            "--ready",
            "GET /ready",
            "--ready-timeout",
            "10",
            "--arg",
            "{port}",
            "--",
            "node",
            "server.cjs",
            "{port}",
        ],
    );
    let door = run(&repo, &["app", "front-door", ".", "--json"]);
    assert_eq!(door["replay"]["total"], 5);
    assert_eq!(door["replay"]["passed"], 5);
    assert_eq!(door["replay"]["fallback"]["cases"], 5);
    assert!(repo.join("python/app/_server.py").is_file());
    assert!(repo.join("python/app/_proxy.py").is_file());
    run(
        &repo,
        &[
            "bridge",
            ".",
            "api.ts",
            "--kind",
            "py-worker",
            "--out",
            "python/api-py",
        ],
    );
    fs::write(
        repo.join("python/api-py/api_py/port.py"),
        "def echo(value: str) -> str:\n    return value\n",
    )
    .unwrap();
    let wire = ["app", "wire", ".", "python/api-py", "--skip-gate", "--json"];
    let state = repo.join("python/app/python-anything.json");
    let before = fs::read(&state).unwrap();
    let bad = common::cli()
        .current_dir(&repo)
        .args(wire)
        .args(["--route", "GET /bad/{*tail}/suffix"])
        .output()
        .unwrap();
    assert!(!bad.status.success(), "{bad:?}");
    assert_eq!(fs::read(&state).unwrap(), before);
    let mut routes = wire.to_vec();
    routes.extend(["--route", "GET /entry/{id}", "--route", "/files/{*tail}"]);
    let stub = run(&repo, &routes);
    assert_eq!(stub["glue_pending"], true);
    fs::write(repo.join(stub["glue"].as_str().unwrap()), GLUE).unwrap();
    let wired = run(&repo, &wire);
    assert_eq!(wired["replay"]["passed"], 5);
    assert_eq!(
        wired["replay"]["fallback"]["names"],
        json!(["method", "redirect"])
    );
    // A slow resolver must not prevent the mixed server from listening.
    // Block reverse lookups only in this replay's Python process.
    fs::write(
        repo.join("no-dns.py"),
        r#"import runpy
import socket

def forbidden(*args, **kwargs):
    raise AssertionError("unexpected reverse lookup on loopback")

socket.getfqdn = socket.gethostbyaddr = forbidden
runpy.run_path("python/app/main.py", run_name="__main__")
"#,
    )
    .unwrap();
    let build = format!("{py} -I -S -B -Xutf8 no-dns.py");
    let replay = run(&repo, &["app", "replay", ".", "--build", &build, "--json"]);
    assert_eq!(replay["passed"], 5, "{replay}");
    assert_eq!(replay["fallback"]["names"], json!(["method", "redirect"]));
    // A unit can be switched back without rewiring or changing the app cases.
    let switched = common::cli()
        .current_dir(&repo)
        .env(stub["switch"].as_str().unwrap(), "original")
        .args([
            "app",
            "replay",
            ".",
            "--build",
            &format!("{py} -I -S -B python/app/main.py"),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(switched.status.success(), "{switched:?}");
    let result: Value = serde_json::from_slice(&switched.stdout).unwrap();
    assert_eq!(result["passed"], 5);
    assert_eq!(result["fallback"]["cases"], 5);
}

#[test]
fn lifted_http_replays_without_the_original_or_the_workspace_port() {
    if !common::have("node") || !common::python_gate_tools() {
        return;
    }
    let repo = Scratch::new(
        std::env::temp_dir().join(format!("python-anything-lift-http-{}", std::process::id())),
    );
    let unit = "python/size-py";
    fs::write(
        repo.join("package.json"),
        r#"{"name":"echo","type":"module"}"#,
    )
    .unwrap();
    fs::write(
        repo.join("size.ts"),
        "export function width(s: string): number { return s.length; }\n",
    )
    .unwrap();
    fs::write(
        repo.join("server.cjs"),
        r#"const { width } = require("./size.ts");
require("node:http").createServer((req, res) => {
  res.setHeader("Content-Type", "text/plain");
  res.end(String(width(req.headers["x-text"] || "")));
}).listen(Number(process.env.PORT), "127.0.0.1");
"#,
    )
    .unwrap();
    fs::write(
        repo.join("inputs.jsonl"),
        r#"{"path":"/echo","headers":{"X-Text":"hello"}}
"#,
    )
    .unwrap();
    run(
        &repo,
        &[
            "app",
            "record",
            ".",
            "--http",
            "--inputs",
            "inputs.jsonl",
            "--no-traps",
            "--ready",
            "GET /echo",
            "--ready-timeout",
            "10",
            "--",
            "node",
            "server.cjs",
        ],
    );
    run(
        &repo,
        &[
            "bridge",
            ".",
            "size.ts",
            "--kind",
            "py-worker",
            "--out",
            unit,
        ],
    );
    run(&repo, &["record", unit, "--count", "24"]);
    let package = repo.join(unit).join("size_py");
    fs::write(
        package.join("port.py"),
        "from . import _pyjs\n\n\ndef width(s: str) -> int:\n    return _pyjs.length(s)\n",
    )
    .unwrap();
    run(&repo, &["build", unit]);
    let door = run(&repo, &["app", "front-door", ".", "--json"]);
    assert_eq!(door["replay"]["fallback"]["cases"], 1, "{door}");
    let stub = run(
        &repo,
        &["app", "wire", ".", unit, "--route", "GET /echo", "--json"],
    );
    assert_eq!(stub["gate"], true, "{stub}");
    fs::write(
        repo.join(stub["glue"].as_str().unwrap()),
        r#"def handle(port, route, params, request):
    text = request["headers"].get("x-text", "")
    return 200, {"Content-Type": "text/plain"}, str(port.width(text)).encode()
"#,
    )
    .unwrap();
    let wired = run(&repo, &["app", "wire", ".", unit, "--skip-gate", "--json"]);
    assert_eq!(wired["replay"]["fallback"]["cases"], 0, "{wired}");
    common::decide_obligations(&repo);
    let lifted = run(&repo, &["app", "lift", ".", "--json"]);
    assert_eq!(lifted["lifted"], true, "{lifted}");
    assert_eq!(lifted["replay"]["passed"], 1, "{lifted}");
    assert_eq!(lifted["replay"]["fallback"]["cases"], 0, "{lifted}");
    let app = repo.join("python/app");
    assert!(app.join("_server.py").is_file());
    for file in ["_proxy.py", "_original.py", "_original.json"] {
        assert!(!app.join(file).exists(), "{file}");
    }
    fs::rename(repo.join("server.cjs"), repo.join("hidden.cjs")).unwrap();
    fs::rename(repo.join("size.ts"), repo.join("hidden.ts")).unwrap();
    fs::rename(package, repo.join("hidden-package")).unwrap();
    let build = format!("{} -I -S -B python/app/main.py", common::python().unwrap());
    let replay = run(&repo, &["app", "replay", ".", "--build", &build, "--json"]);
    assert_eq!(replay["total"], 1, "{replay}");
    assert_eq!(replay["passed"], 1, "{replay}");
    assert_eq!(replay["fallback"]["cases"], 0, "{replay}");
}
