function Get-LabelStream {
    [CmdletBinding()]
    param(
        [AllowNull()][string]$Name = 'Alpha',
        [switch]$Upper,
        [int]$Count = 1
    )
    if ($Count -lt 0) { throw [System.InvalidOperationException]::new('negative count') }
    if ($Count -gt 2) { throw [System.InvalidOperationException]::new("at most two labels") }
    $display = if ($Upper) { $Name.ToUpperInvariant() } else { $Name }
    for ($i = 0; $i -lt $Count; $i++) {
        Write-Output ([pscustomobject][ordered]@{ i=$i; text=$display; matched=($Name -eq 'alpha') })
    }
}

function Get-DistinctStream {
    [CmdletBinding()]
    param([int]$Mode = 0)
    if ($Mode -eq 0) { return }
    if ($Mode -eq 1) { Write-Output $null; return }
    if ($Mode -eq 2) { Write-Output -NoEnumerate @(1,2); return }
    Write-Output 1
    Write-Output 2
}
