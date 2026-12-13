//! The PowerShell side of the JSON dispatcher: a wrapper script with the original functions,
//! each calling `python_anything_call` through P/Invoke methods that Reflection.Emit declares when
//! the wrapper loads (no C# compiler, no `Add-Type`), and the driver `record`, `diff` and `bench`
//! run in `pwsh`.

use std::fmt::Write as _;

use crate::bridge::Manifest;

/// Encodes and decodes values as the other bridges do (`$num` markers for NaN, the infinities
/// and -0), and makes one call into a library. Kept in one script variable so that a module that
/// exports every function does not export these too.
const CODEC_PS1: &str = r#"if ($null -eq $script:PythonAnythingCodec) {
    $script:PythonAnythingCodec = @{}
    $script:PythonAnythingCodec.Options = [System.Text.Json.JsonSerializerOptions]::new()
    $script:PythonAnythingCodec.Options.Encoder = [System.Text.Encodings.Web.JavaScriptEncoder]::UnsafeRelaxedJsonEscaping
    $script:PythonAnythingCodec.Integers = [System.Collections.Generic.HashSet[type]]::new([type[]]@(
        [int], [long], [int16], [byte], [sbyte], [uint16], [uint32], [uint64], [System.Numerics.BigInteger]))
    $script:PythonAnythingCodec.Escaped = '["\\\p{Cc}\p{Cs}]'
    $script:PythonAnythingCodec.Scalar = [regex]'^\{"ok":(?:(true|false|null)|(-?\d{1,18})|(-?\d+(?:\.\d+(?:[eE][-+]?\d+)?|[eE][-+]?\d+))|"([^"\\\p{Cc}]*)")\}$'
    $script:PythonAnythingCodec.String = {
        param([string]$Text)
        [System.Text.Json.JsonSerializer]::Serialize($Text, [string], $script:PythonAnythingCodec.Options)
    }
    $script:PythonAnythingCodec.Write = {
        param($Value, [System.Text.StringBuilder]$Out)
        $codec = $script:PythonAnythingCodec
        if ($null -eq $Value) {
            [void]$Out.Append('null')
            return
        }
        if ($Value -is [System.Management.Automation.PSObject]) { $b = $Value.psobject.BaseObject } else { $b = $Value }
        if ($b -is [string]) {
            if ($b -cmatch $codec.Escaped) {
                [void]$Out.Append([System.Text.Json.JsonSerializer]::Serialize($b, [string], $codec.Options))
            } else {
                [void]$Out.Append('"').Append($b).Append('"')
            }
        } elseif ($codec.Integers.Contains($b.GetType())) {
            [void]$Out.Append($b.ToString([cultureinfo]::InvariantCulture))
        } elseif ($b -is [char]) {
            [void]$Out.Append((& $codec.String ([string]$b)))
        } elseif ($b -is [bool]) {
            [void]$Out.Append($(if ($b) { 'true' } else { 'false' }))
        } elseif ($b -is [System.Management.Automation.SwitchParameter]) {
            [void]$Out.Append($(if ($b.IsPresent) { 'true' } else { 'false' }))
        } elseif ($b -is [double] -or $b -is [float]) {
            $d = [double]$b
            if ([double]::IsNaN($d)) {
                [void]$Out.Append('{"$num":"NaN"}')
            } elseif ([double]::IsPositiveInfinity($d)) {
                [void]$Out.Append('{"$num":"Infinity"}')
            } elseif ([double]::IsNegativeInfinity($d)) {
                [void]$Out.Append('{"$num":"-Infinity"}')
            } elseif ($d -eq 0 -and [double]::IsNegative($d)) {
                [void]$Out.Append('{"$num":"-0"}')
            } else {
                $s = $d.ToString('R', [cultureinfo]::InvariantCulture)
                if ($s -notmatch '[.eE]') { $s += '.0' }
                [void]$Out.Append($s)
            }
        } elseif ($b -is [decimal]) {
            $s = $b.ToString([cultureinfo]::InvariantCulture)
            if ($s -notmatch '[.eE]') { $s += '.0' }
            [void]$Out.Append($s)
        } elseif ($b -is [enum]) {
            [void]$Out.Append((& $codec.String $b.ToString()))
        } elseif ($b -is [System.Collections.IDictionary]) {
            $entries = [object[]]@($b.GetEnumerator())
            if ($b.GetType() -eq [hashtable]) {
                $names = [string[]]::new($entries.Count)
                for ($i = 0; $i -lt $entries.Count; $i++) { $names[$i] = [string]$entries[$i].Key }
                [Array]::Sort($names, $entries, [StringComparer]::Ordinal)
            }
            [void]$Out.Append('{')
            $first = $true
            foreach ($e in $entries) {
                if (-not $first) { [void]$Out.Append(',') }
                $first = $false
                [void]$Out.Append((& $codec.String ([string]$e.Key))).Append(':')
                & $codec.Write $e.Value $Out
            }
            [void]$Out.Append('}')
        } elseif ($b -is [System.Management.Automation.PSCustomObject]) {
            [void]$Out.Append('{')
            $first = $true
            foreach ($p in $Value.psobject.Properties) {
                if (-not $first) { [void]$Out.Append(',') }
                $first = $false
                [void]$Out.Append((& $codec.String $p.Name)).Append(':')
                & $codec.Write $p.Value $Out
            }
            [void]$Out.Append('}')
        } elseif ($b -is [System.Collections.IEnumerable]) {
            [void]$Out.Append('[')
            $first = $true
            foreach ($x in $b) {
                if (-not $first) { [void]$Out.Append(',') }
                $first = $false
                if ($x -is [string] -and $x -cnotmatch $codec.Escaped) {
                    [void]$Out.Append('"').Append($x).Append('"')
                } elseif ($x -is [int] -or $x -is [long]) {
                    [void]$Out.Append($x.ToString([cultureinfo]::InvariantCulture))
                } elseif ($null -eq $x) {
                    [void]$Out.Append('null')
                } else {
                    & $codec.Write $x $Out
                }
            }
            [void]$Out.Append(']')
        } else {
            [void]$Out.Append('{"$object":').Append((& $codec.String $b.GetType().FullName)).Append('}')
        }
    }
    $script:PythonAnythingCodec.Json = {
        param($Value)
        $out = [System.Text.StringBuilder]::new()
        & $script:PythonAnythingCodec.Write $Value $out
        $out.ToString()
    }
    $script:PythonAnythingCodec.DocumentOptions = [System.Text.Json.JsonDocumentOptions]::new()
    $script:PythonAnythingCodec.DocumentOptions.MaxDepth = 100000
    $script:PythonAnythingCodec.Element = {
        param([System.Text.Json.JsonElement]$Element)
        switch ($Element.ValueKind) {
            'String' { return $Element.GetString() }
            'Number' {
                $raw = $Element.GetRawText()
                if ($raw -cmatch '^-?\d+$') {
                    $long = 0L
                    if ([long]::TryParse($raw, [System.Globalization.NumberStyles]::AllowLeadingSign, [cultureinfo]::InvariantCulture, [ref]$long)) { return $long }
                    return [System.Numerics.BigInteger]::Parse($raw, [cultureinfo]::InvariantCulture)
                }
                return [double]::Parse($raw, [cultureinfo]::InvariantCulture)
            }
            'True' { return $true }
            'False' { return $false }
            'Array' {
                $list = [System.Collections.Generic.List[object]]::new()
                foreach ($x in $Element.EnumerateArray()) { $list.Add((& $script:PythonAnythingCodec.Element $x)) }
                return , $list.ToArray()
            }
            'Object' {
                $map = [System.Management.Automation.OrderedHashtable]::new()
                foreach ($p in $Element.EnumerateObject()) { $map[$p.Name] = & $script:PythonAnythingCodec.Element $p.Value }
                return , $map
            }
        }
    }
    $script:PythonAnythingCodec.Parse = {
        param([string]$Json)
        $document = [System.Text.Json.JsonDocument]::Parse($Json, $script:PythonAnythingCodec.DocumentOptions)
        try {
            $v = & $script:PythonAnythingCodec.Element $document.RootElement
        } finally {
            $document.Dispose()
        }
        if ($null -eq $v) { return }
        , $v
    }
    $script:PythonAnythingCodec.Unmark = {
        param($Value)
        if ($null -eq $Value) { return }
        if ($Value -is [System.Collections.IDictionary]) {
            if ($Value.Count -eq 1 -and $Value.Contains('$num')) {
                switch ($Value['$num']) {
                    'NaN' { return [double]::NaN }
                    'Infinity' { return [double]::PositiveInfinity }
                    '-Infinity' { return [double]::NegativeInfinity }
                    '-0' { return [BitConverter]::Int64BitsToDouble([long]::MinValue) }
                }
            }
            if ($Value.Count -eq 1 -and $Value.Contains('$undefined')) { return }
            foreach ($k in @($Value.Keys)) { $Value[$k] = & $script:PythonAnythingCodec.Unmark $Value[$k] }
            return , $Value
        }
        if ($Value -is [array]) {
            for ($i = 0; $i -lt $Value.Count; $i++) { $Value[$i] = & $script:PythonAnythingCodec.Unmark $Value[$i] }
            return , $Value
        }
        $Value
    }
    $script:PythonAnythingCodec.Error = {
        param([string]$Message)
        if ($Message -match '(?s)^([A-Za-z_][\w.+]*): (.*)$') {
            $type = $Matches[1] -as [type]
            $text = $Matches[2]
            if ($null -ne $type -and [Exception].IsAssignableFrom($type)) {
                if ([ArgumentException].IsAssignableFrom($type) -and $text -match "(?s)^(.*) \(Parameter '([^']*)'\)$") {
                    $named = & $script:PythonAnythingCodec.Bare $type $Matches[1] $Matches[2]
                    if ($null -ne $named -and $named.Message -ceq $text) { return $named }
                }
                $built = $null
                try { $built = [Activator]::CreateInstance($type, [object[]]@($text)) } catch { }
                if ($null -ne $built -and $built.Message -ceq $text) { return $built }
                $bare = & $script:PythonAnythingCodec.Bare $type $text $null
                if ($null -ne $bare -and $bare.Message -ceq $text) { return $bare }
                if ($null -ne $built) { return $built }
            }
        }
        [System.Management.Automation.RuntimeException]::new($Message)
    }
    $script:PythonAnythingCodec.Bare = {
        param([type]$Type, [string]$Text, $Parameter)
        try {
            $e = [System.Runtime.CompilerServices.RuntimeHelpers]::GetUninitializedObject($Type)
            $flags = [System.Reflection.BindingFlags]'NonPublic,Instance'
            [Exception].GetField('_message', $flags).SetValue($e, $Text)
            if ($null -ne $Parameter) { [ArgumentException].GetField('_paramName', $flags).SetValue($e, [string]$Parameter) }
            $e
        } catch { }
    }
    $script:PythonAnythingCodec.Load = {
        param([string]$Path)
        if (-not (Test-Path -LiteralPath $Path)) {
            throw "python-anything: no built library at $Path (run ``python-anything build``)"
        }
        $name = 'PythonAnything' + [guid]::NewGuid().ToString('N')
        $assembly = [System.Reflection.Emit.AssemblyBuilder]::DefineDynamicAssembly([System.Reflection.AssemblyName]::new($name), 'Run')
        $type = $assembly.DefineDynamicModule($name).DefineType("$name.Native", 'Public,Class,Abstract,Sealed')
        $call = $type.DefinePInvokeMethod('python_anything_call', $Path, 'Public,Static,PinvokeImpl,HideBySig',
            'Standard', [IntPtr], [type[]]@([byte[]], [byte[]]), 'Cdecl', 'Ansi')
        $call.SetImplementationFlags('PreserveSig')
        $free = $type.DefinePInvokeMethod('python_anything_free', $Path, 'Public,Static,PinvokeImpl,HideBySig',
            'Standard', [void], [type[]]@([IntPtr]), 'Cdecl', 'Ansi')
        $free.SetImplementationFlags('PreserveSig')
        $type.CreateType()
    }
    $script:PythonAnythingCodec.Call = {
        param($Native, [string]$Name, [object[]]$Arguments)
        $codec = $script:PythonAnythingCodec
        $utf8 = [System.Text.Encoding]::UTF8
        $json = [System.Text.StringBuilder]::new()
        & $codec.Write $Arguments $json
        $ptr = $Native::python_anything_call($utf8.GetBytes($Name + [char]0), $utf8.GetBytes($json.Append([char]0).ToString()))
        if ($ptr -eq [IntPtr]::Zero) { throw "python-anything: no answer from ``$Name``" }
        try {
            $text = [System.Runtime.InteropServices.Marshal]::PtrToStringUTF8($ptr)
        } finally {
            $Native::python_anything_free($ptr)
        }
        $scalar = $codec.Scalar.Match($text)
        if ($scalar.Success) {
            $g = $scalar.Groups
            if ($g[1].Success) {
                if ($g[1].Value -eq 'true') { return $true }
                if ($g[1].Value -eq 'false') { return $false }
                return
            }
            if ($g[2].Success) { return [long]::Parse($g[2].Value, [cultureinfo]::InvariantCulture) }
            if ($g[3].Success) { return [double]::Parse($g[3].Value, [cultureinfo]::InvariantCulture) }
            return $g[4].Value
        }
        $answer = & $codec.Parse $text
        if ($answer.Contains('panic')) {
            $failure = [System.InvalidOperationException]::new([string]$answer['panic'])
            $failure.Data['python-anything.failure'] = 'native'
            throw $failure
        }
        if ($answer.Contains('error')) { throw (& $codec.Error ([string]$answer['error'])) }
        $value = $answer['ok']
        if ($text.Contains('"$')) { $value = & $codec.Unmark $value }
        if ($null -eq $value) { return }
        if ($value -is [array] -and $value.Count -ge 2) { return $value }
        if ($value -is [array]) { return , $value }
        $value
    }
}
"#;

pub fn wrapper_path(m: &Manifest) -> String {
    format!("ps/{}.ps1", m.lib_name())
}

fn native_var(m: &Manifest) -> String {
    format!("PythonAnything_{}", m.lib_name())
}

/// P4 worker support starts with explicitly bound scalar functions in .ps1
/// files. Pass only the bound values to Python: parameters that inspect their
/// own invocation need a different contract.
pub fn py_reason(f: &crate::ts::exports::ExportedFn) -> Option<String> {
    static LITERAL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^(?:-?[0-9]+|'(?:[^'\r\n]|'')*'|\$(?:true|false|null))$").unwrap()
    });
    static ATTR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)\[(?:cmdletbinding\(\)|allownull\(\)|string|switch|bool|int|int32|long|int64)\]",
        )
        .unwrap()
    });
    if let Some(reason) = &f.blocker {
        return Some(reason.clone());
    }
    let signature = crate::lang::powershell::param_text(f);
    if !f.file.ends_with(".ps1")
        || f.prototype.is_none()
        || !f.mutates.is_empty()
        || f.prints
        || f.is_generator
        || f.is_async
        || !f
            .name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        || ATTR.replace_all(signature, "").contains(['[', ']'])
    {
        return Some("the PowerShell worker supports simple .ps1 functions only".into());
    }
    let mut seen = std::collections::HashSet::new();
    for p in &f.params {
        let ty = p.native_type.as_deref().unwrap_or("").to_ascii_lowercase();
        if p.rest
            || !matches!(
                ty.as_str(),
                "[string]" | "[switch]" | "[bool]" | "[int]" | "[int32]" | "[long]" | "[int64]"
            )
            || !p
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            || !seen.insert(crate::py_worker::py_name(&p.name))
            || p.default.as_ref().is_some_and(|s| !LITERAL.is_match(s))
        {
            return Some(format!("unsupported PowerShell parameter {}", p.name));
        }
    }
    None
}

/// Apply only when bridging a PowerShell unit to Python. Keep unsupported
/// input/side channels and invocation introspection out of this first subset.
pub fn py_source(functions: &mut [crate::ts::exports::ExportedFn], source: &str) {
    let text = source.to_ascii_lowercase();
    let unsupported = [
        "$psboundparameters",
        "$myinvocation",
        "write-host",
        "write-verbose",
        "write-error",
        "write-warning",
        "write-information",
        "write-debug",
        "write-progress",
    ]
    .iter()
    .any(|marker| text.contains(marker));
    for f in functions {
        if let Some(reason) = py_reason(f) {
            f.blocker = Some(reason);
        } else if unsupported {
            f.blocker = Some("the PowerShell worker compares the success pipeline only and does not expose invocation metadata".into());
        }
    }
}

/// Just the value codec; a Python worker does not need the native loader.
fn py_codec() -> String {
    let (values, _) = CODEC_PS1
        .split_once("    $script:PythonAnythingCodec.Error = ")
        .expect("PowerShell value codec");
    format!("{values}}}\n")
}

/// Each Python result is a list of emissions. Keep the shared protocol 4
/// import isolation, request identity and ping loop unchanged.
pub fn py_worker(m: &Manifest) -> String {
    let shared = include_str!("py_worker/worker.py");
    let main = &shared[shared
        .find("def main() -> None:")
        .expect("shared worker entry point")..];
    let (main, _) = main
        .split_once("\ndef call(")
        .expect("shared worker dispatch");
    let functions: serde_json::Map<_, _> = m
        .exports
        .iter()
        .map(|f| {
            (
                f.name.clone(),
                serde_json::Value::String(crate::py_worker::py_name(&f.name)),
            )
        })
        .collect();
    include_str!("py_worker/powershell_worker.py")
        .replace("__SHARED_MAIN__", main.trim_end())
        .replace("__PACKAGE__", &crate::py_worker::package(m))
        .replace(
            "__FUNCTIONS__",
            &serde_json::Value::Object(functions).to_string(),
        )
}

/// PowerShell binds switches and defaults by name, before the worker is called.
pub fn py_wrapper(m: &Manifest) -> String {
    if m.exports.iter().any(|f| py_reason(f).is_some()) {
        return "throw 'unsupported PowerShell worker signature'\n".into();
    }
    let var = native_var(m);
    let mut out = py_codec();
    out.push('\n');
    out.push_str(&include_str!("py_worker/powershell_wrapper.ps1").replace("__BRIDGE__", &var));
    for f in &m.exports {
        let mut args = "pythonAnythingArgs".to_owned();
        while f.params.iter().any(|p| p.name.eq_ignore_ascii_case(&args)) {
            args.push('_');
        }
        let _ = writeln!(out, "\nfunction {} {{", f.name);
        for line in crate::lang::powershell::param_text(f).lines() {
            let _ = writeln!(out, "    {}", line.trim_end());
        }
        let _ = writeln!(out, "    ${args} = [object[]]::new({})", f.params.len());
        for (i, p) in f.params.iter().enumerate() {
            let _ = writeln!(out, "    ${args}[{i}] = ${{{}}}", p.name);
        }
        let _ = writeln!(
            out,
            "    & $script:{var}.Call $script:{var} '{}' ${args}\n}}",
            f.name
        );
    }
    out
}

pub fn py_driver() -> String {
    format!(
        "{DRIVER_HEAD}\n{}\n{DRIVER_LOAD}$PythonAnythingRun.WorkerStream = $true\ntry {{\n& {{\n{DRIVER_PS1}}} @PythonAnythingRun\n}} finally {{\n    if ($null -ne $script:PythonAnythingPSWorker) {{ & $script:PythonAnythingPSWorker.Close $script:PythonAnythingPSWorker }}\n}}\n",
        py_codec()
    )
}

pub fn wrapper(m: &Manifest) -> String {
    let lib = m.lib_name();
    let var = native_var(m);
    let safe_unit = m.unit.replace(['\r', '\n'], " ");
    let mut out = format!(
        "# The Rust port of `{safe_unit}`, generated by python-anything: the same functions, each calling the\n\
         # Rust library through P/Invoke. Dot-source it after the original functions are defined\n\
         # (`python-anything enable` does that), or on its own. Regenerate with `python-anything refresh`.\n\n\
         {CODEC_PS1}\n\
         if ($null -eq $script:{var}) {{\n    \
         $script:{var} = & $script:PythonAnythingCodec.Load (Join-Path $PSScriptRoot $(if ($IsWindows) {{ '{lib}.dll' }} elseif ($IsMacOS) {{ 'lib{lib}.dylib' }} else {{ 'lib{lib}.so' }}))\n\
         }}\n",
    );
    for f in &m.exports {
        let mut args_var = "pythonAnythingArgs".to_string();
        while f
            .params
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&args_var))
        {
            args_var.push('_');
        }
        let _ = write!(out, "\nfunction {} {{\n", f.name);
        for line in crate::lang::powershell::param_text(f).lines() {
            let _ = writeln!(out, "    {}", line.trim_end());
        }
        let _ = writeln!(out, "    ${args_var} = [object[]]::new({})", f.params.len());
        for (i, p) in f.params.iter().enumerate() {
            let escaped = p.name.replace('`', "``").replace('}', "`}");
            let _ = writeln!(out, "    ${args_var}[{i}] = ${{{escaped}}}");
        }
        let _ = writeln!(
            out,
            "    & $script:PythonAnythingCodec.Call $script:{var} '{}' ${args_var}\n}}",
            f.name.replace('\'', "''")
        );
    }
    out
}

/// Each export's parameter names in order, so the driver can pass recorded arguments by name.
pub fn targets(m: &Manifest) -> serde_json::Value {
    serde_json::Value::Object(
        m.exports
            .iter()
            .map(|f| {
                (
                    f.name.clone(),
                    serde_json::json!({
                        "params": f.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                    }),
                )
            })
            .collect(),
    )
}

pub fn driver() -> String {
    format!("{DRIVER_HEAD}\n{CODEC_PS1}\n{DRIVER_LOAD}& {{\n{DRIVER_PS1}}} @PythonAnythingRun\n")
}

const DRIVER_HEAD: &str = r#"param(
    [string]$Mode,
    [string]$TargetsPath,
    [string]$CasesPath,
    [string]$OutPath,
    [int]$MinMs,
    [Parameter(ValueFromRemainingArguments)][string[]]$Files
)
"#;

const DRIVER_LOAD: &str = r#"$PythonAnythingRun = @{ Mode = $Mode; TargetsPath = $TargetsPath; CasesPath = $CasesPath; OutPath = $OutPath; MinMs = $MinMs }
foreach ($file in $Files) {
    if ($file.EndsWith('.psm1', [StringComparison]::OrdinalIgnoreCase)) {
        Import-Module -Name $file -Force -Global -DisableNameChecking -ErrorAction Stop
    } else {
        . $file
    }
}
"#;

const DRIVER_PS1: &str = r#"param([string]$Mode, [string]$TargetsPath, [string]$CasesPath, [string]$OutPath, [int]$MinMs, [switch]$WorkerStream)
$codec = $script:PythonAnythingCodec
$utf8 = [System.Text.UTF8Encoding]::new($false)
$targets = & $codec.Parse ([System.IO.File]::ReadAllText($TargetsPath))
$commands = @{}
foreach ($name in $targets.Keys) {
    $commands[$name] = Get-Command -Name $name -CommandType Function -ErrorAction Stop | Select-Object -First 1
}

function PythonAnythingSplat($Target, $Arguments) {
    $splat = [ordered]@{}
    $params = $Target['params']
    if ($WorkerStream -and $Arguments.Count -gt $params.Count) { throw 'too many PowerShell worker arguments' }
    for ($i = 0; $i -lt $Arguments.Count -and $i -lt $params.Count; $i++) {
        $a = $Arguments[$i]
        if ($a -is [System.Collections.IDictionary] -and $a.Count -eq 1 -and $a.Contains('$undefined')) { continue }
        if ($WorkerStream -and $null -eq $a) {
            # An empty scriptblock pipeline is AutomationNull, not an explicit null.
            $splat[$params[$i]] = $null
        } else {
            $splat[$params[$i]] = & $codec.Unmark $a
        }
    }
    $splat
}

function PythonAnythingInvoke($Command, $Splat) {
    $text = [System.Text.StringBuilder]::new()
    $result = [ordered]@{}
    try {
        if ($WorkerStream) {
            $all = [System.Collections.Generic.List[object]]::new()
            & $Command @Splat 2>&1 3>&1 4>&1 5>&1 6>&1 | ForEach-Object { $all.Add($_) }
        } else {
            $all = @(& $Command @Splat 2>&1 3>&1 6>&1)
        }
        $items = [System.Collections.Generic.List[object]]::new()
        foreach ($o in $all) {
            if ($WorkerStream -and ($o -is [System.Management.Automation.VerboseRecord] -or $o -is [System.Management.Automation.DebugRecord] -or $o -is [Collections.IDictionary])) {
                throw 'unsupported PowerShell emission'
            }
            if ($o -is [System.Management.Automation.InformationRecord]) {
                [void]$text.Append([string]$o.MessageData).Append("`n")
            } elseif ($o -is [System.Management.Automation.WarningRecord]) {
                [void]$text.Append('WARNING: ').Append($o.Message).Append("`n")
            } elseif ($o -is [System.Management.Automation.ErrorRecord]) {
                [void]$text.Append('ERROR: ').Append($o.ToString()).Append("`n")
            } else {
                $items.Add($o)
            }
        }
        if ($items.Count -eq 0) {
            $value = $null
        } elseif ($items.Count -eq 1) {
            $value = $items[0]
        } else {
            $value = $items.ToArray()
        }
        $result['ok'] = & $codec.Json $value
        if ($WorkerStream) {
            # Keep the original projection for diagnostics AND compare all emissions.
            $result['ps_stream'] = & $codec.Json ($items.ToArray())
        }
    } catch {
        if ($WorkerStream -and $all.Count -gt 0) { throw 'unsupported PowerShell stream or output before a terminating error' }
        $result['error'] = & $codec.String $_.Exception.Message
        $result['error_type'] = & $codec.String $_.Exception.GetType().FullName
        $failure = $_.Exception.Data['python-anything.failure']
        if ($WorkerStream -and $Mode -eq 'diff' -and $failure) {
            $result['failure'] = & $codec.String ([string]$failure)
        } elseif ($failure -eq 'native') {
            $result['failure'] = & $codec.String 'native'
        }
        # The engine fills `CommandName` when it looks a command up and finds none; a unit that
        # throws `CommandNotFoundException` itself leaves it empty, so that one is behavior. A
        # unit that fills it by hand fails closed too: the message names the command it claims.
        if ($_.Exception.GetType().FullName -ceq 'System.Management.Automation.CommandNotFoundException' -and
            $_.CategoryInfo.Category -eq [System.Management.Automation.ErrorCategory]::ObjectNotFound -and
            -not [string]::IsNullOrEmpty($_.Exception.CommandName)) {
            $result['unloaded_command'] = & $codec.String $_.Exception.CommandName
        }
    }
    if ($text.Length -gt 0) { $result['output'] = & $codec.String $text.ToString() }
    $result
}

function PythonAnythingFields($Fields) {
    $parts = foreach ($k in $Fields.Keys) { (& $codec.String $k) + ':' + $Fields[$k] }
    '{' + ($parts -join ',') + '}'
}

function PythonAnythingCases([string]$Path) {
    foreach ($line in [System.IO.File]::ReadLines($Path)) {
        if ($line.Trim() -ne '') { , (& $codec.Parse $line) }
    }
}

function PythonAnythingExpected($Case) {
    $fields = [ordered]@{}
    if ($WorkerStream) {
        if ($Case['ps_pipeline'] -ne 1 -or ($Case.Contains('ok') -and $Case['ps_stream'] -isnot [array])) {
            throw 'PowerShell worker replay needs fresh pipeline evidence; rerun record'
        }
        if ($Case.Contains('ok')) { $fields['ps_stream'] = & $codec.Json $Case['ps_stream'] }
    }
    foreach ($k in 'ok', 'error', 'error_type', 'output') {
        if ($Case.Contains($k)) { $fields[$k] = & $codec.Json $Case[$k] }
    }
    $fields
}

# JSON to compare: with object keys sorted when `record --ignore-key-order` asked.
function PythonAnythingSorted([string]$Json) {
    if ($env:PYTHON_ANYTHING_KEY_ORDER -cne 'sort') { return $Json }
    $document = [System.Text.Json.JsonDocument]::Parse($Json, $codec.DocumentOptions)
    try {
        $stream = [System.IO.MemoryStream]::new()
        $writer = [System.Text.Json.Utf8JsonWriter]::new($stream)
        PythonAnythingWriteSorted $writer $document.RootElement
        $writer.Flush()
        [System.Text.Encoding]::UTF8.GetString($stream.ToArray())
    } catch {
        $Json
    } finally {
        $document.Dispose()
    }
}

function PythonAnythingWriteSorted($Writer, [System.Text.Json.JsonElement]$Element) {
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [string[]]@(foreach ($p in $Element.EnumerateObject()) { $p.Name })
        [Array]::Sort($names, [StringComparer]::Ordinal)
        $Writer.WriteStartObject()
        foreach ($name in $names) {
            $Writer.WritePropertyName($name)
            PythonAnythingWriteSorted $Writer $Element.GetProperty($name)
        }
        $Writer.WriteEndObject()
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        $Writer.WriteStartArray()
        foreach ($x in $Element.EnumerateArray()) { PythonAnythingWriteSorted $Writer $x }
        $Writer.WriteEndArray()
    } else {
        $Element.WriteTo($Writer)
    }
}

function PythonAnythingSame($Expected, $Got) {
    if ($Got.Contains('failure') -or (-not $WorkerStream -and $Got.Contains('error') -and $Got['error'].StartsWith('"Rust panic:'))) { return $false }
    if ($WorkerStream -and $Expected.Contains('ps_stream')) {
        if (-not $Got.Contains('ps_stream') -or
            -not [string]::Equals((PythonAnythingSorted $Expected['ps_stream']), (PythonAnythingSorted $Got['ps_stream']), [StringComparison]::Ordinal)) { return $false }
    }
    $eo = if ($Expected.Contains('output')) { $Expected['output'] } else { '""' }
    $go = if ($Got.Contains('output')) { $Got['output'] } else { '""' }
    if ($eo -cne $go) { return $false }
    if ($Expected.Contains('error')) {
        return $Got.Contains('error') -and $Expected['error_type'] -ceq $Got['error_type'] -and
            ($env:PYTHON_ANYTHING_MESSAGES -ne '1' -or $Expected['error'] -ceq $Got['error'])
    }
    -not $Got.Contains('error') -and (PythonAnythingSorted $Expected['ok']) -ceq (PythonAnythingSorted $Got['ok'])
}

switch ($Mode) {
    'record' {
        $progress = $env:PYTHON_ANYTHING_PROGRESS
        $writer = [System.IO.StreamWriter]::new($OutPath, $false, $utf8)
        $writer.AutoFlush = $true
        $cases = & $codec.Parse ([System.IO.File]::ReadAllText($CasesPath))
        for ($index = 0; $index -lt $cases.Count; $index++) {
            $c = $cases[$index]
            if ($progress) { [System.IO.File]::AppendAllText($progress, "$index`n") }
            $name = [string]$c['fn']
            $arguments = @()
            if ($c.Contains('args')) { $arguments = $c['args'] }
            $got = PythonAnythingInvoke $commands[$name] (PythonAnythingSplat $targets[$name] $arguments)
            if ($got.Contains('unloaded_command')) {
                $unloaded = & $codec.Parse $got['unloaded_command']
                [Console]::Error.WriteLine("error: the unit called ``$unloaded``, which the recording did not load: recording it would write a function that is missing from the harness into cases.jsonl as behavior of $name.")
                [Console]::Error.WriteLine("  Load the file that defines ``$unloaded`` for this run (bridge a unit that contains both files) and record again.")
                exit 1
            }
            $line = [ordered]@{ fn = & $codec.String $name; args = & $codec.Json $arguments }
            if ($WorkerStream) {
                if ($got.Contains('output')) { throw 'only the PowerShell success stream is supported' }
                $line['ps_pipeline'] = '1'
            }
            foreach ($k in $got.Keys) { $line[$k] = $got[$k] }
            $writer.WriteLine((PythonAnythingFields $line))
        }
        $writer.Close()
    }
    'diff' {
        $total = 0
        $passed = 0
        $mismatches = [System.Collections.Generic.List[string]]::new()
        foreach ($c in PythonAnythingCases $CasesPath) {
            $total++
            $name = [string]$c['fn']
            $arguments = @()
            if ($c.Contains('args')) { $arguments = $c['args'] }
            $expected = PythonAnythingExpected $c
            $got = PythonAnythingInvoke $commands[$name] (PythonAnythingSplat $targets[$name] $arguments)
            if (PythonAnythingSame $expected $got) {
                $passed++
            } else {
                $m = [ordered]@{
                    fn = & $codec.String $name
                    args = & $codec.Json $arguments
                    expected = PythonAnythingFields $expected
                    actual = PythonAnythingFields $got
                }
                $mismatches.Add((PythonAnythingFields $m))
            }
        }
        $summary = '{"total":' + $total + ',"passed":' + $passed + ',"failed":' + ($total - $passed) +
            ',"missing":[],"mismatches":[' + ($mismatches -join ',') + ']}'
        [System.IO.File]::WriteAllText($OutPath, $summary, $utf8)
    }
    'bench' {
        $groups = [ordered]@{}
        foreach ($c in PythonAnythingCases $CasesPath) {
            $name = [string]$c['fn']
            if (-not $groups.Contains($name)) { $groups[$name] = [System.Collections.Generic.List[object]]::new() }
            $arguments = @()
            if ($c.Contains('args')) { $arguments = $c['args'] }
            $groups[$name].Add((PythonAnythingSplat $targets[$name] $arguments))
        }
        $parts = [System.Collections.Generic.List[string]]::new()
        foreach ($name in $groups.Keys) {
            $command = $commands[$name]
            $prepared = $groups[$name]
            $once = {
                foreach ($splat in $prepared) {
                    try { $null = & $command @splat 2>$null 3>$null 6>$null } catch { }
                }
            }
            & $once
            $passes = 0
            $watch = [System.Diagnostics.Stopwatch]::StartNew()
            while ($true) {
                & $once
                $passes++
                if ($watch.Elapsed.TotalMilliseconds -ge $MinMs) { break }
            }
            $ns = $watch.Elapsed.TotalMilliseconds * 1e6 / ($passes * $prepared.Count)
            $parts.Add((& $codec.String $name) + ':{"cases":' + $prepared.Count + ',"ns":' + $ns.ToString('R', [cultureinfo]::InvariantCulture) + '}')
        }
        [System.IO.File]::WriteAllText($OutPath, '{' + ($parts -join ',') + '}', $utf8)
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::ts::exports::{ExportedFn, Param};

    fn manifest(crate_name: &str, exports: Vec<ExportedFn>) -> Manifest {
        Manifest {
            schema: String::new(),
            root: std::path::PathBuf::new(),
            root_written: None,
            unit: "TextTools.psm1".into(),
            language: Lang::Powershell,
            kind: crate::bridge::Kind::Ffi,
            crate_name: crate_name.into(),
            exports,
            classes: Vec::new(),
            js_only: Vec::new(),
            batches: Vec::new(),
            allocator: Default::default(),
            float_tolerance: None,
            ignore_key_order: false,
            messages: false,
            no_messages: false,
            end_state: None,
            domain: Default::default(),
            py_runtime: None,
        }
    }

    fn param(name: &str) -> Param {
        Param {
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn test_wrapper_path() {
        let m1 = manifest("my-text-tools", Vec::new());
        assert_eq!(wrapper_path(&m1), "ps/my_text_tools.ps1");

        let m2 = manifest("text_kit", Vec::new());
        assert_eq!(wrapper_path(&m2), "ps/text_kit.ps1");
    }

    #[test]
    fn test_targets() {
        let m = manifest(
            "my-tools",
            vec![
                ExportedFn {
                    name: "add".into(),
                    params: vec![param("first"), param("second")],
                    ..Default::default()
                },
                ExportedFn {
                    name: "greet".into(),
                    params: vec![param("name")],
                    ..Default::default()
                },
            ],
        );

        let t = targets(&m);
        assert_eq!(
            t,
            serde_json::json!({
                "add": {
                    "params": ["first", "second"]
                },
                "greet": {
                    "params": ["name"]
                }
            })
        );
    }

    #[test]
    fn test_wrapper() {
        let m = manifest(
            "calc-tools",
            vec![
                ExportedFn {
                    name: "add".into(),
                    prototype: Some("param([int]$a, [int]$b)".into()),
                    params: vec![param("a"), param("b")],
                    ..Default::default()
                },
                ExportedFn {
                    name: "version".into(),
                    prototype: None,
                    params: Vec::new(),
                    ..Default::default()
                },
            ],
        );

        let ps = wrapper(&m);

        // Header and loader
        assert!(
            ps.contains("if ($null -eq $script:PythonAnything_calc_tools)"),
            "{ps}"
        );

        // Two-parameter export
        assert!(ps.contains("function add {"), "{ps}");
        assert!(ps.contains("    param([int]$a, [int]$b)"), "{ps}");
        assert!(
            ps.contains("    $pythonAnythingArgs = [object[]]::new(2)"),
            "{ps}"
        );
        assert!(ps.contains("    $pythonAnythingArgs[0] = ${a}"), "{ps}");
        assert!(ps.contains("    $pythonAnythingArgs[1] = ${b}"), "{ps}");
        assert!(
            ps.contains(
                "    & $script:PythonAnythingCodec.Call $script:PythonAnything_calc_tools 'add' $pythonAnythingArgs"
            ),
            "{ps}"
        );

        // No-parameter export (prototype falls back to param())
        assert!(ps.contains("function version {"), "{ps}");
        assert!(ps.contains("    param()"), "{ps}");
        assert!(
            ps.contains("    $pythonAnythingArgs = [object[]]::new(0)"),
            "{ps}"
        );
        assert!(
            ps.contains(
                "    & $script:PythonAnythingCodec.Call $script:PythonAnything_calc_tools 'version' $pythonAnythingArgs"
            ),
            "{ps}"
        );
    }
}
