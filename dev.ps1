param(
    [switch]$Try,
    [switch]$Once,
    [int]$DebounceMs = 400
)

$ErrorActionPreference = 'Stop'

$root = $PSScriptRoot
$built = Join-Path $root 'target\fast\smooth.exe'
$running = Join-Path $root 'target\fast\smooth-dev.exe'
$watchDir = Join-Path $root 'crates'

function Write-Status {
    param(
        [string]$Message,
        [ConsoleColor]$Color = [ConsoleColor]::Cyan
    )
    $stamp = Get-Date -Format 'HH:mm:ss'
    Write-Host "[$stamp] $Message" -ForegroundColor $Color
}

function Invoke-BuildAndSwap {
    $locked = @(Get-Process -Name 'smooth' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $built })
    if ($locked.Count -gt 0) {
        Write-Status 'Stopping running target\fast\smooth.exe so cargo can rebuild...' Yellow
        Start-Process -FilePath $built -ArgumentList '--quit' -Wait -NoNewWindow
        for ($i = 0; $i -lt 30; $i++) {
            $still = @(Get-Process -Name 'smooth' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $built })
            if ($still.Count -eq 0) { break }
            Start-Sleep -Milliseconds 100
        }
    }

    Write-Status 'Building (profile: fast)...'
    Push-Location $root
    try {
        & cargo build --profile fast
        if ($LASTEXITCODE -ne 0) {
            Write-Status "Build failed (exit code $LASTEXITCODE); keeping running copy." Red
            return $false
        }
    }
    finally {
        Pop-Location
    }

    if (-not (Test-Path -LiteralPath $built)) {
        Write-Status "Expected binary not found at $built" Red
        return $false
    }

    Write-Status 'Stopping running Smooth...' Yellow
    Start-Process -FilePath $built -ArgumentList '--quit' -Wait -NoNewWindow
    for ($i = 0; $i -lt 30; $i++) {
        $stillDev = @(Get-Process -Name 'smooth-dev' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $running })
        if ($stillDev.Count -eq 0) { break }
        Start-Sleep -Milliseconds 100
    }

    $copied = $false
    for ($i = 0; $i -lt 20; $i++) {
        try {
            Copy-Item -LiteralPath $built -Destination $running -Force
            $copied = $true
            break
        }
        catch {
            Start-Sleep -Milliseconds 100
        }
    }
    if (-not $copied) {
        Write-Status "Could not overwrite $running (still locked)." Red
        return $false
    }

    if ($Try) {
        Start-Process -FilePath $running -ArgumentList '--try'
        Write-Status 'Reloaded smooth-dev.exe --try' Green
    }
    else {
        Start-Process -FilePath $running
        Write-Status 'Reloaded smooth-dev.exe' Green
    }
    return $true
}

$ok = Invoke-BuildAndSwap
if ($Once) {
    exit $(if ($ok) { 0 } else { 1 })
}

$sourceIdPrefix = 'SmoothDevWatch'
$watcher = New-Object System.IO.FileSystemWatcher
$watcher.Path = $watchDir
$watcher.IncludeSubdirectories = $true
$watcher.NotifyFilter = [System.IO.NotifyFilters]'LastWrite, FileName, Size'
$watcher.EnableRaisingEvents = $true

$subscriptions = @()
foreach ($eventName in @('Changed', 'Created', 'Deleted', 'Renamed')) {
    $id = "$sourceIdPrefix.$eventName"
    $subscriptions += Register-ObjectEvent -InputObject $watcher -EventName $eventName -SourceIdentifier $id
}

function Test-SourcePath {
    param([string]$Path)
    if ([string]::IsNullOrEmpty($Path)) { return $false }
    return ($Path.EndsWith('.rs', [System.StringComparison]::OrdinalIgnoreCase) -or
            [System.IO.Path]::GetFileName($Path).Equals('Cargo.toml', [System.StringComparison]::OrdinalIgnoreCase))
}

Write-Status "Watching $watchDir for .rs and Cargo.toml changes (Ctrl+C to stop)..."

$pendingAt = $null
try {
    while ($true) {
        $events = @(Get-Event | Where-Object { $_.SourceIdentifier -like "$sourceIdPrefix.*" })
        foreach ($ev in $events) {
            Remove-Event -EventIdentifier $ev.EventIdentifier -ErrorAction SilentlyContinue
            $evArgs = $ev.SourceEventArgs
            if ((Test-SourcePath $evArgs.FullPath) -or (Test-SourcePath $evArgs.OldFullPath)) {
                $pendingAt = [DateTime]::UtcNow
            }
        }

        if ($null -ne $pendingAt) {
            $elapsedMs = ([DateTime]::UtcNow - $pendingAt).TotalMilliseconds
            if ($elapsedMs -ge $DebounceMs) {
                $pendingAt = $null
                $null = Invoke-BuildAndSwap
                # Drain any events triggered during the build so we don't needlessly loop on old saves.
                $stale = @(Get-Event | Where-Object { $_.SourceIdentifier -like "$sourceIdPrefix.*" })
                $sawNew = $false
                foreach ($ev in $stale) {
                    Remove-Event -EventIdentifier $ev.EventIdentifier -ErrorAction SilentlyContinue
                    $evArgs = $ev.SourceEventArgs
                    if ((Test-SourcePath $evArgs.FullPath) -or (Test-SourcePath $evArgs.OldFullPath)) {
                        $sawNew = $true
                    }
                }
                if ($sawNew) {
                    $pendingAt = [DateTime]::UtcNow
                }
            }
        }

        Start-Sleep -Milliseconds 100
    }
}
finally {
    foreach ($sub in $subscriptions) {
        Unregister-Event -SubscriptionId $sub.Id -ErrorAction SilentlyContinue
    }
    Get-Event | Where-Object { $_.SourceIdentifier -like "$sourceIdPrefix.*" } | Remove-Event -ErrorAction SilentlyContinue
    $watcher.EnableRaisingEvents = $false
    $watcher.Dispose()
    Write-Status 'Stopped watching (running smooth-dev.exe was left alive).' Yellow
}
