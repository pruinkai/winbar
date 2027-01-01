//! Native glass panel renderer for user extensions (`%LOCALAPPDATA%\Winbar\extensions\<id>`).
use crate::state::*;
use crate::ui::*;
use winbar_core::color::Color;
use winbar_core::extensions::Block;
use winbar_core::i18n::tr;
use winbar_core::rect;

const PAD: f32 = 18.0;
const HEAD_H: f32 = 48.0;
const ERR_H: f32 = 44.0;
const DEFAULT_W: f32 = 480.0;
const GAP: f32 = 8.0;

/// Resolve a manifest icon name (or single Unicode character) to a glyph.
pub fn icon_glyph(spec: &str) -> char {
    let trimmed = spec.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "" | "bolt" | "zap" | "flash" => g::BOLT,
        "globe" | "web" | "world" => g::GLOBE,
        "clock" | "time" => g::CLOCK,
        "timer" | "stopwatch" => g::TIMER,
        "terminal" | "shell" | "console" | "window" => g::WINDOW,
        "apps" | "grid" | "tiles" => g::APPS,
        "bell" | "alert" | "notify" => g::BELL,
        "calendar" | "date" => g::CALENDAR,
        "chart" | "speed" | "metrics" => g::SPEED,
        "cpu" | "chip" => g::CPU,
        "disk" | "storage" => g::DISK,
        "network" | "net" => g::NETWORK,
        "folder" | "dir" => g::FOLDER,
        "file" | "doc" => g::FILE,
        "settings" | "gear" => g::SETTINGS,
        "keyboard" | "keys" => g::KEYBOARD,
        "calc" | "money" | "dollar" => g::CALC,
        "sun" | "day" => g::SUN,
        "moon" | "night" => g::MOON,
        "lock" | "security" => g::LOCK,
        "shield" => g::SHIELD,
        "pin" => g::PIN,
        "home" => g::HOME,
        "copy" => g::COPY,
        "info" => g::INFO,
        "sliders" => g::SLIDERS,
        "check" => g::CHECK,
        _ => trimmed.chars().next().unwrap_or(g::BOLT),
    }
}

fn block_height(b: &Block) -> f32 {
    match b {
        Block::Heading { .. } => 28.0,
        Block::Text { text, .. } => {
            let lines = (text.chars().count() as f32 / 58.0).ceil().max(1.0).min(6.0);
            lines * 18.0 + 6.0
        }
        Block::Stat { detail, .. } => if detail.is_some() { 76.0 } else { 62.0 },
        Block::Progress { .. } => 48.0,
        Block::Row { subtitle, .. } => if subtitle.is_some() { 54.0 } else { 42.0 },
        Block::Buttons { .. } => 38.0,
        Block::Input { .. } => 40.0,
        Block::Divider => 13.0,
        Block::Empty { .. } => 96.0,
    }
}

fn content_height(blocks: &[Block]) -> f32 {
    let mut h = 4.0;
    for b in blocks {
        h += block_height(b) + GAP;
    }
    h + 4.0
}

fn parse_accent(spec: Option<&str>, fallback: Color) -> Color {
    spec.and_then(|s| Color::parse(s.trim())).unwrap_or(fallback)
}

pub fn size(st: &State, ctx: Ctx, id: &str) -> (f32, f32) {
    let ext = st.extensions.iter().find(|e| e.id == id);
    let w = ext
        .and_then(|e| e.payload.as_ref())
        .and_then(|p| p.panel.as_ref())
        .and_then(|pv| pv.width)
        .unwrap_or(DEFAULT_W)
        .clamp(340.0, 720.0)
        .min(ctx.w - 24.0);
    let body_h = ext
        .and_then(|e| e.payload.as_ref())
        .and_then(|p| p.panel.as_ref())
        .map(|pv| content_height(&pv.blocks))
        .unwrap_or(140.0);
    let err_h = if ext.is_some_and(|e| e.error.is_some()) { ERR_H + 10.0 } else { 0.0 };
    let h = (PAD + HEAD_H + 10.0 + err_h + body_h + PAD).clamp(180.0, (ctx.h - 48.0).max(200.0));
    (w, h)
}

pub fn draw(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(ext) = st.extensions.iter().find(|e| e.id == id) else {
        let mut top = a.cut_top(HEAD_H);
        ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Close"), Act::Close).tip = Some(tr("Close").into());
        ui.empty(a, g::APPS, tr("Extension not found"), id);
        return;
    };

    let panel = ext.payload.as_ref().and_then(|p| p.panel.as_ref());
    let title = panel.and_then(|p| p.title.as_deref()).filter(|s| !s.is_empty()).unwrap_or(&ext.manifest.name);
    let subtitle = panel
        .and_then(|p| p.subtitle.as_deref())
        .filter(|s| !s.is_empty())
        .or_else(|| (!ext.manifest.description.is_empty()).then_some(ext.manifest.description.as_str()));

    let mut top = a.cut_top(HEAD_H);
    ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Close"), Act::Close).tip = Some(tr("Close").into());
    top.cut_right(4.0);
    let refresh_label = if ext.loading { tr("Refreshing…") } else { tr("Refresh") };
    ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), g::REFRESH, refresh_label, Act::ExtRefresh(ext.id.clone())).tip = Some(refresh_label.into());
    top.cut_right(8.0);
    let ic = top.cut_left(36.0).center(34.0, 34.0);
    ui.plate(ic, 10.0, c.track);
    ui.p.icon(icon_glyph(&ext.manifest.icon), ic, 16.0, c.accent);
    top.cut_left(10.0);
    if let Some(sub) = subtitle {
        ui.text(title, rect(top.x, top.y + 4.0, top.w, 22.0), 16.0, 600, c.text);
        ui.text(sub, rect(top.x, top.y + 26.0, top.w, 16.0), 11.5, 400, c.dim);
    } else {
        ui.text(title, top, 16.0, 600, c.text);
    }
    a.cut_top(10.0);

    if let Some(err) = &ext.error {
        let er = a.cut_top(ERR_H);
        ui.plate(er, 10.0, c.bad.alpha(0.16));
        ui.text(err, er.inset(12.0, 0.0), 12.0, 500, c.bad);
        a.cut_top(10.0);
    }

    if let Some(pv) = panel {
        if pv.blocks.is_empty() {
            ui.empty(a, icon_glyph(&ext.manifest.icon), title, tr("This extension has not returned any panel blocks."));
            return;
        }
        ui.out.body = Some((a, content_height(&pv.blocks)));
    } else if ext.loading {
        ui.empty(a, g::REFRESH, tr("Loading…"), &ext.manifest.name);
    } else if ext.error.is_none() {
        ui.empty(a, icon_glyph(&ext.manifest.icon), title, tr("Click refresh to run this extension."));
    }
}

pub fn body(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let Some(ext) = st.extensions.iter().find(|e| e.id == id) else { return };
    let Some(pv) = ext.payload.as_ref().and_then(|p| p.panel.as_ref()) else { return };

    let mut a = ui.p.area();
    a.cut_top(4.0);
    for b in &pv.blocks {
        let h = block_height(b);
        let r = a.cut_top(h);
        a.cut_top(GAP);
        match b {
            Block::Heading { text, right } => {
                let mut hr = r;
                if let Some(rv) = right {
                    let rw = ui.p.measure(rv, 11.5, 500) + 6.0;
                    ui.right(rv, hr.cut_right(rw), 11.5, 500, c.faint);
                }
                ui.text(text, hr, 12.5, 600, c.accent);
            }
            Block::Text { text, muted } => {
                ui.para(text, r, 13.0, if *muted { c.dim } else { c.text });
            }
            Block::Stat { label, value, detail, color } => {
                ui.card(r);
                let inner = r.inset(14.0, 10.0);
                let col = parse_accent(color.as_deref(), c.text);
                ui.text(label, rect(inner.x, inner.y, inner.w, 16.0), 11.5, 600, c.dim);
                ui.text(value, rect(inner.x, inner.y + 17.0, inner.w, 26.0), 22.0, 600, col);
                if let Some(d) = detail {
                    ui.text(d, rect(inner.x, inner.y + 44.0, inner.w, 16.0), 11.5, 400, c.faint);
                }
            }
            Block::Progress { label, value, text, color } => {
                let mut top = rect(r.x, r.y + 2.0, r.w, 18.0);
                let right_txt = text.clone().unwrap_or_else(|| format!("{}%", (value.clamp(0.0, 1.0) * 100.0).round() as u32));
                let rw = ui.p.measure(&right_txt, 12.0, 600) + 6.0;
                ui.right(&right_txt, top.cut_right(rw), 12.0, 600, c.dim);
                ui.text(label, top, 12.5, 600, c.text);
                let bar = rect(r.x, r.y + 26.0, r.w, 9.0);
                ui.plate(bar, 4.5, c.track);
                let fw = (bar.w * value.clamp(0.0, 1.0)).round();
                if fw >= 2.0 {
                    let col = parse_accent(color.as_deref(), c.accent);
                    ui.p.fill(rect(bar.x, bar.y, fw, bar.h), 4.5, col);
                }
            }
            Block::Row { title, subtitle, value, action, badge, checked } => {
                ui.card(r);
                if let Some(act) = action {
                    ui.spot(r, title, 12.0, Act::ExtAction(ext.id.clone(), act.clone()));
                }
                let mut inner = r.inset(12.0, 0.0);
                if let Some(on) = checked {
                    let chk = inner.cut_left(22.0).center(18.0, 18.0);
                    ui.plate(chk, 5.0, if *on { c.accent } else { c.track });
                    if *on {
                        ui.p.icon(g::CHECK, chk, 11.0, c.on_accent);
                    }
                    inner.cut_left(8.0);
                }
                if let Some(val) = value {
                    let vw = (ui.p.measure(val, 12.5, 600) + 12.0).min(inner.w * 0.4);
                    ui.right(val, inner.cut_right(vw), 12.5, 600, c.text);
                    inner.cut_right(6.0);
                }
                if let Some(bg) = badge {
                    let bw = (ui.p.measure(bg, 10.5, 600) + 14.0).min(inner.w * 0.35);
                    let br = inner.cut_right(bw).center(bw, 22.0);
                    ui.plate(br, 6.0, c.accent.alpha(0.18));
                    ui.center(bg, br, 10.5, 600, c.accent);
                    inner.cut_right(8.0);
                }
                if let Some(sub) = subtitle {
                    ui.text(title, rect(inner.x, inner.y + 8.0, inner.w, 19.0), 13.5, 600, c.text);
                    ui.text(sub, rect(inner.x, inner.y + 28.0, inner.w, 16.0), 11.5, 400, c.dim);
                } else {
                    ui.text(title, inner, 13.5, 600, c.text);
                }
            }
            Block::Buttons { items } => {
                if items.is_empty() {
                    continue;
                }
                let gap = 8.0;
                let bw = ((r.w - gap * (items.len().saturating_sub(1) as f32)) / items.len() as f32).max(60.0);
                let mut x = r.x;
                for item in items {
                    let br = rect(x, r.y, bw, r.h);
                    let kind = if item.primary { Kind::Primary } else { Kind::Normal };
                    ui.button(br, None, &item.label, kind, Act::ExtAction(ext.id.clone(), item.action.clone()));
                    x += bw + gap;
                }
            }
            Block::Input { placeholder, submit_label, action, .. } => {
                let mut ir = r;
                let label = submit_label.as_deref().filter(|s| !s.is_empty()).unwrap_or(tr("Send"));
                let sw = (ui.p.measure(label, 13.0, 600) + 28.0).max(70.0);
                ui.button(ir.cut_right(sw), None, label, Kind::Primary, Act::ExtSubmit(ext.id.clone(), action.clone()));
                ir.cut_right(8.0);
                ui.field(ir, Field::ExtInput, placeholder, None, 13.0);
            }
            Block::Divider => {
                ui.p.fill(rect(r.x, r.cy(), r.w, 1.0), 0.0, c.track);
            }
            Block::Empty { title, subtitle } => {
                ui.empty(r, icon_glyph(&ext.manifest.icon), title, subtitle.as_deref().unwrap_or(""));
            }
        }
    }
}
