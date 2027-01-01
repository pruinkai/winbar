//! Declarative JSON-UI extension protocol and manifest schema.
//!
//! Extensions live outside the repo and installer in `%LOCALAPPDATA%\Winbar\extensions\<id>\`,
//! each containing a `manifest.toml` and a runnable script or executable that prints JSON
//! matching [`Payload`] to `stdout`.
use serde::{Deserialize, Serialize};

/// Metadata and execution rules parsed from `<extension-dir>/manifest.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    /// Named icon (`"bolt"`, `"star"`, `"globe"`, etc.) or a single Unicode character.
    pub icon: String,
    /// Relative script/exe inside the extension folder (e.g. `"run.ps1"`, `"run.py"`), or a command on `PATH`.
    pub command: String,
    pub args: Vec<String>,
    /// Auto-refresh interval in seconds; `0` means on-demand only.
    pub refresh_seconds: u64,
    /// Execution timeout in seconds (clamped to `1..=30`).
    pub timeout_seconds: u64,
    /// Optional Start search keyword alias.
    pub keyword: String,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            version: "0.1.0".into(),
            description: String::new(),
            author: String::new(),
            icon: "bolt".into(),
            command: String::new(),
            args: vec![],
            refresh_seconds: 60,
            timeout_seconds: 10,
            keyword: String::new(),
        }
    }
}

impl Manifest {
    pub fn sanitize_id(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        for c in raw.chars() {
            let l = c.to_ascii_lowercase();
            if l.is_ascii_alphanumeric() || l == '-' || l == '_' {
                out.push(l);
            } else if (l.is_whitespace() || l == '.') && !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        }
        out.trim_matches(['-', '_']).to_string()
    }

    pub fn parse(toml_str: &str, folder_name: &str) -> Result<Self, String> {
        let mut m: Manifest = toml::from_str(toml_str).map_err(|e| format!("Invalid manifest.toml: {e}"))?;
        let raw_id = if m.id.trim().is_empty() { folder_name } else { m.id.trim() };
        m.id = Self::sanitize_id(raw_id);
        if m.id.is_empty() {
            return Err("Extension id cannot be empty".into());
        }
        if m.name.trim().is_empty() {
            m.name = folder_name.to_string();
        } else {
            m.name = m.name.trim().to_string();
        }
        if m.command.trim().is_empty() {
            return Err("manifest.toml must specify `command`".into());
        }
        m.command = m.command.trim().to_string();
        m.version = if m.version.trim().is_empty() { "0.1.0".into() } else { m.version.trim().to_string() };
        m.timeout_seconds = m.timeout_seconds.clamp(1, 30);
        m.keyword = m.keyword.trim().to_string();
        Ok(m)
    }
}

/// Top-level JSON payload printed to `stdout` by an extension process.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Payload {
    pub bar: Option<BarChip>,
    pub panel: Option<PanelView>,
    pub toast: Option<ToastMsg>,
    pub search: Vec<SearchEntry>,
}

impl Payload {
    pub fn parse(json_str: &str) -> Result<Self, String> {
        let trimmed = json_str.trim();
        if trimmed.is_empty() {
            return Err("Extension produced empty output".into());
        }
        serde_json::from_str(trimmed).map_err(|e| format!("Invalid JSON output: {e}"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarChip {
    pub label: String,
    pub detail: String,
    pub color: Option<String>,
    /// Optional progress value in `0.0..=1.0`.
    pub progress: Option<f32>,
    pub tooltip: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelView {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub width: Option<f32>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToastMsg {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchEntry {
    pub title: String,
    pub subtitle: String,
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Block {
    Heading {
        text: String,
        #[serde(default)]
        right: Option<String>,
    },
    Text {
        text: String,
        #[serde(default)]
        muted: bool,
    },
    Stat {
        label: String,
        value: String,
        #[serde(default)]
        detail: Option<String>,
        #[serde(default)]
        color: Option<String>,
    },
    Progress {
        label: String,
        value: f32,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        color: Option<String>,
    },
    Row {
        title: String,
        #[serde(default)]
        subtitle: Option<String>,
        #[serde(default)]
        value: Option<String>,
        #[serde(default)]
        action: Option<String>,
        #[serde(default)]
        badge: Option<String>,
        #[serde(default)]
        checked: Option<bool>,
    },
    Buttons {
        items: Vec<ButtonItem>,
    },
    Input {
        id: String,
        #[serde(default)]
        placeholder: String,
        #[serde(default)]
        submit_label: Option<String>,
        action: String,
    },
    Divider,
    Empty {
        title: String,
        #[serde(default)]
        subtitle: Option<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ButtonItem {
    pub label: String,
    pub action: String,
    pub primary: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_id_normalizes_names() {
        assert_eq!(Manifest::sanitize_id("My Cool.Ext!"), "my-cool-ext");
        assert_eq!(Manifest::sanitize_id("stripe_mrr-2"), "stripe_mrr-2");
        assert_eq!(Manifest::sanitize_id("  ...  "), "");
    }

    #[test]
    fn parses_manifest_with_defaults_and_clamping() {
        let toml = r#"
name = "Hello Demo"
command = "run.ps1"
timeout_seconds = 999
keyword = "hello"
"#;
        let m = Manifest::parse(toml, "Hello Demo").unwrap();
        assert_eq!(m.id, "hello-demo");
        assert_eq!(m.name, "Hello Demo");
        assert_eq!(m.version, "0.1.0");
        assert_eq!(m.icon, "bolt");
        assert_eq!(m.refresh_seconds, 60);
        assert_eq!(m.timeout_seconds, 30);
        assert_eq!(m.keyword, "hello");

        assert!(Manifest::parse("name = \"NoCmd\"", "nocmd").is_err());
        assert!(Manifest::parse("command = \"x.ps1\"", "...").is_err());
    }

    #[test]
    fn parses_full_payload_and_all_block_variants() {
        let json = r##"{
            "bar": { "label": "$4.2k", "detail": "MRR", "color": "#22c55e", "progress": 0.42, "tooltip": "Monthly revenue" },
            "toast": { "title": "Updated", "body": "Saved value" },
            "search": [{ "title": "Reset counter", "subtitle": "Zero it out", "action": "reset" }],
            "panel": {
                "title": "Demo",
                "subtitle": "Subtitle",
                "width": 500,
                "blocks": [
                    { "type": "heading", "text": "Overview", "right": "Live" },
                    { "type": "text", "text": "Hello world", "muted": true },
                    { "type": "stat", "label": "Count", "value": "42", "detail": "+3 today", "color": "#3b82f6" },
                    { "type": "progress", "label": "Goal", "value": 0.75, "text": "75%" },
                    { "type": "row", "title": "Task", "subtitle": "Details", "value": "10m", "action": "toggle:1", "badge": "New", "checked": true },
                    { "type": "buttons", "items": [{ "label": "+1", "action": "inc", "primary": true }, { "label": "Reset", "action": "reset" }] },
                    { "type": "input", "id": "note", "placeholder": "Write a note...", "submit_label": "Save", "action": "note" },
                    { "type": "divider" },
                    { "type": "empty", "title": "Nothing here", "subtitle": "Add something above" }
                ]
            }
        }"##;
        let p = Payload::parse(json).unwrap();
        assert_eq!(p.bar.as_ref().unwrap().label, "$4.2k");
        assert_eq!(p.toast.as_ref().unwrap().title, "Updated");
        assert_eq!(p.search.len(), 1);
        let blocks = &p.panel.as_ref().unwrap().blocks;
        assert_eq!(blocks.len(), 9);
        assert!(matches!(blocks[0], Block::Heading { .. }));
        assert!(matches!(blocks[1], Block::Text { muted: true, .. }));
        assert!(matches!(blocks[2], Block::Stat { .. }));
        assert!(matches!(blocks[3], Block::Progress { .. }));
        assert!(matches!(blocks[4], Block::Row { checked: Some(true), .. }));
        assert!(matches!(blocks[5], Block::Buttons { .. }));
        assert!(matches!(blocks[6], Block::Input { .. }));
        assert!(matches!(blocks[7], Block::Divider));
        assert!(matches!(blocks[8], Block::Empty { .. }));
        assert!(Payload::parse("   ").is_err());
        assert!(Payload::parse("{bad").is_err());
    }
}
