# Read-only. Output is limited to fixed labels and numeric counts.
param(
    [string]$Log = (Join-Path $env:LOCALAPPDATA 'PhoeCord\loader.log'),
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
$raw = @(Read-TailSafe $Log)
$start = -1
for ($i=$raw.Count-1; $i -ge 0; $i--) {
    if ($raw[$i] -match '^\[(\d+)\.(\d{3})\] \[pid (\d+)\] phoecord-loader \S+ started in ') {
        $start = $i
        $since = [DateTimeOffset]::FromUnixTimeMilliseconds(([long]$Matches[1] * 1000) + [long]$Matches[2])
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
$proxy = @(foreach ($line in (Read-TailSafe $ProxyLog)) {
    if ($line -match '^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d))\s') {
        $stamp = [DateTimeOffset]::MinValue
        if ([DateTimeOffset]::TryParse($Matches[1], [ref]$stamp) -and $stamp -ge $since) { $line }
    }
})
if ($proxy.Count -eq 0) { Write-Output 'proxy_session=0'; return }
Write-Output 'proxy_session=1'
$plugin['routed'] = 'loader message menu click translate/translate given to translate'
$plugin['dismiss_routed'] = 'loader message menu click translate/dismiss_translation given to translate'
Write-Counts $proxy $plugin
