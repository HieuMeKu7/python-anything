//! Source languages. TypeScript/JavaScript lives in `crate::ts`; the others are plugins that
//! produce the same workspace, facts and exports, with types mapped into the TS-like type
//! dialect the planner, generators and port stubs use (`string`, `number`, `int`, `T[]`, ...).

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
pub(super) struct TypeAlias {
    pub name: String,
    pub target: String,
    pub generic: bool,
}

#[derive(Debug)]
pub(super) struct ResolvedAlias {
    pub text: String,
    pub expansions: Vec<(String, String)>,
}

const MAX_ALIAS_DEPTH: usize = 64;
const MAX_EXPANDED_TYPE_LEN: usize = 16 * 1024;

pub(crate) fn strip_outer_parens(text: &str) -> Option<&str> {
    let text = text.trim();
    let inner = text.strip_prefix('(')?.strip_suffix(')')?;
    let mut depth = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 && index + ch.len_utf8() != text.len() {
                    return None;
                }
            }
            _ => {}
        }
    }
    (depth == 0).then_some(inner)
}

/// Expands same-file type aliases wherever their names occur in a type.
pub(super) fn resolve_type_aliases(
    ty: &str,
    aliases: &[TypeAlias],
) -> Result<ResolvedAlias, String> {
    resolve_type_aliases_at_use(ty, aliases, aliases)
}

/// Expands aliases visible where `ty` is written, then expands their targets in the file scope
/// where the aliases were declared.
pub(super) fn resolve_type_aliases_at_use(
    ty: &str,
    visible_aliases: &[TypeAlias],
    file_aliases: &[TypeAlias],
) -> Result<ResolvedAlias, String> {
    fn expand(
        ty: &str,
        visible_aliases: &[TypeAlias],
        file_aliases: &[TypeAlias],
        stack: &mut Vec<String>,
        memo: &mut HashMap<String, String>,
        expansions: &mut Vec<(String, String)>,
    ) -> Result<String, String> {
        let mut out = String::with_capacity(ty.len());
        let mut chars = ty.char_indices().peekable();
        while let Some((start, ch)) = chars.next() {
            if !(ch.is_alphabetic() || ch == '_') {
                out.push(ch);
                continue;
            }
            let mut end = start + ch.len_utf8();
            while let Some(&(at, next)) = chars.peek() {
                if !(next.is_alphanumeric() || next == '_') {
                    break;
                }
                chars.next();
                end = at + next.len_utf8();
            }
            let word = &ty[start..end];
            if ty[..start].ends_with('.') {
                out.push_str(word);
                continue;
            }
            let Some(alias) = visible_aliases.iter().find(|alias| alias.name == word) else {
                out.push_str(word);
                continue;
            };
            if alias.generic {
                return Err(format!(
                    "generic type alias `{}` is not supported",
                    alias.name
                ));
            }
            if let Some(first) = stack.iter().position(|name| name == &alias.name) {
                let mut cycle = stack[first..].to_vec();
                cycle.push(alias.name.clone());
                return Err(format!("type alias cycle: {}", cycle.join(" -> ")));
            }
            if stack.len() >= MAX_ALIAS_DEPTH {
                return Err(format!(
                    "type alias expansion exceeds the maximum depth of {MAX_ALIAS_DEPTH}"
                ));
            }
            let expansion_index = expansions
                .iter()
                .position(|(name, _)| name == &alias.name)
                .unwrap_or_else(|| {
                    expansions.push((alias.name.clone(), String::new()));
                    expansions.len() - 1
                });
            let target = if let Some(target) = memo.get(&alias.name) {
                target.clone()
            } else {
                stack.push(alias.name.clone());
                let target = expand(
                    &alias.target,
                    file_aliases,
                    file_aliases,
                    stack,
                    memo,
                    expansions,
                )?;
                stack.pop();
                memo.insert(alias.name.clone(), target.clone());
                target
            };
            expansions[expansion_index].1.clone_from(&target);
            let next = ty[end..].chars().next();
            let parenthesize = target.contains("->")
                || (target.trim_end().ends_with('?') && matches!(next, Some('?' | '!')));
            if parenthesize {
                out.push('(');
            }
            out.push_str(&target);
            if parenthesize {
                out.push(')');
            }
            if out.len() > MAX_EXPANDED_TYPE_LEN {
                return Err(format!(
                    "type alias expansion exceeds the maximum length of {MAX_EXPANDED_TYPE_LEN} bytes"
                ));
            }
        }
        Ok(out)
    }

    let mut expansions = Vec::new();
    let text = expand(
        ty,
        visible_aliases,
        file_aliases,
        &mut Vec::new(),
        &mut HashMap::new(),
        &mut expansions,
    )?;
    Ok(ResolvedAlias { text, expansions })
}

pub(super) fn alias_mapping_reason(
    resolved: &ResolvedAlias,
    reason: String,
    mut mapping_reason: impl FnMut(&str) -> Option<String>,
) -> String {
    let failed = resolved
        .expansions
        .iter()
        .rev()
        .find_map(|(name, target)| mapping_reason(target).map(|why| (name, target, why)));
    failed.map_or(reason, |(name, target, why)| {
        format!("type alias `{name}` resolves to `{target}`: {why}")
    })
}

#[cfg(test)]
mod alias_tests {
    use super::*;

    fn alias(name: &str, target: &str) -> TypeAlias {
        TypeAlias {
            name: name.into(),
            target: target.into(),
            generic: false,
        }
    }

    #[test]
    fn aliases_leave_qualified_names_alone_and_preserve_postfix_binding() {
        let aliases = [
            alias("Data", "[UInt8]"),
            alias("Row", "[]int"),
            alias("Fn", "(Int) -> Int"),
            alias("O", "Int?"),
        ];
        assert_eq!(
            resolve_type_aliases("Foundation.Data", &aliases)
                .unwrap()
                .text,
            "Foundation.Data"
        );
        assert_eq!(
            resolve_type_aliases("other.Row", &aliases).unwrap().text,
            "other.Row"
        );
        assert_eq!(
            resolve_type_aliases("Fn?", &aliases).unwrap().text,
            "((Int) -> Int)?"
        );
        assert_eq!(
            resolve_type_aliases("O?", &aliases).unwrap().text,
            "(Int?)?"
        );
    }

    #[test]
    fn alias_expansion_has_a_bounded_output() {
        let mut aliases = vec![alias("A0", "Int")];
        for i in 1..20 {
            aliases.push(alias(
                &format!("A{i}"),
                &format!("(A{}, A{})", i - 1, i - 1),
            ));
        }
        assert_eq!(
            resolve_type_aliases("A19", &aliases).unwrap_err(),
            "type alias expansion exceeds the maximum length of 16384 bytes"
        );
    }

    #[test]
    fn mapping_reason_names_the_alias_whose_target_is_refused() {
        let resolved = resolve_type_aliases(
            "map[Key]Bad",
            &[alias("Key", "string"), alias("Bad", "chan int")],
        )
        .unwrap();
        let reason = alias_mapping_reason(&resolved, "takes or returns a channel".into(), |ty| {
            ty.contains("chan")
                .then(|| "takes or returns a channel".to_string())
        });
        assert_eq!(
            reason,
            "type alias `Bad` resolves to `chan int`: takes or returns a channel"
        );
    }

    #[test]
    fn mapping_reason_stays_plain_when_no_alias_target_is_refused() {
        let resolved = resolve_type_aliases("Set<Row>", &[alias("Row", "[Int]")]).unwrap();
        let reason = alias_mapping_reason(
            &resolved,
            "uses `Set`, an unordered collection".into(),
            |ty| ty.starts_with("Set<").then(|| "refused set".to_string()),
        );
        assert_eq!(reason, "uses `Set`, an unordered collection");
    }
}

pub mod c;
pub mod csharp;
pub mod effects;
pub mod go;
pub mod java;
pub mod kotlin;
pub mod php;
pub mod powershell;
pub mod python;
pub mod ruby;
pub mod swift;
pub mod syntax;

/// Why an export of an overloaded name stays in the original: the bindings name each export by
/// its name alone, so one name cannot carry several signatures.
pub const OVERLOADED: &str = "overloaded: one name, several signatures";

/// `text` without a leading byte-order mark. Windows editors save manifests with one and
/// `npm` accepts it, but `serde_json` does not, so a manifest read for its JSON goes through here.
pub fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Why an export that takes or returns an object of a class stays in the original.
pub fn uses_class(class: &str) -> String {
    format!("uses the class `{class}`")
}

/// Whether `reason` is [`uses_class`]: the export hands over an object, and state the original
/// owns with it.
pub fn is_uses_class(reason: &str) -> bool {
    reason.starts_with("uses the class `")
}

/// Why an export that reads state the running app owns stays in the original, `what` naming that
/// state: a singleton's accessor, a static field.
pub fn reads_app_state(what: &str) -> String {
    format!("reads app state ({what})")
}

/// Whether `reason` says the export depends on state the original owns: an object of a class,
/// app state, the clock or the default locale.
pub fn holds_state(reason: &str) -> bool {
    is_uses_class(reason)
        || [
            "reads app state (",
            "reads the clock (",
            "reads the default locale (",
        ]
        .iter()
        .any(|p| reason.starts_with(p))
}

/// Whether `reason` keeps an export for something it reads that a caller could pass in instead
/// (the environment, the clock or randomness, state outside its arguments), not for its shape.
pub fn reads_outside_input(reason: &str) -> bool {
    holds_state(reason)
        || [
            "reads ",
            "takes nothing and reads ",
            "uses state outside its arguments (",
        ]
        .iter()
        .any(|p| reason.starts_with(p))
}

/// Whether `call`, as a plugin names it in `ExportedFn::calls`, reaches a singleton through a
/// static accessor: `LocaleManager.instance`, `AppService.getInstance`, a bare `getInstance`.
pub fn is_singleton_call(call: &str) -> bool {
    let (owner, name) = call.rsplit_once('.').unwrap_or(("", call));
    let accessor = matches!(name, "instance" | "getInstance");
    let class = owner
        .rsplit('.')
        .next()
        .and_then(|o| o.chars().next())
        .is_some_and(char::is_uppercase);
    accessor && (class || (owner.is_empty() && name == "getInstance"))
}

fn ends_with_call(call: &str, name: &str) -> bool {
    call == name
        || call
            .strip_suffix(name)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

/// Why a Java or Kotlin export that reads the clock stays in the original.
pub fn reads_clock(calls: &[String]) -> Option<String> {
    const CLOCK: [&str; 18] = [
        "System.currentTimeMillis",
        "System.nanoTime",
        "measureTimeMillis",
        "measureNanoTime",
        "TimeSource.Monotonic.markNow",
        "Instant.now",
        "LocalDate.now",
        "LocalTime.now",
        "LocalDateTime.now",
        "ZonedDateTime.now",
        "OffsetDateTime.now",
        "OffsetTime.now",
        "Year.now",
        "YearMonth.now",
        "MonthDay.now",
        "Clock.systemUTC",
        "Clock.systemDefaultZone",
        "Clock.system",
    ];
    calls
        .iter()
        .find(|call| CLOCK.iter().any(|name| ends_with_call(call, name)))
        .map(|call| format!("reads the clock (`{call}`)"))
}

/// The JVM calls that read the machine's default locale, time zone or charset.
const DEFAULT_LOCALE: [&str; 4] = [
    "Locale.getDefault",
    "TimeZone.getDefault",
    "ZoneId.systemDefault",
    "Charset.defaultCharset",
];

/// Why a Java or Kotlin export that reads the machine's default locale, time zone or charset
/// stays in the original: case folding, number formatting and the first day of the week follow
/// the machine the port runs on, not the one the original ran on. `calls` are named as in
/// `ExportedFn::calls`, so `java.util.Locale.getDefault` matches too.
pub fn reads_default_locale(calls: &[String]) -> Option<String> {
    calls
        .iter()
        .find(|call| DEFAULT_LOCALE.iter().any(|name| ends_with_call(call, name)))
        .map(|call| format!("reads the default locale (`{call}`)"))
}

/// Why a function that calls a singleton's static accessor stays in the original.
pub fn reads_singleton(calls: &[String]) -> Option<String> {
    calls
        .iter()
        .find(|call| is_singleton_call(call))
        .map(|call| reads_app_state(&format!("`{call}`")))
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, clap::ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ts,
    Python,
    C,
    Go,
    Ruby,
    Java,
    Kotlin,
    Php,
    Csharp,
    Powershell,
    Swift,
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ts => "TypeScript/JavaScript",
            Self::Python => "Python",
            Self::C => "C",
            Self::Go => "Go",
            Self::Ruby => "Ruby",
            Self::Java => "Java",
            Self::Kotlin => "Kotlin",
            Self::Php => "PHP",
            Self::Csharp => "C#",
            Self::Powershell => "PowerShell",
            Self::Swift => "Swift",
        }
    }

    /// Where third-party dependencies come from in this language: used when a dependency
    /// is not in the crate table, so a Python stdlib omission is not reported as `npm`.
    pub fn registry(self) -> &'static str {
        match self {
            Self::Ts => "npm",
            Self::Python => "PyPI",
            Self::C => "system libraries",
            Self::Go => "Go modules",
            Self::Ruby => "gems",
            Self::Java => "Maven",
            Self::Kotlin => "Maven",
            Self::Php => "Composer",
            Self::Csharp => "NuGet",
            Self::Powershell => "the PowerShell Gallery",
            Self::Swift => "Swift packages",
        }
    }

    /// The language of a repository: from its manifest files, else its most common source files.
    pub fn detect(root: &Path) -> Self {
        Self::detect_optional(root).unwrap_or(Self::Ts)
    }

    /// The language a workload command runs, from its program (`python3.12 app.py`, `npx tsx`,
    /// `./gradlew run`); `None` for a program that names no language (`sh`, `make`).
    pub fn of_workload(command: &[String]) -> Option<Self> {
        let program = command.first()?;
        let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
        let lower = name.to_ascii_lowercase();
        let name = [".exe", ".cmd", ".bat"]
            .iter()
            .find_map(|ext| lower.strip_suffix(ext))
            .unwrap_or(&lower);
        let versioned_python = name
            .strip_prefix("python")
            .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'));
        Some(match name {
            _ if versioned_python => Self::Python,
            "uv" | "pytest" | "poetry" => Self::Python,
            "node" | "npx" | "npm" | "pnpm" | "yarn" | "tsx" | "ts-node" | "bun" | "deno" => {
                Self::Ts
            }
            "go" => Self::Go,
            "java" | "mvn" | "gradle" | "gradlew" => Self::Java,
            "ruby" | "bundle" | "rake" => Self::Ruby,
            "php" => Self::Php,
            "dotnet" => Self::Csharp,
            "pwsh" => Self::Powershell,
            "swift" => Self::Swift,
            "kotlin" => Self::Kotlin,
            _ => return None,
        })
    }

    /// The language of a workload in `root`: from the program it runs, else the repository's. A
    /// JVM build tool runs Kotlin as well as Java, so a Kotlin module stays Kotlin.
    pub fn for_workload(root: &Path, command: &[String]) -> Self {
        match Self::of_workload(command) {
            Some(Self::Java) if Self::detect_optional(root) == Some(Self::Kotlin) => Self::Kotlin,
            Some(lang) => lang,
            None => Self::detect(root),
        }
    }

    /// Like `detect`, but returns `None` when there are no manifest files and no source files
    /// of any supported language.
    pub fn detect_optional(root: &Path) -> Option<Self> {
        let has = |name: &str| root.join(name).exists();
        if has("go.mod") {
            return Some(Self::Go);
        }
        if has("pom.xml") || has("build.gradle") || has("build.gradle.kts") {
            // A Gradle Kotlin DSL module can hold Kotlin, Java or both. Kotlin owns only a
            // module with Kotlin sources and no Java sources; mixed modules stay Java in
            // phase 1. `pom.xml` modules are Java unless `--lang kotlin` overrides.
            if !has("pom.xml") && (has("build.gradle.kts") || has("build.gradle")) {
                let mut kt = 0usize;
                let mut java = 0usize;
                let module = root.to_path_buf();
                for entry in crate::walk::filtered(root, move |e| {
                    if !e.file_type().is_some_and(|kind| kind.is_dir()) {
                        return true;
                    }
                    let name = e.file_name().to_string_lossy();
                    if ![
                        "build",
                        ".gradle",
                        ".kotlin",
                        "out",
                        "node_modules",
                        "target",
                    ]
                    .contains(&name.as_ref())
                    {
                        return true;
                    }
                    // `src/main/java/com/acme/build/` is a package, not build output.
                    e.path()
                        .strip_prefix(&module)
                        .unwrap_or(e.path())
                        .components()
                        .any(|c| c.as_os_str() == std::ffi::OsStr::new("src"))
                })
                .hidden(true)
                .require_git(false)
                .build()
                .flatten()
                {
                    if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                        continue;
                    }
                    match entry.path().extension().and_then(|e| e.to_str()) {
                        // `kts` is the Gradle Kotlin DSL build script, not Kotlin source.
                        Some("kt") => kt += 1,
                        Some("java") => java += 1,
                        _ => {}
                    }
                }
                if kt > 0 && java == 0 {
                    return Some(Self::Kotlin);
                }
            }
            return Some(Self::Java);
        }
        let dotnet = std::fs::read_dir(root).is_ok_and(|entries| {
            entries.flatten().any(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.ends_with(".csproj") || name.ends_with(".sln") || name.ends_with(".slnx")
            })
        });
        if dotnet || has("Directory.Build.props") {
            return Some(Self::Csharp);
        }
        if has("pyproject.toml") || has("setup.py") || has("setup.cfg") {
            return Some(Self::Python);
        }
        if has("Gemfile") {
            return Some(Self::Ruby);
        }
        if has("composer.json") {
            return Some(Self::Php);
        }
        if has("package.json") {
            return Some(Self::Ts);
        }
        if has("Package.swift") {
            return Some(Self::Swift);
        }
        let mut counts = [0usize; Self::ALL.len()];
        for entry in crate::walk::builder(root)
            .hidden(true)
            .require_git(false)
            .build()
            .flatten()
        {
            let ext = entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                continue;
            }
            if let Some(i) = Self::ALL.iter().position(|l| l.extensions().contains(&ext)) {
                counts[i] += 1;
            }
        }
        if counts.iter().all(|&c| c == 0) {
            return None;
        }
        let best = (0..Self::ALL.len())
            .max_by_key(|&i| (counts[i], std::cmp::Reverse(i)))
            .unwrap_or(0);
        Some(Self::ALL[best])
    }

    pub const ALL: [Self; 11] = [
        Self::Ts,
        Self::Python,
        Self::C,
        Self::Go,
        Self::Ruby,
        Self::Java,
        Self::Kotlin,
        Self::Php,
        Self::Csharp,
        Self::Powershell,
        Self::Swift,
    ];

    /// Starts of a line that is a comment, not code, for counting lines of code. `* ` and `*/`
    /// rather than `*`, so a C or Go line that starts with a dereference stays code.
    pub fn comment_prefixes(self) -> &'static [&'static str] {
        match self {
            Lang::Python => &["#"],
            Lang::Ruby => &["#", "=begin"],
            Lang::Php => &["//", "#", "/*", "* ", "*/"],
            Lang::Powershell => &["#", "<#"],
            _ => &["//", "/*", "* ", "*/"],
        }
    }

    /// File extensions of the language's source files.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Ts => &[
                "ts", "mts", "cts", "js", "mjs", "cjs", "tsx", "jsx", "vue", "svelte", "astro",
            ],
            Self::Python => &["py"],
            Self::C => &["c", "h"],
            Self::Go => &["go"],
            Self::Ruby => &["rb"],
            Self::Java => &["java"],
            Self::Kotlin => &["kt"],
            Self::Php => &["php"],
            Self::Csharp => &["cs"],
            Self::Powershell => &["ps1", "psm1"],
            Self::Swift => &["swift"],
        }
    }
}

/// Where an import points, for languages other than TS.
pub enum Resolution {
    File(usize),
    External(String),
    Stdlib,
    Unresolved,
}

pub fn discover(lang: Lang, root: &Path) -> anyhow::Result<crate::ts::discover::Workspace> {
    match lang {
        Lang::Python => python::discover(root),
        Lang::C => c::discover(root),
        Lang::Go => go::discover(root),
        Lang::Ruby => ruby::discover(root),
        Lang::Java => java::discover(root),
        Lang::Kotlin => kotlin::discover(root),
        Lang::Php => php::discover(root),
        Lang::Csharp => csharp::discover(root),
        Lang::Powershell => powershell::discover(root),
        Lang::Swift => swift::discover(root),
        _ => anyhow::bail!("{} is not supported yet", lang.name()),
    }
}

/// Whether `lang`'s discovery skips the folder `dir` of the repository `root` (a path relative to
/// the root, with `/`) because of its name. TypeScript's answer is discovery's own
/// (`ts::discover::skips`), which also looks at where the folder sits: a build-output name is
/// skipped only at the root or beside a `package.json`.
pub fn skips_dir(lang: Lang, root: &Path, dir: &str) -> bool {
    let (parent, name) = dir.rsplit_once('/').unwrap_or(("", dir));
    let named: &[&str] = match lang {
        Lang::Ts => {
            let parent = if parent.is_empty() {
                root.to_path_buf()
            } else {
                root.join(parent)
            };
            return crate::ts::discover::skips(root, Some(&parent), name);
        }
        Lang::Python => python::SKIP_DIRS,
        Lang::C => c::SKIP_DIRS,
        Lang::Go => go::SKIP_DIRS,
        Lang::Ruby => ruby::SKIP_DIRS,
        Lang::Java => java::SKIP_DIRS,
        Lang::Kotlin => kotlin::SKIP_DIRS,
        Lang::Php => php::SKIP_DIRS,
        Lang::Csharp => csharp::SKIP_DIRS,
        Lang::Powershell => powershell::SKIP_DIRS,
        Lang::Swift => swift::SKIP_DIRS,
    };
    named.contains(&name)
}

pub fn scan(lang: Lang, _path: &str, text: &str) -> crate::ts::scan::FileFacts {
    let mut facts = scan_syntax(lang, text);
    effects::scan_risks(lang, text, &mut facts);
    facts
}

pub(crate) fn scan_syntax(lang: Lang, text: &str) -> crate::ts::scan::FileFacts {
    match lang {
        Lang::Python => python::scan(text),
        Lang::C => c::scan(text),
        Lang::Go => go::scan(text),
        Lang::Ruby => ruby::scan(text),
        Lang::Java => java::scan(text),
        Lang::Kotlin => kotlin::scan(text),
        Lang::Php => php::scan(text),
        Lang::Csharp => csharp::scan(text),
        Lang::Powershell => powershell::scan(text),
        Lang::Swift => swift::scan(text),
        _ => crate::ts::scan::FileFacts::default(),
    }
}

pub fn resolve(
    lang: Lang,
    from: &str,
    spec: &str,
    index: &std::collections::HashMap<&str, usize>,
    ws: &crate::ts::discover::Workspace,
) -> Resolution {
    resolve_cached(lang, from, spec, index, ws, &ResolveCache::default())
}

/// Lookup tables for [`resolve_cached`] that a run builds once, on first use by the language
/// that needs them, instead of once per import.
#[derive(Default)]
pub struct ResolveCache<'a> {
    python: std::cell::OnceCell<python::PathIndex<'a>>,
    java: std::cell::OnceCell<java::DirIndex<'a>>,
    csharp: std::cell::OnceCell<csharp::FolderIndex<'a>>,
}

/// [`resolve`] sharing the tables of `cache` with every other call that uses it. Keep one cache
/// per run over one `index` and `ws`: it does not notice either changing.
pub fn resolve_cached<'a>(
    lang: Lang,
    from: &str,
    spec: &str,
    index: &std::collections::HashMap<&'a str, usize>,
    ws: &'a crate::ts::discover::Workspace,
    cache: &ResolveCache<'a>,
) -> Resolution {
    match lang {
        Lang::Python => match python::resolve_with(
            from,
            spec,
            index,
            cache
                .python
                .get_or_init(|| python::PathIndex::new(index, ws)),
        ) {
            python::Resolution::File(i) => Resolution::File(i),
            python::Resolution::External(n) => Resolution::External(n),
            python::Resolution::Stdlib => Resolution::Stdlib,
            python::Resolution::Unresolved => Resolution::Unresolved,
        },
        Lang::C => c::resolve(from, spec, index),
        Lang::Go => go::resolve(spec, index, ws),
        Lang::Ruby => ruby::resolve(from, spec, index, ws),
        Lang::Java => java::resolve(
            spec,
            index,
            ws,
            cache.java.get_or_init(|| java::DirIndex::new(index)),
        ),
        Lang::Kotlin => kotlin::resolve(
            spec,
            index,
            ws,
            cache.java.get_or_init(|| java::DirIndex::new(index)),
        ),
        Lang::Php => php::resolve(from, spec, index, ws),
        Lang::Csharp => csharp::resolve(
            spec,
            ws,
            cache.csharp.get_or_init(|| csharp::FolderIndex::new(index)),
        ),
        Lang::Powershell => powershell::resolve(from, spec, index, ws),
        Lang::Swift => swift::resolve(spec, index, ws),
        _ => Resolution::Unresolved,
    }
}

pub fn exports(
    lang: Lang,
    path: &str,
    text: &str,
) -> (
    Vec<crate::ts::exports::ExportedFn>,
    Vec<crate::ts::exports::ExportedClass>,
) {
    match lang {
        Lang::Python => python::exports(path, text),
        Lang::C => (c::exports(path, text), Vec::new()),
        Lang::Go => (go::exports(path, text), Vec::new()),
        Lang::Ruby => (ruby::exports(path, text), Vec::new()),
        Lang::Java => (java::exports(path, text), Vec::new()),
        Lang::Kotlin => (kotlin::exports(path, text), Vec::new()),
        Lang::Php => (php::exports(path, text), Vec::new()),
        Lang::Csharp => (csharp::exports(path, text), Vec::new()),
        Lang::Powershell => (powershell::exports(path, text), Vec::new()),
        Lang::Swift => (swift::exports(path, text), Vec::new()),
        _ => (Vec::new(), Vec::new()),
    }
}

/// Dependency tables of the languages without their own module entry yet.
pub fn lookup(lang: Lang, name: &str) -> Option<crate::ts::deps::CrateMatch> {
    match lang {
        Lang::C => c::lookup(name),
        Lang::Go => go::lookup(name),
        Lang::Ruby => ruby::lookup(name),
        Lang::Java => java::lookup(name),
        Lang::Kotlin => kotlin::lookup(name),
        Lang::Php => php::lookup(name),
        Lang::Csharp => csharp::lookup(name),
        Lang::Powershell => powershell::lookup(name),
        Lang::Swift => swift::lookup(name),
        _ => None,
    }
}

fn strip_digit_underscores(s: &str, is_digit: fn(u8) -> bool) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'_' {
            let prev = i.checked_sub(1).and_then(|j| bytes.get(j)).copied();
            let next = bytes.get(i + 1).copied();
            if !prev.is_some_and(is_digit) || !next.is_some_and(is_digit) {
                return None;
            }
        } else {
            out.push(b as char);
        }
    }
    Some(out)
}

fn parse_radix_int(sign: &str, digits: &str, base: u32, is_digit: fn(u8) -> bool) -> Option<i64> {
    let cleaned = strip_digit_underscores(digits, is_digit)?;
    i64::from_str_radix(&format!("{sign}{cleaned}"), base).ok()
}

/// Parses an integer literal written with optional leading `-`/`+`, `_` digit separators, and
/// `0x`/`0b`/`0o` radix prefixes.
pub(crate) fn parse_int_literal(value: &str) -> Option<i64> {
    let v = value.trim();
    let (sign, rest) = if let Some(rest) = v.strip_prefix('-') {
        ("-", rest)
    } else if let Some(rest) = v.strip_prefix('+') {
        ("", rest)
    } else {
        ("", v)
    };
    if let Some(d) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        return parse_radix_int(sign, d, 16, |b| b.is_ascii_hexdigit());
    }
    if let Some(d) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
        return parse_radix_int(sign, d, 2, |b| matches!(b, b'0' | b'1'));
    }
    if let Some(d) = rest.strip_prefix("0o").or_else(|| rest.strip_prefix("0O")) {
        return parse_radix_int(sign, d, 8, |b| matches!(b, b'0'..=b'7'));
    }
    let cleaned = strip_digit_underscores(rest, |b| b.is_ascii_digit())?;
    format!("{sign}{cleaned}").parse::<i64>().ok()
}

/// The dialect type (`"int"` or `"number"`) of a Ruby or PHP numeric literal default, allowing
/// `_` digit separators and `0x`/`0b`/`0o` prefixes with an optional leading `-` or `+`.
pub(crate) fn numeric_literal_type(value: &str) -> Option<&'static str> {
    if parse_int_literal(value).is_some() {
        return Some("int");
    }
    let v = value.trim();
    let (sign, rest) = if let Some(rest) = v.strip_prefix('-') {
        ("-", rest)
    } else if let Some(rest) = v.strip_prefix('+') {
        ("", rest)
    } else {
        ("", v)
    };
    if rest.starts_with("0x")
        || rest.starts_with("0X")
        || rest.starts_with("0b")
        || rest.starts_with("0B")
        || rest.starts_with("0o")
        || rest.starts_with("0O")
    {
        return None;
    }
    let cleaned = strip_digit_underscores(rest, |b| b.is_ascii_digit())?;
    let signed = format!("{sign}{cleaned}");
    (cleaned.bytes().any(|b| b.is_ascii_digit()) && signed.parse::<f64>().is_ok())
        .then_some("number")
}

#[cfg(test)]
mod tests {
    use super::Lang;
    use std::path::PathBuf;

    fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "python-anything-detect-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        dir
    }

    #[test]
    fn kotlin_dsl_with_only_kotlin_sources_is_kotlin() {
        let dir = project(
            "kotlin-only",
            &[
                ("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
                ("src/main/kotlin/com/example/A.kt", "package com.example\n"),
            ],
        );
        assert_eq!(Lang::detect(&dir), Lang::Kotlin);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_mixed_module_stays_java() {
        let dir = project(
            "mixed",
            &[
                ("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
                ("src/main/kotlin/A.kt", "package a\n"),
                ("src/main/java/B.java", "package a;\n"),
            ],
        );
        assert_eq!(Lang::detect(&dir), Lang::Java);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_build_script_alone_does_not_make_a_kotlin_project() {
        let dir = project("script-only", &[("build.gradle.kts", "plugins { java }\n")]);
        assert_eq!(Lang::detect(&dir), Lang::Java);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn maven_with_kotlin_sources_stays_java_until_overridden() {
        let dir = project(
            "maven-kotlin",
            &[
                ("pom.xml", "<project/>\n"),
                ("src/main/kotlin/A.kt", "package a\n"),
            ],
        );
        assert_eq!(Lang::detect(&dir), Lang::Java);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_workload_is_the_language_of_the_program_it_runs() {
        let of = |command: &[&str]| {
            Lang::of_workload(&command.iter().map(|w| w.to_string()).collect::<Vec<_>>())
        };
        for (command, lang) in [
            (&["python3", "app.py"][..], Lang::Python),
            (&["python3.12", "app.py"], Lang::Python),
            (&["/usr/bin/python", "app.py"], Lang::Python),
            (&["uv", "run", "app.py"], Lang::Python),
            (&["pytest", "-q"], Lang::Python),
            (&["poetry", "run", "bench"], Lang::Python),
            (&["node", "bench.mjs"], Lang::Ts),
            (&["npx", "tsx", "bench.ts"], Lang::Ts),
            (&["pnpm", "bench"], Lang::Ts),
            (&["bun", "bench.ts"], Lang::Ts),
            (&["go", "run", "."], Lang::Go),
            (&["./gradlew", "run"], Lang::Java),
            (&["mvn", "exec:java"], Lang::Java),
            (&["bundle", "exec", "rake"], Lang::Ruby),
            (&["php", "bench.php"], Lang::Php),
            (&["dotnet", "run"], Lang::Csharp),
            (&["pwsh", "bench.ps1"], Lang::Powershell),
            (&["swift", "run"], Lang::Swift),
            (&["kotlin", "Bench.jar"], Lang::Kotlin),
            (&["C:\\Python312\\python.exe", "app.py"], Lang::Python),
        ] {
            assert_eq!(of(command), Some(lang), "{command:?}");
        }
        for command in [
            &["sh", "bench.sh"][..],
            &["make", "bench"],
            &["pythonista"],
            &[],
        ] {
            assert_eq!(of(command), None, "{command:?}");
        }
    }

    #[test]
    fn a_python_workload_in_a_folder_with_a_package_json_is_python() {
        let dir = project(
            "mixed-workload",
            &[
                (
                    "package.json",
                    "{\"devDependencies\": {\"prettier\": \"^3\"}}\n",
                ),
                ("scripts/lint.js", "module.exports = 1\n"),
                ("app.py", "print(1)\n"),
            ],
        );
        assert_eq!(Lang::detect(&dir), Lang::Ts);
        let command = ["python3".to_string(), "app.py".to_string()];
        assert_eq!(Lang::for_workload(&dir, &command), Lang::Python);
        assert_eq!(Lang::for_workload(&dir, &["make".to_string()]), Lang::Ts);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_jvm_build_tool_in_a_kotlin_module_runs_kotlin() {
        let dir = project(
            "kotlin-workload",
            &[
                ("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
                ("src/main/kotlin/A.kt", "package a\n"),
            ],
        );
        let gradle = ["./gradlew".to_string(), "run".to_string()];
        assert_eq!(Lang::for_workload(&dir, &gradle), Lang::Kotlin);
        let _ = std::fs::remove_dir_all(dir);
    }
}
