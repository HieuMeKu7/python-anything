$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/lib/Labels.ps1"
$line = 0
foreach ($raw in [IO.File]::ReadLines("$PSScriptRoot/inputs.jsonl")) {
    $line++
    $case = $raw | ConvertFrom-Json -AsHashtable
    $f = $case.fn
    [string[]]$names = if ($f -eq 'Get-LabelStream') { 'Name','Upper','Count' } else { 'Mode' }
    $splat = [ordered]@{}
    for ($i=0; $i -lt $case.args.Count; $i++) {
        $item = $case.args[$i]
        if ($item -is [Collections.IDictionary] -and $item.Contains('$undefined') -and $item.Count -eq 1) { continue }
        $splat[$names[$i]] = $item
    }
    $row = [ordered]@{line=$line; fn=$f; bound=$splat}
    try {
        $stream = @(& $f @splat)
        $row.count = $stream.Count
        $row.stream = $stream
        $row.ok = & $f @splat
    } catch {
        $row.error_type = $_.Exception.GetType().FullName
        $row.error = $_.Exception.Message
    }
    ConvertTo-Json -InputObject $row -Depth 12 -Compress
}
