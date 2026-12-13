//! Kotlin's generated artifacts are Java artifacts.
//!
//! A Kotlin top-level function compiles to a static method on `<File>Kt`, and `@JvmStatic`
//! in an `object` compiles to a static method on that class. Java source can call both, so
//! the Java JNI codegen, batch codegen, reflection driver and shadow generation are reused
//! unchanged. Keeping one generator also keeps generated code under the same clippy gate.

pub use crate::codegen_java::{
    DRIVER_JAVA, ERROR_JAVA, JSON_JAVA, WIRE_JAVA, native_class, shadows, targets, typed_rs,
    wire_rs, wrappers,
};

use crate::bridge::{Kind, Manifest};
use crate::lang::java::receiver;
use crate::ts::exports::ExportedFn;
use anyhow::{Result, ensure};

/// Kotlin's wrapper has Java syntax but a distinct loader and runtime identity.
/// The native/JNI templates above, including Java's transport pin, stay intact.
pub const TRANSPORT: &str = "kotlin/pythonanything/KotlinWorker.java";

fn ident(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn py_reason(f: &ExportedFn) -> Option<String> {
    if let Some(reason) = &f.blocker {
        return Some(reason.clone());
    }
    let (owner, name) = receiver(f);
    let [p] = f.params.as_slice() else {
        return Some("Kotlin worker requires one nullable Int parameter".into());
    };
    let prototype = format!("{owner}.{name}(Int? {})", p.name);
    if f.prototype.as_deref() != Some(prototype.as_str())
        || !owner.split('.').all(ident)
        || owner.ends_with("Kt")
        || ["java.", "kotlin.", "pythonanything."]
            .iter()
            .any(|prefix| owner.starts_with(prefix))
        || !ident(&name)
        || name != f.name
        || !ident(&p.name)
        || !ident(&crate::py_worker::py_name(&name))
        || !f.file.ends_with(".kt")
        || !std::path::Path::new(&f.file)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        || p.keyword_only
        || p.optional
        || p.rest
        || p.default.is_some()
        || p.ts_type != "int | undefined"
        || p.native_type.as_deref() != Some("Integer")
        || f.returns != "int | undefined"
        || f.native_return.as_deref() != Some("Integer")
        || !f.type_params.is_empty()
        || f.is_async
        || f.is_generator
        || !f.mutates.is_empty()
    {
        return Some("expected an object @JvmStatic (Int?) -> Int? method".into());
    }
    None
}

pub fn py_check(m: &Manifest) -> Result<()> {
    ensure!(
        m.language == crate::lang::Lang::Kotlin
            && m.kind == Kind::PyWorker
            && m.classes.is_empty()
            && m.batches.is_empty()
            && ident(&crate::py_worker::package(m)),
        "expected a Kotlin worker manifest"
    );
    let [f] = m.exports.as_slice() else {
        anyhow::bail!("Kotlin worker requires exactly one static export");
    };
    ensure!(
        !m.js_only.iter().any(|other| other.name == f.name),
        "ambiguous Kotlin method"
    );
    if let Some(reason) = py_reason(f) {
        anyhow::bail!("unsupported Kotlin method {}: {reason}", f.name);
    }
    Ok(())
}

pub fn wrapper_path(m: &Manifest) -> String {
    if py_check(m).is_err() {
        return "kotlin/Unsupported.java".into();
    }
    format!(
        "kotlin/{}.java",
        receiver(&m.exports[0]).0.replace('.', "/")
    )
}

pub fn py_wrapper(m: &Manifest) -> String {
    if py_check(m).is_err() {
        return "// Unsupported Kotlin worker.\n".into();
    }
    let (owner, name) = receiver(&m.exports[0]);
    let (package, class) = owner
        .rsplit_once('.')
        .map_or((String::new(), owner.as_str()), |(pkg, cls)| {
            (format!("package {pkg};\n\n"), cls)
        });
    format!(
        "{package}public final class {class} {{\n    private {class}() {{}}\n    public static Integer {name}(Integer value) {{\n        return pythonanything.KotlinWorker.call(\"{name}\", value);\n    }}\n}}\n"
    )
}

/// Reuse the JVM transport's frame reader, process, checked IDs and deadlines.
/// Specialize only the boxed call and forbid Java's application-error branch.
pub fn py_transport() -> String {
    let shared = include_str!("py_worker/java_transport.java");
    let (before, tail) = shared
        .split_once("    public static synchronized int call(")
        .expect("JVM call");
    let (_, close) = tail
        .split_once("    public static synchronized void close()")
        .expect("JVM cleanup");
    format!(
        "{before}{}    public static synchronized void close(){close}",
        include_str!("py_worker/kotlin_call.inc")
    )
    .replace("JvmWorker", "KotlinWorker")
}

pub fn py_worker(m: &Manifest) -> String {
    if py_check(m).is_err() {
        return "raise RuntimeError('unsupported Kotlin worker')\n".into();
    }
    let shared = include_str!("py_worker/worker.py");
    let main = &shared[shared.find("def main() -> None:").expect("P4 main")..];
    let (main, _) = main.split_once("\ndef call(").expect("P4 dispatch");
    let name = &m.exports[0].name;
    include_str!("py_worker/kotlin_worker.py")
        .replace("__SHARED_MAIN__", main.trim_end())
        .replace("__PACKAGE__", &crate::py_worker::package(m))
        .replace("__METHOD__", name)
        .replace("__PY_NAME__", &crate::py_worker::py_name(name))
}

/// Validate native owner + @JvmStatic + both boxed descriptors before loading
/// the method. Validate the wire scalar before Java's general numeric conversion.
pub(crate) fn py_driver(m: &Manifest, replay: bool) -> Result<String> {
    py_check(m)?;
    let (owner, name) = receiver(&m.exports[0]);
    let (before, tail) = DRIVER_JAVA
        .split_once("    @SuppressWarnings(\"unchecked\")\n    private static void load(")
        .expect("JVM driver load");
    let (_, after) = tail
        .split_once("    /** {\"ok\": v} |")
        .expect("JVM driver call");
    let load = include_str!("py_worker/kotlin_bind.inc")
        .replace("__OWNER__", &owner)
        .replace("__METHOD__", &name)
        .replace("__REPLAY__", if replay { "true" } else { "false" });
    let mut driver = format!("{before}{load}\n    /** {{\"ok\": v}} |{after}");
    let marker = "Type[] types = m.getGenericParameterTypes();";
    ensure!(driver.contains(marker), "missing JVM argument binding");
    driver = driver.replacen(
        marker,
        &format!(
            "if (!boxedArg(args)) {{ out.put(\"invalid\", true); return out; }}\n        {marker}"
        ),
        1,
    );
    let marker = "Throwable cause = e.getCause();";
    ensure!(driver.contains(marker), "missing JVM exception binding");
    let branch = if replay {
        "out.put(\"failure\", cause instanceof KotlinWorker.Failure failure ? failure.kind : \"bridge\");"
    } else {
        "throw new IllegalStateException(\"unsupported Kotlin source exception\", cause);"
    };
    if replay {
        driver = driver.replacen(marker, &format!("{marker}\n            {branch}"), 1);
    } else {
        // Don't allow an application error to become an expected success or
        // exception. This Kotlin slice has no supported throwing result.
        let (start, rest) = driver.split_once(marker).expect("JVM exception");
        let (_, end) = rest
            .split_once("} catch (ReflectiveOperationException e) {")
            .expect("JVM reflection");
        driver = format!(
            "{start}{marker}\n            {branch}\n        }} catch (ReflectiveOperationException e) {{{end}"
        );
    }
    Ok(driver)
}
