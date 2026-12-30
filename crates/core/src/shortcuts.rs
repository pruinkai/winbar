//! Searchable catalog of Smooth and tiling keyboard shortcuts.
use crate::config::TilingKeys;
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub keys: Cow<'static, str>,
    pub title: &'static str,
    pub detail: &'static str,
    pub category: &'static str,
    pub keywords: &'static str,
}

fn s(keys: impl Into<Cow<'static, str>>, title: &'static str, detail: &'static str, category: &'static str, keywords: &'static str) -> Shortcut {
    Shortcut { keys: keys.into(), title, detail, category, keywords }
}

pub fn all(k: &TilingKeys) -> Vec<Shortcut> {
    vec![
        // Tiling
        s(
            format!("Win + {} / {} / {} / {}", k.left, k.down, k.up, k.right),
            "Focus tiled window",
            "Move focus left, down, up, or right (crosses monitors)",
            "Tiling",
            "hyprland bsp dwindle arrows vim navigate",
        ),
        s(
            format!("Win + Shift + {} / {} / {} / {}", k.left, k.down, k.up, k.right),
            "Swap tiled window",
            "Swap with neighbor, or move to an adjacent monitor at the edge",
            "Tiling",
            "hyprland bsp dwindle move reorder arrows",
        ),
        s(
            format!("Win + Ctrl + {} / {} / {} / {}", k.left, k.down, k.up, k.right),
            "Resize split",
            "Grow or shrink the active split; hold to repeat",
            "Tiling",
            "hyprland bsp dwindle ratio size arrows",
        ),
        s(format!("Win + {}", k.close), "Close focused window", "Close the active window and collapse its tile", "Tiling", "hyprland kill quit exit"),
        s(format!("Win + {}", k.float), "Toggle floating", "Float or re-tile the focused window", "Tiling", "hyprland tile untile"),
        s(format!("Win + {}", k.monocle), "Toggle monocle", "Expand the focused tile to fill the work area", "Tiling", "hyprland maximize fullscreen zoom"),
        s(format!("Win + {}", k.toggle_split), "Flip split direction", "Switch the parent split between horizontal and vertical", "Tiling", "hyprland togglesplit rotate axis"),
        s(format!("Win + {}", k.retile), "Retile desktop", "Re-sync and animate all tiled windows on this desktop", "Tiling", "hyprland refresh layout"),
        s(
            format!("Win + {}", k.toggle_tiling),
            "Toggle window tiling",
            "Turn Dwindle tiling on or off (falls back to regular Windows management)",
            "Tiling",
            "hyprland pause disable enable off on",
        ),
        s("Win + 1…9", "Switch workspace", "Jump to workspace 1–9 (auto-creates new workspaces if needed)", "Tiling", "hyprland virtual desktop"),
        s("Win + Ctrl / Shift + 1…9", "Move window to workspace", "Move the focused window to workspace 1–9", "Tiling", "hyprland virtual desktop send"),
        s("Win + Right-drag", "Resize tiled window", "Drag anywhere on a tiled window to resize its splits", "Tiling", "hyprland mouse border ratio"),
        s("Win + Left-drag", "Swap tiled windows", "Drag a tiled window over another tile to swap their places", "Tiling", "hyprland mouse move reorder"),
        // Shell & Panels
        s(format!("Win + {}", k.shortcuts), "Keyboard shortcuts", "Open this searchable shortcut reference", "Shell & Panels", "help cheatsheet keys hotkeys"),
        s(format!("Win + Shift + {}", k.color_picker), "Color picker", "Pick any colour from the screen and copy its hex code", "Shell & Panels", "eyedropper hex colour rgb sample"),
        s(format!("Win + Shift + {}", k.screenshot), "Screenshot", "Open Windows Snipping Tool to capture the screen", "Shell & Panels", "snip capture screenclip printscreen"),
        s(format!("Win + Shift + {}", k.screen_record), "Screen recording", "Start or stop recording the focused monitor to MP4", "Shell & Panels", "video record capture mp4 screen"),
        s(format!("Win + {}", k.scratchpad), "Toggle scratchpad", "Drop down or hide the scratchpad overlay on the focused monitor", "Tiling", "omarchy hyprland dropdown terminal overlay"),
        s(format!("Win + Ctrl + {}", k.scratchpad), "Send to scratchpad", "Move the focused window into or out of the scratchpad", "Tiling", "omarchy hyprland dropdown terminal overlay move"),
        s(format!("Win + {}", k.pin), "Pin window across workspaces", "Keep the focused window floating on top across all workspaces", "Tiling", "omarchy hyprland sticky pin pip topmost"),
        s(format!("Win + {}", k.terminal), "Open terminal", "Launch your configured terminal on the focused monitor", "Shell & Panels", "omarchy wt powershell ghostty wezterm shell"),
        s(format!("Win + Shift + {}", k.browser), "Open browser", "Launch your configured or default web browser", "Shell & Panels", "omarchy chrome edge firefox brave"),
        s(format!("Win + Shift + {}", k.file_manager), "Open file manager", "Launch your configured file manager or Explorer", "Shell & Panels", "omarchy explorer files folder"),
        s(format!("Win + {}", k.goals), "Monetary goals", "Open your monetary goals, sub-goals, and progress tracker", "Shell & Panels", "money revenue earnings target finance progress"),
        s("Win", "Start and search", "Search apps, files, calculations, settings, and the web (or Ctrl + Esc)", "Shell & Panels", "launcher menu"),
        s("Win + A", "Quick settings", "Wi-Fi, Bluetooth, audio, brightness, power, and tray icons", "Shell & Panels", "control center wifi bluetooth volume"),
        s("Win + N", "Notifications", "Open notifications in the home panel", "Shell & Panels", "alerts messages bell"),
        s("Win + X", "System tools", "Windows tools, terminal, and power menu (or right-click Start)", "Shell & Panels", "power menu admin terminal"),
        s("Win + B", "Background tray icons", "Focus notification-area icons; Shift + F10 opens their menu", "Shell & Panels", "system tray"),
        s("Win + Ctrl + V", "Sound & volume mixer", "Per-app volume sliders and audio output device", "Shell & Panels", "audio speaker output"),
        s("Esc", "Clear or close", "Clear the active search field, or close the open panel", "Shell & Panels", "dismiss cancel"),
        // Windows & Switcher
        s("Win + 1…9", "Open or focus bar app", "Switch to the 1st–9th app on the bar (when tiling is off)", "Windows & Switcher", "taskbar launch"),
        s("Win + Shift + 1…9", "New window of bar app", "Open an additional window of that app (when tiling is off)", "Windows & Switcher", "taskbar launch"),
        s("Alt + Tab", "Switch windows", "Live window switcher; type to filter or press a number to jump", "Windows & Switcher", "task switcher"),
        s("Alt + Shift + Tab", "Switch windows backwards", "Move backwards through the live window switcher", "Windows & Switcher", "task switcher"),
        s("Alt + `", "Switch windows of same app", "Cycle windows of the currently focused application (key above Tab)", "Windows & Switcher", "same app switcher"),
        s("Del / Ctrl + W", "Close window in switcher", "Close the highlighted window while Alt+Tab is open", "Windows & Switcher", "kill close switcher"),
        // Clipboard & Search
        s("Win + V", "Clipboard history", "Search copied texts, links, colours, files, and pictures", "Clipboard & Search", "stash paste history"),
        s("Ctrl + Enter", "Copy without pasting / Run as admin", "In Clipboard: copy only. In Start search: run as administrator", "Clipboard & Search", "clipboard elevated"),
        s("Ctrl + P", "Pin clipboard item", "Keep the selected clipboard entry permanently", "Clipboard & Search", "keep favourite"),
        s("Space", "Enlarge clipboard preview", "Toggle full preview in Clipboard when the search field is empty", "Clipboard & Search", "peek zoom image"),
        // Bar & Mouse
        s("Scroll on Pill / Status", "Volume or virtual desktops", "Adjust volume, or switch virtual desktops if enabled in Bar settings", "Bar & Mouse", "wheel audio"),
        s("Middle-click app", "New window or close app", "Opens a new window (or closes all windows if configured)", "Bar & Mouse", "mouse bar"),
        s("Shift + Click app", "Open new window", "Always launches a new window of that app", "Bar & Mouse", "mouse bar"),
        s("Right-click bar", "Bar menu", "Quick access to Settings, Shortcuts, Islands, and Task Manager", "Bar & Mouse", "context menu"),
        s("Shift + Right-click tray", "Tray icon actions", "Pin, unpin, or end a background tray application", "Bar & Mouse", "notification area"),
        s("Drag window preview", "Move window", "Drag a live window preview to reposition or move it across monitors", "Bar & Mouse", "hover preview monitor"),
    ]
}

pub fn search(query: &str, keys: &TilingKeys) -> Vec<Shortcut> {
    let list = all(keys);
    let tokens: Vec<String> = query.split_whitespace().map(|t| t.to_lowercase()).collect();
    if tokens.is_empty() {
        return list;
    }
    let mut ranked: Vec<(u8, usize, Shortcut)> = Vec::new();
    for (idx, item) in list.into_iter().enumerate() {
        let kl = item.keys.to_lowercase();
        let tl = item.title.to_lowercase();
        let dl = item.detail.to_lowercase();
        let cl = item.category.to_lowercase();
        let kw = item.keywords.to_lowercase();
        let all_match = tokens.iter().all(|tok| kl.contains(tok) || tl.contains(tok) || dl.contains(tok) || cl.contains(tok) || kw.contains(tok));
        if !all_match {
            continue;
        }
        let rank = if tokens.iter().any(|tok| tl.starts_with(tok) || kl.starts_with(tok)) {
            0
        } else if tokens.iter().all(|tok| tl.contains(tok) || kl.contains(tok)) {
            1
        } else {
            2
        };
        ranked.push((rank, idx, item));
    }
    ranked.sort_by_key(|(r, idx, _)| (*r, *idx));
    ranked.into_iter().map(|(_, _, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_returns_all() {
        let k = TilingKeys::default();
        assert_eq!(search("", &k).len(), all(&k).len());
        assert_eq!(search("   ", &k).len(), all(&k).len());
    }

    #[test]
    fn filters_and_ranks_matches() {
        let k = TilingKeys::default();
        let hypr = search("hyprland", &k);
        assert!(hypr.len() >= 11);
        assert!(hypr.iter().all(|s| s.category == "Tiling"));

        let swap = search("win swap", &k);
        assert_eq!(swap.len(), 2);
        assert_eq!(swap[0].title, "Swap tiled window");
        assert_eq!(swap[1].title, "Swap tiled windows");

        let monocle = search("monocle", &k);
        assert_eq!(monocle.len(), 1);
        assert_eq!(monocle[0].keys, "Win + M");

        let clip = search("clipboard", &k);
        assert!(clip.iter().any(|s| s.keys == "Win + V"));

        assert!(search("xyznonexistenttoken", &k).is_empty());
    }

    #[test]
    fn reflects_rebound_keys() {
        let k = TilingKeys { close: "W".into(), ..Default::default() };
        let hits = search("win w", &k);
        assert!(hits.iter().any(|s| s.title == "Close focused window" && s.keys == "Win + W"));
    }
}
