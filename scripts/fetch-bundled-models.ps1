# Downloads the models that ship inside the Spenmanship package, so it works
# offline from the first launch: the default speech model and the default AI
# tidy-up model. Each file is checked against the SHA-256 in
# src-tauri\src\models\registry.json. Files already present and correct are kept.
#
# Output: src-tauri\target\bundled-models\ (not committed to git; ~1.3 GB)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root 'src-tauri\target\bundled-models'
$bundled = @('whisper-small.en-q5_1', 'qwen2.5-1.5b-instruct-q4_k_m')

$registry = Get-Content (Join-Path $root 'src-tauri\src\models\registry.json') -Raw | ConvertFrom-Json
New-Item -ItemType Directory -Force $dest | Out-Null

foreach ($id in $bundled) {
    $m = $registry | Where-Object { $_.id -eq $id }
    if (-not $m) { throw "Model '$id' is not in registry.json." }
    $file = Join-Path $dest $m.file

    if ((Test-Path $file) -and (Get-Item $file).Length -eq $m.size) {
        $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
        if ($hash -eq $m.sha256) { Write-Host "OK (already here): $($m.file)"; continue }
    }

    # Reuse a copy the app already downloaded, if there is one.
    $appCopy = Join-Path $env:LOCALAPPDATA "app.spenmanship.desktop\models\$($m.file)"
    if ((Test-Path $appCopy) -and (Get-Item $appCopy).Length -eq $m.size) {
        Copy-Item $appCopy "$file.part" -Force
    } else {
        Write-Host "Downloading $($m.name) ($([math]::Round($m.size / 1MB)) MB)..."
        & curl.exe -L --fail --progress-bar -o "$file.part" $m.url
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $($m.url)" }
    }
    $hash = (Get-FileHash "$file.part" -Algorithm SHA256).Hash.ToLower()
    if ($hash -ne $m.sha256) {
        Remove-Item "$file.part"
        throw "$($m.file) failed its SHA-256 check and was deleted."
    }
    Move-Item "$file.part" $file -Force
    Write-Host "OK: $($m.file)"
}
