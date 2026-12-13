# Prints the CHANGELOG.md section of a version as release notes (used by release.yml).
# Hard-wrapped lines are joined: GitHub shows every line break in a release body.
# Fails when the section is missing or empty.
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $OutFile,
    [string] $Changelog
)
$ErrorActionPreference = "Stop"
if (-not $Changelog) { $Changelog = Join-Path $PSScriptRoot "../CHANGELOG.md" }

$notes = New-Object System.Collections.Generic.List[string]
$inside = $false
foreach ($line in [IO.File]::ReadAllLines((Resolve-Path $Changelog).Path)) {
    if ($line.StartsWith("## ")) {
        if ($inside) { break }
        $inside = $line.StartsWith("## [$Version]")
        continue
    }
    if (-not $inside) { continue }
    $text = $line.Trim()
    $last = if ($notes.Count) { $notes[$notes.Count - 1] } else { "" }
    $continues = $text -and $last -and -not $last.StartsWith("#") -and $text -notmatch '^([-*]|#+) '
    if ($continues) { $notes[$notes.Count - 1] = "$last $text" } else { $notes.Add($line.TrimEnd()) }
}
$body = ($notes -join "`n").Trim()
if (-not $body) { throw "CHANGELOG.md has no entry for $Version. Add a '## [$Version]' section." }
$path = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutFile)
[IO.File]::WriteAllText($path, $body + "`n")
