//! `doctor --json`: one entry per check, and the exit code follows the required checks.

mod common;

use serde_json::Value;

#[test]
fn doctor_json_lists_every_check_with_a_fix_for_each_problem() {
    let home = std::env::temp_dir().join(format!("python-anything-doctor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let out = common::cli()
        .args(["doctor", "--json"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&home).unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!("{e}: {}", String::from_utf8_lossy(&out.stdout));
    });
    let checks = report["checks"].as_array().expect("a checks array");
    let mut all_required_ok = true;
    for c in checks {
        let status = c["status"].as_str().expect("a status");
        assert!(
            ["ok", "missing", "outdated", "foreign", "unknown", "warn"].contains(&status),
            "{c}"
        );
        assert!(c["name"].is_string() && c["detail"].is_string(), "{c}");
        assert_eq!(c["fix"].is_string(), status != "ok", "{c}");
        if c["required"].as_bool().expect("required is a bool") && status != "ok" {
            all_required_ok = false;
        }
    }
    let names: Vec<&str> = checks.iter().filter_map(|c| c["name"].as_str()).collect();
    for name in [
        "cargo",
        "node",
        "python3",
        "go",
        "ruby",
        "java",
        "php",
        "mcp server",
        "mcp on PATH",
        "test environment",
    ] {
        assert!(names.contains(&name), "no {name} check in {names:?}");
    }
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        assert!(names.contains(&"sandbox"), "no sandbox check in {names:?}");
    }
    let mcp = checks.iter().find(|c| c["name"] == "mcp server").unwrap();
    assert_eq!(mcp["status"], "ok", "{mcp}");
    assert_eq!(out.status.success(), all_required_ok, "{report:#}");
    assert_eq!(
        report["ok"].as_bool(),
        Some(all_required_ok),
        "the top-level verdict follows the required checks: {report:#}"
    );
    assert!(matches!(out.status.code(), Some(0 | 1)));
}

#[cfg(unix)]
#[test]
fn doctor_reports_whether_php_has_the_ffi_extension() {
    use std::os::unix::fs::PermissionsExt;

    let dir =
        std::env::temp_dir().join(format!("python-anything-doctor-php-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let home = dir.join("home");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    for (tool, banner) in [("cargo", "cargo 1.97.0"), ("cc", "cc 1.0")] {
        let path = bin.join(tool);
        std::fs::write(&path, format!("#!/bin/sh\necho '{banner}'\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let php = bin.join("php");
    let write_php = |modules: &str| {
        let _ = std::fs::remove_file(&php);
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  echo 'PHP 8.3.4 (cli) (built: Mar 12 2024)'\nelif [ \"$1\" = \"-m\" ]; then\n  printf '%s\\n' {modules}\nfi\n"
        );
        std::fs::write(&php, script).unwrap();
        std::fs::set_permissions(&php, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let run_doctor = |args: &[&str]| {
        common::cli()
            .args(args)
            .env("PATH", &bin)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .output()
            .unwrap()
    };

    write_php("'[PHP Modules]' Core json");
    let without_ffi = run_doctor(&["doctor", "--json"]);
    assert!(
        without_ffi.status.success(),
        "missing PHP FFI is optional: {}",
        String::from_utf8_lossy(&without_ffi.stdout)
    );
    let report: Value = serde_json::from_slice(&without_ffi.stdout).unwrap();
    let check = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "php")
        .unwrap();
    assert_eq!(check["status"], "missing", "{check}");
    assert_eq!(check["required"], false, "{check}");
    assert!(
        check["detail"]
            .as_str()
            .unwrap()
            .contains("FFI extension not loaded"),
        "{check}"
    );
    assert!(
        check["fix"].as_str().unwrap().contains("extension=ffi"),
        "{check}"
    );
    let human = String::from_utf8(run_doctor(&["doctor"]).stdout).unwrap();
    assert!(
        human.contains("FFI extension not loaded (optional)"),
        "{human}"
    );

    write_php("'[PHP Modules]' Core FFI json");
    let with_ffi = run_doctor(&["doctor", "--json"]);
    assert!(with_ffi.status.success());
    let report: Value = serde_json::from_slice(&with_ffi.stdout).unwrap();
    let check = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "php")
        .unwrap();
    assert_eq!(check["status"], "ok", "{check}");
    assert!(
        check["detail"].as_str().unwrap().ends_with("(FFI loaded)"),
        "{check}"
    );
    assert!(check["fix"].is_null(), "{check}");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn doctor_fails_without_the_linker_cargo_links_with() {
    use std::os::unix::fs::PermissionsExt;

    let dir =
        std::env::temp_dir().join(format!("python-anything-doctor-cc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let home = dir.join("home");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let cargo = bin.join("cargo");
    std::fs::write(&cargo, "#!/bin/sh\necho 'cargo 1.97.0'\n").unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = common::cli()
        .args(["doctor", "--json"])
        .env("PATH", &bin)
        .env("HOME", &home)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let cc = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "cc")
        .unwrap();
    assert_eq!(cc["status"], "missing", "{cc}");
    assert_eq!(cc["required"], true, "{cc}");
    assert_eq!(out.status.code(), Some(1), "{report:#}");
    assert_eq!(report["ok"], false);
}

#[test]
fn the_doctor_page_names_every_runtime_the_install_guide_does() {
    let install = include_str!("../docs/install.md");
    let page = include_str!("../website/pages/en/docs/introduction/doctor.md");
    let runtimes = install
        .split("\n\n")
        .find(|p| p.starts_with("`record`, `diff` and `bench` run the original"))
        .expect("docs/install.md says what each language needs")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for name in ["kotlinc", "FFI", "dotnet", "pwsh", "swiftc"] {
        assert!(runtimes.contains(name), "docs/install.md: {runtimes}");
        assert!(page.contains(name), "the Doctor page does not name {name}");
    }
    assert!(
        page.contains(&runtimes),
        "the Doctor page's runtime paragraph differs from docs/install.md: {runtimes}"
    );
}

#[test]
fn the_faq_covers_swift_in_its_runtime_and_error_tables() {
    let faq = include_str!("../docs/faq.md");
    let row = |prefix: &str| {
        faq.lines()
            .find(|l| l.starts_with(prefix))
            .unwrap_or_else(|| panic!("docs/faq.md has no `{prefix}` row"))
    };
    // `doctor` checks `swiftc`, so the table of what to install says so.
    assert!(row("| Swift 5.9+").contains("`swiftc`"));
    // The error table's example is what the wrapper really throws.
    let manifest: python_anything::bridge::Manifest = serde_json::from_value(serde_json::json!({
        "schema": python_anything::bridge::SCHEMA,
        "root": ".",
        "unit": "a.swift",
        "language": "swift",
        "kind": "ffi",
        "crate_name": "foo-rs",
        "exports": [],
    }))
    .unwrap();
    let thrown = python_anything::codegen_swift::error_type(&manifest);
    assert_eq!(thrown, "FooRsError");
    let errors = row("| Swift | a name");
    assert!(errors.contains(&format!("`{thrown}`")), "{errors}");
    assert!(
        errors.contains("`typeName`") && errors.contains("`message`"),
        "{errors}"
    );
    // Swift is no longer "not supported yet".
    assert!(
        !faq.contains("Swift is not\nsupported yet"),
        "the FAQ calls Swift unsupported"
    );
}

/// A settings file with comments is read as JSONC, and one that does not parse says so with the
/// parser's error instead of calling the entry foreign.
#[test]
fn agent_settings_with_comments_are_read_and_a_broken_file_is_named() {
    let home = std::env::temp_dir().join(format!(
        "python-anything-doctor-jsonc-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".gemini")).unwrap();
    std::fs::create_dir_all(home.join(".config/opencode")).unwrap();
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::write(
        home.join(".gemini/settings.json"),
        "{\n  // my theme\n  \"theme\": \"Dracula\",\n  \"mcpServers\": {\"python-anything\": {\"command\": \"/old/python-anything\", \"args\": [\"mcp\"]}},\n}\n",
    )
    .unwrap();
    std::fs::write(home.join(".config/opencode/opencode.json"), "{ \"theme\": ").unwrap();
    std::fs::write(
        home.join(".codex/config.toml"),
        "[mcp_servers.other]\ncommand = \"x\"\nargs = [\"a\",\n",
    )
    .unwrap();
    let out = common::cli()
        .args(["doctor", "--json"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&home).unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let row = |name: &str| {
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap_or_else(|| panic!("no {name} row: {report:#}"))
            .clone()
    };
    let gemini = row("Gemini CLI mcp");
    assert_eq!(gemini["status"], "outdated", "{gemini}");
    let fix = gemini["fix"].as_str().unwrap();
    assert!(
        fix.starts_with("add the `python-anything` entry to ") && fix.contains("by hand"),
        "{gemini}"
    );
    let opencode = row("OpenCode mcp");
    assert_eq!(opencode["status"], "unknown", "{opencode}");
    let detail = opencode["detail"].as_str().unwrap();
    assert!(
        detail.starts_with("can't read ") && detail.contains("opencode.json: EOF while parsing"),
        "{opencode}"
    );
    let fix = opencode["fix"].as_str().unwrap();
    assert!(
        fix.starts_with("fix the syntax error in ") && fix.contains("setup --agent opencode"),
        "{opencode}"
    );
    let codex = row("Codex mcp");
    assert_eq!(codex["status"], "unknown", "{codex}");
    let detail = codex["detail"].as_str().unwrap();
    assert!(!detail.contains('\n'), "{codex}");
    assert!(
        detail.starts_with("can't read ")
            && detail.contains("line 3, column 13")
            && detail.contains("unclosed array"),
        "{codex}"
    );
    let fix = codex["fix"].as_str().unwrap();
    assert!(
        fix.starts_with("fix the syntax error in ") && fix.contains("setup --agent codex"),
        "{codex}"
    );
}

/// `mcpServers` that is there but not an object is named, with a fix that makes it one first:
/// `setup` refuses to add the server to anything else. A file without the key is still `missing`.
#[test]
fn agent_settings_with_mcp_servers_not_an_object_are_named() {
    let home = std::env::temp_dir().join(format!(
        "python-anything-doctor-mcpservers-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".gemini")).unwrap();
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    let gemini_config = home.join(".gemini/settings.json");
    std::fs::write(&gemini_config, "{\"mcpServers\": []}").unwrap();
    std::fs::write(home.join(".cursor/mcp.json"), "{}").unwrap();
    let out = common::cli()
        .args(["doctor", "--json"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&home).unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let row = |name: &str| {
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap_or_else(|| panic!("no {name} row: {report:#}"))
            .clone()
    };
    let gemini = row("Gemini CLI mcp");
    assert_eq!(gemini["status"], "unknown", "{gemini}");
    assert_eq!(
        gemini["detail"],
        format!(
            "`mcpServers` in {} is not an object",
            gemini_config.display()
        ),
        "{gemini}"
    );
    let fix = gemini["fix"].as_str().unwrap();
    assert!(
        fix.starts_with(&format!(
            "make `mcpServers` in {} an object (`{{}}`), then run `",
            gemini_config.display()
        )) && fix.ends_with(" setup --agent gemini`"),
        "{gemini}"
    );
    let cursor = row("Cursor mcp");
    assert_eq!(cursor["status"], "missing", "{cursor}");
    assert!(
        cursor["detail"]
            .as_str()
            .unwrap()
            .starts_with("no `python-anything` server in "),
        "{cursor}"
    );
    assert!(
        cursor["fix"]
            .as_str()
            .unwrap()
            .ends_with(" setup --agent cursor"),
        "{cursor}"
    );
}

#[test]
fn a_stale_android_ndk_home_error_names_the_variable() {
    let dir =
        std::env::temp_dir().join(format!("python-anything-doctor-ndk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let old_ndk = dir.join("old-ndk");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&old_ndk).unwrap();

    let out = common::cli()
        .args(["doctor", "--json"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("ANDROID_NDK_HOME", &old_ndk)
        .env_remove("ANDROID_NDK_ROOT")
        .env_remove("ANDROID_HOME")
        .env_remove("ANDROID_SDK_ROOT")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let ndk = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Android NDK")
        .unwrap();
    assert_eq!(ndk["status"], "missing", "{ndk}");
    let detail = ndk["detail"].as_str().unwrap();
    assert!(detail.starts_with("ANDROID_NDK_HOME"), "{ndk}");
    assert!(detail.contains("is not a usable Android NDK"), "{ndk}");
    assert!(detail.contains("unset it"), "{ndk}");
}
