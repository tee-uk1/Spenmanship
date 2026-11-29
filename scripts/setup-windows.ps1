# Spenmanship - Windows developer setup
#
# Checks for (and installs, via winget) everything needed to build Spenmanship:
#   - Rust (rustup, stable MSVC toolchain)
#   - Visual Studio 2022+ Build Tools with the C++ workload
#   - CMake
#   - LLVM / clang (needed to generate the whisper.cpp bindings)
#   - Node.js LTS (for the UI)
#   - Vulkan SDK (optional, only for GPU acceleration: run with -Gpu)
#
# Usage (from the project folder, in PowerShell):
#   powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1 -Gpu
#
# Windows may show "Do you want to allow this app to make changes?" prompts
# while installing. Click Yes. Safe to run more than once.

param([switch]$Gpu)

$ErrorActionPreference = 'Stop'

function Write-Step($msg) { Write-Host "`n==> $msg" -ForegroundColor Cyan }
function Write-Ok($msg)   { Write-Host "    OK: $msg" -ForegroundColor Green }
function Write-Todo($msg) { Write-Host "    Installing: $msg" -ForegroundColor Yellow }

function Update-SessionPath {
    $machine = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $user = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = "$machine;$user;$env:USERPROFILE\.cargo\bin"
}

function Install-WithWinget($id, $extra = @()) {
    $wgArgs = @('install', '--id', $id, '-e', '--accept-source-agreements', '--accept-package-agreements', '--silent') + $extra
    & winget @wgArgs
    if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne -1978335189) {
        # -1978335189 = "already installed / no newer version"
        throw "winget could not install $id (exit code $LASTEXITCODE)"
    }
    Update-SessionPath
}

if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    throw "winget was not found. Install 'App Installer' from the Microsoft Store, then run this script again."
}

Update-SessionPath

# --- Smart App Control ----------------------------------------------------------
# When it is on, Windows blocks the unsigned helper programs the build creates.
$sac = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState
if ($sac -eq 1) {
    Write-Host "`nWARNING: Smart App Control is ON. Windows will block the build with" -ForegroundColor Red
    Write-Host "'An Application Control policy has blocked this file'. See README step 1." -ForegroundColor Red
}

# --- Visual Studio Build Tools (C++) ---------------------------------------
Write-Step 'C++ build tools'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$hasVc = $false
if (Test-Path $vswhere) {
    $p = & $vswhere -all -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($p) { $hasVc = $true; Write-Ok "found at $p" }
}
if (-not $hasVc) {
    Write-Todo 'Visual Studio Build Tools with C++ (this is large and can take a while)'
    Install-WithWinget 'Microsoft.VisualStudio.2022.BuildTools' @('--override', '--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
}

# --- Rust -----------------------------------------------------------------------
Write-Step 'Rust'
if (Get-Command cargo -ErrorAction SilentlyContinue) {
    Write-Ok (& rustc --version)
} else {
    Write-Todo 'Rust (rustup)'
    Install-WithWinget 'Rustlang.Rustup'
    & rustup default stable-x86_64-pc-windows-msvc
    Write-Ok (& rustc --version)
}

# --- CMake ----------------------------------------------------------------------
Write-Step 'CMake'
if ((Get-Command cmake -ErrorAction SilentlyContinue) -or (Test-Path 'C:\Program Files\CMake\bin\cmake.exe')) {
    Write-Ok 'CMake is installed'
} else {
    Write-Todo 'CMake'
    Install-WithWinget 'Kitware.CMake'
}

# --- LLVM / clang ---------------------------------------------------------------
Write-Step 'LLVM / clang'
if ((Get-Command clang -ErrorAction SilentlyContinue) -or (Test-Path 'C:\Program Files\LLVM\bin\clang.exe')) {
    Write-Ok 'LLVM is installed'
} else {
    Write-Todo 'LLVM'
    Install-WithWinget 'LLVM.LLVM'
}

# --- Node.js --------------------------------------------------------------------
Write-Step 'Node.js'
if (Get-Command node -ErrorAction SilentlyContinue) {
    Write-Ok (& node --version)
} else {
    Write-Todo 'Node.js LTS'
    Install-WithWinget 'OpenJS.NodeJS.LTS'
}

# --- Vulkan SDK (optional) ------------------------------------------------------
if ($Gpu) {
    Write-Step 'Vulkan SDK (GPU acceleration)'
    if ($env:VULKAN_SDK -or (Test-Path 'C:\VulkanSDK')) {
        Write-Ok 'Vulkan SDK is installed'
    } else {
        Write-Todo 'Vulkan SDK'
        Install-WithWinget 'KhronosGroup.VulkanSDK'
    }
}

# --- Project dependencies -------------------------------------------------------
Write-Step 'Project packages'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    & npm install
    if ($LASTEXITCODE -ne 0) { throw 'npm install failed' }
    Write-Ok 'npm packages installed'
} finally {
    Pop-Location
}

Write-Host "`nAll set. Close this window, open a NEW PowerShell window in the project folder, and run:" -ForegroundColor Green
Write-Host '    npm run app' -ForegroundColor White
