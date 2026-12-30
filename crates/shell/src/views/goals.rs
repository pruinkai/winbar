//! Monetary Goals panel (`Win + G`): target amounts, timeframes, pace bars, and rolling sub-goals.
use crate::state::*;
use crate::ui::*;
use smooth_core::goals::{format_money, Goal};
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 20.0;
const SUB_H: f32 = 36.0;
const INLINE_LOG_H: f32 = 42.0;
const INLINE_SUB_H: f32 = 44.0;
const CARD_BASE_H: f32 = 96.0;
const CARD_GAP: f32 = 10.0;

/// Button width matching `Ui::button`'s `13.0` / `600` font metrics and internal padding.
fn btn_w(ui: &Ui, label: &str, with_icon: bool) -> f32 {
    let pad = if with_icon { 44.0 } else { 28.0 };
    ui.p.measure(label, 13.0, 600).ceil() + pad
}

pub fn size(ctx: Ctx) -> (f32, f32) {
    (720.0f32.min(ctx.w - 24.0), 640.0f32.min(ctx.h - 48.0))
}

fn card_height(st: &State, g: &Goal) -> f32 {
    let mut h = CARD_BASE_H;
    let logging_here = st.goal_log_for.is_some_and(|(gid, _)| gid == g.id);
    if logging_here {
        h += INLINE_LOG_H;
    }
    if st.goal_sub_for == Some(g.id) {
        h += INLINE_SUB_H;
    }
    if !g.subgoals.is_empty() {
        h += 6.0 + g.subgoals.len() as f32 * SUB_H;
    }
    h
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);

    // Header
    let mut head = a.cut_top(38.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close).tip = Some(tr("Close").into());
    head.cut_right(6.0);
    let show_new = st.goal_new || st.goals.goals.is_empty();
    let new_label = tr("New goal");
    let new_w = btn_w(ui, new_label, true);
    ui.button(head.cut_right(new_w).center(new_w, 30.0), Some(g::ADD), new_label, if show_new { Kind::Primary } else { Kind::Normal }, Act::GoalToggleNew);
    head.cut_right(6.0);
    let cur = &st.goals.currency;
    let cur_w = btn_w(ui, cur, false).max(38.0);
    ui.button(head.cut_right(cur_w).center(cur_w, 30.0), None, cur, Kind::Normal, Act::GoalCycleCurrency).tip = Some(tr("Switch currency").into());
    ui.p.icon(g::BOLT, head.cut_left(26.0), 20.0, c.accent);
    head.cut_left(6.0);
    ui.text(tr("Monetary goals"), head, 18.0, 600, c.text);

    // Overall summary bar
    if !st.goals.goals.is_empty() {
        a.cut_top(10.0);
        let sum = a.cut_top(58.0);
        ui.plate(sum, 14.0, c.card);
        let mut s = sum.inset(14.0, 10.0);
        let top = s.cut_top(20.0);
        let total_earned = st.goals.total_earned_cents();
        let total_target = st.goals.total_target_cents();
        let pct = st.goals.overall_progress();
        let summary = format!("{} / {}  ·  {}%", format_money(total_earned, cur), format_money(total_target, cur), (pct * 100.0).round() as u32);
        let sw = ui.p.measure(&summary, 13.0, 600);
        ui.text(&summary, rect(top.x, top.y, sw + 4.0, top.h), 13.0, 600, c.text);
        let count = if st.goals.goals.len() == 1 { "1 goal".into() } else { format!("{} goals", st.goals.goals.len()) };
        ui.right(&count, top, 12.0, 400, c.dim);
        s.cut_top(8.0);
        let bar = s.cut_top(10.0);
        ui.p.fill(bar, 5.0, c.track);
        let fill_w = (bar.w * pct).round().max(if total_earned > 0 { 8.0 } else { 0.0 });
        if fill_w > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, fill_w.min(bar.w), bar.h), 5.0, if pct >= 1.0 { c.good } else { c.accent });
        }
    }

    // Collapsible new-goal form
    if show_new {
        a.cut_top(10.0);
        let form = a.cut_top(126.0);
        ui.plate(form, 14.0, c.card);
        let mut f = form.inset(14.0, 10.0);
        ui.field(f.cut_top(32.0), Field::GoalTitle, tr("Goal name (e.g. Q1 Revenue)"), Some(g::EDIT), 13.0);
        f.cut_top(6.0);
        let mut row = f.cut_top(32.0);
        let half = (row.w - 8.0) * 0.5;
        ui.field(row.cut_left(half), Field::GoalTarget, tr("Target (e.g. 10000 or 10k)"), Some(g::BOLT), 13.0);
        row.cut_left(8.0);
        ui.field(row, Field::GoalTimeframe, tr("Timeframe (30d, 3m, year, YYYY-MM-DD)"), Some(g::CALENDAR), 13.0);
        f.cut_top(8.0);
        let mut actions = f.cut_top(28.0);
        let add_w = btn_w(ui, tr("Add goal"), true);
        ui.button(actions.cut_right(add_w), Some(g::ADD), tr("Add goal"), Kind::Primary, Act::GoalCreate);
        for (label, val) in [("30d", "30d"), ("90d", "90d"), ("Month", "month"), ("Year", "year")] {
            let w = btn_w(ui, label, false);
            ui.button(actions.cut_left(w), None, label, Kind::Normal, Act::GoalPresetTime(val));
            actions.cut_left(5.0);
        }
    }

    a.cut_top(10.0);
    let foot = a.cut_bottom(20.0);
    a.cut_bottom(4.0);
    ui.center(tr("Win + G to toggle · Sub-goals automatically roll up into the goal total"), foot, 11.5, 400, c.faint);

    if st.goals.goals.is_empty() {
        ui.empty(a, g::BOLT, tr("No monetary goals yet"), tr("Create a goal above and break it down into sub-goals"));
        return;
    }

    let total_h: f32 = st.goals.goals.iter().map(|g| card_height(st, g) + CARD_GAP).sum::<f32>() + 4.0;
    ui.out.body = Some((a, total_h));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let cur = &st.goals.currency;
    let mut a = ui.p.area();
    a.cut_top(2.0);

    for goal in &st.goals.goals {
        let ch = card_height(st, goal);
        let card = a.cut_top(ch).inset(1.0, 0.0);
        a.cut_top(CARD_GAP);
        ui.plate(card, 14.0, c.card);
        let mut r = card.inset(16.0, 12.0);

        // Row 1: title on left, action buttons on right
        let mut top = r.cut_top(30.0);
        ui.icon_button(top.cut_right(28.0).center(28.0, 28.0), g::DELETE, tr("Delete goal"), Act::GoalDelete(goal.id)).tip = Some(tr("Delete goal").into());
        top.cut_right(6.0);
        let sub_lbl = tr("Sub-goal");
        let sub_w = btn_w(ui, sub_lbl, false);
        let sub_on = st.goal_sub_for == Some(goal.id);
        ui.button(top.cut_right(sub_w).center(sub_w, 28.0), None, sub_lbl, if sub_on { Kind::Primary } else { Kind::Normal }, Act::GoalStartSub(goal.id));
        top.cut_right(6.0);
        let log_on = st.goal_log_for == Some((goal.id, None));
        let log_lbl = tr("Log");
        let log_w = btn_w(ui, log_lbl, true);
        ui.button(top.cut_right(log_w).center(log_w, 28.0), Some(g::ADD), log_lbl, if log_on { Kind::Primary } else { Kind::Normal }, Act::GoalStartLog(goal.id, None));
        top.cut_right(10.0);
        ui.text(&goal.title, top, 15.0, 600, c.text);

        // Row 2: earned/target/percent on left, pace & due date right-aligned
        r.cut_top(4.0);
        let mut meta = r.cut_top(20.0);
        let reached = goal.target_cents > 0 && goal.earned_cents() >= goal.target_cents;
        let nums = format!("{} / {} · {}%", format_money(goal.earned_cents(), cur), format_money(goal.target_cents, cur), goal.percent());
        let nw = ui.p.measure(&nums, 13.0, 600).ceil() + 8.0;
        let left = goal.days_left(today);
        let (pace_text, pace_col) = if reached {
            (tr("Goal reached!").to_string(), c.good)
        } else if left < 0 {
            (format!("{}d overdue · Due {}", -left, goal.deadline.key()), c.warn)
        } else if let Some(per_day) = goal.per_day_needed_cents(today) {
            (format!("{}d left · {}/day needed · Due {}", left, format_money(per_day, cur), goal.deadline.key()), c.dim)
        } else {
            (format!("Due {}", goal.deadline.key()), c.dim)
        };
        let pw = ui.p.measure(&pace_text, 12.0, 400).ceil() + 8.0;
        let num_col = if reached { c.good } else { c.text };
        ui.text(&nums, meta.cut_left(nw.min(meta.w)), 13.0, 600, num_col);
        if meta.w > 8.0 {
            ui.right(&pace_text, meta.cut_right(pw.min(meta.w)), 12.0, 400, pace_col);
        }

        // Row 3: progress bar with time-pace tick
        r.cut_top(8.0);
        let bar = r.cut_top(8.0);
        ui.p.fill(bar, 4.0, c.track);
        let prog = goal.progress();
        let fill_w = (bar.w * prog).round().max(if goal.earned_cents() > 0 { 6.0 } else { 0.0 });
        if fill_w > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, fill_w.min(bar.w), bar.h), 4.0, if prog >= 1.0 { c.good } else { c.accent });
        }
        let tp = goal.time_progress(today);
        if tp > 0.02 && tp < 0.98 && prog < 1.0 {
            let mx = bar.x + (bar.w * tp).round();
            ui.p.fill(rect(mx - 1.0, bar.y - 2.0, 2.0, bar.h + 4.0), 1.0, c.text.alpha(0.65));
        }

        // Inline Log bar (for direct goal earnings OR a specific sub-goal)
        if let Some((gid, sid)) = st.goal_log_for.filter(|(gid, _)| *gid == goal.id) {
            r.cut_top(8.0);
            let mut lr = r.cut_top(32.0);
            let add_w = btn_w(ui, tr("Add"), false);
            ui.button(lr.cut_right(add_w), None, tr("Add"), Kind::Primary, Act::GoalLogSubmit);
            lr.cut_right(5.0);
            for (lbl, cents) in [("+1k", 100_000i64), ("+500", 50_000), ("+100", 10_000)] {
                let w = btn_w(ui, lbl, false);
                ui.button(lr.cut_right(w), None, lbl, Kind::Normal, Act::GoalLogDelta(gid, sid, cents));
                lr.cut_right(4.0);
            }
            let placeholder = if let Some(sub_id) = sid {
                let sub_name = goal.subgoals.iter().find(|s| s.id == sub_id).map_or("sub-goal", |s| s.title.as_str());
                format!("Add to {sub_name} (e.g. 250 or -50)")
            } else {
                "Amount earned (e.g. 250 or -50)".into()
            };
            ui.field(lr, Field::GoalLog, &placeholder, Some(g::BOLT), 12.5);
        }

        // Inline Add Sub-goal form
        if st.goal_sub_for == Some(goal.id) {
            r.cut_top(8.0);
            let mut sr = r.cut_top(34.0);
            let add_w = btn_w(ui, tr("Add"), false);
            ui.button(sr.cut_right(add_w), None, tr("Add"), Kind::Primary, Act::GoalCreateSub(goal.id));
            sr.cut_right(6.0);
            let target_w = 150.0;
            ui.field(sr.cut_right(target_w), Field::SubGoalTarget, tr("Amount (e.g. 2000)"), Some(g::BOLT), 12.5);
            sr.cut_right(6.0);
            ui.field(sr, Field::SubGoalTitle, tr("Sub-goal name"), Some(g::EDIT), 12.5);
        }

        // Sub-goals list
        if !goal.subgoals.is_empty() {
            r.cut_top(6.0);
            for sub in &goal.subgoals {
                let mut row = r.cut_top(SUB_H).inset(2.0, 2.0);
                // Left guide line
                ui.p.fill(rect(row.x + 2.0, row.y + 4.0, 2.0, row.h - 8.0), 1.0, if sub.is_done() { c.good } else { c.line });
                row.cut_left(10.0);
                ui.icon_button(row.cut_right(26.0).center(24.0, 24.0), g::DELETE, tr("Remove"), Act::GoalDeleteSub(goal.id, sub.id));
                row.cut_right(2.0);
                let sub_log_on = st.goal_log_for == Some((goal.id, Some(sub.id)));
                ui.icon_button(row.cut_right(26.0).center(24.0, 24.0), g::ADD, tr("Log"), Act::GoalStartLog(goal.id, Some(sub.id))).tip = Some(tr("Log to sub-goal").into());
                let _ = sub_log_on;
                row.cut_right(6.0);

                // Mini progress bar
                let bar_w = 88.0;
                let mini = row.cut_right(bar_w).center(bar_w, 5.0);
                ui.p.fill(mini, 2.5, c.track);
                let sp = sub.progress();
                if sp > 0.0 {
                    ui.p.fill(rect(mini.x, mini.y, (mini.w * sp).max(4.0), mini.h), 2.5, if sub.is_done() { c.good } else { c.accent });
                }
                row.cut_right(8.0);
                let sn = format!("{} / {}", format_money(sub.earned_cents, cur), format_money(sub.target_cents, cur));
                let snw = ui.p.measure(&sn, 12.0, 500).ceil() + 8.0;
                ui.right(&sn, row.cut_right(snw), 12.0, 500, c.dim);
                row.cut_right(6.0);

                let chk = row.cut_left(24.0).center(20.0, 20.0);
                if sub.is_done() {
                    ui.p.circle(chk.cx(), chk.cy(), 8.5, c.good);
                    ui.p.icon(g::CHECK, chk, 10.5, c.on_accent);
                } else {
                    ui.p.ring(chk.cx(), chk.cy(), 8.0, 1.4, 1.0, c.dim, c.dim);
                }
                ui.spot(chk, &sub.title, 10.0, Act::GoalToggleSub(goal.id, sub.id)).role = Role::Toggle(sub.is_done());
                row.cut_left(6.0);
                ui.text(&sub.title, row, 13.0, 500, if sub.is_done() { c.dim } else { c.text });
            }
        }
    }
}
