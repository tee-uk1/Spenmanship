# Render packaging/store/box-art.svg to docs/store-screenshots/box-art-1080.png
# (Partner Center > Store listings > Store logos > 1:1 box art) using headless Edge.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$svg = Join-Path $root 'packaging\store\box-art.svg'
$out = Join-Path $root 'docs\store-screenshots\box-art-1080.png'
$edge = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) { throw 'Microsoft Edge was not found.' }

$tmp = Join-Path ([IO.Path]::GetTempPath()) "spen-box-art-$PID"
New-Item -ItemType Directory -Force $tmp | Out-Null
$html = Join-Path $tmp 'box-art.html'
$body = Get-Content $svg -Raw
[IO.File]::WriteAllText($html, "<!doctype html><html><body style='margin:0;overflow:hidden'>$body</body></html>")
& $edge --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 --window-size=1080,1080 `
    "--user-data-dir=$tmp\profile" "--screenshot=$out" ([Uri]$html).AbsoluteUri | Out-Null
Start-Sleep -Seconds 1
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
if (-not (Test-Path $out)) { throw 'Edge did not produce the image.' }
"Saved $out"
