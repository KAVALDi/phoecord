# Read-only. Only fixed labels and counts leave this script.
param(
    [string]$Log = (Join-Path $env:LOCALAPPDATA 'PhoeCord\loader.log'),
    [int]$Tail = 5000
)
$ErrorActionPreference = 'Stop'
if ($Tail -lt 1 -or $Tail -gt 100000) { throw 'Tail must be 1..100000' }
if (-not (Test-Path -LiteralPath $Log -PathType Leaf)) { throw 'Log unavailable. Check phoecord.exe paths.' }
$events = [ordered]@{
    layout_missing = 'context menu: no menu layout'
    menu_off = 'context menu: message menu off'
    rows_off = 'message rows: off'
    row_controls_off = 'message rows: no buttons'
    native_click = 'translate: native message menu clicked'
    accepted = 'translate: message action accepted'
    ready = 'translate: translation ready'
    no_text = 'translate: no readable text'
    provider_error = 'translate: provider failed'
    row_observed = 'translate: message row received translated text'
    dismissed = 'translate: translation dismissed'
}
$lines = @(Get-Content -LiteralPath $Log -Tail $Tail -ErrorAction SilentlyContinue)
if ($lines.Count -eq 0) { throw 'Log empty or unreadable' }
foreach ($key in $events.Keys) {
    $count = @($lines | Select-String -SimpleMatch -Pattern $events[$key]).Count
    Write-Output "$key=$count"
}
