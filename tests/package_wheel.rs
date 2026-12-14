//! Check the actual wheel produced by package, not just its name or a saved gate verdict.

mod common;

use std::path::Path;
use std::process::Command;

use common::Scratch;
use serde_json::{Value, json};

fn cli(root: &Path, args: &[&str], ok: bool) -> std::process::Output {
    let out = common::cli().current_dir(root).args(args).output().unwrap();
    assert_eq!(out.status.success(), ok, "{args:?}: {out:?}");
    out
}

fn fixture(label: &str) -> Scratch {
    let root = Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-wheel-{label}-{}",
        std::process::id()
    )));
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"source","version":"9.9.9"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("size.ts"),
        "export function width(s: string): number { return s.length; }\n",
    )
    .unwrap();
    cli(
        &root,
        &[
            "bridge",
            ".",
            "size.ts",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
        true,
    );
    root
}

#[test]
fn wheel_preview_is_local_and_rejects_unsafe_or_unsupported_inputs() {
    if common::python().is_none() {
        return;
    }
    let root = fixture("preview");
    let preview = ["package", "port", "--dry-run", "--json"];
    let report: Value = serde_json::from_slice(&cli(&root, &preview, true).stdout).unwrap();
    assert_eq!(report["kind"], "wheel");
    assert_eq!(report["files"], json!(["size_py-0.1.0-py3-none-any.whl"]));
    assert_eq!(report["dry_run"], true);
    assert!(!root.join("port/package").exists());
    assert!(!root.join("port/.python-anything/last-gate.json").exists());
    for (flag, value) in [
        ("--name", "../escape"),
        ("--version", "1.2.3-not-a-python-version"),
        ("--fallback", "source"),
        ("--out", "port/size_py/inside"),
    ] {
        cli(&root, &["package", "port", "--dry-run", flag, value], false);
    }
    let pkg = root.join("port/size_py");
    #[cfg(unix)]
    {
        let link = pkg.join("link.py");
        std::os::unix::fs::symlink(root.join("size.ts"), &link).unwrap();
        cli(&root, &preview, false);
        std::fs::remove_file(link).unwrap();
    }
    std::fs::write(pkg.join("native.so"), "binary").unwrap();
    cli(&root, &preview, false);
    std::fs::remove_file(pkg.join("native.so")).unwrap();
    let path = root.join("port/pyproject.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replace("dependencies = []", "dependencies = ['external']"),
    )
    .unwrap();
    cli(&root, &preview, false);
}

#[test]
fn wheel_installs_offline_and_a_prior_pass_does_not_allow_a_wrong_port() {
    if !common::have("node") || !common::python_gate_tools() {
        return;
    }
    let root = fixture("install");
    cli(&root, &["record", "port", "--count", "24"], true);
    let recording = root.join("port/cases.jsonl");
    let evidence = std::fs::read(&recording).unwrap();
    assert!(!evidence.is_empty());
    let pkg = root.join("port/size_py");
    std::fs::write(
        pkg.join("port.py"),
        "from .helpers import count\n\n\ndef width(s: str) -> int:\n    return count(s)\n",
    )
    .unwrap();
    std::fs::write(
        pkg.join("helpers.py"),
        "from . import _pyjs\n\n\ndef count(s: str) -> int:\n    return _pyjs.length(s)\n",
    )
    .unwrap();
    std::fs::write(pkg.join(".private"), "not for installation").unwrap();
    let args = [
        "package",
        "port",
        "--name",
        "My..Size-py",
        "--version",
        "1.2.3",
        "-o",
        "dist",
        "--json",
    ];
    let report: Value = serde_json::from_slice(&cli(&root, &args, true).stdout).unwrap();
    let file = "my_size_py-1.2.3-py3-none-any.whl";
    assert_eq!(report["files"], json!([file]));
    assert_eq!(report["module"], "size_py");
    let wheel = root.join("dist").join(file);
    assert_eq!(std::fs::read_dir(root.join("dist")).unwrap().count(), 1);
    // No search index, dependency resolution, package build or checkout on sys.path.
    let check = Command::new(common::python().unwrap())
        .current_dir(&root)
        .args(["-I", "-c", INSTALL])
        .arg(&wheel)
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    let before = std::fs::read(&wheel).unwrap();
    let correct = std::fs::read(pkg.join("port.py")).unwrap();
    std::fs::write(
        pkg.join("port.py"),
        "def width(s: str) -> int:\n    return len(s) + 1\n",
    )
    .unwrap();
    let err = cli(&root, &["package", "port"], false);
    assert!(
        String::from_utf8_lossy(&err.stderr).contains("behavior"),
        "{err:?}"
    );
    assert!(!root.join("port/package").exists());

    // pytest can change files. Even a typing marker, not part of the Python
    // source stamp and not affecting replay, must not appear after preflight.
    std::fs::write(pkg.join("port.py"), correct).unwrap();
    std::fs::write(
        root.join("port/tests/test_write.py"),
        "from pathlib import Path\n\n\ndef test_write() -> None:\n    Path(\"size_py/py.typed\").touch()\n",
    ).unwrap();
    let err = cli(&root, &["package", "port"], false);
    assert!(
        String::from_utf8_lossy(&err.stderr).contains("wheel inputs changed"),
        "{err:?}"
    );
    assert!(!root.join("port/package").exists());
    assert_eq!(std::fs::read(&wheel).unwrap(), before);
    assert_eq!(std::fs::read(&recording).unwrap(), evidence);
}

const INSTALL: &str = r#"
import base64, csv, hashlib, os, subprocess, sys, venv, zipfile
from pathlib import Path
wheel = sys.argv[1]
info = 'my_size_py-1.2.3.dist-info/'
with zipfile.ZipFile(wheel) as z:
    names = set(z.namelist())
    assert names == {
        'size_py/__init__.py', 'size_py/port.py', 'size_py/helpers.py',
        'size_py/_pyjs/__init__.py', 'size_py/_pyjs/VERSION',
        info + 'METADATA', info + 'WHEEL', info + 'RECORD',
    }, names
    assert b'Root-Is-Purelib: true' in z.read(info + 'WHEEL')
    rows = list(csv.reader(z.read(info + 'RECORD').decode().splitlines()))
    assert {r[0] for r in rows} == names
    assert rows[-1] == [info + 'RECORD', '', '']
    for path, digest, size in rows[:-1]:
        data = z.read(path)
        assert int(size) == len(data)
        assert digest == 'sha256=' + base64.urlsafe_b64encode(hashlib.sha256(data).digest()).decode().rstrip('=')
env = Path('isolated').resolve()
venv.create(env, with_pip=True)
python = env / ('Scripts/python.exe' if os.name == 'nt' else 'bin/python')
subprocess.run([python, '-I', '-m', 'pip', '--isolated', '--disable-pip-version-check',
                'install', '--no-index', '--no-cache-dir', '--no-deps', wheel], check=True)
subprocess.run([python, '-I', '-c', '''
import importlib.metadata, size_py, sys
from pathlib import Path
assert Path(size_py.__file__).is_relative_to(sys.prefix)
assert importlib.metadata.version('my-size-py') == '1.2.3'
assert size_py.width('a😀') == 3
'''], check=True)
"#;
