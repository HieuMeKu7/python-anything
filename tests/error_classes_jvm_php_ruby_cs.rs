//! A port whose errors behave like the original's passes `diff --messages` in Java, PHP, Ruby,
//! C# and PowerShell: the glue raises the recorded class with exactly the recorded message, also
//! for checked exceptions, constructors that take other arguments or rewrite the message, and
//! classes the ported file declares. `record --ignore-key-order` is honoured by each driver.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use python_anything::bridge::{self, Kind};
use python_anything::harness;

fn project(name: &str, files: &[(&str, &str)]) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-error-classes-{name}-{}",
        std::process::id()
    )));
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn succeeded(output: &std::process::Output) {
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn counts(out: &Path) -> (u64, u64) {
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap();
    (
        report["passed"].as_u64().unwrap(),
        report["failed"].as_u64().unwrap(),
    )
}

/// `{"fn": "pairs"}` recorded as `{"a": 2, "b": 1}`, which every unit below returns as b, a.
const PAIRS: &str = "{\"fn\":\"pairs\",\"args\":[1],\"ok\":{\"a\":2,\"b\":1},\"post\":true}\n";

/// `force`: tree-sitter-powershell reads a constructor's `: base($m)` as a parse error.
fn bridged(root: &Path, unit: &str, kind: Option<Kind>, name: &str, force: bool) -> PathBuf {
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root,
        unit,
        kind,
        out: Some(dir.clone()),
        name: Some(name.to_string()),
        force,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    dir
}

/// Replaces the one `unimplemented!` stub of the port with `body` and builds it.
fn port_with(dir: &Path, body: &str) {
    let path = dir.join("src/port.rs");
    let port = std::fs::read_to_string(&path).unwrap();
    let start = port.find("unimplemented!(").expect(&port);
    let end = start + port[start..].find("\")").expect(&port) + 2;
    std::fs::write(&path, format!("{}{body}{}", &port[..start], &port[end..])).unwrap();
    harness::build(dir).unwrap();
}

fn record_and_diff(dir: &Path, inputs: &str) -> serde_json::Value {
    let path = dir.join("inputs.jsonl");
    std::fs::write(&path, inputs).unwrap();
    let out = common::cli()
        .arg("record")
        .arg(dir)
        .args(["--count", "0", "--messages", "--inputs"])
        .arg(&path)
        .output()
        .unwrap();
    succeeded(&out);
    let json = common::cli()
        .arg("diff")
        .arg(dir)
        .arg("--json")
        .output()
        .unwrap();
    serde_json::from_slice(&json.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {}\n{}",
            String::from_utf8_lossy(&json.stdout),
            String::from_utf8_lossy(&json.stderr)
        )
    })
}

const JAVA_UNIT: &str = r#"import java.util.LinkedHashMap;
import java.util.Map;

public class Thrower {
    public static int check(int n) throws Exception {
        switch (n) {
            case 1: throw new com.acme.ValidationException("bad age");
            case 2: throw new java.io.IOException("disk");
            case 3: java.time.LocalDate.parse("x"); return 0;
            case 4: throw new com.acme.FieldError("age", "too old");
            case 5: throw new com.acme.NotFound(7);
            case 6: throw new IllegalStateException();
            case 7: throw new java.nio.file.NoSuchFileException("/x");
            default: return n;
        }
    }

    public static Map<String, Integer> pairs(int n) {
        Map<String, Integer> out = new LinkedHashMap<>();
        out.put("b", 1);
        out.put("a", 2);
        return out;
    }
}
"#;

/// What the generated JNI glue does with each `Err` of a faithful port: `from` for the JSON
/// dispatcher, the slot for typed calls (an `Err` without `": "` has an empty type there).
const JAVA_PORT: &str = r#"import pythonanything.PythonAnythingError;

public class Port {
    public static int check(int n) {
        switch (n) {
            case 1: throw PythonAnythingError.from("com.acme.ValidationException: bad age");
            case 2: PythonAnythingError.check(new String[] {"java.io.IOException", "disk"}); return 0;
            case 3: throw PythonAnythingError.from("DateTimeParseException: Text 'x' could not be parsed at index 0");
            case 4: throw new PythonAnythingError("com.acme.FieldError", "age: too old").real();
            case 5: throw PythonAnythingError.from("com.acme.NotFound: record 7 not found");
            case 6: PythonAnythingError.check(new String[] {"", "IllegalStateException"}); return 0;
            case 7: throw PythonAnythingError.from("NoSuchFileException: /x");
            default: return n;
        }
    }

    public static java.util.Map<String, Integer> pairs(int n) {
        java.util.Map<String, Integer> out = new java.util.LinkedHashMap<>();
        out.put("b", 1);
        out.put("a", 2);
        return out;
    }
}
"#;

#[test]
fn java_ports_raise_checked_custom_and_bare_exception_classes() {
    if !common::have("java") || !common::have("javac") {
        return;
    }
    let dir = project(
        "java",
        &[
            (
                "pythonanything/PythonAnythingDriver.java",
                python_anything::codegen_java::DRIVER_JAVA,
            ),
            (
                "pythonanything/PythonAnythingJson.java",
                python_anything::codegen_java::JSON_JAVA,
            ),
            (
                "pythonanything/PythonAnythingError.java",
                python_anything::codegen_java::ERROR_JAVA,
            ),
            (
                "com/acme/ValidationException.java",
                "package com.acme;\npublic class ValidationException extends Exception { public ValidationException(String m) { super(m); } }\n",
            ),
            (
                "com/acme/FieldError.java",
                "package com.acme;\npublic class FieldError extends RuntimeException { public FieldError(String field, String m) { super(field + \": \" + m); } }\n",
            ),
            (
                "com/acme/NotFound.java",
                "package com.acme;\npublic class NotFound extends RuntimeException { public NotFound(int id) { super(\"record \" + id + \" not found\"); } }\n",
            ),
            ("Thrower.java", JAVA_UNIT),
            ("Port.java", JAVA_PORT),
            (
                "original.json",
                r#"{"check":["Thrower","check"],"pairs":["Thrower","pairs"]}"#,
            ),
            (
                "port.json",
                r#"{"check":["Port","check"],"pairs":["Port","pairs"]}"#,
            ),
            (
                "inputs.json",
                &format!(
                    "[{}]",
                    (1..=8)
                        .map(|n| format!("{{\"fn\":\"check\",\"args\":[{n}]}}"))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            ),
            ("pairs.jsonl", PAIRS),
        ],
    );
    let compiled = Command::new("javac")
        .current_dir(&*dir)
        .args([
            "-d",
            ".",
            "pythonanything/PythonAnythingDriver.java",
            "pythonanything/PythonAnythingJson.java",
            "pythonanything/PythonAnythingError.java",
            "com/acme/ValidationException.java",
            "com/acme/FieldError.java",
            "com/acme/NotFound.java",
            "Thrower.java",
            "Port.java",
        ])
        .output()
        .unwrap();
    succeeded(&compiled);
    let java = |properties: &[&str], args: &[&str]| {
        let output = Command::new("java")
            .current_dir(&*dir)
            .env_remove("PYTHON_ANYTHING_KEY_ORDER")
            .args(properties)
            .args(["-cp", ".", "pythonanything.PythonAnythingDriver"])
            .args(args)
            .output()
            .unwrap();
        succeeded(&output);
    };
    java(
        &[],
        &["record", "original.json", "inputs.json", "cases.jsonl"],
    );
    let cases = std::fs::read_to_string(dir.join("cases.jsonl")).unwrap();
    for line in [
        r#""error":"bad age","error_type":"ValidationException""#,
        r#""error":"null","error_type":"IllegalStateException""#,
        r#""error_type":"DateTimeParseException""#,
    ] {
        assert!(cases.contains(line), "{line}\n{cases}");
    }
    java(
        &["-Dpython-anything.messages=true"],
        &["diff", "port.json", "cases.jsonl", "diff.json"],
    );
    assert_eq!(
        counts(&dir.join("diff.json")),
        (8, 0),
        "{}",
        std::fs::read_to_string(dir.join("diff.json")).unwrap()
    );

    java(&[], &["diff", "port.json", "pairs.jsonl", "diff.json"]);
    assert_eq!(counts(&dir.join("diff.json")), (0, 1));
    java(
        &["-Dpython-anything.keyorder=sort"],
        &["diff", "port.json", "pairs.jsonl", "diff.json"],
    );
    assert_eq!(counts(&dir.join("diff.json")), (1, 0));
}

#[test]
fn the_java_error_lookup_knows_the_parse_and_file_packages() {
    for prefix in [
        "\"java.time.format.\"",
        "\"java.util.regex.\"",
        "\"java.text.\"",
        "\"java.nio.file.\"",
    ] {
        assert!(
            python_anything::codegen_java::ERROR_JAVA.contains(prefix),
            "{prefix}"
        );
    }
}

fn dotnet() -> Command {
    let mut c = Command::new("dotnet");
    c.env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1");
    c
}

const CSHARP_UNIT: &str = r#"namespace Acme
{
    using global::System.Collections.Generic;

    public sealed class RecordNotFound : global::System.Exception
    {
        public RecordNotFound(int id) : base($"record {id} not found") { }
    }

    public static class Thrower
    {
        public static int Check(int n) => n switch
        {
            1 => throw new global::System.ArgumentOutOfRangeException("i", "must be positive"),
            2 => throw new global::System.ArgumentNullException("s"),
            3 => throw new global::System.ObjectDisposedException(null, "closed"),
            4 => throw new RecordNotFound(7),
            5 => throw new global::System.ArgumentException("bad", "x"),
            _ => n,
        };

        public static Dictionary<string, int> Pairs(int n) => new() { ["b"] = 1, ["a"] = 2 };
    }
}

namespace Acme.Rust
{
    using global::System.Collections.Generic;
    using global::PythonAnything.Driver;

    public static class Thrower
    {
        public static int Check(int n) => n switch
        {
            1 => throw DriverCodec.Error("System.ArgumentOutOfRangeException: must be positive (Parameter 'i')"),
            2 => throw DriverCodec.Error("System.ArgumentNullException: Value cannot be null. (Parameter 's')"),
            3 => throw DriverCodec.Error("System.ObjectDisposedException: closed"),
            4 => throw DriverCodec.Error("Acme.RecordNotFound: record 7 not found"),
            5 => throw Named(DriverCodec.Error("System.ArgumentException: bad (Parameter 'x')"), "x"),
            _ => n,
        };

        private static global::System.Exception Named(global::System.Exception e, string parameter) =>
            e is global::System.ArgumentException a && a.ParamName == parameter
                ? e
                : new global::System.InvalidOperationException("ParamName was not kept");

        public static Dictionary<string, int> Pairs(int n) => new() { ["b"] = 1, ["a"] = 2 };
    }
}
"#;

#[test]
fn csharp_ports_raise_parameter_name_and_custom_constructor_exceptions() {
    if !common::have("dotnet") {
        return;
    }
    let dir = project("csharp", &[]);
    let version = dotnet().arg("--version").output().unwrap();
    let major = String::from_utf8_lossy(&version.stdout)
        .trim()
        .split('.')
        .next()
        .unwrap()
        .to_string();
    std::fs::write(
        dir.join("Driver.cs"),
        python_anything::codegen_csharp::driver(),
    )
    .unwrap();
    std::fs::write(dir.join("Thrower.cs"), CSHARP_UNIT).unwrap();
    std::fs::write(
        dir.join("Check.csproj"),
        format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    \
             <TargetFramework>net{major}.0</TargetFramework>\n    <Nullable>enable</Nullable>\n    \
             <LangVersion>latest</LangVersion>\n    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>\n  \
             </PropertyGroup>\n</Project>\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("targets.json"),
        r#"{"check": {"original": "Acme.Thrower", "rust": "Acme.Rust.Thrower", "method": "Check"},
            "pairs": {"original": "Acme.Thrower", "rust": "Acme.Rust.Thrower", "method": "Pairs"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("inputs.json"),
        format!(
            "[{}]",
            (1..=6)
                .map(|n| format!("{{\"fn\":\"check\",\"args\":[{n}]}}"))
                .collect::<Vec<_>>()
                .join(",")
        ),
    )
    .unwrap();
    std::fs::write(dir.join("pairs.jsonl"), PAIRS).unwrap();
    let built = dotnet()
        .current_dir(&*dir)
        .args(["build", "Check.csproj", "-o", "bin", "--nologo", "-v", "q"])
        .output()
        .unwrap();
    succeeded(&built);
    let run = |env: &[(&str, &str)], args: &[&str]| {
        let mut c = dotnet();
        c.current_dir(&*dir)
            .env_remove("PYTHON_ANYTHING_MESSAGES")
            .env_remove("PYTHON_ANYTHING_KEY_ORDER")
            .envs(env.iter().copied())
            .arg(dir.join("bin").join("Check.dll"))
            .args(args);
        succeeded(&c.output().unwrap());
    };
    run(
        &[],
        &["record", "targets.json", "inputs.json", "cases.jsonl", "0"],
    );
    run(
        &[("PYTHON_ANYTHING_MESSAGES", "1")],
        &[
            "diff",
            "targets.json",
            "cases.jsonl",
            "diff.json",
            "0",
            "rust",
        ],
    );
    assert_eq!(
        counts(&dir.join("diff.json")),
        (6, 0),
        "{}",
        std::fs::read_to_string(dir.join("diff.json")).unwrap()
    );

    let diff_pairs = |env: &[(&str, &str)]| {
        run(
            env,
            &[
                "diff",
                "targets.json",
                "pairs.jsonl",
                "diff.json",
                "0",
                "rust",
            ],
        );
        counts(&dir.join("diff.json"))
    };
    assert_eq!(diff_pairs(&[]), (0, 1));
    assert_eq!(diff_pairs(&[("PYTHON_ANYTHING_KEY_ORDER", "sort")]), (1, 0));
}

const PHP_UNIT: &str = r#"<?php
namespace Acme;

use Vendor\Lib\VendorError;

class ValidationException extends \InvalidArgumentException {}

class NotFound extends \RuntimeException
{
    public function __construct(int $id)
    {
        parent::__construct("record $id not found");
    }
}

function check_age(int $age): int
{
    if ($age < 0) {
        throw new ValidationException("age must not be negative");
    }
    if ($age === 7) {
        throw new NotFound(7);
    }
    if ($age === 13) {
        throw new VendorError("unlucky", vendor_code());
    }
    if ($age > 150) {
        throw new \RangeException("age too large");
    }
    return $age * 2;
}
"#;

/// Composer's loader in miniature: `files` it requires once by id, then an autoloader.
const PHP_AUTOLOAD: &str = r#"<?php
foreach ((require __DIR__ . '/composer/autoload_files.php') as $id => $file) {
    if (empty($GLOBALS['__composer_autoload_files'][$id])) {
        $GLOBALS['__composer_autoload_files'][$id] = true;
        require $file;
    }
}
spl_autoload_register(static function (string $class): void {
    $file = __DIR__ . '/acme/lib/src/' . substr($class, strlen('Vendor\\Lib\\')) . '.php';
    if (str_starts_with($class, 'Vendor\\Lib\\') && is_file($file)) {
        require $file;
    }
});
"#;

#[test]
fn php_ports_raise_classes_of_the_ported_file_and_of_vendor() {
    if !common::have("php") {
        return;
    }
    let root = project(
        "php",
        &[
            (
                "composer.json",
                r#"{"name":"acme/v","autoload":{"psr-4":{"Acme\\":"src/"},"files":["src/validate.php"]}}"#,
            ),
            ("src/validate.php", PHP_UNIT),
            ("vendor/autoload.php", PHP_AUTOLOAD),
            (
                "vendor/composer/autoload_files.php",
                "<?php\nreturn [\n    'a1' => __DIR__ . '/../../src/validate.php',\n    'b2' => __DIR__ . '/../acme/lib/helpers.php',\n];\n",
            ),
            (
                "vendor/acme/lib/helpers.php",
                "<?php\nfunction vendor_code(): int { return 13; }\n",
            ),
            (
                "vendor/acme/lib/src/VendorError.php",
                "<?php\nnamespace Vendor\\Lib;\nclass VendorError extends \\Exception\n{\n    public function __construct(string $m, int $code)\n    {\n        parent::__construct($m, $code);\n    }\n}\n",
            ),
        ],
    );
    let dir = bridged(
        &root,
        "src/validate.php",
        None,
        "validate-classes-rs",
        false,
    );
    let wrapper = std::fs::read_to_string(dir.join("php/validate_classes_rs.php")).unwrap();
    assert!(
        wrapper
            .contains("namespace Acme {\nuse Vendor\\Lib\\VendorError;\nclass ValidationException"),
        "{wrapper}"
    );
    port_with(
        &dir,
        "if age < 0 { return Err(\"Acme\\\\ValidationException: age must not be negative\".into()); }\n    \
         if age == 7 { return Err(\"Acme\\\\NotFound: record 7 not found\".into()); }\n    \
         if age == 13 { return Err(\"Vendor\\\\Lib\\\\VendorError: unlucky\".into()); }\n    \
         if age > 150 { return Err(\"RangeException: age too large\".into()); }\n    \
         Ok(age * 2)",
    );
    let report = record_and_diff(
        &dir,
        "{\"fn\": \"check_age\", \"args\": [-1]}\n{\"fn\": \"check_age\", \"args\": [7]}\n\
         {\"fn\": \"check_age\", \"args\": [13]}\n{\"fn\": \"check_age\", \"args\": [200]}\n\
         {\"fn\": \"check_age\", \"args\": [5]}\n",
    );
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(5), Some(0)),
        "{report:#}"
    );
    assert_eq!(report["comparison"]["messages"], true, "{report:#}");
}

#[test]
fn the_php_driver_ignores_key_order_when_asked() {
    if !common::have("php") {
        return;
    }
    let dir = project(
        "php-keys",
        &[
            (
                "unit.php",
                "<?php\nfunction pairs($n) { return ['b' => 1, 'a' => 2]; }\n",
            ),
            ("targets.json", r#"{"pairs": "pairs"}"#),
            ("cases.jsonl", PAIRS),
        ],
    );
    std::fs::write(
        dir.join("driver.php"),
        python_anything::codegen_php::driver(),
    )
    .unwrap();
    let run = |sort: bool| {
        let mut c = Command::new("php");
        c.env_remove("PYTHON_ANYTHING_KEY_ORDER");
        if sort {
            c.env("PYTHON_ANYTHING_KEY_ORDER", "sort");
        }
        c.arg(dir.join("driver.php"))
            .arg("diff")
            .arg(dir.join("targets.json"))
            .arg(dir.join("cases.jsonl"))
            .arg(dir.join("diff.json"))
            .arg("0")
            .arg(dir.join("unit.php"));
        succeeded(&c.output().unwrap());
        counts(&dir.join("diff.json"))
    };
    assert_eq!(run(false), (0, 1));
    assert_eq!(run(true), (1, 0));
}

fn have_pwsh_74() -> bool {
    common::have_with(
        "pwsh",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "exit [int]($PSVersionTable.PSVersion -lt [version]'7.4')",
        ],
        "7.4 or newer was not found",
    )
}

#[test]
fn powershell_ports_raise_classes_the_script_defines_and_parameter_names() {
    if !have_pwsh_74() {
        return;
    }
    let root = project(
        "pwsh",
        &[(
            "Tools.ps1",
            "class ValidationError : System.ArgumentException {\n    ValidationError([string]$m) : base($m) {}\n}\n\n\
             function Test-Age {\n    param([int]$Age)\n    \
             if ($Age -lt 0) { throw [ValidationError]::new('age must not be negative') }\n    \
             if ($Age -gt 150) { throw [System.ArgumentOutOfRangeException]::new('Age', 'age too large') }\n    \
             $Age * 2\n}\n",
        )],
    );
    let dir = bridged(&root, "Tools.ps1", None, "tools-classes-rs", true);
    port_with(
        &dir,
        "if age < 0 { return Err(\"ValidationError: age must not be negative\".into()); }\n    \
         if age > 150 { return Err(\"System.ArgumentOutOfRangeException: age too large (Parameter 'Age')\".into()); }\n    \
         Ok((age * 2).into())",
    );
    let report = record_and_diff(
        &dir,
        "{\"fn\": \"Test-Age\", \"args\": [-1]}\n{\"fn\": \"Test-Age\", \"args\": [200]}\n\
         {\"fn\": \"Test-Age\", \"args\": [5]}\n",
    );
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(3), Some(0)),
        "{report:#}"
    );
    let cases = std::fs::read_to_string(dir.join("cases.jsonl")).unwrap();
    assert!(
        cases.contains(r#""error":"age too large (Parameter 'Age')","error_type":"System.ArgumentOutOfRangeException""#),
        "{cases}"
    );
}

#[test]
fn the_powershell_driver_ignores_key_order_when_asked() {
    if !have_pwsh_74() {
        return;
    }
    let dir = project(
        "pwsh-keys",
        &[
            (
                "Tools.ps1",
                "function pairs { param([int]$n) [ordered]@{ b = 1; a = 2 } }\n",
            ),
            ("targets.json", r#"{"pairs": {"params": ["n"]}}"#),
            ("cases.jsonl", PAIRS),
        ],
    );
    std::fs::write(
        dir.join("driver.ps1"),
        python_anything::codegen_powershell::driver(),
    )
    .unwrap();
    let run = |sort: bool| {
        let mut c = Command::new("pwsh");
        c.env_remove("PYTHON_ANYTHING_KEY_ORDER");
        if sort {
            c.env("PYTHON_ANYTHING_KEY_ORDER", "sort");
        }
        c.args(["-NoProfile", "-NonInteractive", "-File"])
            .arg(dir.join("driver.ps1"))
            .arg("diff")
            .arg(dir.join("targets.json"))
            .arg(dir.join("cases.jsonl"))
            .arg(dir.join("diff.json"))
            .arg("0")
            .arg(dir.join("Tools.ps1"));
        succeeded(&c.output().unwrap());
        counts(&dir.join("diff.json"))
    };
    assert_eq!(run(false), (0, 1));
    assert_eq!(run(true), (1, 0));
}

#[test]
fn the_ruby_driver_ignores_key_order_when_asked() {
    if !common::have("ruby") {
        return;
    }
    let dir = project(
        "ruby-keys",
        &[
            (
                "thrower.rb",
                "module Thrower\n  def self.pairs(*_args)\n    { \"b\" => 1, \"a\" => 2 }\n  end\nend\n",
            ),
            ("targets.json", r#"{"pairs":["Thrower","pairs"]}"#),
            ("cases.jsonl", PAIRS),
        ],
    );
    let run = |sort: bool| {
        let mut c = Command::new("ruby");
        c.env_remove("PYTHON_ANYTHING_KEY_ORDER");
        if sort {
            c.env("PYTHON_ANYTHING_KEY_ORDER", "sort");
        }
        c.arg("-e")
            .arg(python_anything::codegen_ruby::driver())
            .arg("diff")
            .arg(dir.join("targets.json"))
            .arg(dir.join("cases.jsonl"))
            .arg(dir.join("diff.json"))
            .arg("0")
            .arg(dir.join("thrower.rb"));
        succeeded(&c.output().unwrap());
        counts(&dir.join("diff.json"))
    };
    assert_eq!(run(false), (0, 1));
    assert_eq!(run(true), (1, 0));
}

#[test]
fn ruby_ports_raise_classes_whose_initialize_takes_other_arguments() {
    if !common::have_ruby_3() {
        return;
    }
    let root = project(
        "ruby",
        &[(
            "lib/guard.rb",
            "module Guard\n  class NotFound < StandardError\n    def initialize(id)\n      super(\"record #{id} not found\")\n    end\n  end\n\n  \
             class Pair < StandardError\n    def initialize(a, b)\n      super(\"#{a}/#{b}\")\n    end\n  end\n\n  \
             module_function\n\n  # @param n [Integer]\n  # @return [Integer]\n  def check(n)\n    \
             raise NotFound.new(n) if n == 7\n    raise Pair.new(\"x\", n) if n == 8\n\n    n * 2\n  end\nend\n",
        )],
    );
    let dir = bridged(&root, "lib/guard.rb", None, "guard-classes-rs", false);
    port_with(
        &dir,
        "if n == 7 { return Err(\"Guard::NotFound: record 7 not found\".into()); }\n    \
         if n == 8 { return Err(\"Guard::Pair: x/8\".into()); }\n    \
         Ok(n * 2)",
    );
    let report = record_and_diff(
        &dir,
        "{\"fn\": \"check\", \"args\": [7]}\n{\"fn\": \"check\", \"args\": [8]}\n\
         {\"fn\": \"check\", \"args\": [2]}\n",
    );
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(3), Some(0)),
        "{report:#}"
    );
}
