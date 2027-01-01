---
name: winbar-extension
description: Build, test, and install modular user extensions for Winbar using its folder-based declarative JSON-UI protocol. Use when the user asks to create, edit, debug, or install a Winbar extension, custom bar chip, or custom native glass panel without modifying the Winbar repo or binary.
---

# Winbar Extension Skill

Winbar extensions live outside the repository and installer in:

```text
%LOCALAPPDATA%\Winbar\extensions\<extension-id>\
  ├── manifest.toml    # Metadata, icon, runnable command, refresh interval, search keyword
  ├── run.ps1          # Or run.py, run.js, run.cmd, run.exe — anything runnable
  └── data\            # Auto-created persistent data dir ($env:WINBAR_EXT_DATA)
```

Extensions **hot-reload automatically** whenever files change in `%LOCALAPPDATA%\Winbar\extensions\`, survive Winbar auto-updates, run out-of-process with a timeout (`CREATE_NO_WINDOW`), and render with Winbar's native Direct2D glass theme.

---

## 1. `manifest.toml` Schema

```toml
id = "my-extension"          # optional; sanitized from folder name if omitted ([a-z0-9_-])
name = "My Extension"        # required display name
version = "0.1.0"            # optional semver string
description = "Short summary"
author = "You"
icon = "bolt"                # named icon or single Unicode character (see list below)
command = "run.ps1"          # relative script/exe in folder, or command on PATH
args = []                    # optional extra CLI args
refresh_seconds = 60         # 0 = on-demand only (runs when panel opens or action clicked)
timeout_seconds = 10         # clamped to 1..=30
keyword = "myext"            # optional alias for Start search (Win key)
```

Supported runners by extension:
- `.ps1` → `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File <path>`
- `.py` → `python <path>`
- `.js` / `.mjs` → `node <path>`
- `.cmd` / `.bat` → `cmd.exe /C <path>`
- `.exe` (or anything else) → invoked directly

Supported named icons:
`bolt`, `globe`, `clock`, `timer`, `terminal`, `apps`, `bell`, `calendar`, `chart`, `cpu`, `disk`, `network`, `folder`, `file`, `settings`, `keyboard`, `calc`, `money`, `sun`, `moon`, `lock`, `shield`, `pin`, `home`, `copy`, `info`, `sliders`, `check` — or any single Unicode character.

---

## 2. Environment Variables & Actions

Winbar invokes your command with:
- Working directory: the extension folder
- `WINBAR_EXT_ID` — extension ID
- `WINBAR_EXT_DIR` — absolute path to the extension folder
- `WINBAR_EXT_DATA` — absolute path to `<extension-dir>\data` (already created)
- `WINBAR_ACTION` — action ID when triggered by a click/submit (also passed as `--action <id>`)
- `WINBAR_VALUE` — input text when triggered by an `input` block (also passed as `--value <text>`)

---

## 3. JSON `stdout` Contract

Print **only valid UTF-8 JSON** to `stdout` (max 1 MB). All top-level fields are optional:

```json
{
  "bar": {
    "label": "42",
    "detail": "Tasks",
    "color": "#22c55e",
    "progress": 0.42,
    "tooltip": "Hover text for the bar island"
  },
  "toast": {
    "title": "Saved",
    "body": "Optional pill notification shown after this run"
  },
  "search": [
    {
      "title": "Reset counter",
      "subtitle": "Optional action exposed directly in Start search",
      "action": "reset"
    }
  ],
  "panel": {
    "title": "My Extension",
    "subtitle": "Optional subtitle",
    "width": 480,
    "blocks": []
  }
}
```

### Supported `panel.blocks` Types

1. **`heading`**: `{ "type": "heading", "text": "Section", "right": "Optional" }`
2. **`text`**: `{ "type": "text", "text": "Body copy", "muted": false }`
3. **`stat`**: `{ "type": "stat", "label": "Label", "value": "42", "detail": "Optional", "color": "#rrggbb" }`
4. **`progress`**: `{ "type": "progress", "label": "Goal", "value": 0.75, "text": "75%", "color": "#rrggbb" }`
5. **`row`**: `{ "type": "row", "title": "Title", "subtitle": "Optional", "value": "Right", "badge": "Tag", "checked": true, "action": "toggle:1" }`
6. **`buttons`**: `{ "type": "buttons", "items": [{ "label": "+1", "action": "inc", "primary": true }, { "label": "Reset", "action": "reset" }] }`
7. **`input`**: `{ "type": "input", "id": "note", "placeholder": "Type here…", "submit_label": "Add", "action": "add" }`
8. **`divider`**: `{ "type": "divider" }`
9. **`empty`**: `{ "type": "empty", "title": "Nothing yet", "subtitle": "Optional" }`

> On non-zero exit code, Winbar displays the trimmed `stderr` inside the panel's error banner without crashing Winbar.

---

## 4. Workflow Checklist

1. Create `%LOCALAPPDATA%\Winbar\extensions\<id>\manifest.toml` and script (e.g. `run.ps1`).
2. Keep state in `$env:WINBAR_EXT_DATA` (JSON file).
3. Test directly from PowerShell before handing off:
   ```powershell
   $env:WINBAR_EXT_DATA = "$env:TEMP\ext-test"
   powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Winbar\extensions\<id>\run.ps1" | ConvertFrom-Json
   ```
4. Test an action if applicable:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Winbar\extensions\<id>\run.ps1" --action inc | ConvertFrom-Json
   ```
5. Winbar hot-reloads automatically; the user can also open **Settings → Extensions → Reload**, enable the **Extensions** island under *Settings → Islands*, or search the extension's name/keyword with `Win`.

---

## 5. Minimal PowerShell Template

```powershell
param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Rest
)

$ErrorActionPreference = 'Stop'
$action = $env:WINBAR_ACTION
$value  = $env:WINBAR_VALUE
$dataDir = if ($env:WINBAR_EXT_DATA) { $env:WINBAR_EXT_DATA } else { Join-Path $PSScriptRoot 'data' }
New-Item -ItemType Directory -Path $dataDir -Force | Out-Null

$stateFile = Join-Path $dataDir 'state.json'
$state = if (Test-Path $stateFile) {
    Get-Content $stateFile -Raw | ConvertFrom-Json
} else {
    [pscustomobject]@{ count = 0 }
}

$toast = $null
if ($action -eq 'inc') {
    $state.count++
    $state | ConvertTo-Json | Set-Content -Path $stateFile -Encoding UTF8
    $toast = @{ title = 'Counter'; body = "Count is now $($state.count)" }
}

$out = @{
    bar = @{ label = "$($state.count)"; detail = 'Demo'; tooltip = 'Demo counter' }
    panel = @{
        title = 'Demo'
        blocks = @(
            @{ type = 'stat'; label = 'Count'; value = "$($state.count)" },
            @{ type = 'buttons'; items = @(@{ label = '+1'; action = 'inc'; primary = $true }) }
        )
    }
}
if ($toast) { $out.toast = $toast }
$out | ConvertTo-Json -Depth 8 -Compress
```
