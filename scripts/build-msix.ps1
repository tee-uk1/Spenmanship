# Builds an MSIX package of Spenmanship.
#
#   scripts\build-msix.ps1              Test package for your own PC, signed with a local test certificate.
#   scripts\build-msix.ps1 -Store       Unsigned package for uploading to the Microsoft Store
#                                       (the Store signs it). Needs the "store" values in
#                                       packaging\msix\identity.json.
#   -SkipBuild                          Reuse the existing release build instead of rebuilding.
#
# Output goes to src-tauri\target\msix\.

param(
    [switch]$Store,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'src-tauri\target\msix'
$stage = Join-Path $out 'stage'

# --- Windows SDK tools ---------------------------------------------------------
$sdkBin = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory -Filter '10.*' -ErrorAction SilentlyContinue |
    Where-Object { Test-Path (Join-Path $_.FullName 'x64\makeappx.exe') } |
    Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (-not $sdkBin) { throw 'makeappx.exe not found. Install the Windows 10/11 SDK (it comes with the Visual Studio C++ Build Tools).' }
$makeappx = Join-Path $sdkBin.FullName 'x64\makeappx.exe'
$makepri = Join-Path $sdkBin.FullName 'x64\makepri.exe'
$signtool = Join-Path $sdkBin.FullName 'x64\signtool.exe'

# --- Version and identity --------------------------------------------------------
$conf = Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
$semver = $conf.version -replace '[-+].*$', ''
$parts = $semver.Split('.')
if ($parts.Count -ne 3) { throw "Unexpected version '$($conf.version)' in tauri.conf.json (expected x.y.z)." }
# The Store requires the fourth number to be 0.
$version = "$semver.0"

$ids = Get-Content (Join-Path $root 'packaging\msix\identity.json') -Raw | ConvertFrom-Json
$id = if ($Store) { $ids.store } else { $ids.test }
foreach ($p in 'identityName', 'publisher', 'publisherDisplayName') {
    if (-not $id.$p -or $id.$p -like 'FILL-IN*') {
        throw "packaging\msix\identity.json: fill in store.$p from Partner Center (Product identity page) first."
    }
}

# --- Release build ---------------------------------------------------------------
$exe = Join-Path $root 'src-tauri\target\release\spenmanship.exe'
if (-not $SkipBuild) {
    Push-Location $root
    try {
        & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'with-build-env.ps1') npx tauri build --no-bundle
        if ($LASTEXITCODE -ne 0) { throw "Release build failed (exit $LASTEXITCODE)." }
    } finally { Pop-Location }
}
if (-not (Test-Path $exe)) { throw "No release build at $exe. Run without -SkipBuild." }

# --- Stage the package folder -------------------------------------------------------
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'Assets') | Out-Null
Copy-Item $exe $stage

# The AI engine (llama.cpp) and the Parakeet engine (sherpa-onnx, ONNX Runtime)
# are DLLs that must sit next to the exe.
$dlls = Get-ChildItem (Split-Path $exe) -Filter '*.dll' |
    Where-Object { $_.Name -match '^(llama|ggml|onnxruntime|sherpa-onnx-c-api)' }
foreach ($required in 'llama.dll', 'sherpa-onnx-c-api.dll', 'onnxruntime.dll') {
    if (-not ($dlls | Where-Object Name -eq $required)) { throw "$required is missing from the release build." }
}
$dlls | Copy-Item -Destination $stage

# Models that ship inside the package (spenmanship.exe looks in .\models).
& (Join-Path $PSScriptRoot 'fetch-bundled-models.ps1')
if ($LASTEXITCODE -and $LASTEXITCODE -ne 0) { throw 'Could not get the bundled models.' }
$modelsOut = Join-Path $stage 'models'
New-Item -ItemType Directory -Force $modelsOut | Out-Null
Get-ChildItem (Join-Path $root 'src-tauri\target\bundled-models') -File | Where-Object { $_.Extension -ne '.part' } |
    Copy-Item -Destination $modelsOut

# Licence texts the bundled models and engine require us to ship.
Copy-Item (Join-Path $root 'packaging\licenses') (Join-Path $stage 'licenses') -Recurse
Copy-Item (Join-Path $root 'THIRD_PARTY_LICENSES.md'), (Join-Path $root 'LICENSE') (Join-Path $stage 'licenses')

# Tile and taskbar icons in every size Windows asks for (made by render-msix-assets.ps1).
$assets = Join-Path $root 'packaging\msix\Assets'
if (-not (Test-Path (Join-Path $assets 'Square44x44Logo.targetsize-48_altform-unplated.png'))) {
    throw 'packaging\msix\Assets is incomplete. Run scripts\render-msix-assets.ps1.'
}
Copy-Item (Join-Path $assets '*.png') (Join-Path $stage 'Assets')

$manifest = Get-Content (Join-Path $root 'packaging\msix\AppxManifest.xml') -Raw
$manifest = $manifest.Replace('{{IDENTITY_NAME}}', [Security.SecurityElement]::Escape($id.identityName))
$manifest = $manifest.Replace('{{PUBLISHER}}', [Security.SecurityElement]::Escape($id.publisher))
$manifest = $manifest.Replace('{{PUBLISHER_DISPLAY_NAME}}', [Security.SecurityElement]::Escape($id.publisherDisplayName))
$manifest = $manifest.Replace('{{VERSION}}', $version)
[IO.File]::WriteAllText((Join-Path $stage 'AppxManifest.xml'), $manifest, (New-Object Text.UTF8Encoding $false))

# --- Resource index (resources.pri) ------------------------------------------------
# Without it Windows only sees the plain logo files and ignores the sized and
# unplated variants. Index just the manifest and Assets (in a separate folder with
# the same layout), so makepri doesn't walk the 1 GB of models.
$priRoot = Join-Path $out 'pri'
if (Test-Path $priRoot) { Remove-Item $priRoot -Recurse -Force }
New-Item -ItemType Directory -Force $priRoot | Out-Null
Copy-Item (Join-Path $stage 'Assets') (Join-Path $priRoot 'Assets') -Recurse
Copy-Item (Join-Path $stage 'AppxManifest.xml') $priRoot
$priConfig = Join-Path $out 'priconfig.xml'
& $makepri createconfig /cf $priConfig /dq en-GB /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed (exit $LASTEXITCODE)." }
# The default config splits scale variants into resources.scale-*.pri for bundles;
# this is a single package, so keep everything in one resources.pri.
$cfg = [xml](Get-Content $priConfig -Raw)
$cfg.SelectNodes('//packaging') | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$cfg.Save($priConfig)
& $makepri new /pr $priRoot /cf $priConfig /mn (Join-Path $priRoot 'AppxManifest.xml') /of (Join-Path $stage 'resources.pri') /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri new failed (exit $LASTEXITCODE)." }
Remove-Item $priRoot -Recurse -Force

# --- Pack ----------------------------------------------------------------------------
$suffix = if ($Store) { 'store' } else { 'test' }
$msix = Join-Path $out "Spenmanship_${version}_x64_$suffix.msix"
& $makeappx pack /o /h SHA256 /d $stage /p $msix | Out-Host
if ($LASTEXITCODE -ne 0) { throw "makeappx failed (exit $LASTEXITCODE)." }

if ($Store) {
    Write-Host ''
    Write-Host "Store package: $msix"
    Write-Host 'Upload it in Partner Center > your app > Packages. The Store signs it for you.'
    exit 0
}

# --- Sign the test package with a local test certificate ---------------------------
$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $id.publisher -and $_.NotAfter -gt (Get-Date) } |
    Sort-Object NotAfter -Descending | Select-Object -First 1
if (-not $cert) {
    Write-Host "Creating test signing certificate '$($id.publisher)' in your personal certificate store..."
    $cert = New-SelfSignedCertificate -Type Custom -Subject $id.publisher -KeyUsage DigitalSignature `
        -FriendlyName 'Spenmanship MSIX test signing' -CertStoreLocation Cert:\CurrentUser\My `
        -NotAfter (Get-Date).AddYears(3) `
        -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
}
$cer = Join-Path $out 'Spenmanship_test_certificate.cer'
Export-Certificate -Cert $cert -FilePath $cer | Out-Null

& $signtool sign /fd SHA256 /sha1 $cert.Thumbprint $msix | Out-Host
if ($LASTEXITCODE -ne 0) { throw "signtool failed (exit $LASTEXITCODE)." }

Write-Host ''
Write-Host "Test package: $msix"
Write-Host 'To install it on this PC:'
Write-Host "  1. Once only, in an administrator PowerShell, trust the test certificate:"
Write-Host "       Import-Certificate -FilePath '$cer' -CertStoreLocation Cert:\LocalMachine\TrustedPeople"
Write-Host "  2. Add-AppxPackage '$msix'"
