//! Web App Creator panel: create and manage chromeless `--app=` shortcuts that appear in Win Search.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::WebApp;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 20.0;
const ROW_H: f32 = 54.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (560.0f32.min(ctx.w - 24.0), 500.0f32.min(ctx.h - 48.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);

    let mut head = a.cut_top(40.0);
    ui.icon_button(head.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Close"), Act::Close).tip = Some(tr("Close").into());
    ui.p.icon(g::GLOBE, head.cut_left(26.0), 20.0, c.accent);
    head.cut_left(8.0);
    ui.text(tr("Web apps"), head, 18.0, 600, c.text);

    a.cut_top(10.0);
    let form = a.cut_top(134.0);
    ui.plate(form, 16.0, c.card);
    let mut f = form.inset(14.0, 12.0);
    ui.field(f.cut_top(34.0), Field::WebAppName, tr("App name (e.g. YouTube Music)"), Some(g::APPS), 13.5);
    f.cut_top(8.0);
    ui.field(f.cut_top(34.0), Field::WebAppUrl, tr("URL (e.g. music.youtube.com)"), Some(g::LINK), 13.5);
    f.cut_top(10.0);
    let btn_w = ui.p.measure(tr("Create web app"), 13.0, 600) + 32.0;
    ui.button(rect(f.right() - btn_w, f.y, btn_w, 30.0), Some(g::ADD), tr("Create web app"), Kind::Primary, Act::CreateWebApp);
    ui.text(tr("Opens as a standalone window & appears in Win Search"), rect(f.x, f.y, (f.w - btn_w - 10.0).max(1.0), 30.0), 11.5, 400, c.dim);

    a.cut_top(14.0);
    if st.cfg.webapps.is_empty() {
        ui.empty(a, g::GLOBE, tr("No web apps yet"), tr("Add any site above to install it as a chromeless app"));
        return;
    }
    let content_h = (st.cfg.webapps.len() as f32) * ROW_H + 8.0;
    ui.out.body = Some((a, content_h));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    a.cut_top(4.0);
    for (i, app) in st.cfg.webapps.iter().enumerate() {
        let r = a.cut_top(ROW_H).inset(2.0, 3.0);
        ui.plate(r, 14.0, c.card);
        let mut inner = r.inset(12.0, 0.0);
        let del = inner.cut_right(32.0).center(30.0, 30.0);
        ui.icon_button(del, g::DELETE, tr("Remove"), Act::DeleteWebApp(i)).tip = Some(tr("Remove").into());
        inner.cut_right(4.0);
        let ref_r = inner.cut_right(32.0).center(30.0, 30.0);
        ui.icon_button(ref_r, g::REFRESH, tr("Refresh favicon"), Act::RefreshWebAppIcon(i)).tip = Some(tr("Refresh favicon").into());
        inner.cut_right(6.0);
        let open_w = ui.p.measure(tr("Open"), 12.5, 600) + 24.0;
        let open_r = inner.cut_right(open_w).center(open_w, 30.0);
        ui.button(open_r, None, tr("Open"), Kind::Normal, Act::LaunchWebApp(i));
        inner.cut_right(10.0);
        let ico_r = inner.cut_left(36.0).center(30.0, 30.0);
        if !app.icon.is_empty() {
            ui.picture(&IconRef::File(app.icon.clone()), ico_r);
        } else {
            ui.p.icon(g::GLOBE, ico_r, 20.0, c.accent);
        }
        inner.cut_left(10.0);
        ui.text(&app.name, rect(inner.x, inner.y + 7.0, inner.w, 19.0), 13.5, 600, c.text);
        ui.text(&WebApp::host(&app.url), rect(inner.x, inner.y + 25.0, inner.w, 16.0), 11.5, 400, c.dim);
    }
}
