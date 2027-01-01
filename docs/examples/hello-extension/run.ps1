param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Rest
)

$ErrorActionPreference = 'Stop'

# Prefer env vars injected by Winbar; fall back to parsing --action / --value for CLI testing.
$action = $env:WINBAR_ACTION
$value = $env:WINBAR_VALUE
if (-not $action -and $Rest) {
    for ($i = 0; $i -lt $Rest.Length; $i++) {
        if ($Rest[$i] -eq '--action' -and ($i + 1) -lt $Rest.Length) { $action = $Rest[$i + 1] }
        if ($Rest[$i] -eq '--value' -and ($i + 1) -lt $Rest.Length) { $value = $Rest[$i + 1] }
    }
}

$dataDir = if ($env:WINBAR_EXT_DATA) { $env:WINBAR_EXT_DATA } else { Join-Path $PSScriptRoot 'data' }
New-Item -ItemType Directory -Path $dataDir -Force | Out-Null
$stateFile = Join-Path $dataDir 'state.json'

if (Test-Path -LiteralPath $stateFile) {
    $raw = Get-Content -LiteralPath $stateFile -Raw | ConvertFrom-Json
    $count = [int]$raw.count
    $goal = if ($raw.goal) { [int]$raw.goal } else { 10 }
    $notes = @($raw.notes | Where-Object { $_ })
}
else {
    $count = 0
    $goal = 10
    $notes = @()
}

$toast = $null
switch ($action) {
    'inc' {
        $count++
        $toast = @{ title = 'Hello Counter'; body = "Count is now $count / $goal" }
    }
    'dec' {
        $count = [Math]::Max(0, $count - 1)
    }
    'reset' {
        $count = 0
        $toast = @{ title = 'Hello Counter'; body = 'Counter reset to 0' }
    }
    'add-note' {
        $trimmed = if ($value) { $value.Trim() } else { '' }
        if ($trimmed) {
            $notes = @($trimmed) + @($notes | Select-Object -First 4)
            $toast = @{ title = 'Hello Counter'; body = "Saved note: $trimmed" }
        }
    }
    'clear-notes' {
        $notes = @()
    }
}

if ($action) {
    [ordered]@{ count = $count; goal = $goal; notes = $notes } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $stateFile -Encoding UTF8
}

$ratio = [Math]::Min(1.0, [Math]::Round($count / [Math]::Max(1, $goal), 3))
$pct = [int][Math]::Round($ratio * 100)

$blocks = @(
    @{
        type = 'stat'
        label = 'Current Count'
        value = "$count"
        detail = "Daily target: $goal"
        color = '#22c55e'
    },
    @{
        type = 'progress'
        label = 'Progress'
        value = $ratio
        text = "$pct%"
        color = '#22c55e'
    },
    @{
        type = 'buttons'
        items = @(
            @{ label = '+1'; action = 'inc'; primary = $true },
            @{ label = '-1'; action = 'dec' },
            @{ label = 'Reset'; action = 'reset' }
        )
    },
    @{ type = 'divider' },
    @{
        type = 'heading'
        text = 'Quick Notes'
        right = "$($notes.Count) saved"
    },
    @{
        type = 'input'
        id = 'note'
        placeholder = 'Add a quick note...'
        submit_label = 'Save'
        action = 'add-note'
    }
)

if ($notes.Count -eq 0) {
    $blocks += @{ type = 'empty'; title = 'No notes yet'; subtitle = 'Type above and press Save or Enter' }
}
else {
    foreach ($n in $notes) {
        $blocks += @{ type = 'row'; title = "$n"; badge = 'Note' }
    }
    $blocks += @{
        type = 'buttons'
        items = @(@{ label = 'Clear notes'; action = 'clear-notes' })
    }
}

$payload = @{
    bar = @{
        label = "$count/$goal"
        detail = 'Hello'
        color = '#22c55e'
        progress = $ratio
        tooltip = "Hello Counter: $count of $goal ($pct%)"
    }
    search = @(
        @{ title = 'Increment Hello Counter'; subtitle = "Bump count from $count to $($count + 1)"; action = 'inc' },
        @{ title = 'Reset Hello Counter'; subtitle = 'Set count back to 0'; action = 'reset' }
    )
    panel = @{
        title = 'Hello Counter'
        subtitle = 'Sample declarative JSON-UI extension'
        width = 460
        blocks = $blocks
    }
}

if ($toast) { $payload.toast = $toast }

$payload | ConvertTo-Json -Depth 10 -Compress
