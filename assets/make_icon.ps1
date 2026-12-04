param([string]$OutDir)
Add-Type -AssemblyName System.Drawing

function New-RoundedPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function Fill-Key($g, [float]$x, [float]$y, [float]$w, [float]$h, $top, $bottom, [float]$r) {
    $path = New-RoundedPath $x $y $w $h $r
    $rect = New-Object Drawing.RectangleF $x, $y, $w, $h
    $br = New-Object Drawing.Drawing2D.LinearGradientBrush $rect, $top, $bottom, 90
    $g.FillPath($br, $path)
    $pen = New-Object Drawing.Pen ([Drawing.Color]::FromArgb(200, 223, 229, 245)), ([Math]::Max(1, $w * 0.06))
    $g.DrawPath($pen, $path)
}

$S = 256
$bmp = New-Object Drawing.Bitmap $S, $S, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = 'AntiAlias'
$g.Clear([Drawing.Color]::Transparent)

# corpo
$body = New-RoundedPath 16 8 224 240 36
$br = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.RectangleF 16, 8, 224, 240), ([Drawing.Color]::FromArgb(255, 0x3a, 0x51, 0xad)), ([Drawing.Color]::FromArgb(255, 0x0b, 0x12, 0x40)), 90
$g.FillPath($br, $body)
$g.DrawPath((New-Object Drawing.Pen ([Drawing.Color]::FromArgb(255, 10, 12, 30)), 10), $body)
$g.DrawPath((New-Object Drawing.Pen ([Drawing.Color]::FromArgb(255, 0xdf, 0xe5, 0xf5)), 6), $body)

# visor
$disp = New-RoundedPath 42 34 172 54 10
$g.FillPath((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 0x07, 0x0b, 0x22))), $disp)
$g.DrawPath((New-Object Drawing.Pen ([Drawing.Color]::FromArgb(160, 0xdf, 0xe5, 0xf5)), 3), $disp)
# "dígitos" estilizados no visor
$gold = [Drawing.Color]::FromArgb(255, 0xf2, 0xd2, 0x7a)
$g.FillRectangle((New-Object Drawing.SolidBrush $gold), 150, 52, 48, 18)

# teclas 3x3 + coluna de operação
$blueTop = [Drawing.Color]::FromArgb(255, 0x4a, 0x5f, 0xc0)
$blueBot = [Drawing.Color]::FromArgb(255, 0x15, 0x20, 0x60)
$kw = 37; $kh = 36; $gap = 8; $x0 = 43; $y0 = 106
for ($row = 0; $row -lt 3; $row++) {
    for ($col = 0; $col -lt 3; $col++) {
        Fill-Key $g ($x0 + $col * ($kw + $gap)) ($y0 + $row * ($kh + $gap)) $kw $kh $blueTop $blueBot 7
    }
}
# tecla "=" dourada (coluna da direita, altura dupla na parte de baixo)
$ex = $x0 + 3 * ($kw + $gap)
Fill-Key $g $ex $y0 $kw $kh ([Drawing.Color]::FromArgb(255, 0x6a, 0x55, 0xc8)) ([Drawing.Color]::FromArgb(255, 0x22, 0x18, 0x60)) 7
Fill-Key $g $ex ($y0 + $kh + $gap) $kw ($kh * 2 + $gap) ([Drawing.Color]::FromArgb(255, 0xf0, 0xc8, 0x60)) ([Drawing.Color]::FromArgb(255, 0x7a, 0x55, 0x12)) 7
# símbolo "=" na tecla dourada
$eqY = $y0 + $kh + $gap + ($kh * 2 + $gap) / 2
$dark = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 0x3a, 0x26, 0x05))
$g.FillRectangle($dark, $ex + 9, $eqY - 10, 19, 6)
$g.FillRectangle($dark, $ex + 9, $eqY + 4, 19, 6)
$g.Dispose()

$bmp.Save((Join-Path $OutDir 'icon.png'), [Drawing.Imaging.ImageFormat]::Png)

# ICO com várias resoluções (entradas PNG)
$sizes = 16, 24, 32, 48, 64, 128, 256
$pngs = foreach ($s in $sizes) {
    $b = New-Object Drawing.Bitmap $s, $s, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $gg = [Drawing.Graphics]::FromImage($b)
    $gg.InterpolationMode = 'HighQualityBicubic'; $gg.SmoothingMode = 'AntiAlias'; $gg.PixelOffsetMode = 'HighQuality'
    $gg.DrawImage($bmp, 0, 0, $s, $s); $gg.Dispose()
    $ms = New-Object IO.MemoryStream; $b.Save($ms, [Drawing.Imaging.ImageFormat]::Png); , $ms.ToArray()
}
$out = New-Object IO.MemoryStream
$w = New-Object IO.BinaryWriter $out
$w.Write([UInt16]0); $w.Write([UInt16]1); $w.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]; $d = $pngs[$i]
    $w.Write([byte]($s % 256)); $w.Write([byte]($s % 256)); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([UInt16]1); $w.Write([UInt16]32); $w.Write([UInt32]$d.Length); $w.Write([UInt32]$offset)
    $offset += $d.Length
}
foreach ($d in $pngs) { $w.Write($d) }
[IO.File]::WriteAllBytes((Join-Path $OutDir 'icon.ico'), $out.ToArray())
"ok"
