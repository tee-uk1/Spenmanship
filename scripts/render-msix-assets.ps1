# Makes the MSIX tile and taskbar icons in packaging\msix\Assets\ from
# src-tauri\icons\icon.png (512x512, generated from app-icon.svg by `tauri icon`).
#
# Windows picks the right file for each place it shows the icon:
#   *.targetsize-N_altform-unplated   taskbar, Start's app list, Alt+Tab, Task Manager.
#                                     "Unplated" means drawn as-is, full size, instead of
#                                     shrunk onto a coloured square.
#   *.scale-N                         Start tiles and the Store logo on high-DPI screens.
# build-msix.ps1 indexes these into resources.pri, which is how Windows finds them.
#
# Re-run after changing the app icon, then commit the PNGs.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $root 'src-tauri\icons\icon.png'
$out = Join-Path $root 'packaging\msix\Assets'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force $out | Out-Null

$source = [Drawing.Image]::FromFile($src)
function Save-Icon([string]$name, [int]$size) {
    $bmp = New-Object Drawing.Bitmap $size, $size, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CompositingMode = 'SourceCopy'
    $g.CompositingQuality = 'HighQuality'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.SmoothingMode = 'HighQuality'
    $attrs = New-Object Drawing.Imaging.ImageAttributes
    $attrs.SetWrapMode([Drawing.Drawing2D.WrapMode]::TileFlipXY) # no faded edges
    $g.DrawImage($source, (New-Object Drawing.Rectangle 0, 0, $size, $size), 0, 0, $source.Width, $source.Height, 'Pixel', $attrs)
    $g.Dispose()
    $bmp.Save((Join-Path $out $name), [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

try {
    # Base logos the manifest names (these count as the 100% scale).
    $base = @{ 'StoreLogo' = 50; 'Square44x44Logo' = 44; 'Square71x71Logo' = 71; 'Square150x150Logo' = 150 }
    foreach ($logo in $base.Keys) {
        Save-Icon "$logo.png" $base[$logo]
        foreach ($scale in 125, 150, 200, 400) {
            $px = [int][math]::Round($base[$logo] * $scale / 100)
            if ($px -le $source.Width) { Save-Icon "$logo.scale-$scale.png" $px }
        }
    }
    # Taskbar / app list icons, drawn without a plate, for dark and light taskbars.
    foreach ($size in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) {
        Save-Icon "Square44x44Logo.targetsize-${size}_altform-unplated.png" $size
        Save-Icon "Square44x44Logo.targetsize-${size}_altform-lightunplated.png" $size
    }
} finally {
    $source.Dispose()
}
"Saved $((Get-ChildItem $out).Count) images to $out"
