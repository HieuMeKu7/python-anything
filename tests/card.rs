//! End-to-end test for `card::report` on a real bridged, recorded, and built N-API crate.

use std::path::{Path, PathBuf};

use python_anything::bridge::{self, Kind};
use python_anything::card;
use python_anything::enable;
use python_anything::harness::{self, RecordOptions};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("python-anything-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_file(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn assert_valid_svg_xml(xml: &str) {
    let mut stack: Vec<String> = Vec::new();
    let mut pos = 0;
    let bytes = xml.as_bytes();
    let mut found_root = false;

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            let mut end = pos + 1;
            let mut in_quote = None;
            while end < bytes.len() {
                let b = bytes[end];
                if in_quote.is_none() && (b == b'"' || b == b'\'') {
                    in_quote = Some(b);
                } else if in_quote == Some(b) {
                    in_quote = None;
                } else if in_quote.is_none() && b == b'>' {
                    break;
                }
                end += 1;
            }
            assert!(end < bytes.len(), "unclosed XML tag starting at {pos}");
            let tag_content = xml[pos + 1..end].trim();
            if tag_content.starts_with("!--") {
                // comment: find end
            } else if tag_content.starts_with('?') || tag_content.starts_with('!') {
                // PI or DOCTYPE
            } else if let Some(closing) = tag_content.strip_prefix('/') {
                let tag_name = closing.trim();
                let last = stack.pop().expect("unexpected closing tag in XML");
                assert_eq!(last, tag_name, "mismatched XML closing tag");
            } else {
                let self_closing = tag_content.ends_with('/');
                let inner = if self_closing {
                    tag_content[..tag_content.len() - 1].trim()
                } else {
                    tag_content
                };
                let tag_name = inner
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .expect("empty tag name in XML");
                if !found_root {
                    assert_eq!(tag_name, "svg", "root element must be svg");
                    assert!(
                        inner.contains("xmlns=\"http://www.w3.org/2000/svg\""),
                        "root element must declare SVG namespace"
                    );
                    found_root = true;
                }
                if !self_closing {
                    stack.push(tag_name.to_string());
                }
            }
            pos = end + 1;
        } else if bytes[pos] == b'&' {
            let end = xml[pos..].find(';').expect("unclosed XML entity") + pos;
            let entity = &xml[pos + 1..end];
            let valid = matches!(entity, "amp" | "lt" | "gt" | "quot" | "apos")
                || (entity.starts_with('#')
                    && (entity[1..].chars().all(|c| c.is_ascii_digit())
                        || (entity.starts_with("#x")
                            && entity[2..].chars().all(|c| c.is_ascii_hexdigit()))));
            assert!(valid, "invalid XML entity: &{entity};");
            pos = end + 1;
        } else {
            pos += 1;
        }
    }
    assert!(found_root, "missing root svg tag");
    assert!(stack.is_empty(), "unclosed XML tags: {stack:?}");
}

#[test]
fn report_on_a_built_crate_writes_markdown_and_svg_and_reflects_enable() {
    let tmp = TempDir::new("card-e2e");
    let root = tmp.path();
    write_file(
        &root.join("package.json"),
        "{\"name\":\"card-e2e\",\"version\":\"1.0.0\"}\n",
    );
    write_file(
        &root.join("src/math.ts"),
        "export function add(a: number, b: number): number { return a + b; }\n\
         export function mul(a: number, b: number): number { return a * b; }\n",
    );
    write_file(
        &root.join("src/index.ts"),
        "import { add, mul } from \"./math\";\n\
         export function run() { return add(2, 3) + mul(2, 3); }\n",
    );

    let crate_dir = root.join("rust/math");
    bridge::bridge(&bridge::Options {
        root,
        unit: "src/math.ts",
        kind: Some(Kind::Napi),
        out: Some(crate_dir.clone()),
        name: None,
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();

    let recorded = harness::record(&RecordOptions {
        crate_dir: &crate_dir,
        count: 10,
        inputs: None,
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    assert!(recorded.cases > 0, "{recorded:?}");

    // Port `add`, and drop `mul` from `src/port.rs`, then refresh so `mul` is missing in Rust and contributes to `fallback_cases`.
    let port_path = crate_dir.join("src/port.rs");
    let port = std::fs::read_to_string(&port_path).unwrap();
    let ported = port.replacen(
        "unimplemented!(\"port `add` from src/math.ts\")",
        "Ok(a + b)",
        1,
    );
    assert_ne!(ported, port);
    let (port_without_mul, _) = ported
        .split_once("/// Port of `mul`")
        .expect("expected mul in port.rs");
    std::fs::write(&port_path, port_without_mul.trim_end()).unwrap();

    bridge::refresh(&crate_dir).unwrap();

    let out_dir = root.join("custom-report");
    let card_before = card::report(&card::Options {
        crate_dir: &crate_dir,
        out: Some(&out_dir),
        min_ms: 5,
        node_args: &[],
        resolve_from: None,
    })
    .unwrap();
    assert_eq!(card_before.markdown, out_dir.join("REPORT.md"));
    assert_eq!(card_before.svg, out_dir.join("card.svg"));
    assert!(card_before.markdown.is_file());
    assert!(card_before.svg.is_file());
    assert!(card_before.matched > 0);
    assert!(card_before.matched < card_before.cases);
    assert_eq!(
        card_before.fallback_cases,
        card_before.cases - card_before.matched
    );
    assert_eq!(card_before.enabled, Some(false));
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out_dir.join("report.json")).unwrap())
            .unwrap();
    assert_eq!(saved["schema"], card::SCHEMA);
    assert_eq!(saved["matched"], card_before.matched);
    assert_eq!(saved["language_id"], "ts");
    assert_eq!(saved["language"], "TypeScript/JavaScript");
    assert_eq!(
        saved["port"],
        python_anything::state::port_version(&crate_dir.canonicalize().unwrap())
    );

    let md_before = std::fs::read_to_string(&card_before.markdown).unwrap();
    assert!(
        md_before.contains("| Unit | `src/math.ts` (TypeScript/JavaScript) |"),
        "{md_before}"
    );
    assert!(
        md_before.contains(&format!(
            "| Recorded cases matched | {} / {} |",
            card_before.matched, card_before.cases
        )),
        "{md_before}"
    );
    assert!(
        md_before.contains("| Speedup, call included |"),
        "{md_before}"
    );
    assert!(
        md_before.contains("| Fallback to the original |"),
        "{md_before}"
    );
    assert!(md_before.contains("| Switched on | off |"), "{md_before}");
    assert!(md_before.contains("| `add` |"), "{md_before}");
    assert!(
        md_before.contains("### Remaining differences"),
        "{md_before}"
    );
    assert!(
        md_before.contains("`mul: return (no response)`"),
        "{md_before}"
    );
    assert_eq!(card_before.differences.len(), 1);

    let svg = std::fs::read_to_string(&card_before.svg).unwrap();
    assert_valid_svg_xml(&svg);

    // `mul` is not in the Rust module, so a full switch-on would rebind it to nothing: `enable`
    // loads the module first and refuses. `add` alone goes on, and `mul` keeps its original.
    let err = enable::enable(&crate_dir).unwrap_err().to_string();
    assert!(err.contains("does not provide mul"), "{err}");
    enable::enable_only(&crate_dir, Some(&["add".to_string()]), &[]).unwrap();

    let card_after = card::report(&card::Options {
        crate_dir: &crate_dir,
        out: Some(&out_dir),
        min_ms: 5,
        node_args: &[],
        resolve_from: None,
    })
    .unwrap();
    assert_eq!(card_after.enabled, Some(true));
    let md_after = std::fs::read_to_string(&card_after.markdown).unwrap();
    assert!(md_after.contains("| Switched on | on |"), "{md_after}");
}

#[test]
fn report_refuses_a_recording_that_cannot_be_trusted() {
    // A card is a green number for a pull request: it is not written for a recording whose
    // fingerprint file is gone (so nothing says it is still the original's behavior), whose
    // cases were edited, or whose original changed.
    let tmp = TempDir::new("card-untrusted");
    let root = tmp.path();
    write_file(
        &root.join("package.json"),
        "{\"name\":\"card-untrusted\",\"version\":\"1.0.0\"}\n",
    );
    write_file(
        &root.join("src/math.ts"),
        "export function add(a: number, b: number): number { return a + b; }\n",
    );
    let crate_dir = root.join("rust/math");
    bridge::bridge(&bridge::Options {
        root,
        unit: "src/math.ts",
        kind: Some(Kind::Napi),
        out: Some(crate_dir.clone()),
        name: Some("math".into()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    write_file(
        &crate_dir.join("cases.jsonl"),
        "{\"fn\":\"add\",\"args\":[1,2],\"ok\":3}\n",
    );
    let options = || card::Options {
        crate_dir: &crate_dir,
        out: None,
        min_ms: 5,
        node_args: &[],
        resolve_from: None,
    };
    // No recorded-from.json at all.
    let err = card::report(&options()).unwrap_err().to_string();
    assert!(err.contains("cannot be trusted"), "{err}");
    assert!(err.contains("recorded-from.json"), "{err}");
    assert!(!crate_dir.join("report").exists(), "no card was written");
    // The original changed after it was recorded.
    let manifest = bridge::Manifest::load(&crate_dir).unwrap();
    python_anything::recording::save_fingerprint(&crate_dir, &manifest, None).unwrap();
    write_file(
        &root.join("src/math.ts"),
        "export function add(a: number, b: number): number { return a + b + 1; }\n",
    );
    let err = card::report(&options()).unwrap_err().to_string();
    assert!(err.contains("changed since it was recorded"), "{err}");
}

#[test]
fn the_card_says_when_errors_were_compared_by_class_only() {
    // A crate recorded without `--messages` keeps `unchecked_messages > 0`, and `diff`, `gate` and
    // the MCP tool all print the line that says so. The card did not, which read as a stronger
    // claim than the run made (review of #1675).
    let tmp = TempDir::new("card-messages");
    let root = tmp.path();
    write_file(
        &root.join("package.json"),
        "{\"name\":\"card-messages\",\"version\":\"1.0.0\"}\n",
    );
    write_file(
        &root.join("src/parse.ts"),
        "export function parse(s: string): number {\n\
         \x20 const n = Number(s);\n\
         \x20 if (Number.isNaN(n)) { throw new Error(\"not a number: \" + s); }\n\
         \x20 return n;\n\
         }\n",
    );
    let inputs = root.join("inputs.jsonl");
    write_file(&inputs, "{\"fn\":\"parse\",\"args\":[\"abc\"]}\n");

    let crate_dir = root.join("rust/parse");
    bridge::bridge(&bridge::Options {
        root,
        unit: "src/parse.ts",
        kind: Some(Kind::Napi),
        out: Some(crate_dir.clone()),
        name: None,
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    harness::record(&RecordOptions {
        crate_dir: &crate_dir,
        count: 0,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();

    let out = root.join("report");
    card::report(&card::Options {
        crate_dir: &crate_dir,
        out: Some(&out),
        min_ms: 1,
        node_args: &[],
        resolve_from: None,
    })
    .unwrap();
    let markdown = std::fs::read_to_string(out.join("REPORT.md")).unwrap();
    assert!(
        markdown.contains("error messages not compared"),
        "the card has to say the errors were compared by class only:\n{markdown}"
    );
}
