# VirusTotal scan of a release, used by .github/workflows/release.yml and virustotal.yml.
#
# 1. Uploads valtrix.exe and the release zip to VirusTotal (public API, key in $env:VT_API_KEY).
# 2. Waits for the exe's analysis (up to ~10 min) and reads its detection counts.
# 3. Replaces the "### VirusTotal" section of the release notes with links to both reports.
# 4. Updates the VirusTotal badge in README.md on the default branch and pushes it
#    (skipped for pre-releases), so the README always shows the latest release's result.
#
# Needs: gh (GH_TOKEN), git, curl.exe; the job must have `contents: write`.
param(
    [Parameter(Mandatory)] [string] $Tag,
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Zip,
    [string] $Repo = $env:GITHUB_REPOSITORY
)
$ErrorActionPreference = "Stop"
if (-not $env:VT_API_KEY) { throw "VT_API_KEY is not set" }
$api = "https://www.virustotal.com/api/v3"

# One VirusTotal API call: returns @{ Code = <http status>; Json = <parsed body or $null>; Raw = <body> }.
function Invoke-VT([string[]] $CurlArgs) {
    $out = (curl.exe -s -w "`n%{http_code}" --header "x-apikey: $env:VT_API_KEY" @CurlArgs) -join "`n"
    $i = $out.LastIndexOf("`n")
    $raw = $out.Substring(0, [Math]::Max($i, 0))
    $json = $null
    try { $json = $raw | ConvertFrom-Json } catch { }
    @{ Code = [int]$out.Substring($i + 1); Json = $json; Raw = $raw }
}

# Uploads a file; returns the analysis id, or $null (the error is printed). The public
# API allows 4 requests a minute, so a 429 waits a minute and tries again.
function Send-File([string] $path) {
    for ($try = 1; $try -le 3; $try++) {
        $url = "$api/files"
        # Files over 32 MB need a one-off upload URL.
        if ((Get-Item $path).Length -gt 32MB) {
            $url = (Invoke-VT @("--url", "$api/files/upload_url")).Json.data
        }
        $r = Invoke-VT @("--request", "POST", "--url", $url, "--form", "file=@$path")
        if ($r.Code -eq 200) { return $r.Json.data.id }
        Write-Host "Upload of $(Split-Path $path -Leaf) answered HTTP $($r.Code): $($r.Raw)"
        if ($r.Code -ne 429) { break }
        Start-Sleep -Seconds 65
    }
    return $null
}

function Get-Sha256([string] $path) { (Get-FileHash -Algorithm SHA256 $path).Hash.ToLowerInvariant() }

$exeHash = Get-Sha256 $Exe
$zipHash = Get-Sha256 $Zip
$analysis = Send-File $Exe
Start-Sleep -Seconds 16
if (-not (Send-File $Zip)) { Write-Host "Zip upload failed; its link may show no report yet." }

# The exe's result: wait for the new analysis (poll every 30 s, the API allows 4 calls a
# minute); without one (upload refused or still running), use the file's last analysis.
$stats = $null
if ($analysis) {
    for ($i = 0; $i -lt 20; $i++) {
        Start-Sleep -Seconds 30
        $a = (Invoke-VT @("--url", "$api/analyses/$analysis")).Json
        if ($a.data.attributes.status -eq "completed") { $stats = $a.data.attributes.stats; break }
        Write-Host "Analysis $($a.data.attributes.status)…"
    }
}
if (-not $stats) {
    $f = Invoke-VT @("--url", "$api/files/$exeHash")
    if ($f.Code -eq 200 -and $f.Json.data.attributes.last_analysis_stats) {
        $stats = $f.Json.data.attributes.last_analysis_stats
        Write-Host "Using the file's last analysis"
    } elseif (-not $analysis) {
        throw "VirusTotal has no report for valtrix.exe ($exeHash): upload failed and the file is unknown (HTTP $($f.Code))."
    }
}

$exeLink = "https://www.virustotal.com/gui/file/$exeHash"
$zipLink = "https://www.virustotal.com/gui/file/$zipHash"
if ($stats) {
    $flagged = [int]$stats.malicious + [int]$stats.suspicious
    $total = $flagged + [int]$stats.undetected + [int]$stats.harmless
    $label = "$flagged%2F$total"
    $color = if ($flagged -eq 0) { "brightgreen" } elseif ($flagged -le 3) { "yellow" } else { "red" }
    $summary = "$flagged / $total engines flag ``valtrix.exe``"
} else {
    $label = "scanned"; $color = "blue"; $summary = "analysis still running, see the report"
}
Write-Host "Result: $summary"

# Release notes: one "### VirusTotal" section, replaced on a re-scan.
# gh prints UTF-8, one array item per line: keep both the characters and the line breaks.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$body = (gh release view $Tag --repo $Repo --json body --jq .body) -join "`n"
if ($body -match "### VirusTotal") { $body = ($body -split "`n### VirusTotal")[0] }
$section = @(
    "", "### VirusTotal", "",
    "- ``valtrix.exe`` ($summary): $exeLink",
    "- ``$(Split-Path $Zip -Leaf)``: $zipLink"
) -join "`n"
$notes = Join-Path $env:RUNNER_TEMP "vt-notes.md"
[IO.File]::WriteAllText($notes, $body.TrimEnd() + "`n" + $section + "`n")
gh release edit $Tag --repo $Repo --notes-file $notes

# README badge on the default branch (stable releases only).
if ($Tag.Contains("-")) { Write-Host "Pre-release: README badge left alone"; return }
$branch = gh repo view $Repo --json defaultBranchRef --jq .defaultBranchRef.name
$work = Join-Path $env:RUNNER_TEMP "readme"
git clone --quiet --depth 1 --branch $branch "https://x-access-token:$($env:GH_TOKEN)@github.com/$Repo.git" $work
$readme = Join-Path $work "README.md"
$text = [IO.File]::ReadAllText($readme)
$badge = "[![VirusTotal](https://img.shields.io/badge/VirusTotal-${label}-${color}?logo=virustotal&logoColor=white)]($exeLink)"
$new = [regex]::Replace($text, '\[!\[VirusTotal\]\([^)]*\)\]\([^)]*\)', $badge.Replace('$', '$$'))
if ($new -eq $text) { Write-Host "README badge unchanged"; return }
[IO.File]::WriteAllText($readme, $new)
git -C $work config user.name "github-actions[bot]"
git -C $work config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git -C $work commit --quiet -am "docs: VirusTotal result for $Tag [skip ci]"
git -C $work push --quiet origin $branch
Write-Host "README badge updated"
