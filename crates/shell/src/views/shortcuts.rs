//! Searchable keyboard shortcuts overlay (Win + /).
use crate::state::*;
use crate::ui::*;
use winbar_core::i18n::{plural, tr};
use winbar_core::rect;
use winbar_core::shortcuts;

const PAD: f32 = 18.0;
const TOP: f32 = 44.0;
const LIST: f32 = 440.0;
const ROW: f32 = 52.0;
const HEAD: f32 = 28.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (640.0f32.min(ctx.w - 24.0), (PAD + TOP + 12.0 + LIST + 12.0 + 20.0 + PAD).min(ctx.h - 24.0))
}

fn content_height(hits: &[shortcuts::Shortcut]) -> f32 {
    let mut h = 4.0;
    let mut last_cat = "";
    for s in hits {
        if s.category != last_cat {
            h += HEAD;
            last_cat = s.category;
        }
        h += ROW;
    }
    h + 8.0
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(TOP);
    ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Close"), Act::Close).tip = Some(tr("Close").into());
    top.cut_right(8.0);
    ui.field(top, Field::Shortcuts, tr("Search keyboard shortcuts"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);

    let query = st.draft(Field::Shortcuts);
    let keys = &st.cfg.tiling.keys;
    let apps = &st.cfg.general.app_shortcuts;
    let is_de = st.german_shortcuts();
    let total = shortcuts::all(keys, apps, is_de).len();
    let hits = shortcuts::search(query, keys, apps, is_de);

    let mut foot = a.cut_bottom(20.0);
    a.cut_bottom(12.0);
    let count = if query.trim().is_empty() { plural(hits.len() as u64, "shortcut", "shortcuts") } else { format!("{} / {}", hits.len(), total) };
    let cw = ui.p.measure(&count, 11.5, 400) + 4.0;
    ui.right(&count, foot.cut_right(cw), 11.5, 400, c.faint);

    let toggle_key = format!("Win + {}", keys.shortcuts);
    let esc_label = if query.is_empty() { tr("Close") } else { tr("Clear") };
    for (key, what) in [(toggle_key.as_str(), tr("Toggle")), ("Esc", esc_label)] {
        let kw = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(kw);
        ui.plate(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let tw = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(tw), 11.5, 400, c.faint);
    }

    if hits.is_empty() {
        ui.empty(a, g::KEYBOARD, tr("No matching shortcuts"), query);
        return;
    }
    ui.out.body = Some((a, content_height(&hits)));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let hits = shortcuts::search(st.draft(Field::Shortcuts), &st.cfg.tiling.keys, &st.cfg.general.app_shortcuts, st.german_shortcuts());
    let mut a = ui.p.area();
    a.cut_top(4.0);
    let mut last_cat = "";
    for s in hits {
        if s.category != last_cat {
            ui.text(s.category, a.cut_top(HEAD).inset(6.0, 0.0), 12.0, 600, c.accent);
            last_cat = s.category;
        }
        let r = a.cut_top(ROW).inset(2.0, 2.0);
        ui.spot(r, &format!("{}: {}", s.title, s.keys), 12.0, Act::None);
        let bw = (ui.p.measure(&s.keys, 12.0, 600) + 20.0).min(r.w * 0.48);
        let badge = rect(r.right() - bw - 10.0, r.cy() - 13.0, bw, 26.0);
        ui.plate(badge, 8.0, c.track);
        ui.center(&s.keys, badge, 12.0, 600, c.text);
        let tx = r.x + 12.0;
        let tw = (badge.x - 12.0 - tx).max(1.0);
        ui.text(&s.title, rect(tx, r.y + 7.0, tw, 19.0), 13.5, 600, c.text);
        ui.text(&s.detail, rect(tx, r.y + 26.0, tw, 16.0), 11.5, 400, c.dim);
    }
}
