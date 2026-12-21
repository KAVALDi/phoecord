# Verify both files before running even the CLI. Never run setup or stop another proxy.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $id = (Get-Content -LiteralPath .\BUILD-ID.txt -Raw).Trim()
    if ($id -cnotmatch '^translate-rc4-b2-[a-f0-9]{40}$') { throw 'Unexpected release' }
    foreach ($file in 'phoecord.exe','loader/version.dll') {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
        if ((Get-Content -LiteralPath .\COMPONENTS.sha256) -notcontains "$hash  $file") {
            throw "Wrong $file. Extract the complete ZIP into an empty folder."
        }
    }
    $version = & .\phoecord.exe --version
    if ($LASTEXITCODE -ne 0 -or "$version".Trim() -cne "phoecord 1.4.0+$id") { throw 'Unexpected CLI identity' }
    Write-Host $version
    & .\phoecord.exe enable translate
    if ($LASTEXITCODE -ne 0) { throw 'Could not enable Translate' }
    & .\phoecord.exe launch --channel phoenix --build installed --transport proxy
    if ($LASTEXITCODE -ne 0) { throw 'Phoenix launch failed' }
} finally { Pop-Location }
