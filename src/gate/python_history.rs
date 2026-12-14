//! Golden manifests from the historical renderers. The samples use
//! different package names, snake-case bindings, a mutable input, void class
//! methods and (p3 and later) an async function. Their digests are fixed, not
//! computed with the production code being tested.

use std::fs;

use super::{Manifest, generated_check};
use crate::py_worker::{self, digest};

#[test]
fn historical_templates_match_their_port_and_nothing_else() {
    for (manifest, init, worker, index, codec, asynchronous) in [
        (
            include_str!("../../tests/fixtures/py-worker/releases/p2.json"),
            include_str!("../../tests/fixtures/py-worker/releases/0.3.0.py.in"),
            include_str!("../py_worker/releases/p2/worker.py.in"),
            include_str!("../py_worker/releases/p2/index.cjs.in"),
            include_str!("../py_worker/releases/p2/codec.cjs.in"),
            "[]",
        ),
        (
            include_str!("../../tests/fixtures/py-worker/releases/p3.json"),
            py_worker::PYJS_INIT,
            include_str!("../py_worker/releases/p3/worker.py.in"),
            include_str!("../py_worker/releases/p3/index.cjs.in"),
            include_str!("../py_worker/releases/p3/codec.cjs.in"),
            r#"["changeValues"]"#,
        ),
        (
            include_str!("../../tests/fixtures/py-worker/releases/p4.json"),
            py_worker::PYJS_INIT,
            include_str!("../py_worker/releases/p4/worker.py.in"),
            include_str!("../py_worker/releases/p4/index.cjs.in"),
            include_str!("../py_worker/releases/p3/codec.cjs.in"),
            r#"["changeValues"]"#,
        ),
    ] {
        let m: Manifest = serde_json::from_str(manifest).unwrap();
        for language in [
            crate::lang::Lang::Ruby,
            crate::lang::Lang::Php,
            crate::lang::Lang::Powershell,
            crate::lang::Lang::Go,
            crate::lang::Lang::Java,
            crate::lang::Lang::Kotlin,
            crate::lang::Lang::C,
            crate::lang::Lang::Swift,
            crate::lang::Lang::Csharp,
        ] {
            let mut other = m.clone();
            other.language = language;
            assert!(
                py_worker::releases::expected(&other).is_err(),
                "JS-only historical release"
            );
        }
        let pin = m.py_runtime.as_ref().unwrap();
        let pkg = py_worker::package(&m);
        let worker = worker
            .replace("__PACKAGE__", &pkg)
            .replace("__FUNCTIONS__", r#"{"changeValues":"change_values"}"#)
            .replace(
                "__CLASSES__",
                r#"{"Bucket":["Bucket",{"dropLast":"drop_last"}]}"#,
            )
            .replace("__ASYNC__", asynchronous)
            .replace("__VOID__", r#"["changeValues","Bucket.dropLast"]"#);
        let index = index
            .replace("__ASYNC__", asynchronous)
            .replace("__CODEC__", codec)
            .replace("__PACKAGE_JSON__", &format!("\"{pkg}\""))
            .replace("__FUNCTIONS__", r#"{"changeValues":[0]}"#)
            .replace("__CLASSES__", r#"{"Bucket":{"dropLast":[]}}"#);
        let dir = crate::app::temp_dir("history").unwrap();
        let check = |m: &Manifest| generated_check(&dir, m, &mut Vec::new());
        let files = [
            (py_worker::WORKER.to_string(), worker),
            ("index.cjs".into(), index),
            (format!("{pkg}/_pyjs/__init__.py"), init.to_string()),
            (format!("{pkg}/_pyjs/VERSION"), format!("{}\n", pin.pyjs)),
        ];
        for (path, text) in &files {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            assert_eq!(digest(text.as_bytes()), pin.digests[path], "{path}");
            fs::write(file, text.replace('\n', "\r\n")).unwrap();
        }
        let mut notes = Vec::new();
        let good = generated_check(&dir, &m, &mut notes);
        assert!(good.passed, "{good:?}");
        if pin.protocol != py_worker::PROTOCOL {
            assert!(
                notes
                    .iter()
                    .any(|s| s.contains("refresh") && s.contains("diff"))
            );
        }

        // Even an updated manifest cannot authorize a different static or
        // dynamic region, including a substitution valid for a different port.
        for (path, text) in &files {
            for changed in [
                format!("{text}\n"),
                text.replace("changeValues", "otherName"),
            ] {
                if changed == *text {
                    continue;
                }
                fs::write(dir.join(path), &changed).unwrap();
                let mut edited = m.clone();
                edited
                    .py_runtime
                    .as_mut()
                    .unwrap()
                    .digests
                    .insert(path.clone(), digest(changed.as_bytes()));
                let bad = check(&edited);
                assert!(!bad.passed && bad.detail.contains(path), "{bad:?}");
                fs::write(dir.join(path), text).unwrap();
            }
        }

        let mut edited = m.clone();
        edited.py_runtime.as_mut().unwrap().protocol = if pin.protocol == 2 { 3 } else { 2 };
        assert!(!check(&edited).passed, "mixed pair");
        edited.py_runtime.as_mut().unwrap().protocol = 99;
        assert!(!check(&edited).passed, "unknown protocol");
        let mut edited = m.clone();
        edited
            .py_runtime
            .as_mut()
            .unwrap()
            .digests
            .insert("extra".into(), digest(b""));
        assert!(!check(&edited).passed, "extra digest");
        edited.py_runtime.as_mut().unwrap().digests.remove("extra");
        edited
            .py_runtime
            .as_mut()
            .unwrap()
            .digests
            .remove("index.cjs");
        assert!(!check(&edited).passed, "missing digest");
        let mut edited = m.clone();
        edited.exports[0].mutates.clear();
        assert!(!check(&edited).passed, "wrong export shape");
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn go_workers_require_the_source_owned_stdio_runtime() {
    let dir = crate::app::temp_dir("go-runtime").unwrap();
    let source = "package fx\nfunc Double(x int64) int64 { return x*2 }\n";
    fs::write(dir.join("fx.go"), source).unwrap();
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema": crate::bridge::SCHEMA, "root": dir, "unit": "fx.go",
        "language": "go", "kind": "py-worker", "crate_name": "fx-py",
        "exports": crate::lang::go::exports("fx.go", source)
    }))
    .unwrap();
    py_worker::refresh(&dir, &m).unwrap();
    let pinned = Manifest::load(&dir).unwrap();
    let check = |m: &Manifest| generated_check(&dir, m, &mut Vec::new());
    assert!(!check(&m).passed);
    assert!(check(&pinned).passed);
    let version = crate::state::port_version(&dir);
    for path in [py_worker::WORKER, py_worker::GO_LOADER] {
        let changed = "not generated";
        fs::write(dir.join(path), changed).unwrap();
        let mut edited = pinned.clone();
        edited
            .py_runtime
            .as_mut()
            .unwrap()
            .digests
            .insert(path.into(), digest(changed.as_bytes()));
        assert_ne!(version, crate::state::port_version(&dir));
        assert!(!check(&edited).passed, "self-certified {path}");
        py_worker::refresh(&dir, &pinned).unwrap();
        assert!(check(&pinned).passed);
        assert_eq!(version, crate::state::port_version(&dir));
    }
    fs::write(dir.join("index.cjs"), "unused").unwrap();
    assert!(!check(&pinned).passed);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_php_worker_pins_its_wrapper_and_rejects_other_loaders() {
    let dir = crate::app::temp_dir("php-runtime").unwrap();
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema": "python-anything/bridge@1", "root": dir, "unit": "src/total.php",
        "language": "php", "kind": "py-worker", "crate_name": "total-py",
        "exports": crate::lang::php::exports("src/total.php", "<?php function total(?int $n): int {return $n ?? 0;}")
    })).unwrap();
    assert_eq!(m.exports.len(), 1);
    py_worker::refresh(&dir, &m).unwrap();
    let pinned = Manifest::load(&dir).unwrap();
    let check = |m: &Manifest| generated_check(&dir, m, &mut Vec::new());
    assert!(check(&pinned).passed);
    assert!(
        !check(&m).passed,
        "a PHP runtime has never been unversioned"
    );

    let version = crate::state::port_version(&dir);
    let loader = dir.join(crate::codegen_php::wrapper_path(&pinned));
    fs::write(&loader, "<?php // replaced").unwrap();
    assert_ne!(version, crate::state::port_version(&dir));
    assert!(!check(&pinned).passed);
    py_worker::refresh(&dir, &pinned).unwrap();
    assert_eq!(version, crate::state::port_version(&dir));
    assert!(check(&pinned).passed);

    for path in [
        "index.cjs".to_owned(),
        crate::harness_ruby::wrapper_path(&pinned),
        crate::codegen_powershell::wrapper_path(&pinned),
        py_worker::GO_LOADER.to_owned(),
        py_worker::JVM_TRANSPORT.to_owned(),
        crate::codegen_kotlin::TRANSPORT.to_owned(),
        crate::codegen_swift::wrapper_path(&pinned),
        crate::codegen_c::PY_WRAPPER.to_owned(),
        crate::codegen_csharp::PY_WRAPPER.to_owned(),
    ] {
        let foreign = dir.join(path);
        fs::create_dir_all(foreign.parent().unwrap()).unwrap();
        fs::write(&foreign, "unused").unwrap();
        assert!(!check(&pinned).passed, "foreign loader: {foreign:?}");
        fs::remove_file(foreign).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn java_pins_the_wrapper_and_transport_separately() {
    let dir = crate::app::temp_dir("java-runtime").unwrap();
    let unit = "units/TextUnits.java";
    let source = include_str!("../../tests/fixtures/lib/java/units/TextUnits.java");
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema": crate::bridge::SCHEMA, "root": dir, "unit": unit,
        "language": "java", "kind": "py-worker", "crate_name": "units-py",
        "exports": crate::lang::java::exports(unit, source)
    }))
    .unwrap();
    crate::codegen_java::py_check(&m).unwrap();
    require_jvm_pins(
        dir,
        m,
        "java/units/TextUnits.java",
        py_worker::JVM_TRANSPORT,
        crate::codegen_kotlin::TRANSPORT,
    );
}

#[cfg(unix)]
#[test]
fn kotlin_pins_the_wrapper_and_transport_separately() {
    let dir = crate::app::temp_dir("kotlin-runtime").unwrap();
    let unit = "units/IntStep.kt";
    let source = include_str!("../../tests/fixtures/lib/kotlin/units/IntStep.kt");
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema": crate::bridge::SCHEMA, "root": dir, "unit": unit,
        "language": "kotlin", "kind": "py-worker", "crate_name": "units-py",
        "exports": crate::lang::kotlin::exports(unit, source)
    }))
    .unwrap();
    crate::codegen_kotlin::py_check(&m).unwrap();
    require_jvm_pins(
        dir,
        m,
        "kotlin/units/IntStep.java",
        crate::codegen_kotlin::TRANSPORT,
        py_worker::JVM_TRANSPORT,
    );
}

#[cfg(unix)]
fn require_jvm_pins(
    dir: std::path::PathBuf,
    m: Manifest,
    wrapper: &str,
    transport: &str,
    foreign: &str,
) {
    py_worker::refresh(&dir, &m).unwrap();
    let pinned = Manifest::load(&dir).unwrap();
    let check = |m: &Manifest| generated_check(&dir, m, &mut Vec::new());
    assert!(!check(&m).passed);
    assert!(check(&pinned).passed);
    let version = crate::state::port_version(&dir);
    for path in [py_worker::WORKER, wrapper, transport] {
        let changed = "not generated";
        fs::write(dir.join(path), changed).unwrap();
        let mut edited = pinned.clone();
        edited
            .py_runtime
            .as_mut()
            .unwrap()
            .digests
            .insert(path.into(), digest(changed.as_bytes()));
        assert_ne!(version, crate::state::port_version(&dir));
        assert!(!check(&edited).passed, "self-certified {path}");
        py_worker::refresh(&dir, &pinned).unwrap();
        assert!(check(&pinned).passed);
        assert_eq!(version, crate::state::port_version(&dir));
    }
    for path in [foreign, "index.cjs"] {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "unused").unwrap();
        assert!(!check(&pinned).passed);
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn csharp_rejects_recertified_wrapper_or_worker_on_stage_and_gate() {
    let dir = crate::app::temp_dir("csharp-runtime").unwrap();
    let unit = "src/Scores.cs";
    let source = include_str!("../../tests/fixtures/lib/csharp/src/Scores.cs");
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema": crate::bridge::SCHEMA, "root": dir, "unit": unit,
        "language": "csharp", "kind": "py-worker", "crate_name": "scores-py",
        "exports": crate::lang::csharp::exports(unit, source)
    }))
    .unwrap();
    assert!(crate::codegen_csharp::py_manifest_reason(&m).is_none());
    check_compiled_adapter(dir, m, crate::codegen_csharp::PY_WRAPPER, "stale C# worker");
}

#[cfg(unix)]
#[test]
fn c_rejects_recertified_wrapper_or_worker_on_stage_and_gate() {
    let dir = crate::app::temp_dir("c-runtime").unwrap();
    let unit = "src/scalar.c";
    let source = include_str!("../../tests/fixtures/lib/c-scalar/src/scalar.c");
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema": crate::bridge::SCHEMA, "root": dir, "unit": unit,
        "language": "c", "kind": "py-worker", "crate_name": "scalar-py",
        "exports": crate::lang::c::exports(unit, source)
    }))
    .unwrap();
    assert!(crate::codegen_c::py_manifest_reason(&m).is_none());
    check_compiled_adapter(dir, m, crate::codegen_c::PY_WRAPPER, "stale C worker");
}

#[cfg(all(unix, target_pointer_width = "64"))]
#[test]
fn swift_rejects_recertified_wrapper_or_worker_on_stage_and_gate() {
    let dir = crate::app::temp_dir("swift-runtime").unwrap();
    let unit = "Sources/Scores/Scores.swift";
    let source = include_str!("../../tests/fixtures/lib/swift/Sources/Scores/Scores.swift");
    let m: Manifest = serde_json::from_value(serde_json::json!({
        "schema":crate::bridge::SCHEMA,"root":dir,"unit":unit,
        "language":"swift","kind":"py-worker","crate_name":"scores-py",
        "exports":crate::lang::swift::exports(unit,source)
    }))
    .unwrap();
    crate::codegen_swift::py_check(&m).unwrap();
    check_compiled_adapter(dir, m, "swift/ScoresPy.swift", "stale Swift worker");
}

#[cfg(unix)]
fn check_compiled_adapter(dir: std::path::PathBuf, m: Manifest, wrapper: &str, expected: &str) {
    py_worker::refresh(&dir, &m).unwrap();
    let pinned = Manifest::load(&dir).unwrap();
    let check = |m: &Manifest| generated_check(&dir, m, &mut Vec::new());
    assert!(!check(&m).passed);
    assert!(check(&pinned).passed);
    fs::write(dir.join(py_worker::package(&m)).join("port.py"), "").unwrap();
    let version = crate::state::port_version(&dir);
    for path in [py_worker::WORKER, wrapper] {
        let changed = "not generated";
        fs::write(dir.join(path), changed).unwrap();
        let mut edited = pinned.clone();
        edited
            .py_runtime
            .as_mut()
            .unwrap()
            .digests
            .insert(path.into(), digest(changed.as_bytes()));
        assert_ne!(version, crate::state::port_version(&dir));
        assert!(!check(&edited).passed);
        assert!(
            py_worker::stage(&dir, &edited)
                .unwrap_err()
                .to_string()
                .contains(expected)
        );
        py_worker::refresh(&dir, &pinned).unwrap();
        assert!(check(&pinned).passed);
        assert_eq!(version, crate::state::port_version(&dir));
    }
    fs::remove_dir_all(dir).unwrap();
}
