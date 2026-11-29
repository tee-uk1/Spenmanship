# Runs a command with the C++ compiler environment loaded.
#
# whisper.cpp is built with CMake + Ninja inside the Visual Studio developer
# environment. This works even when CMake's own Visual Studio detection fails
# (for example with brand-new Build Tools versions).
#
# Usage: powershell -ExecutionPolicy Bypass -File scripts\with-build-env.ps1 <command> [args...]

$ErrorActionPreference = 'Stop'
$cmd = $args

# Fresh PATH (tools installed by winget may not be on it yet in old windows).
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' +
            [Environment]::GetEnvironmentVariable('Path', 'User') + ";$env:USERPROFILE\.cargo\bin"

if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $installer = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer"
    $env:Path = "$installer;$env:Path"   # the dev shell itself calls vswhere
    $vswhere = Join-Path $installer 'vswhere.exe'
    $vs = & $vswhere -latest -all -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vs) { throw 'Visual Studio C++ Build Tools not found. Run scripts\setup-windows.ps1 first.' }
    $devShell = Join-Path $vs 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll'
    Import-Module $devShell
    Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' | Out-Null
}

$env:CMAKE_GENERATOR = 'Ninja'
if (-not $env:LIBCLANG_PATH -and (Test-Path 'C:\Program Files\LLVM\bin\libclang.dll')) {
    $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'
}
if ($env:VULKAN_SDK -eq $null) {
    $sdk = Get-ChildItem 'C:\VulkanSDK' -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
    if ($sdk) { $env:VULKAN_SDK = $sdk.FullName }
}

$exe = $cmd[0]
$rest = @()
if ($cmd.Count -gt 1) { $rest = $cmd[1..($cmd.Count - 1)] }
& $exe @rest
exit $LASTEXITCODE
