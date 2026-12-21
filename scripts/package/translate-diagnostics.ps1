# Read-only. Output is limited to fixed labels and numeric counts.
param(
    [string]$Log,
    [string]$ProxyLog,
    [ValidateRange(1,100000)][int]$Tail = 50000
)
$ErrorActionPreference = 'Stop'
function Read-TailSafe([string]$File) {
    try { Get-Content -LiteralPath $File -Tail $Tail -ErrorAction Stop } catch { return }
}
function Write-Counts($Lines,$Events) {
    foreach ($key in $Events.Keys) {
        $count = @($Lines | Where-Object { $_ -and $_.Contains($Events[$key]) }).Count
        Write-Output "$key=$count"
    }
}
$manifest = Join-Path $PSScriptRoot 'BUILD-ID.txt'
$expected = $null
if (Test-Path -LiteralPath $manifest) {
    $id = (Get-Content -LiteralPath $manifest -Raw).Trim()
    if ($id -cnotmatch '^[a-z0-9-]+-[a-f0-9]{40}$') { throw 'Invalid build ID' }
    $expected = "1.4.0+$id"
    if (-not $Log) { $Log = Join-Path $env:LOCALAPPDATA "PhoeCord-Labs\$id\loader.log" }
}
if (-not $Log) { $Log = Join-Path $env:LOCALAPPDATA 'PhoeCord\loader.log' }
$raw = @(Read-TailSafe $Log)
$start = -1
for ($i=$raw.Count-1; $i -ge 0; $i--) {
    if ($raw[$i] -match '^\[(\d+)\.(\d{3})\] \[pid (\d+)\] phoecord-loader \S+ started in ') {
        $start = $i
        $since = [DateTimeOffset]::FromUnixTimeMilliseconds(([long]$Matches[1] * 1000) + [long]$Matches[2])
        $loaderPid = $Matches[3]
        $processTag = "[pid $($Matches[3])] "
        break
    }
}
if ($start -lt 0) { Write-Output 'session_found=0'; return }
if (-not $ProxyLog) { $ProxyLog = [IO.Path]::Combine([IO.Path]::GetDirectoryName($Log), "proxy.log") }
Write-Output 'session_found=1'
$loader = @($raw[$start..($raw.Count-1)] | Where-Object { $_.Contains("] $processTag") })
Write-Counts $loader ([ordered]@{
    layout_missing = 'context menu: no menu layout'
    menu_off = 'context menu: message menu off'
    rows_off = 'message rows: off'
    row_controls_off = 'message rows: no buttons'
    menu_built = 'context menu: first message menu built'
    context_ok = 'message menu: context resolved'
    context_missing = 'message menu: context unavailable'
    anchor_missing = "message menu's anchor holds no ids"
    prepared_icon = 'translate: menu action prepared with icon'
    prepared_no_icon = 'translate: menu action prepared without icon'
    section_prepared = 'translate: native section prepared'
    quick_click = 'translate: row translate clicked'
    row_dismiss = 'translate: row dismiss clicked'
    toolbar_prepared = 'translate: toolbar node bridge ready'
    toolbar_disabled = 'translate: toolbar disabled or row controls unavailable'
    toolbar_unsupported = 'translate: toolbar unsupported node ABI'
    toolbar_setup_failed = 'translate: toolbar setup refused'
    toolbar_install_failed = 'translate: toolbar install failed'
    toolbar_installed = 'translate: toolbar hooks installed'
    toolbar_builder = 'translate: toolbar builder entered'
    toolbar_unknown = 'translate: toolbar message unknown'
    toolbar_wrap = 'translate: toolbar wrap entered'
    toolbar_bound = 'translate: toolbar message bound'
    toolbar_pending = 'translate: toolbar layout pending'
    toolbar_layout_off = 'translate: toolbar layout disabled'
    toolbar_binding_refused = 'translate: toolbar binding refused'
    toolbar_first = 'translate: toolbar slot first'
    toolbar_appended = 'translate: toolbar slot appended'
    toolbar_container = 'translate: toolbar container laid out'
    toolbar_slot = 'translate: toolbar slot laid out'
    toolbar_children_unknown = 'translate: toolbar children unknown'
    toolbar_occupied = 'translate: toolbar slot occupied'
    toolbar_svg_missing = 'translate: toolbar svg unavailable'
    toolbar_listener = 'translate: toolbar listener attached'
    toolbar_listener_missing = 'translate: toolbar listener missing'
    toolbar_hover_missing = 'translate: toolbar hover missing'
    toolbar_style_missing = 'translate: toolbar style missing'
    toolbar_restore = 'translate: toolbar restore inserted'
    toolbar_stale = 'translate: toolbar stale click'
    toolbar_inserted = 'translate: toolbar action inserted'
    toolbar_missing = 'translate: toolbar anchor unavailable'
    toolbar_refused = 'translate: toolbar insertion refused'
    caption_planned = 'translate: native caption planned'
    translate_added = 'translate: translate record appended'
    dismiss_added = 'translate: dismiss record appended'
    stale_ignored = 'message menu: stale callback ignored'
    capacity = 'message menu: handler capacity reached'
    native_click = 'translate: native message menu clicked'
    row_observed = 'translate: message row received translated text'
    body_inserted = 'translate: result inserted after body'
    row_inserted = 'translate: result composed below row'
    placement_unknown = 'translate: result placement unconfirmed'
})
$plugin = [ordered]@{
    accepted = 'translate: message action accepted'
    ready = 'translate: translation ready'
    update_queued = 'translate: native update queued'
    restore_queued = 'translate: native restore queued'
    card_fallback = 'translate: card fallback'
    stale_result = 'translate: stale result skipped'
    no_text = 'translate: no readable text'
    provider_error = 'translate: provider failed'
    dismissed = 'translate: translation dismissed'
}
$local = [ordered]@{}
foreach ($key in $plugin.Keys) { $local["local_$key"] = $plugin[$key] }
Write-Counts $loader $local
$history = @(Read-TailSafe $ProxyLog)
if ($expected) {
    $cli = $false
    $verified = $false
    foreach ($line in $history) {
        if ($line.Contains('experiment: cli ') -and $line.Contains(' updates disabled,')) {
            $cli = $false
            $verified = $false
        }
        if ($line.Contains("experiment: verified loader $expected sha256 ")) { $verified = $true }
        if ($line.TrimEnd().EndsWith("experiment: cli $expected launched pid $loaderPid")) { $cli = $true }
    }
    Write-Output "cli_match=$([int]$cli)"
    Write-Output "dll_verified=$([int]$verified)"
    Write-Output "loader_match=$([int]($raw[$start].Contains("phoecord-loader $expected started in ")))"
}
$proxy = @(foreach ($line in $history) {
    if ($line -match '^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d))\s') {
        $stamp = [DateTimeOffset]::MinValue
        if ([DateTimeOffset]::TryParse($Matches[1], [ref]$stamp) -and $stamp -ge $since) { $line }
    }
})
if ($expected) {
    $confirmed = @($proxy | Where-Object { $_.TrimEnd().EndsWith("experiment: proxy $expected accepted loader pid $loaderPid") }).Count -gt 0
    Write-Output "proxy_match=$([int]$confirmed)"
    if (-not $confirmed) { Write-Output 'proxy_session=0'; return }
}
if ($proxy.Count -eq 0) { Write-Output 'proxy_session=0'; return }
Write-Output 'proxy_session=1'
$plugin['routed'] = 'loader message menu click translate/translate given to translate'
$plugin['dismiss_routed'] = 'loader message menu click translate/dismiss_translation given to translate'
Write-Counts $proxy $plugin
