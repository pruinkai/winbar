param(
    [Parameter(Position = 0)]
    [string]$Version = "",

    [ValidateSet("", "patch", "minor", "major")]
    [string]$Bump = "",

    [string]$Notes = ""
)

$ErrorActionPreference = 'Stop'

$root = $PSScriptRoot
$cargoToml = Join-Path $root 'Cargo.toml'
$exe = Join-Path $root 'target\release\winbar.exe'
$repo = 'pruinkai/winbar-releases'

if ($Version -and $Bump) {
    throw 'Specify either an explicit -Version or -Bump, not both.'
}

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw 'GitHub CLI (gh) is required. Install it from https://cli.github.com/'
}

& gh auth status | Out-Null
if ($LASTEXITCODE -ne 0) {
    throw 'GitHub CLI is not authenticated. Run `gh auth login` first.'
}

if (-not (Test-Path -LiteralPath $cargoToml)) {
    throw "Cargo.toml not found at $cargoToml"
}

$content = Get-Content -LiteralPath $cargoToml -Raw
$sectionMatch = [regex]::Match($content, '(?ms)(\[workspace\.package\]\r?\n.*?)(?=^\[|\z)')
if (-not $sectionMatch.Success) {
    throw 'Could not locate [workspace.package] section in Cargo.toml.'
}

$verMatch = [regex]::Match($sectionMatch.Value, '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"')
if (-not $verMatch.Success) {
    throw 'Could not locate version = "X.Y.Z" inside [workspace.package] in Cargo.toml.'
}

$currentVersion = $verMatch.Groups[1].Value

if ($Bump) {
    $parts = $currentVersion.Split('.') | ForEach-Object { [int]$_ }
    switch ($Bump) {
        'patch' { $parts[2]++ }
        'minor' { $parts[1]++; $parts[2] = 0 }
        'major' { $parts[0]++; $parts[1] = 0; $parts[2] = 0 }
    }
    $targetVersion = "$($parts[0]).$($parts[1]).$($parts[2])"
}
elseif ($Version) {
    $targetVersion = $Version.TrimStart('v')
}
else {
    $targetVersion = $currentVersion
}

if ($targetVersion -notmatch '^\d+\.\d+\.\d+$') {
    throw "Invalid version '$targetVersion'. Expected X.Y.Z (digits only, no prerelease suffix)."
}

$versionChanged = ($targetVersion -ne $currentVersion)
if ($versionChanged) {
    Write-Host "Bumping version: $currentVersion -> $targetVersion" -ForegroundColor Cyan
    $oldLine = $verMatch.Value
    $newLine = "version = `"$targetVersion`""
    $updatedSection = $sectionMatch.Value.Replace($oldLine, $newLine)
    $updatedContent = $content.Remove($sectionMatch.Index, $sectionMatch.Length).Insert($sectionMatch.Index, $updatedSection)
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($cargoToml, $updatedContent, $utf8NoBom)
}
else {
    Write-Host "Releasing version: $targetVersion" -ForegroundColor Cyan
}

Push-Location $root
try {
    Write-Host 'Building release binary (cargo build --release)...' -ForegroundColor Cyan
    & cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }

    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Expected release binary not found at $exe"
    }

    # Verify --version output via redirected stdout (matches Winbar's in-app updater self-check).
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $exe
    $psi.Arguments = '--version'
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    $proc = [System.Diagnostics.Process]::Start($psi)
    if (-not $proc.WaitForExit(20000)) {
        $proc.Kill()
        throw 'winbar.exe --version timed out.'
    }
    $reported = $proc.StandardOutput.ReadToEnd().Trim()
    $expected = "Winbar $targetVersion"
    if ($proc.ExitCode -ne 0 -or $reported -ne $expected) {
        throw "Version check failed: expected '$expected', got '$reported' (exit $($proc.ExitCode))."
    }
    Write-Host "Verified binary: $reported" -ForegroundColor Green

    # Commit Cargo.toml / Cargo.lock if version changed.
    $dirtyCargo = (& git status --porcelain -- Cargo.toml Cargo.lock)
    if ($dirtyCargo) {
        & git add -- Cargo.toml Cargo.lock
        if ($LASTEXITCODE -ne 0) { throw 'git add failed.' }
        & git commit -m "Release v$targetVersion"
        if ($LASTEXITCODE -ne 0) { throw 'git commit failed.' }
        & git push origin main
        if ($LASTEXITCODE -ne 0) { throw 'git push origin main failed.' }
    }

    $tag = "v$targetVersion"
    $head = (& git rev-parse HEAD).Trim()
    $existingTag = (& git tag -l $tag)
    if ($existingTag) {
        $tagCommit = (& git rev-list -n 1 $tag).Trim()
        if ($tagCommit -ne $head) {
            throw "Tag $tag already exists and points to $tagCommit (HEAD is $head). Bump the version instead."
        }
        Write-Host "Tag $tag already points to HEAD." -ForegroundColor Yellow
    }
    else {
        & git tag -a $tag -m "Winbar $tag"
        if ($LASTEXITCODE -ne 0) { throw "Failed to create tag $tag." }
    }

    & git push origin $tag
    if ($LASTEXITCODE -ne 0) { throw "Failed to push tag $tag." }

    $releaseNotes = if ($Notes) { $Notes } else { "Winbar $tag" }
    $ghArgs = @('release', 'create', $tag, $exe, '-R', $repo, '--target', 'main', '--title', "Winbar $tag", '--latest', '--notes', $releaseNotes)

    Write-Host "Publishing GitHub Release $tag to $repo..." -ForegroundColor Cyan
    & gh @ghArgs
    if ($LASTEXITCODE -ne 0) {
        throw "gh release create failed with exit code $LASTEXITCODE"
    }

    Write-Host ''
    Write-Host "Published Winbar $tag!" -ForegroundColor Green
    Write-Host "Latest release:  https://github.com/$repo/releases/latest"
    Write-Host "Direct download: https://github.com/$repo/releases/download/$tag/winbar.exe"
}
finally {
    Pop-Location
}
