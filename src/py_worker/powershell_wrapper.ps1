# Generated worker wrapper for pwsh 7 on Unix. One JSON line per exchange;
# one response list per success pipeline, never implicitly flattened.
$script:__BRIDGE__ = @{
    Path = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../bridge/worker.py'))
    Lock = [object]::new()
    Sequence = 0L
    Utf8 = [Text.UTF8Encoding]::new($false, $true)
}
$script:__BRIDGE__.Fail = {
    param($Kind, $Message)
    $ex = [InvalidOperationException]::new([string]$Message)
    $ex.Data['python-anything.failure'] = $Kind
    throw $ex
}
$script:__BRIDGE__.Close = {
    param($Worker)
    $child = $Worker.Process
    $Worker.Process = $null
    if ($null -ne $child) {
        try {
            if (-not $child.HasExited) { $child.Kill() }
            [void]$child.WaitForExit(2000)
        } catch { } finally { $child.Dispose() }
    }
}
$script:__BRIDGE__.Limit = {
    param($Name, $Fallback)
    $value = [Environment]::GetEnvironmentVariable("PYTHON_ANYTHING_$Name")
    if ([string]::IsNullOrEmpty($value)) { return $Fallback }
    if ($value -cnotmatch '^[0-9]{1,9}$') { throw "invalid $Name" }
    [int]$value
}
$script:__BRIDGE__.Wait = {
    param($Worker, $Task, [long]$Deadline)
    $remaining = $Deadline - [Environment]::TickCount64
    if ($remaining -le 0 -or -not $Task.Wait([int]$remaining)) {
        & $Worker.Fail 'timeout' 'PowerShell worker deadline exceeded'
    }
}
$script:__BRIDGE__.Receive = {
    param($Worker, [long]$Deadline)
    $reader = $Worker.Process.StandardOutput.BaseStream
    $frame = [IO.MemoryStream]::new()
    $buffer = [byte[]]::new(16384)
    try {
        while ($true) {
            $read = $reader.ReadAsync($buffer, 0, $buffer.Length)
            & $Worker.Wait $Worker $read $Deadline
            $n = $read.Result
            if ($n -eq 0) { & $Worker.Fail 'exited' 'Python worker closed its output' }
            if ($frame.Length + $n -gt $Worker.Bound) { & $Worker.Fail 'reply-size' 'oversize worker reply' }
            $frame.Write($buffer, 0, $n)
            $end = [Array]::IndexOf($buffer, [byte]10, 0, $n)
            if ($end -lt 0) { continue }
            if ($end -ne $n - 1) { & $Worker.Fail 'protocol' 'extra worker output' }
            break
        }
        try {
            $reply = & $script:PythonAnythingCodec.Parse ($Worker.Utf8.GetString($frame.ToArray()))
        } catch {
            & $Worker.Fail 'protocol' 'invalid worker JSON'
        }
        if ($reply -isnot [Collections.IDictionary]) { & $Worker.Fail 'protocol' 'expected an object' }
        return ,$reply
    } finally { $frame.Dispose() }
}
$script:__BRIDGE__.Exchange = {
    param($Worker, $Request, [long]$Deadline)
    $bytes = $Worker.Utf8.GetBytes((& $script:PythonAnythingCodec.Json $Request) + [char]10)
    $writer = $Worker.Process.StandardInput.BaseStream
    & $Worker.Wait $Worker ($writer.WriteAsync($bytes, 0, $bytes.Length)) $Deadline
    & $Worker.Wait $Worker ($writer.FlushAsync()) $Deadline
    $reply = & $Worker.Receive $Worker $Deadline
    $keys = @($reply.Keys)
    if ($keys -cnotcontains 'id' -or $reply['id'] -isnot [long] -or $reply['id'] -ne $Request.id) {
        & $Worker.Fail 'protocol' 'invalid worker reply id'
    }
    if ($keys.Length -eq 2 -and $keys -ccontains 'ok') {
        if ($Request.id -eq 0 -and $reply['ok'] -is [string] -and $reply['ok'] -ceq 'pong') { return }
        if ($Request.id -ne 0 -and $reply['ok'] -is [array]) { return ,$reply }
    }
    if ($keys.Length -eq 3 -and $keys -ccontains 'error' -and $reply['error'] -is [string]) {
        if ($keys -ccontains 'failure' -and $reply['failure'] -is [string] -and
            $reply['failure'] -cin @('port', 'import', 'bridge', 'protocol')) {
            & $Worker.Fail $reply['failure'] $reply['error']
        }
        if ($Request.id -ne 0 -and $keys -ccontains 'error_type' -and $reply['error_type'] -is [string] -and
            $reply['error_type'] -ceq 'System.InvalidOperationException') { return ,$reply }
    }
    & $Worker.Fail 'protocol' 'malformed worker reply'
}
$script:__BRIDGE__.Start = {
    param($Worker)
    $deadline = [Environment]::TickCount64 + (& $Worker.Limit 'START_MS' 15000)
    $Worker.Bound = & $Worker.Limit 'MAX_REPLY_BYTES' 134217728
    if ($Worker.Bound -lt 1 -or -not [IO.Path]::IsPathFullyQualified($env:PYTHON_ANYTHING_PYTHON)) {
        & $Worker.Fail 'start' 'expected an absolute Python path and a positive reply limit'
    }
    $info = [Diagnostics.ProcessStartInfo]::new($env:PYTHON_ANYTHING_PYTHON)
    $info.UseShellExecute = $false
    $info.WorkingDirectory = [IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName($Worker.Path))
    $info.RedirectStandardInput = $info.RedirectStandardOutput = $info.RedirectStandardError = $true
    $info.StandardInputEncoding = $Worker.Utf8
    foreach ($a in '-I', '-S', $Worker.Path, '--stdio') { $info.ArgumentList.Add($a) }
    $Worker.Process = [Diagnostics.Process]::Start($info)
    $Worker.Process.BeginErrorReadLine()
    $ready = & $Worker.Receive $Worker $deadline
    if ($ready.Count -ne 1 -or $ready['ready'] -isnot [long] -or $ready['ready'] -ne 1) {
        & $Worker.Fail 'protocol' 'missing worker handshake'
    }
    & $Worker.Exchange $Worker ([ordered]@{ id = 0L; ping = $true }) $deadline
}
$script:__BRIDGE__.Call = {
    param($Worker, [string]$Function, [object[]]$Arguments)
    $ErrorActionPreference = 'Stop'
    [Threading.Monitor]::Enter($Worker.Lock)
    try {
        if ($null -eq $Worker.Process) { & $Worker.Start $Worker }
        $Worker.Sequence++
        $ms = & $Worker.Limit 'CALL_MS' 120000
        if ($ms -eq 0) { & $Worker.Fail 'protocol' 'a finite call deadline is required' }
        $request = [ordered]@{ id = $Worker.Sequence; fn = $Function; args = $Arguments }
        $reply = & $Worker.Exchange $Worker $request ([Environment]::TickCount64 + $ms)
    } catch {
        & $Worker.Close $Worker
        if ($_.Exception.Data['python-anything.failure']) { throw }
        & $Worker.Fail 'bridge' $_.Exception.Message
    } finally { [Threading.Monitor]::Exit($Worker.Lock) }
    if ($reply.Contains('error')) { throw [InvalidOperationException]::new($reply['error']) }
    foreach ($item in $reply['ok']) {
        if ($null -eq $item) { Write-Output $null }
        elseif ($item -is [array]) { Write-Output -NoEnumerate $item }
        elseif ($item -is [Collections.IDictionary]) { [pscustomobject]$item }
        else { $item }
    }
}
$script:PythonAnythingPSWorker = $script:__BRIDGE__
