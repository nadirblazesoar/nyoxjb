# Screenshots for the site (site/assets/img/*.jpg and site/assets/og.jpg) and the README
# (docs/screenshots/*.png).
#
# Renders the pages of a built valtrix.exe with its offline demo data (the developer
# screenshot mode, see README "Developer screenshots") and converts them.
# The exe is copied to a temporary folder with a portable.flag next to it, so your own
# settings and data are neither used nor touched.
#
#   powershell -File tools/site_screenshots.ps1 [-Exe target\release\valtrix.exe]
#
# After a release: run it, then update "Valtrix X.Y.Z" in the captions of site/index.html.
param(
    [string]$Exe = "target\release\valtrix.exe",
    [int]$Quality = 82,
    # Hub pages are cut above the sidebar's status pills: those depend on the machine
    # (a running copy of Valtrix holds the hotkey), the rest of the page does not.
    [int]$PageHeight = 688,
    [int]$OverlayHeight = 900
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$repo = Split-Path -Parent $PSScriptRoot
$exePath = (Resolve-Path (Join-Path $repo $Exe)).Path
$img = Join-Path $repo "site\assets\img"
$docs = Join-Path $repo "docs\screenshots"
$work = Join-Path ([System.IO.Path]::GetTempPath()) "valtrix-site-shots"
if (Test-Path $work) { Remove-Item -Recurse -Force $work -Confirm:$false }
New-Item -ItemType Directory -Force (Join-Path $work "app") | Out-Null
New-Item -ItemType Directory -Force $img | Out-Null
Copy-Item $exePath (Join-Path $work "app\valtrix.exe")
New-Item -ItemType File (Join-Path $work "app\portable.flag") | Out-Null

# Runs the app once in screenshot mode; returns the folder with hub.png / overlay.png.
function Invoke-Shot([string]$Name, [hashtable]$Vars) {
    $out = Join-Path $work $Name
    New-Item -ItemType Directory -Force $out | Out-Null
    $all = @{ VALTRIX_DEV_SHOT = $out; VALTRIX_DEV_LANG = "en"; VALTRIX_DEV_THEME = "valtrix" }
    foreach ($k in $Vars.Keys) { $all[$k] = $Vars[$k] }
    foreach ($k in $all.Keys) { Set-Item -Path "env:$k" -Value $all[$k] }
    try {
        Start-Process -FilePath (Join-Path $work "app\valtrix.exe") -Wait
    } finally {
        foreach ($k in $all.Keys) { Remove-Item -Path "env:$k" -ErrorAction SilentlyContinue }
    }
    return $out
}

# A crop of a screenshot (from its top-left corner unless $Left / $Top say otherwise), saved
# as JPEG or PNG by the name of $Out.
function Save-Crop([string]$Png, [string]$Out, [int]$Width, [int]$Height, [int]$Left = 0, [int]$Top = 0) {
    if (-not (Test-Path $Png)) { throw "missing screenshot: $Png" }
    $src = [System.Drawing.Image]::FromFile($Png)
    try {
        if ($src.Width -lt $Left + $Width -or $src.Height -lt $Top + $Height) {
            throw "$Png is $($src.Width)x$($src.Height), expected at least $($Left + $Width)x$($Top + $Height)"
        }
        $bmp = New-Object System.Drawing.Bitmap $Width, $Height
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $rect = New-Object System.Drawing.Rectangle 0, 0, $Width, $Height
        $from = New-Object System.Drawing.Rectangle $Left, $Top, $Width, $Height
        $g.DrawImage($src, $rect, $from, [System.Drawing.GraphicsUnit]::Pixel)
        if ($Out.EndsWith(".png")) {
            $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
        } else {
            $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
            $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
            $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), ([long]$Quality)
            $bmp.Save($Out, $codec, $ep)
        }
        $g.Dispose(); $bmp.Dispose()
    } finally {
        $src.Dispose()
    }
    "{0}: {1:N0} KB" -f (Split-Path -Leaf $Out), ((Get-Item $Out).Length / 1KB)
}

$pages = @(
    # readme: the file in docs/screenshots. Without site = $false the site gets the page too.
    # The whole dashboard, down to the build card.
    @{ name = "dashboard"; readme = "dashboard"; height = 1408; vars = @{ VALTRIX_DEV_PAGE = "dashboard"; VALTRIX_DEV_TALL = "1" } },
    # The economy page needs a few seconds to load its data and icons.
    @{ name = "economy"; readme = "economy"; vars = @{ VALTRIX_DEV_PAGE = "economy"; VALTRIX_DEV_SHOT_AT = "7" } },
    @{ name = "build"; readme = "build"; vars = @{ VALTRIX_DEV_PAGE = "build" } },
    # Parts of the Build page, cut out of the whole page (left / top / width / height). The item tooltip is
    # shown without a pointer over the slot; the tree is the card under the skills.
    @{ name = "tooltip"; readme = "build-tooltip"; left = 240; top = 460; width = 864; height = 670; vars = @{ VALTRIX_DEV_PAGE = "build"; VALTRIX_DEV_TIP = "BodyArmour"; VALTRIX_DEV_TALL = "1" } },
    @{ name = "tree"; readme = "build-tree"; left = 240; top = 470; width = 864; height = 690; vars = @{ VALTRIX_DEV_PAGE = "build"; VALTRIX_DEV_TAB = "tree"; VALTRIX_DEV_TALL = "1" } },
    @{ name = "compare"; readme = "build-compare"; site = $false; vars = @{ VALTRIX_DEV_PAGE = "build"; VALTRIX_DEV_BUILD = "compare" } },
    @{ name = "craft"; readme = "crafting"; vars = @{ VALTRIX_DEV_PAGE = "craft" } },
    # The assistant with a pasted item and two goals, down to the "usable now" row.
    @{ name = "assist"; readme = "crafting-assistant"; site = $false; height = 990; vars = @{ VALTRIX_DEV_PAGE = "craft"; VALTRIX_DEV_TAB = "assist"; VALTRIX_DEV_TALL = "1" } },
    @{ name = "mechanics"; readme = "mechanics"; vars = @{ VALTRIX_DEV_PAGE = "mechanics" } },
    @{ name = "nord"; readme = "theme-nord"; site = $false; vars = @{ VALTRIX_DEV_PAGE = "dashboard"; VALTRIX_DEV_THEME = "nord" } }
)
foreach ($p in $pages) {
    $dir = Invoke-Shot $p.name $p.vars
    $hub = Join-Path $dir "hub.png"
    $h = if ($p.height) { $p.height } else { $PageHeight }
    $w = if ($p.width) { $p.width } else { 1120 }
    $left = if ($p.left) { $p.left } else { 0 }
    $top = if ($p.top) { $p.top } else { 0 }
    if ($p.site -ne $false) { Save-Crop $hub (Join-Path $img "$($p.name).jpg") $w $h $left $top }
    Save-Crop $hub (Join-Path $docs "$($p.readme).png") $w $h $left $top
}

$dir = Invoke-Shot "overlay" @{ VALTRIX_DEV_PAGE = "pricecheck"; VALTRIX_DEV_ITEM = "0"; VALTRIX_DEV_TALL = "1"; VALTRIX_DEV_STYLE = "detailed" }
Save-Crop (Join-Path $dir "overlay.png") (Join-Path $img "overlay.jpg") 420 $OverlayHeight
Save-Crop (Join-Path $dir "overlay.png") (Join-Path $docs "price-check.png") 420 $OverlayHeight

# The other looks, README only.
foreach ($look in @(@{ name = "minimal"; height = 900 }, @{ name = "game"; height = 1000 })) {
    $dir = Invoke-Shot "overlay-$($look.name)" @{ VALTRIX_DEV_PAGE = "pricecheck"; VALTRIX_DEV_ITEM = "0"; VALTRIX_DEV_TALL = "1"; VALTRIX_DEV_STYLE = $look.name }
    Save-Crop (Join-Path $dir "overlay.png") (Join-Path $docs "price-check-$($look.name).png") 420 $look.height
}

# Open Graph preview: the dashboard at 1200 px, top 630 px.
$dir = Invoke-Shot "og" @{ VALTRIX_DEV_PAGE = "dashboard"; VALTRIX_DEV_WIDTH = "1200" }
Save-Crop (Join-Path $dir "hub.png") (Join-Path $repo "site\assets\og.jpg") 1200 630

Remove-Item -Recurse -Force $work -Confirm:$false
