//! Searchable catalog of Winbar and tiling keyboard shortcuts.
use crate::config::{AppShortcut, TilingKeys};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub keys: Cow<'static, str>,
    pub title: Cow<'static, str>,
    pub detail: Cow<'static, str>,
    pub category: &'static str,
    pub keywords: &'static str,
}

fn s(
    keys: impl Into<Cow<'static, str>>,
    title: impl Into<Cow<'static, str>>,
    detail: impl Into<Cow<'static, str>>,
    category: &'static str,
    keywords: &'static str,
) -> Shortcut {
    Shortcut { keys: keys.into(), title: title.into(), detail: detail.into(), category, keywords }
}

pub fn all(k: &TilingKeys, apps: &[AppShortcut], is_german: bool) -> Vec<Shortcut> {
    let above_tab = if is_german { "^" } else { "`" };
    let mut list = vec![
        // Shell & Panels
        s("Win / Ctrl + Esc", "Start and search", "Search apps, files, calculations, settings, and the web", "Shell & Panels", "launcher menu"),
        s("Win + Q", "Start and search (tiling off)", "Open Start search when tiling is off and Win+S search is enabled", "Shell & Panels", "launcher menu search"),
        s(format!("Win + {}", k.shortcuts), "Keyboard shortcuts", "Open this searchable shortcut reference", "Shell & Panels", "help cheatsheet keys hotkeys"),
        s("Win + A", "Quick settings", "Wi-Fi, Bluetooth, audio, brightness, power, and tray icons", "Shell & Panels", "control center wifi bluetooth volume"),
        s("Win + N", "Notifications", "Open notifications in the home panel", "Shell & Panels", "alerts messages bell"),
        s("Win + X", "System tools", "Windows tools, terminal, and power menu (or right-click Start)", "Shell & Panels", "power menu admin terminal"),
        s("Win + B", "Background tray icons", "Focus notification-area icons; Shift + F10 opens their menu", "Shell & Panels", "system tray"),
        s("Win + Ctrl + V", "Sound & volume mixer", "Per-app volume sliders and audio output device", "Shell & Panels", "audio speaker output"),
        s(format!("Win + {}", k.terminal), "Open terminal", "Launch your configured terminal on the focused monitor", "Shell & Panels", "omarchy wt powershell ghostty wezterm shell"),
        s(format!("Win + Shift + {}", k.browser), "Open browser", "Launch your configured or default web browser", "Shell & Panels", "omarchy chrome edge firefox brave"),
        s(format!("Win + Shift + {}", k.file_manager), "Open file manager", "Launch your configured file manager or Explorer", "Shell & Panels", "omarchy explorer files folder"),
        s(format!("Win + Shift + {}", k.color_picker), "Color picker", "Pick any colour from the screen and copy its hex code", "Shell & Panels", "eyedropper hex colour rgb sample"),
        s(format!("Win + Shift + {}", k.screenshot), "Screenshot", "Open Windows Snipping Tool to capture the screen", "Shell & Panels", "snip capture screenclip printscreen"),
        s(format!("Win + Shift + {}", k.screen_record), "Screen recording", "Start or stop recording the focused monitor to MP4", "Shell & Panels", "video record capture mp4 screen"),
        s("Volume Up / Down / Mute", "Volume & mute", "Adjust system volume or toggle mute with Winbar's pill OSD", "Shell & Panels", "audio sound speaker media keys"),
        s("Esc", "Clear or close", "Clear the active search field, or close the open panel or menu", "Shell & Panels", "dismiss cancel"),
    ];

    // App Shortcuts (user-defined custom shortcuts)
    for entry in apps {
        let keys = entry.display_keys();
        if keys.is_empty() {
            continue;
        }
        let title = if entry.name.is_empty() { entry.app.clone() } else { entry.name.clone() };
        list.push(s(keys, title, "Launch custom app shortcut on the active monitor", "App Shortcuts", "custom app launch user shortcut"));
    }

    list.extend([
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
        s(format!("Win + {}", k.scratchpad), "Toggle scratchpad", "Drop down or hide the scratchpad overlay on the focused monitor", "Tiling", "omarchy hyprland dropdown terminal overlay"),
        s(format!("Win + Ctrl + {}", k.scratchpad), "Send to scratchpad", "Move the focused window into or out of the scratchpad", "Tiling", "omarchy hyprland dropdown terminal overlay move"),
        s(format!("Win + {}", k.pin), "Pin window across workspaces", "Keep the focused window floating on top across all workspaces", "Tiling", "omarchy hyprland sticky pin pip topmost"),
        s("Win + 1…9", "Switch workspace", "Jump to workspace 1–9 (auto-creates new workspaces if needed)", "Tiling", "hyprland virtual desktop"),
        s("Win + Ctrl / Shift + 1…9", "Move window to workspace", "Move the focused window to workspace 1–9", "Tiling", "hyprland virtual desktop send"),
        s("Win + Right-drag", "Resize tiled window", "Drag anywhere on a tiled window to resize its splits", "Tiling", "hyprland mouse border ratio"),
        s("Win + Left-drag", "Swap tiled windows", "Drag a tiled window over another tile to swap their places", "Tiling", "hyprland mouse move reorder"),
        // Windows & Switcher
        s("Win + 1…9", "Open or focus bar app", "Switch to the 1st–9th app on the bar (when tiling is off)", "Windows & Switcher", "taskbar launch"),
        s("Win + Shift + 1…9", "New window of bar app", "Open an additional window of that app (when tiling is off)", "Windows & Switcher", "taskbar launch"),
        s("Alt + Tab", "Switch windows", "Live window switcher; type to filter or press 1–9 to jump", "Windows & Switcher", "task switcher"),
        s("Alt + Shift + Tab", "Switch windows backwards", "Move backwards through the live window switcher", "Windows & Switcher", "task switcher"),
        s(format!("Alt + {above_tab}"), "Switch windows of same app", "Cycle windows of the currently focused application (key above Tab)", "Windows & Switcher", "same app switcher"),
        s(format!("Alt + Shift + {above_tab}"), "Same app backwards", "Cycle windows of the focused application backwards", "Windows & Switcher", "same app switcher"),
        s("Arrows", "Navigate switcher", "Move selection left, right, up, or down while Alt+Tab is open", "Windows & Switcher", "task switcher select"),
        s("1…9", "Jump to window in switcher", "Switch directly to the 1st–9th window (when filter is empty)", "Windows & Switcher", "task switcher jump"),
        s("Type / Backspace", "Filter switcher", "Type to filter open windows by app or title while Alt+Tab is open", "Windows & Switcher", "task switcher search"),
        s("Enter", "Confirm switcher", "Switch to the highlighted window in Alt+Tab", "Windows & Switcher", "task switcher select activate"),
        s("Del / Ctrl + W", "Close window in switcher", "Close the highlighted window while Alt+Tab is open", "Windows & Switcher", "kill close switcher"),
        s("Esc", "Cancel switcher", "Close the window switcher without switching", "Windows & Switcher", "task switcher dismiss cancel"),
        // Clipboard
        s("Win + V", "Clipboard history", "Search copied texts, links, colours, files, and pictures", "Clipboard", "stash paste history"),
        s("Enter", "Paste clipboard item", "Paste the selected clipboard entry into the previous window", "Clipboard", "clipboard stash paste"),
        s("Ctrl + Enter / Ctrl + C", "Copy without pasting", "Copy the selected clipboard entry without pasting it", "Clipboard", "clipboard stash copy"),
        s("Ctrl + P", "Pin clipboard item", "Keep the selected clipboard entry permanently", "Clipboard", "clipboard keep favourite"),
        s("Space", "Enlarge clipboard preview", "Toggle full preview in Clipboard when the search field is empty", "Clipboard", "clipboard peek zoom image"),
        s("Delete", "Delete clipboard item", "Remove the selected entry from clipboard history", "Clipboard", "clipboard remove stash"),
        s("Ctrl + Tab", "Switch clipboard filter", "Cycle clipboard categories (All, Texts, Links, Pictures, etc.)", "Clipboard", "clipboard sort category"),
        s("Ctrl + Home / End", "Jump to first or last clip", "Jump to the top or bottom of clipboard history", "Clipboard", "clipboard navigate"),
        s("Page Up / Page Down", "Scroll clipboard list", "Scroll clipboard history one page up or down", "Clipboard", "clipboard navigate pgup pgdn"),
        // Start & Search
        s("Ctrl + Enter", "Run as administrator", "Launch the selected Start search result elevated", "Start & Search", "admin elevated search"),
        s("Left / Right", "Result actions", "Jump between the search box and the selected result's action buttons", "Start & Search", "search navigate actions"),
        s("Ctrl + Arrows", "Reorder Start tiles", "Move a focused pinned app or folder tile in Start", "Start & Search", "start pins reorder move"),
        s("yt / gh / wiki / maps / so / crates", "Web search prefixes", "Type a prefix + query in Start (YouTube, GitHub, Wikipedia, Maps, SO, crates.io)", "Start & Search", "web bang shortcut youtube github wikipedia"),
        // Panel & Menu Navigation
        s("Tab / Shift + Tab", "Move focus", "Step keyboard focus forward or backward through panel controls", "Panel & Menu Navigation", "accessibility keyboard focus"),
        s("Arrows", "Navigate or adjust slider", "Move focus between controls, or nudge a focused slider by 5%", "Panel & Menu Navigation", "keyboard focus slider"),
        s("Enter / Space", "Activate control", "Press the currently focused button or toggle", "Panel & Menu Navigation", "keyboard focus press click"),
        s("Shift + F10 / Menu", "Context menu", "Open the context menu for the focused item", "Panel & Menu Navigation", "keyboard right-click menu"),
        s("Type a letter", "Jump in menu", "Jump to the next menu item starting with that letter", "Panel & Menu Navigation", "menu mnemonic jump"),
        // Color Picker
        s("Left-click", "Pick colour", "Sample the colour under the cursor and copy its hex code", "Color Picker", "color eyedropper hex copy"),
        s("Right-click / Esc", "Cancel colour picker", "Exit the colour picker without copying", "Color Picker", "color cancel dismiss"),
        // Bar & Mouse
        s("Scroll on Pill / Status", "Volume or virtual desktops", "Adjust volume, or switch virtual desktops if enabled in Bar settings", "Bar & Mouse", "wheel audio"),
        s("Middle-click app", "New window or close app", "Opens a new window (or closes all windows if configured)", "Bar & Mouse", "mouse bar"),
        s("Shift + Click app", "Open new window", "Always launches a new window of that app", "Bar & Mouse", "mouse bar"),
        s("Right-click bar", "Bar menu", "Quick access to Settings, Shortcuts, Islands, and Task Manager", "Bar & Mouse", "context menu"),
        s("Shift + Right-click tray", "Tray icon actions", "Pin, unpin, or end a background tray application", "Bar & Mouse", "notification area"),
        s("Drag window preview", "Move window", "Drag a live window preview to reposition or move it across monitors", "Bar & Mouse", "hover preview monitor"),
    ]);

    list
}

pub fn search(query: &str, keys: &TilingKeys, apps: &[AppShortcut], is_german: bool) -> Vec<Shortcut> {
    let list = all(keys, apps, is_german);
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
        assert_eq!(search("", &k, &[], false).len(), all(&k, &[], false).len());
        assert_eq!(search("   ", &k, &[], false).len(), all(&k, &[], false).len());
    }

    #[test]
    fn filters_and_ranks_matches() {
        let k = TilingKeys::default();
        let hypr = search("hyprland", &k, &[], false);
        assert!(hypr.len() >= 11);
        assert!(hypr.iter().all(|s| s.category == "Tiling"));

        let swap = search("win swap", &k, &[], false);
        assert_eq!(swap.len(), 2);
        assert_eq!(swap[0].title, "Swap tiled window");
        assert_eq!(swap[1].title, "Swap tiled windows");

        let monocle = search("monocle", &k, &[], false);
        assert_eq!(monocle.len(), 1);
        assert_eq!(monocle[0].keys, "Win + M");

        let clip = search("clipboard", &k, &[], false);
        assert!(clip.iter().any(|s| s.keys == "Win + V"));
        assert!(clip.iter().any(|s| s.keys == "Ctrl + Tab"));

        assert!(search("volume", &k, &[], false).iter().any(|s| s.keys == "Volume Up / Down / Mute"));
        assert!(search("yt", &k, &[], false).iter().any(|s| s.title == "Web search prefixes"));

        assert!(search("xyznonexistenttoken", &k, &[], false).is_empty());
    }

    #[test]
    fn includes_custom_app_shortcuts() {
        let k = TilingKeys::default();
        let apps = vec![
            AppShortcut { app: "notepad.exe".into(), name: "Notepad".into(), mods: AppShortcut::MOD_WIN | AppShortcut::MOD_ALT, key: "N".into() },
            AppShortcut { app: "calc.exe".into(), name: String::new(), mods: AppShortcut::MOD_CTRL | AppShortcut::MOD_ALT, key: "C".into() },
            AppShortcut { app: "ignored.exe".into(), name: "Ignored".into(), mods: 0, key: "X".into() },
        ];
        let hits = search("App Shortcuts", &k, &apps, false);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].keys, "Win + Alt + N");
        assert_eq!(hits[0].title, "Notepad");
        assert_eq!(hits[1].keys, "Ctrl + Alt + C");
        assert_eq!(hits[1].title, "calc.exe");
    }

    #[test]
    fn reflects_rebound_keys() {
        let k = TilingKeys { close: "W".into(), ..Default::default() };
        let hits = search("win w", &k, &[], false);
        assert!(hits.iter().any(|s| s.title == "Close focused window" && s.keys == "Win + W"));
    }

    #[test]
    fn reflects_german_layout() {
        let k = TilingKeys::de();
        let list = all(&k, &[], true);
        assert!(list.iter().any(|s| s.title == "Keyboard shortcuts" && s.keys == "Win + -"));
        assert!(list.iter().any(|s| s.title == "Switch windows of same app" && s.keys == "Alt + ^"));
        assert!(list.iter().any(|s| s.title == "Same app backwards" && s.keys == "Alt + Shift + ^"));
    }
}
