# Generates apps/openotch/openotch.ico from the proportions in openotch.svg.
#
# The glyph is original: a near-black rounded square with one warm off-white
# bar, the collapsed-notch silhouette. It is rendered at every standard Windows
# icon size and packed into a PNG-compressed .ico (Vista and later).
#
# Run from the repository root with either shell:
#   powershell -NoProfile -File apps/openotch/assets/generate-icon.ps1
#   pwsh -File apps/openotch/assets/generate-icon.ps1
#
# Colours mirror docs/design.md: surface base #0B0B0C, primary text #EFEDE8.

[CmdletBinding()]
param(
    [string]$OutputPath = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrEmpty($OutputPath)) {
    $OutputPath = Join-Path (Split-Path -Parent $PSScriptRoot) 'openotch.ico'
}

Add-Type -AssemblyName System.Drawing

$sizes = @(16, 20, 24, 32, 40, 48, 64, 128, 256)
$surface = [System.Drawing.ColorTranslator]::FromHtml('#0B0B0C')
$barColor = [System.Drawing.ColorTranslator]::FromHtml('#EFEDE8')

function Add-RoundedRect {
    param(
        [System.Drawing.Drawing2D.GraphicsPath]$Path,
        [single]$X,
        [single]$Y,
        [single]$Width,
        [single]$Height,
        [single]$Radius
    )

    $diameter = [single][Math]::Min([Math]::Min($Radius * 2.0, $Width), $Height)
    $Path.AddArc($X, $Y, $diameter, $diameter, 180.0, 90.0)
    $Path.AddArc($X + $Width - $diameter, $Y, $diameter, $diameter, 270.0, 90.0)
    $Path.AddArc(
        $X + $Width - $diameter,
        $Y + $Height - $diameter,
        $diameter,
        $diameter,
        0.0,
        90.0
    )
    $Path.AddArc($X, $Y + $Height - $diameter, $diameter, $diameter, 90.0, 90.0)
    $Path.CloseFigure()
}

function New-IconPng {
    param([int]$Size)

    $bitmap = [System.Drawing.Bitmap]::new(
        $Size,
        $Size,
        [System.Drawing.Imaging.PixelFormat]::Format32bppArgb
    )
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $graphics.Clear([System.Drawing.Color]::Transparent)

        # openotch.svg uses a 256-unit canvas with an 8-unit inset and a
        # 240-unit body. Scale those proportions to the requested size.
        $inset = [Math]::Max(1.0, $Size * 8.0 / 256.0)
        $side = $Size - (2.0 * $inset)
        $bodyRadius = [single]($side * 56.0 / 240.0)

        $body = [System.Drawing.Drawing2D.GraphicsPath]::new()
        try {
            Add-RoundedRect -Path $body -X ([single]$inset) -Y ([single]$inset) `
                -Width ([single]$side) -Height ([single]$side) -Radius $bodyRadius
            $bodyBrush = [System.Drawing.SolidBrush]::new($surface)
            try {
                $graphics.FillPath($bodyBrush, $body)
            }
            finally {
                $bodyBrush.Dispose()
            }
        }
        finally {
            $body.Dispose()
        }

        $barWidth = [single]($side * 112.0 / 240.0)
        $barHeight = [single][Math]::Max(2.0, $side * 24.0 / 240.0)
        $barX = [single]($inset + ($side * 64.0 / 240.0))
        $barY = [single]($inset + ($side * 108.0 / 240.0))
        $barRadius = [single]($barHeight / 2.0)

        $bar = [System.Drawing.Drawing2D.GraphicsPath]::new()
        try {
            Add-RoundedRect -Path $bar -X $barX -Y $barY -Width $barWidth `
                -Height $barHeight -Radius $barRadius
            $barBrush = [System.Drawing.SolidBrush]::new($barColor)
            try {
                $graphics.FillPath($barBrush, $bar)
            }
            finally {
                $barBrush.Dispose()
            }
        }
        finally {
            $bar.Dispose()
        }

        $stream = [System.IO.MemoryStream]::new()
        try {
            $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
            return [pscustomobject]@{
                Size = $Size
                Bytes = $stream.ToArray()
            }
        }
        finally {
            $stream.Dispose()
        }
    }
    finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

$images = @(foreach ($size in $sizes) { New-IconPng -Size $size })

$outputFullPath = [System.IO.Path]::GetFullPath($OutputPath)
$outputDirectory = [System.IO.Path]::GetDirectoryName($outputFullPath)
if (-not [System.IO.Directory]::Exists($outputDirectory)) {
    [System.IO.Directory]::CreateDirectory($outputDirectory) | Out-Null
}

$file = [System.IO.File]::Create($outputFullPath)
$writer = [System.IO.BinaryWriter]::new($file)
try {
    # ICONDIR
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$images.Count)

    # ICONDIRENTRY for every image, then the PNG payloads.
    $offset = 6 + (16 * $images.Count)
    foreach ($image in $images) {
        $dimension = if ($image.Size -ge 256) { 0 } else { $image.Size }
        $writer.Write([byte]$dimension)
        $writer.Write([byte]$dimension)
        $writer.Write([byte]0)
        $writer.Write([byte]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$image.Bytes.Length)
        $writer.Write([uint32]$offset)
        $offset += $image.Bytes.Length
    }
    foreach ($image in $images) {
        $writer.Write($image.Bytes)
    }
}
finally {
    $writer.Dispose()
}

Write-Output "wrote $outputFullPath ($($images.Count) sizes)"
