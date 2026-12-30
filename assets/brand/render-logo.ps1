# Renders the Openotch brand mark from hand-authored vector geometry.
# Uses System.Drawing: draws in 1024-unit space at 4x supersampling, then
# downscales to each output size. Also writes the multi-frame application ICO
# and a light/dark contact sheet.
#
# Usage (from anywhere):
#   powershell -NoProfile -ExecutionPolicy Bypass -File assets\brand\render-logo.ps1

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$AppRoot = (Resolve-Path (Join-Path $ScriptDir '..\..')).Path
$IcoPath = Join-Path $AppRoot 'apps\openotch\openotch.ico'

# --- Geometry (1024-unit design space, identical to openotch-logo.svg) ---

function New-SquirclePath {
    param([single]$X, [single]$Y, [single]$Size, [single]$R, [single]$K)
    $x1 = $X + $Size
    $y1 = $Y + $Size
    $rk = $R * $K
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $p.StartFigure()
    $p.AddLine([single]($X + $R), $Y, [single]($x1 - $R), $Y)
    # top-right corner
    $p.AddBezier(
        [single]($x1 - $R), $Y,
        [single]($x1 - $R + $rk), $Y,
        $x1, [single]($Y + $R - $rk),
        $x1, [single]($Y + $R))
    $p.AddLine($x1, [single]($Y + $R), $x1, [single]($y1 - $R))
    # bottom-right corner
    $p.AddBezier(
        $x1, [single]($y1 - $R),
        $x1, [single]($y1 - $R + $rk),
        [single]($x1 - $R + $rk), $y1,
        [single]($x1 - $R), $y1)
    $p.AddLine([single]($x1 - $R), $y1, [single]($X + $R), $y1)
    # bottom-left corner
    $p.AddBezier(
        [single]($X + $R), $y1,
        [single]($X + $R - $rk), $y1,
        $X, [single]($y1 - $R + $rk),
        $X, [single]($y1 - $R))
    $p.AddLine($X, [single]($y1 - $R), $X, [single]($Y + $R))
    # top-left corner
    $p.AddBezier(
        $X, [single]($Y + $R),
        $X, [single]($Y + $R - $rk),
        [single]($X + $R - $rk), $Y,
        [single]($X + $R), $Y)
    $p.CloseFigure()
    return $p
}

function New-NotchPath {
    param([single]$X0, [single]$X1, [single]$Top, [single]$Bottom, [single]$R, [single]$K)
    $rk = $R * $K
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $p.StartFigure()
    $p.AddLine($X0, $Top, $X1, $Top)
    $p.AddLine($X1, $Top, $X1, [single]($Bottom - $R))
    # bottom-right corner
    $p.AddBezier(
        $X1, [single]($Bottom - $R),
        $X1, [single]($Bottom - $R + $rk),
        [single]($X1 - $R + $rk), $Bottom,
        [single]($X1 - $R), $Bottom)
    $p.AddLine([single]($X1 - $R), $Bottom, [single]($X0 + $R), $Bottom)
    # bottom-left corner
    $p.AddBezier(
        [single]($X0 + $R), $Bottom,
        [single]($X0 + $R - $rk), $Bottom,
        $X0, [single]($Bottom - $R + $rk),
        $X0, [single]($Bottom - $R))
    $p.AddLine($X0, [single]($Bottom - $R), $X0, $Top)
    $p.CloseFigure()
    return $p
}

function New-ColorBlend {
    param([single[]]$Positions, [System.Drawing.Color[]]$Colors)
    $blend = [System.Drawing.Drawing2D.ColorBlend]::new()
    $blend.Positions = $Positions
    $blend.Colors = $Colors
    return $blend
}

function Draw-Mark {
    param([System.Drawing.Graphics]$Graphics)

    $teal = [System.Drawing.Color]::FromArgb(45, 212, 232)
    $violet = [System.Drawing.Color]::FromArgb(139, 92, 246)

    $tileRect = [System.Drawing.RectangleF]::new(64, 64, 896, 896)
    $tile = New-SquirclePath 64 64 896 216 0.60
    $notch = New-NotchPath 288 736 64 300 118 0.60

    # Tile: deep charcoal/navy glass gradient (#141A24 -> #0A0C11).
    $fill = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        $tileRect,
        [System.Drawing.Color]::FromArgb(255, 20, 26, 36),
        [System.Drawing.Color]::FromArgb(255, 10, 12, 17),
        [single]45)
    $Graphics.FillPath($fill, $tile)
    $fill.Dispose()

    # Inner glow and rim stay inside the tile edge.
    $Graphics.SetClip($tile)

    $glowBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new($tileRect, $teal, $violet, [single]45)
    $glowBrush.InterpolationColors = New-ColorBlend @(0.0, 0.42, 0.58, 1.0) @(
        [System.Drawing.Color]::FromArgb(56, 45, 212, 232),
        [System.Drawing.Color]::FromArgb(0, 45, 212, 232),
        [System.Drawing.Color]::FromArgb(0, 139, 92, 246),
        [System.Drawing.Color]::FromArgb(66, 139, 92, 246))
    $Graphics.FillRectangle($glowBrush, $tileRect)
    $glowBrush.Dispose()

    $rimBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new($tileRect, $teal, $violet, [single]45)
    $rimBrush.InterpolationColors = New-ColorBlend @(0.0, 1.0) @(
        [System.Drawing.Color]::FromArgb(217, 45, 212, 232),
        [System.Drawing.Color]::FromArgb(217, 139, 92, 246))
    $rimPen = [System.Drawing.Pen]::new($rimBrush, [single]24)
    $rimPen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $Graphics.DrawPath($rimPen, $tile)
    $rimPen.Dispose()
    $rimBrush.Dispose()

    $Graphics.ResetClip()

    # Hanging notch capsule: near-white with a subtle vertical gradient.
    $notchRect = [System.Drawing.RectangleF]::new(288, 64, 448, 236)
    $notchBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        $notchRect,
        [System.Drawing.Color]::FromArgb(255, 255, 255, 255),
        [System.Drawing.Color]::FromArgb(255, 231, 237, 245),
        [single]90)
    $notchBrush.InterpolationColors = New-ColorBlend @(0.0, 0.5, 1.0) @(
        [System.Drawing.Color]::FromArgb(255, 255, 255, 255),
        [System.Drawing.Color]::FromArgb(255, 245, 247, 250),
        [System.Drawing.Color]::FromArgb(255, 231, 237, 245))
    $Graphics.FillPath($notchBrush, $notch)
    $notchBrush.Dispose()

    # Status dot halo: radial teal glow fading to transparent.
    $haloPath = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $haloPath.AddEllipse([single]408, [single]92, [single]208, [single]208)
    $halo = [System.Drawing.Drawing2D.PathGradientBrush]::new($haloPath)
    $halo.CenterPoint = [System.Drawing.PointF]::new(512, 196)
    $halo.CenterColor = [System.Drawing.Color]::FromArgb(255, 45, 212, 232)
    $halo.SurroundColors = [System.Drawing.Color[]]@([System.Drawing.Color]::FromArgb(0, 45, 212, 232))
    $haloBlend = [System.Drawing.Drawing2D.Blend]::new()
    $haloBlend.Positions = [single[]]@(0.0, 0.45, 1.0)
    $haloBlend.Factors = [single[]]@(0.50, 0.20, 0.0)
    $halo.Blend = $haloBlend
    $Graphics.FillPath($halo, $haloPath)
    $halo.Dispose()
    $haloPath.Dispose()

    # Status dot: teal-cyan gradient (#2DD4E8 -> #06B6D4).
    $dotRect = [System.Drawing.RectangleF]::new(462, 146, 100, 100)
    $dotBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        $dotRect,
        [System.Drawing.Color]::FromArgb(255, 45, 212, 232),
        [System.Drawing.Color]::FromArgb(255, 6, 182, 212),
        [single]45)
    $Graphics.FillEllipse($dotBrush, $dotRect)
    $dotBrush.Dispose()

    $tile.Dispose()
    $notch.Dispose()
}

function New-IconBitmap {
    param([int]$Size)
    $scale = 4
    $big = $Size * $scale

    $large = [System.Drawing.Bitmap]::new($big, $big, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($large)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $factor = [single]($big / 1024.0)
    $g.ScaleTransform($factor, $factor)
    Draw-Mark $g
    $g.Dispose()

    $out = [System.Drawing.Bitmap]::new($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $go = [System.Drawing.Graphics]::FromImage($out)
    $go.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $go.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $go.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $go.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $go.Clear([System.Drawing.Color]::Transparent)
    $attrs = [System.Drawing.Imaging.ImageAttributes]::new()
    $attrs.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $dest = [System.Drawing.Rectangle]::new(0, 0, $Size, $Size)
    $go.DrawImage($large, $dest, 0, 0, $big, $big, [System.Drawing.GraphicsUnit]::Pixel, $attrs)
    $attrs.Dispose()
    $go.Dispose()
    $large.Dispose()
    return $out
}

function Save-Png {
    param([System.Drawing.Bitmap]$Bitmap, [string]$Path)
    $Bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
}

# --- ICO encoding ---

function Get-DibBytes {
    param([System.Drawing.Bitmap]$Bitmap)
    $w = $Bitmap.Width
    $h = $Bitmap.Height
    $maskStride = [int]([math]::Floor(($w + 31) / 32) * 4)
    $xorSize = $w * $h * 4
    $andSize = $maskStride * $h
    $ms = [System.IO.MemoryStream]::new()
    $bw = [System.IO.BinaryWriter]::new($ms)
    $bw.Write([uint32]40)
    $bw.Write([int32]$w)
    $bw.Write([int32]($h * 2))
    $bw.Write([uint16]1)
    $bw.Write([uint16]32)
    $bw.Write([uint32]0)
    $bw.Write([uint32]($xorSize + $andSize))
    $bw.Write([int32]0)
    $bw.Write([int32]0)
    $bw.Write([uint32]0)
    $bw.Write([uint32]0)
    for ($y = $h - 1; $y -ge 0; $y--) {
        for ($x = 0; $x -lt $w; $x++) {
            $c = $Bitmap.GetPixel($x, $y)
            $bw.Write([byte]$c.B)
            $bw.Write([byte]$c.G)
            $bw.Write([byte]$c.R)
            $bw.Write([byte]$c.A)
        }
    }
    for ($y = $h - 1; $y -ge 0; $y--) {
        $row = [byte[]]::new($maskStride)
        for ($x = 0; $x -lt $w; $x++) {
            if ($Bitmap.GetPixel($x, $y).A -lt 128) {
                $idx = [int][math]::Floor($x / 8)
                $row[$idx] = [byte]($row[$idx] -bor (0x80 -shr ($x % 8)))
            }
        }
        $bw.Write($row)
    }
    $bw.Flush()
    $bytes = $ms.ToArray()
    $bw.Dispose()
    $ms.Dispose()
    return ,$bytes
}

function Write-IcoFile {
    param([string]$Path, [object[]]$Frames)
    $sorted = @($Frames | Sort-Object Size)
    $fs = [System.IO.File]::Create($Path)
    $bw = [System.IO.BinaryWriter]::new($fs)
    $bw.Write([uint16]0)
    $bw.Write([uint16]1)
    $bw.Write([uint16]$sorted.Count)
    $offset = 6 + 16 * $sorted.Count
    foreach ($frame in $sorted) {
        $dim = 0
        if ($frame.Size -lt 256) { $dim = $frame.Size }
        $bw.Write([byte]$dim)
        $bw.Write([byte]$dim)
        $bw.Write([byte]0)
        $bw.Write([byte]0)
        $bw.Write([uint16]1)
        $bw.Write([uint16]32)
        $bw.Write([uint32]$frame.Data.Length)
        $bw.Write([uint32]$offset)
        $offset += $frame.Data.Length
    }
    foreach ($frame in $sorted) {
        $bw.Write([byte[]]$frame.Data)
    }
    $bw.Flush()
    $bw.Dispose()
    $fs.Dispose()
}

function New-SingleFrameIco {
    param([byte[]]$Directory, [int]$EntryIndex, [byte[]]$Data)
    $ms = [System.IO.MemoryStream]::new()
    $bw = [System.IO.BinaryWriter]::new($ms)
    $o = 6 + 16 * $EntryIndex
    $bw.Write([uint16]0)
    $bw.Write([uint16]1)
    $bw.Write([uint16]1)
    $bw.Write($Directory[$o])
    $bw.Write($Directory[$o + 1])
    $bw.Write($Directory[$o + 2])
    $bw.Write($Directory[$o + 3])
    $bw.Write([uint16]1)
    $bw.Write([uint16]32)
    $bw.Write([uint32]$Data.Length)
    $bw.Write([uint32]22)
    $bw.Write($Data)
    $bw.Flush()
    $bytes = $ms.ToArray()
    $bw.Dispose()
    $ms.Dispose()
    return ,$bytes
}

function Test-IcoFrame {
    param([System.Drawing.Icon]$Icon, [int]$Size)
    if ($Icon.Width -ne $Size -or $Icon.Height -ne $Size) {
        throw "ICO frame $Size did not load at its size: got $($Icon.Width)x$($Icon.Height)"
    }
    $bmp = $Icon.ToBitmap()
    if ($bmp.Width -ne $Size -or $bmp.Height -ne $Size) {
        throw "ICO frame $Size converted to $($bmp.Width)x$($bmp.Height)"
    }
    $opaque = 0
    for ($y = 0; $y -lt $bmp.Height; $y++) {
        for ($x = 0; $x -lt $bmp.Width; $x++) {
            if ($bmp.GetPixel($x, $y).A -gt 0) { $opaque++ }
        }
    }
    if ($opaque -eq 0) { throw "ICO frame $Size rendered empty" }
    if ($bmp.GetPixel(0, 0).A -ne 0) { throw "ICO frame $Size corner should be transparent" }
    $bmp.Dispose()
}

function Test-IcoFile {
    param([string]$Path, [int[]]$ExpectedSizes)
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    $count = [BitConverter]::ToUInt16($bytes, 4)
    $found = @()
    $entries = @{}
    for ($i = 0; $i -lt $count; $i++) {
        $o = 6 + 16 * $i
        $dim = [int]$bytes[$o]
        if ($dim -eq 0) { $dim = 256 }
        $found += $dim
        $entries[$dim] = $i
    }
    $expected = @($ExpectedSizes | Sort-Object)
    $actual = @($found | Sort-Object)
    if (($expected -join ',') -ne ($actual -join ',')) {
        throw "ICO directory mismatch: expected [$($expected -join ', ')], found [$($actual -join ', ')]"
    }
    foreach ($size in $ExpectedSizes) {
        if ($size -eq 256) {
            # System.Drawing.Icon treats a 256 entry (width byte 0) as smaller
            # than 128 during multi-frame selection, so load that frame through
            # a single-frame ICO stream built from the same directory entry.
            $idx = $entries[$size]
            $o = 6 + 16 * $idx
            $len = [int][BitConverter]::ToUInt32($bytes, $o + 8)
            $off = [int][BitConverter]::ToUInt32($bytes, $o + 12)
            $data = [byte[]]::new($len)
            [Array]::Copy($bytes, $off, $data, 0, $len)
            $single = New-SingleFrameIco $bytes $idx $data
            $stream = [System.IO.MemoryStream]::new($single, $false)
            $icon = [System.Drawing.Icon]::new($stream)
            Test-IcoFrame $icon $size
            $icon.Dispose()
            $stream.Dispose()
        } else {
            $icon = [System.Drawing.Icon]::new($Path, [System.Drawing.Size]::new($size, $size))
            Test-IcoFrame $icon $size
            $icon.Dispose()
        }
    }
    Write-Host ("ICO validated via .NET: frames [{0}]" -f ($(($ExpectedSizes | Sort-Object) -join ', ')))
}

# --- Preview contact sheet ---

function New-PreviewSheet {
    param([hashtable]$Bitmaps, [string]$Path)
    $sizes = @(16, 24, 32, 48, 64, 128, 256)
    $width = 1440
    $height = 884
    $sheet = [System.Drawing.Bitmap]::new($width, $height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($sheet)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.Clear([System.Drawing.Color]::FromArgb(255, 255, 255, 255))

    $titleFont = [System.Drawing.Font]::new('Segoe UI', [single]24, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $subFont = [System.Drawing.Font]::new('Segoe UI', [single]13, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $labelFont = [System.Drawing.Font]::new('Segoe UI', [single]12, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $numFont = [System.Drawing.Font]::new('Segoe UI', [single]12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $center = [System.Drawing.StringFormat]::new()
    $center.Alignment = [System.Drawing.StringAlignment]::Center

    $g.DrawString('Openotch brand mark', $titleFont, [System.Drawing.Brushes]::Black, [single]40, [single]20)
    $g.DrawString('Actual pixel sizes on light and dark surfaces: 16, 24, 32, 48, 64, 128, 256', $subFont, [System.Drawing.Brushes]::DimGray, [single]40, [single]54)

    $panels = @(
        @{ Y = 88; Back = [System.Drawing.Color]::FromArgb(255, 241, 243, 245); Border = [System.Drawing.Color]::FromArgb(255, 216, 220, 226); Text = [System.Drawing.Color]::FromArgb(255, 55, 65, 81); Num = [System.Drawing.Color]::FromArgb(255, 75, 85, 99); Name = 'Light' },
        @{ Y = 480; Back = [System.Drawing.Color]::FromArgb(255, 11, 11, 12); Border = [System.Drawing.Color]::FromArgb(255, 34, 34, 35); Text = [System.Drawing.Color]::FromArgb(255, 239, 237, 232); Num = [System.Drawing.Color]::FromArgb(255, 185, 182, 174); Name = 'Dark' }
    )
    $panelX = 32
    $panelW = 1376
    $panelH = 372
    $gap = 36
    $totalW = ($sizes | Measure-Object -Sum).Sum + $gap * ($sizes.Count - 1)
    $startX = [int]($panelX + ($panelW - $totalW) / 2)

    foreach ($panel in $panels) {
        $py = $panel.Y
        $backBrush = [System.Drawing.SolidBrush]::new($panel.Back)
        $g.FillRectangle($backBrush, $panelX, $py, $panelW, $panelH)
        $backBrush.Dispose()
        $borderPen = [System.Drawing.Pen]::new($panel.Border, [single]1)
        $g.DrawRectangle($borderPen, $panelX, $py, $panelW - 1, $panelH - 1)
        $borderPen.Dispose()
        $textBrush = [System.Drawing.SolidBrush]::new($panel.Text)
        $numBrush = [System.Drawing.SolidBrush]::new($panel.Num)
        $g.DrawString($panel.Name, $labelFont, $textBrush, [single]($panelX + 24), [single]($py + 18))

        $baseline = $py + 326
        $x = $startX
        foreach ($size in $sizes) {
            $bmp = $Bitmaps[$size]
            $g.DrawImageUnscaled($bmp, $x, $baseline - $size)
            $labelRect = [System.Drawing.RectangleF]::new($x - 20, $baseline + 14, $size + 40, 20)
            $g.DrawString([string]$size, $numFont, $numBrush, $labelRect, $center)
            $x += $size + $gap
        }
        $textBrush.Dispose()
        $numBrush.Dispose()
    }

    $center.Dispose()
    $titleFont.Dispose()
    $subFont.Dispose()
    $labelFont.Dispose()
    $numFont.Dispose()
    $g.Dispose()
    Save-Png $sheet $Path
    $sheet.Dispose()
}

# --- Main ---

Write-Host 'Rendering Openotch brand mark...'
$cache = @{}
foreach ($size in @(16, 24, 32, 48, 64, 128, 256)) {
    $cache[$size] = New-IconBitmap $size
}

foreach ($size in @(1024, 512, 256)) {
    $bmp = New-IconBitmap $size
    $outPath = Join-Path $ScriptDir ("openotch-logo-{0}.png" -f $size)
    Save-Png $bmp $outPath
    $bmp.Dispose()
    Write-Host ("Wrote {0}" -f $outPath)
}

$previewPath = Join-Path $ScriptDir 'openotch-logo-preview.png'
New-PreviewSheet $cache $previewPath
Write-Host ("Wrote {0}" -f $previewPath)

$frames = @()
foreach ($size in @(16, 24, 32, 48, 64, 128, 256)) {
    # Uncompressed 32-bit DIB frames load in every Windows and .NET icon API.
    $frames += [pscustomobject]@{ Size = $size; Data = (Get-DibBytes $cache[$size]) }
}
Write-IcoFile $IcoPath $frames
Write-Host ("Wrote {0}" -f $IcoPath)
Test-IcoFile $IcoPath @(16, 24, 32, 48, 64, 128, 256)

foreach ($size in $cache.Keys) { $cache[$size].Dispose() }
Write-Host 'Done.'
