//! Shell-side controller for Hyprland-style Dwindle (BSP) tiling.
use winbar_core::color::Color;
use winbar_core::config::{Animations, Config, TileCorners, Tiling, WindowBlur};
use winbar_core::tile::{Dir, Tree};
use winbar_core::{rect, Rect};
use winbar_motion::{Animated, Motion, Spring};
use winbar_platform::{desks, keys, util, wins};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Paces tiling animation frames to DWM VBlank via `DwmFlush`.
/// Sleeps on a condvar at 0% CPU whenever no tiling animation is active.
pub struct TilePacer {
    active: Arc<(Mutex<bool>, Condvar)>,
    pending: Arc<AtomicBool>,
}

impl TilePacer {
    pub fn start(link: crate::jobs::Link) -> Self {
        let active = Arc::new((Mutex::new(false), Condvar::new()));
        let pending = Arc::new(AtomicBool::new(false));
        let a = Arc::clone(&active);
        let p = Arc::clone(&pending);
        let _ = std::thread::Builder::new().name("tile-vsync".into()).spawn(move || loop {
            {
                let (lock, cv) = &*a;
                let mut on = lock.lock().unwrap_or_else(|e| e.into_inner());
                while !*on {
                    on = cv.wait(on).unwrap_or_else(|e| e.into_inner());
                }
            }
            if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
            let still_on = *a.0.lock().unwrap_or_else(|e| e.into_inner());
            if still_on && !p.swap(true, Ordering::AcqRel) {
                link.send(crate::jobs::Msg::TileFrame);
            }
        });
        Self { active, pending }
    }

    pub fn set_active(&self, on: bool) {
        let (lock, cv) = &*self.active;
        let mut cur = lock.lock().unwrap_or_else(|e| e.into_inner());
        let wake = on && !*cur;
        *cur = on;
        if !on {
            self.pending.store(false, Ordering::Release);
        }
        if wake {
            cv.notify_one();
        }
    }

    pub fn ack(&self) {
        self.pending.store(false, Ordering::Release);
    }
}

fn color_rgb(c: Color) -> (u8, u8, u8) {
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (to_u8(c.r), to_u8(c.g), to_u8(c.b))
}

fn resolve_border(spec: &str, accent: Color, active: bool) -> wins::BorderColor {
    match spec.trim() {
        "" => {
            if active {
                let (r, g, b) = color_rgb(accent);
                wins::BorderColor::Rgb(r, g, b)
            } else {
                wins::BorderColor::Default
            }
        }
        "off" => wins::BorderColor::None,
        "default" => wins::BorderColor::Default,
        "subtle" => {
            let (r, g, b) = color_rgb(accent.mix(winbar_core::color::rgb(0x1e1e2e), 0.65));
            wins::BorderColor::Rgb(r, g, b)
        }
        hex => match Color::parse(hex) {
            Some(c) => {
                let (r, g, b) = color_rgb(c);
                wins::BorderColor::Rgb(r, g, b)
            }
            None => wins::BorderColor::Default,
        },
    }
}

fn monitor_in_dir(from_mon: isize, dir: Dir) -> Option<isize> {
    let mons = util::monitors();
    let from = mons.iter().find(|m| m.id == from_mon)?;
    let (fx, fy) = (from.x as f32 + from.w as f32 * 0.5, from.y as f32 + from.h as f32 * 0.5);
    let mut best: Option<(f32, f32, isize)> = None;
    for m in &mons {
        if m.id == from_mon {
            continue;
        }
        let (cx, cy) = (m.x as f32 + m.w as f32 * 0.5, m.y as f32 + m.h as f32 * 0.5);
        let (valid, primary, perp) = match dir {
            Dir::Left => (cx < fx - 10.0, fx - cx, (cy - fy).abs()),
            Dir::Right => (cx > fx + 10.0, cx - fx, (cy - fy).abs()),
            Dir::Up => (cy < fy - 10.0, fy - cy, (cx - fx).abs()),
            Dir::Down => (cy > fy + 10.0, cy - fy, (cx - fx).abs()),
        };
        if valid && best.is_none_or(|(bp, bq, _)| primary < bp - 1.0 || ((primary - bp).abs() <= 1.0 && perp < bq)) {
            best = Some((primary, perp, m.id));
        }
    }
    best.map(|b| b.2)
}

fn monitor_at_point(x: i32, y: i32) -> Option<isize> {
    util::monitors().into_iter().find(|m| x >= m.x && x < m.x + m.w && y >= m.y && y < m.y + m.h).map(|m| m.id)
}

fn dir_from_u8(d: u8) -> Dir {
    match d {
        0 => Dir::Left,
        1 => Dir::Right,
        2 => Dir::Up,
        _ => Dir::Down,
    }
}

fn close_rect(a: Rect, b: Rect, eps: f32) -> bool {
    (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps && (a.w - b.w).abs() <= eps && (a.h - b.h).abs() <= eps
}

#[derive(Clone, Copy, Debug)]
struct AnimRect {
    l: Animated,
    t: Animated,
    r: Animated,
    b: Animated,
    margins: wins::FrameMargins,
    last_sent: Option<(i32, i32, i32, i32)>,
}

impl AnimRect {
    fn new(rc: Rect, margins: wins::FrameMargins) -> Self {
        Self {
            l: Animated::new(rc.x),
            t: Animated::new(rc.y),
            r: Animated::new(rc.right()),
            b: Animated::new(rc.bottom()),
            margins,
            last_sent: None,
        }
    }

    fn target_rect(&self) -> Rect {
        let l = self.l.target();
        let t = self.t.target();
        rect(l, t, (self.r.target() - l).max(1.0), (self.b.target() - t).max(1.0))
    }

    fn matches_target(&self, rc: Rect) -> bool {
        close_rect(self.target_rect(), rc, 1.0)
    }

    fn go(&mut self, now: Instant, target: Rect, spring: Option<Spring>) {
        self.l.go(now, target.x, spring);
        self.t.go(now, target.y, spring);
        self.r.go(now, target.right(), spring);
        self.b.go(now, target.bottom(), spring);
    }

    fn sample(&self, now: Instant) -> ((i32, i32, i32, i32), Rect, bool) {
        let (l, vl) = self.l.at(now);
        let (t, vt) = self.t.at(now);
        let (r, vr) = self.r.at(now);
        let (b, vb) = self.b.at(now);
        let tl = self.l.target();
        let tt = self.t.target();
        let tr = self.r.target();
        let tb = self.b.target();
        let all_settled = self.l.settled(now) && self.t.settled(now) && self.r.settled(now) && self.b.settled(now);
        let near = (l - tl).abs() < 0.4
            && (t - tt).abs() < 0.4
            && (r - tr).abs() < 0.4
            && (b - tb).abs() < 0.4
            && vl.abs() < 8.0
            && vt.abs() < 8.0
            && vr.abs() < 8.0
            && vb.abs() < 8.0;
        let (fl, ft, fr, fb, finished) = if all_settled || near { (tl, tt, tr, tb, true) } else { (l, t, r, b, false) };
        let li = fl.round() as i32;
        let ti = ft.round() as i32;
        let ri = (fr.round() as i32).max(li + 1);
        let bi = (fb.round() as i32).max(ti + 1);
        ((li, ti, ri, bi), rect(li as f32, ti as f32, (ri - li) as f32, (bi - ti) as f32), finished)
    }
}

struct OpacityAnim {
    from: f32,
    to: f32,
    blur_from: f32,
    blur_to: f32,
    blur_kind: WindowBlur,
    start: Instant,
    duration: Duration,
}

impl OpacityAnim {
    fn sample(&self, now: Instant) -> (f32, f32, bool) {
        if self.duration.is_zero() {
            return (self.to, self.blur_to, true);
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - t).powi(3);
        let op = self.from + (self.to - self.from) * e;
        let blur = self.blur_from + (self.blur_to - self.blur_from) * e;
        let done = t >= 1.0;
        if done {
            (self.to, self.blur_to, true)
        } else {
            (op, blur, false)
        }
    }
}

#[derive(Clone, Copy)]
struct BorderAnim {
    from: (u8, u8, u8),
    to: (u8, u8, u8),
    start: Instant,
    duration: Duration,
}

impl BorderAnim {
    fn sample(&self, now: Instant) -> (wins::BorderColor, bool) {
        if self.duration.is_zero() {
            let (r, g, b) = self.to;
            return (wins::BorderColor::Rgb(r, g, b), true);
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
        if t >= 1.0 {
            let (r, g, b) = self.to;
            return (wins::BorderColor::Rgb(r, g, b), true);
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        let lerp = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * ease).round().clamp(0.0, 255.0) as u8 };
        (wins::BorderColor::Rgb(lerp(self.from.0, self.to.0), lerp(self.from.1, self.to.1), lerp(self.from.2, self.to.2)), false)
    }
}

const FOCUS_GRACE: Duration = Duration::from_millis(120);

fn resolve_active_hwnd(
    current: &HashSet<isize>,
    foreground: isize,
    fg_root: isize,
    active_border_hwnd: Option<isize>,
    pending_focus: Option<(isize, Instant)>,
    now: Instant,
) -> (isize, Option<(isize, Instant)>) {
    let mut next_pending = pending_focus;
    if let Some((target, at)) = pending_focus {
        if now.saturating_duration_since(at) >= FOCUS_GRACE || !current.contains(&target) {
            next_pending = None;
        } else if foreground == target || fg_root == target {
            return (target, None);
        } else {
            return (target, next_pending);
        }
    }
    if foreground == 0 {
        return (active_border_hwnd.filter(|h| current.contains(h)).unwrap_or(0), next_pending);
    }
    if current.contains(&foreground) {
        return (foreground, next_pending);
    }
    if fg_root != 0 && current.contains(&fg_root) {
        return (fg_root, next_pending);
    }
    (0, next_pending)
}

enum MouseDrag {
    Resize { desktop: String, monitor: isize, hwnd: isize, right_side: bool, bottom_side: bool, last_x: i32, last_y: i32 },
    Move { desktop: String, monitor: isize, hwnd: isize },
}

#[derive(Default)]
pub struct Tiler {
    /// One BSP tree per `(desktop_id, monitor_id)`.
    trees: HashMap<(String, isize), Tree>,
    /// Windows explicitly toggled to float.
    floating: HashSet<isize>,
    /// Windows pinned on top across all workspaces.
    pinned: HashSet<isize>,
    /// Active spring animations keyed by window handle.
    anims: HashMap<isize, AnimRect>,
    /// Active Win+mouse drag operation.
    drag: Option<MouseDrag>,
    /// Windows whose DWM border colour or corner preference we customised.
    styled: HashSet<isize>,
    /// Last DWM border colour actually sent per HWND.
    applied_borders: HashMap<isize, wins::BorderColor>,
    /// Last DWM corner preference actually sent per HWND.
    applied_corners: HashMap<isize, TileCorners>,
    /// Active VBlank-synced RGB border cross-fades keyed by window handle.
    border_anims: HashMap<isize, BorderAnim>,
    /// Last tiled window that held the active border (preserved across transient zero foreground).
    active_border_hwnd: Option<isize>,
    /// Target HWND Winbar just asked Windows to focus, with timestamp to suppress stale bounce-backs.
    pending_focus: Option<(isize, Instant)>,
    /// Delayed single re-assert for apps (e.g. Electron/Chromium) that reset their DWM border after WM_ACTIVATE.
    border_reassert: Option<(isize, Instant)>,
    /// Visible non-minimized, non-away, non-fullscreen open windows from the latest sync.
    visible_wins: HashSet<isize>,
    /// Windows whose opacity or DWM backdrop blur we customised.
    appearance_styled: HashSet<isize>,
    /// Current animated `(opacity_pct, blur_alpha, blur_kind)` per HWND.
    opacity_state: HashMap<isize, (f32, f32, WindowBlur)>,
    /// Active opacity & blur fade animations keyed by window handle.
    opacity_anims: HashMap<isize, OpacityAnim>,
    /// Composition blur panes behind translucent windows (None in unit tests).
    blurs: Option<crate::backdrop::WindowBlurs>,
    /// Last focused tiled window per `(desktop_id, monitor_id)` so new windows split it.
    last_focus: HashMap<(String, isize), isize>,
    /// When the last tiling pass was applied.
    pub last_applied: Option<Instant>,
}

impl Tiler {
    pub fn with_blurs(blurs: crate::backdrop::WindowBlurs) -> Self {
        Self { blurs: Some(blurs), ..Default::default() }
    }

    pub fn sync_blur_positions(&mut self) {
        if let Some(blurs) = &mut self.blurs {
            blurs.refresh_positions();
        }
    }

    pub fn pinned_windows(&self) -> Vec<isize> {
        self.pinned.iter().copied().filter(|h| wins::exists(*h)).collect()
    }

    pub fn unpin(&mut self, h: isize) {
        if self.pinned.remove(&h) && wins::exists(h) {
            wins::set_topmost(h, false);
        }
    }

    pub fn animating(&self) -> bool {
        !self.anims.is_empty() || !self.opacity_anims.is_empty() || !self.border_anims.is_empty()
    }

    pub fn animating_rects(&self) -> bool {
        !self.anims.is_empty()
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn snap_all(&mut self) {
        if self.anims.is_empty() {
            return;
        }
        let moves: Vec<(isize, Rect)> = self.anims.drain().map(|(h, a)| (h, a.target_rect())).collect();
        wins::tile_batch(&moves);
        self.last_applied = Some(Instant::now());
    }

    pub fn step(&mut self, now: Instant) -> bool {
        if self.anims.is_empty() && self.opacity_anims.is_empty() && self.border_anims.is_empty() {
            return false;
        }
        let mut moves: Vec<(isize, Rect, wins::FrameMargins)> = Vec::with_capacity(self.anims.len());
        let mut done: Vec<isize> = Vec::new();
        for (&h, a) in &mut self.anims {
            let (ints, r, finished) = a.sample(now);
            if a.last_sent != Some(ints) {
                moves.push((h, r, a.margins));
                a.last_sent = Some(ints);
            }
            if finished {
                done.push(h);
            }
        }
        if !moves.is_empty() {
            wins::tile_batch_cached(&moves);
            if let Some(blurs) = &mut self.blurs {
                let rect_moves: Vec<(isize, Rect)> = moves.iter().map(|(h, r, _)| (*h, *r)).collect();
                blurs.update_rects(&rect_moves);
            }
            self.last_applied = Some(now);
        }
        for h in done {
            self.anims.remove(&h);
        }
        if !self.border_anims.is_empty() {
            let mut border_updates: Vec<(isize, wins::BorderColor, bool)> = Vec::with_capacity(self.border_anims.len());
            for (&h, anim) in &self.border_anims {
                let (color, finished) = anim.sample(now);
                border_updates.push((h, color, finished));
            }
            for (h, color, finished) in border_updates {
                self.set_border_cached(h, color);
                if finished {
                    self.border_anims.remove(&h);
                }
            }
        }
        if !self.opacity_anims.is_empty() {
            let mut op_done: Vec<isize> = Vec::new();
            for (&h, anim) in &self.opacity_anims {
                let (op, blur_a, finished) = anim.sample(now);
                let kind = if finished && blur_a <= 0.001 { WindowBlur::Off } else { anim.blur_kind };
                self.opacity_state.insert(h, (op, blur_a, kind));
                wins::set_opacity_f32(h, op);
                if let Some(blurs) = &mut self.blurs {
                    blurs.set_opacity(h, blur_a);
                }
                if finished {
                    op_done.push(h);
                }
            }
            for h in op_done {
                self.opacity_anims.remove(&h);
            }
        }
        self.animating()
    }

    fn queue_layout(&mut self, targets: &[(isize, Rect)], motion: Motion, redirected: &[isize]) -> bool {
        let spring = motion.tile();
        if spring.is_none() {
            self.anims.clear();
            wins::tile_batch(targets);
            self.last_applied = Some(Instant::now());
            return false;
        }
        let now = Instant::now();
        let wanted: HashSet<isize> = targets.iter().map(|(h, _)| *h).collect();
        self.anims.retain(|h, _| wanted.contains(h));
        let mut immediate: Vec<(isize, Rect)> = Vec::new();
        for &(h, target) in targets {
            if redirected.contains(&h) {
                self.anims.remove(&h);
                immediate.push((h, target));
                continue;
            }
            if let Some(a) = self.anims.get_mut(&h) {
                if !a.matches_target(target) {
                    a.go(now, target, spring);
                }
            } else {
                wins::restore_if_zoomed(h);
                match wins::visible_rect(h) {
                    Some(cur) if !close_rect(cur, target, 1.0) => {
                        let margins = wins::frame_margins(h);
                        let mut a = AnimRect::new(cur, margins);
                        a.last_sent = Some((cur.x.round() as i32, cur.y.round() as i32, cur.right().round() as i32, cur.bottom().round() as i32));
                        a.go(now, target, spring);
                        self.anims.insert(h, a);
                    }
                    Some(_) => {}
                    None => immediate.push((h, target)),
                }
            }
        }
        if !immediate.is_empty() {
            wins::tile_batch(&immediate);
            self.last_applied = Some(now);
        }
        !self.anims.is_empty()
    }

    fn publish_tiled(&self, desktop_id: &str) {
        let hwnds = self.trees.iter().filter(|((d, _), _)| d == desktop_id).flat_map(|(_, t)| t.windows());
        keys::set_tiled_windows(hwnds);
    }

    pub fn sync(&mut self, cfg: &Config, accent: Color, motion: Motion, wins: &[wins::Win], away: &[isize], desktop_id: &str, foreground: isize) {
        self.sync_with(cfg, accent, motion, wins, away, desktop_id, foreground, &[], None, &[], &[]);
    }

    pub fn sync_with(
        &mut self,
        cfg: &Config,
        accent: Color,
        motion: Motion,
        wins: &[wins::Win],
        away: &[isize],
        desktop_id: &str,
        foreground: isize,
        redirected: &[isize],
        prev_focus: Option<isize>,
        pending_show: &[isize],
        exclude: &[isize],
    ) {
        self.visible_wins = wins
            .iter()
            .filter(|w| !w.minimized && !away.contains(&w.hwnd) && wins::fullscreen(w.hwnd).is_none())
            .map(|w| w.hwnd)
            .collect();
        if !cfg.tiling.enabled {
            self.drag = None;
            self.anims.clear();
            self.trees.clear();
            self.reset_tiling_styles();
            keys::set_tiled_windows([]);
            self.apply_appearance(cfg, foreground);
            return;
        }
        if self.drag.is_some() {
            return;
        }
        self.floating.retain(|h| wins::exists(*h));
        self.pinned.retain(|h| wins::exists(*h));
        let mut by_monitor: HashMap<isize, Vec<isize>> = HashMap::new();
        for w in wins {
            if w.minimized || away.contains(&w.hwnd) || self.floating.contains(&w.hwnd) || self.pinned.contains(&w.hwnd) || exclude.contains(&w.hwnd) {
                continue;
            }
            if wins::tileable(w.hwnd, &w.exe, &cfg.tiling.float_apps) {
                let mon = if self.anims.contains_key(&w.hwnd) { self.find_window(desktop_id, w.hwnd).unwrap_or(w.monitor) } else { w.monitor };
                by_monitor.entry(mon).or_default().push(w.hwnd);
            }
        }
        let visible_tileable: HashSet<isize> = by_monitor.values().flat_map(|v| v.iter().copied()).collect();
        if !pending_show.is_empty() {
            for ((d, mon), tree) in &self.trees {
                if d != desktop_id {
                    continue;
                }
                for h in tree.windows() {
                    if pending_show.contains(&h) && !self.floating.contains(&h) && !self.pinned.contains(&h) && !exclude.contains(&h) && !visible_tileable.contains(&h) && wins::exists(h) {
                        by_monitor.entry(*mon).or_default().push(h);
                    }
                }
            }
        }
        let mut monitors: HashSet<isize> = by_monitor.keys().copied().collect();
        for (d, m) in self.trees.keys() {
            if d == desktop_id {
                monitors.insert(*m);
            }
        }
        let inner = cfg.tiling.inner_gap as f32;
        let outer = cfg.tiling.outer_gap as f32;
        let fg_root = if foreground != 0 { wins::root_owner(foreground) } else { 0 };
        let mut targets: Vec<(isize, Rect)> = Vec::new();
        for monitor in monitors {
            let key = (desktop_id.to_string(), monitor);
            let Some(hwnds) = by_monitor.get(&monitor) else {
                self.trees.remove(&key);
                self.last_focus.remove(&key);
                continue;
            };
            let Some(work) = wins::work_area(monitor) else {
                continue;
            };
            let prev_last = self.last_focus.get(&key).copied();
            let tree = self.trees.entry(key.clone()).or_default();
            let fg_candidate = if hwnds.contains(&foreground) && tree.contains(foreground) {
                foreground
            } else if fg_root != 0 && hwnds.contains(&fg_root) && tree.contains(fg_root) {
                fg_root
            } else {
                foreground
            };
            let focus = resolve_focus(tree, hwnds, fg_candidate, prev_focus, prev_last);
            tree.sync(hwnds, focus, work);
            if tree.contains(foreground) {
                self.last_focus.insert(key, foreground);
            } else if fg_root != 0 && tree.contains(fg_root) {
                self.last_focus.insert(key, fg_root);
            }
            targets.extend(tree.layout(work, inner, outer).into_iter().filter(|(h, _)| visible_tileable.contains(h)));
        }
        self.queue_layout(&targets, motion, redirected);
        self.publish_tiled(desktop_id);
        self.apply_styles(cfg, accent, desktop_id, foreground, false);
    }

    fn note_tiled_focus(&mut self, desktop_id: &str, h: isize) {
        if h == 0 {
            return;
        }
        if let Some(mon) = self.find_window(desktop_id, h) {
            self.last_focus.insert((desktop_id.to_string(), mon), h);
        }
    }

    fn set_border_cached(&mut self, h: isize, color: wins::BorderColor) {
        if self.applied_borders.get(&h) != Some(&color) {
            wins::set_border_color(h, color);
            self.applied_borders.insert(h, color);
        }
    }

    fn set_border_force(&mut self, h: isize, color: wins::BorderColor) {
        wins::set_border_color(h, color);
        self.applied_borders.insert(h, color);
    }

    fn set_corners_cached(&mut self, h: isize, corners: TileCorners) {
        if self.applied_corners.get(&h) != Some(&corners) {
            wins::set_corners(h, corners);
            self.applied_corners.insert(h, corners);
        }
    }

    fn resolve_active_tiled(&mut self, current: &HashSet<isize>, foreground: isize, now: Instant) -> isize {
        let fg_root = if foreground != 0 && !current.contains(&foreground) { wins::root_owner(foreground) } else { 0 };
        let (active, next_pending) = resolve_active_hwnd(current, foreground, fg_root, self.active_border_hwnd, self.pending_focus, now);
        self.pending_focus = next_pending;
        active
    }

    fn transition_border(&mut self, h: isize, target: wins::BorderColor, duration: Duration, now: Instant, force: bool) {
        if duration.is_zero() {
            self.border_anims.remove(&h);
            if force {
                self.set_border_force(h, target);
            } else {
                self.set_border_cached(h, target);
            }
            return;
        }
        let cur = self.applied_borders.get(&h).copied();
        if cur == Some(target) {
            self.border_anims.remove(&h);
            if force {
                self.set_border_force(h, target);
            }
            return;
        }
        if let (Some(wins::BorderColor::Rgb(fr, fg, fb)), wins::BorderColor::Rgb(tr, tg, tb)) = (cur, target) {
            if self.border_anims.get(&h).is_some_and(|a| a.to == (tr, tg, tb)) {
                return;
            }
            self.border_anims.insert(h, BorderAnim { from: (fr, fg, fb), to: (tr, tg, tb), start: now, duration });
        } else {
            self.border_anims.remove(&h);
            if force {
                self.set_border_force(h, target);
            } else {
                self.set_border_cached(h, target);
            }
        }
    }

    pub fn prepare_focus(&mut self, cfg: &Config, accent: Color, desktop_id: &str, target: isize) {
        self.pending_focus = None;
        self.note_tiled_focus(desktop_id, target);
        self.apply_styles(cfg, accent, desktop_id, target, false);
        self.pending_focus = (target != 0).then(|| (target, Instant::now()));
    }

    pub fn on_foreground(&mut self, cfg: &Config, accent: Color, desktop_id: &str, foreground: isize) {
        self.note_tiled_focus(desktop_id, foreground);
        if foreground != 0 && self.find_window(desktop_id, foreground).is_none() {
            let root = wins::root_owner(foreground);
            if root != 0 && root != foreground {
                self.note_tiled_focus(desktop_id, root);
            }
        }
        self.apply_styles(cfg, accent, desktop_id, foreground, true);
        if let Some(h) = self.active_border_hwnd {
            self.border_reassert = Some((h, Instant::now() + Duration::from_millis(80)));
        } else {
            self.border_reassert = None;
        }
    }

    pub fn check_border_reassert(&mut self, cfg: &Config, accent: Color, desktop_id: &str, foreground: isize) {
        let Some((h, at)) = self.border_reassert else { return };
        if Instant::now() < at {
            return;
        }
        self.border_reassert = None;
        if self.active_border_hwnd == Some(h) {
            self.apply_styles(cfg, accent, desktop_id, foreground, true);
        }
    }

    fn apply_styles(&mut self, cfg: &Config, accent: Color, desktop_id: &str, foreground: isize, force_active: bool) {
        if !cfg.tiling.enabled {
            self.reset_tiling_styles();
            self.apply_appearance(cfg, foreground);
            return;
        }
        self.note_tiled_focus(desktop_id, foreground);
        let now = Instant::now();
        let current: HashSet<isize> = self.trees.iter().filter(|((d, _), _)| d == desktop_id).flat_map(|(_, t)| t.windows()).collect();
        let active_fg = self.resolve_active_tiled(&current, foreground, now);
        self.active_border_hwnd = (active_fg != 0 && current.contains(&active_fg)).then_some(active_fg);
        for h in self.styled.difference(&current) {
            self.border_anims.remove(h);
            self.applied_borders.remove(h);
            self.applied_corners.remove(h);
            wins::set_border_color(*h, wins::BorderColor::Default);
            wins::set_corners(*h, TileCorners::Default);
        }
        let duration = if cfg.look.animations == Animations::Off { Duration::ZERO } else { Duration::from_millis(140) };
        let corners = cfg.tiling.corners;
        let border_for = |is_active: bool| {
            if cfg.tiling.active_border {
                if is_active {
                    resolve_border(&cfg.tiling.active_border_colour, accent, true)
                } else {
                    resolve_border(&cfg.tiling.inactive_border_colour, accent, false)
                }
            } else {
                wins::BorderColor::Default
            }
        };
        if active_fg != 0 && current.contains(&active_fg) {
            self.set_corners_cached(active_fg, corners);
            self.transition_border(active_fg, border_for(true), duration, now, force_active);
        }
        for &h in &current {
            if h == active_fg {
                continue;
            }
            self.set_corners_cached(h, corners);
            self.transition_border(h, border_for(false), duration, now, false);
        }
        self.styled = current;
        let appearance_fg = if active_fg != 0 { active_fg } else { foreground };
        self.apply_appearance(cfg, appearance_fg);
    }

    fn apply_appearance(&mut self, cfg: &Config, foreground: isize) {
        let wants_any = cfg.tiling.active_opacity < 100
            || cfg.tiling.inactive_opacity < 100
            || cfg.tiling.active_blur != WindowBlur::Off
            || cfg.tiling.inactive_blur != WindowBlur::Off;
        if !wants_any {
            self.reset_appearance();
            return;
        }
        let targets: HashSet<isize> = self
            .visible_wins
            .iter()
            .chain(self.styled.iter())
            .copied()
            .filter(|h| wins::fullscreen(*h).is_none())
            .collect();
        let duration = if cfg.look.animations == Animations::Off { Duration::ZERO } else { Duration::from_millis(160) };
        let now = Instant::now();
        for h in self.appearance_styled.difference(&targets) {
            self.opacity_anims.remove(h);
            self.opacity_state.remove(h);
            wins::reset_opacity(*h);
        }
        let mut blur_targets: Vec<(isize, Rect, WindowBlur, f32)> = Vec::new();
        for &h in &targets {
            let is_active = h == foreground;
            let opacity = if is_active { cfg.tiling.active_opacity } else { cfg.tiling.inactive_opacity };
            let blur = if is_active { cfg.tiling.active_blur } else { cfg.tiling.inactive_blur };
            let to_op = opacity as f32;
            let to_blur = if blur != WindowBlur::Off && opacity < 100 { 1.0 } else { 0.0 };
            let (cur_op, cur_blur, cur_kind) = self.opacity_state.get(&h).copied().unwrap_or((100.0, 0.0, WindowBlur::Off));
            let active_blur_kind = if blur != WindowBlur::Off { blur } else { cur_kind };
            if duration.is_zero() || ((cur_op - to_op).abs() < 0.25 && (cur_blur - to_blur).abs() < 0.01) {
                self.opacity_anims.remove(&h);
                self.opacity_state.insert(h, (to_op, to_blur, blur));
                wins::set_opacity_f32(h, to_op);
                if to_blur > 0.001 {
                    if let Some(r) = wins::visible_rect(h) {
                        blur_targets.push((h, r, blur, to_blur));
                    }
                }
            } else {
                let keep_existing = self.opacity_anims.get(&h).is_some_and(|a| {
                    (a.to - to_op).abs() < 0.25 && (a.blur_to - to_blur).abs() < 0.01 && a.blur_kind == active_blur_kind
                });
                if !keep_existing {
                    self.opacity_anims.insert(
                        h,
                        OpacityAnim {
                            from: cur_op,
                            to: to_op,
                            blur_from: cur_blur,
                            blur_to: to_blur,
                            blur_kind: active_blur_kind,
                            start: now,
                            duration,
                        },
                    );
                }
                if (cur_blur > 0.001 || to_blur > 0.001) && active_blur_kind != WindowBlur::Off {
                    if let Some(r) = wins::visible_rect(h) {
                        blur_targets.push((h, r, active_blur_kind, cur_blur));
                    }
                }
            }
        }
        if let Some(blurs) = &mut self.blurs {
            blurs.sync(&blur_targets, cfg.tiling.corners);
        }
        self.appearance_styled = targets;
    }

    fn reset_tiling_styles(&mut self) {
        self.border_anims.clear();
        self.active_border_hwnd = None;
        self.pending_focus = None;
        self.border_reassert = None;
        self.applied_borders.clear();
        self.applied_corners.clear();
        for h in self.styled.drain() {
            wins::set_border_color(h, wins::BorderColor::Default);
            wins::set_corners(h, TileCorners::Default);
        }
    }

    fn reset_appearance(&mut self) {
        self.opacity_anims.clear();
        self.opacity_state.clear();
        for h in self.appearance_styled.drain() {
            wins::reset_opacity(h);
        }
        if let Some(blurs) = &mut self.blurs {
            blurs.clear();
        }
    }

    fn reset_all_styles(&mut self) {
        self.reset_tiling_styles();
        self.reset_appearance();
    }

    fn apply_monitor(&mut self, cfg: &Config, motion: Motion, desktop_id: &str, monitor: isize) {
        let Some(work) = wins::work_area(monitor) else { return };
        let Some(tree) = self.trees.get(&(desktop_id.to_string(), monitor)) else { return };
        let inner = cfg.tiling.inner_gap as f32;
        let outer = cfg.tiling.outer_gap as f32;
        let targets = tree.layout(work, inner, outer);
        self.queue_layout(&targets, motion, &[]);
    }

    fn find_window(&self, desktop_id: &str, h: isize) -> Option<isize> {
        self.trees.iter().find(|((d, _), t)| d == desktop_id && t.contains(h)).map(|((_, m), _)| *m)
    }

    fn move_to_monitor(&mut self, cfg: &Config, accent: Color, motion: Motion, desktop_id: &str, hwnd: isize, from_mon: isize, dest_mon: isize) -> Option<Rect> {
        let dest_work = wins::work_area(dest_mon)?;
        let from_key = (desktop_id.to_string(), from_mon);
        let dest_key = (desktop_id.to_string(), dest_mon);
        if let Some(tree) = self.trees.get_mut(&from_key) {
            tree.remove(hwnd);
            if tree.is_empty() {
                self.trees.remove(&from_key);
            }
        }
        let dest_tree = self.trees.entry(dest_key.clone()).or_default();
        dest_tree.insert(hwnd, None, dest_work);
        let inner = cfg.tiling.inner_gap as f32;
        let outer = cfg.tiling.outer_gap as f32;
        let mut targets: Vec<(isize, Rect)> = Vec::new();
        if let Some(from_work) = wins::work_area(from_mon) {
            if let Some(from_tree) = self.trees.get(&from_key) {
                targets.extend(from_tree.layout(from_work, inner, outer));
            }
        }
        let dest_targets = self.trees.get(&dest_key)?.layout(dest_work, inner, outer);
        let new_rect = dest_targets.iter().find(|(w, _)| *w == hwnd).map(|(_, r)| *r);
        targets.extend(dest_targets);
        let redirected: &[isize] = if from_mon != dest_mon && wins::move_to_monitor(hwnd, dest_mon, true) { &[hwnd] } else { &[] };
        self.queue_layout(&targets, motion, redirected);
        self.publish_tiled(desktop_id);
        self.apply_styles(cfg, accent, desktop_id, hwnd, false);
        new_rect
    }

    fn cross_monitor_neighbor(&self, desktop_id: &str, from_mon: isize, dir: Dir) -> Option<isize> {
        let from_work = wins::work_area(from_mon)?;
        let mut best: Option<(f32, isize)> = None;
        for ((d, mon), tree) in &self.trees {
            if d != desktop_id || *mon == from_mon || tree.is_empty() {
                continue;
            }
            let Some(work) = wins::work_area(*mon) else { continue };
            let (valid, dist) = match dir {
                Dir::Right => (work.cx() > from_work.cx() + 10.0, work.cx() - from_work.cx()),
                Dir::Left => (work.cx() < from_work.cx() - 10.0, from_work.cx() - work.cx()),
                Dir::Down => (work.cy() > from_work.cy() + 10.0, work.cy() - from_work.cy()),
                Dir::Up => (work.cy() < from_work.cy() - 10.0, from_work.cy() - work.cy()),
            };
            if valid && best.is_none_or(|(bd, _)| dist < bd) {
                if let Some(&h) = tree.windows().first() {
                    best = Some((dist, h));
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn handle_key(
        &mut self,
        tk: keys::TileKey,
        cfg: &Config,
        accent: Color,
        motion: Motion,
        wins: &[wins::Win],
        away: &[isize],
        desks: &desks::Desks,
        foreground: isize,
    ) -> Option<&'static str> {
        if !cfg.tiling.enabled {
            return None;
        }
        let desktop_id = desks.all.get(desks.shown).map(|d| d.id.as_str()).unwrap_or("");
        let inner = cfg.tiling.inner_gap as f32;
        let outer = cfg.tiling.outer_gap as f32;
        match tk {
            keys::TileKey::Workspace(_) | keys::TileKey::MoveToWorkspace(_) => None,
            keys::TileKey::Close => {
                if foreground != 0 {
                    wins::close(foreground);
                }
                None
            }
            keys::TileKey::Float => {
                if foreground == 0 {
                    return None;
                }
                let msg = if self.floating.remove(&foreground) {
                    self.unpin(foreground);
                    "Tiled"
                } else {
                    self.floating.insert(foreground);
                    self.anims.remove(&foreground);
                    self.styled.remove(&foreground);
                    self.border_anims.remove(&foreground);
                    self.applied_borders.remove(&foreground);
                    self.applied_corners.remove(&foreground);
                    if self.active_border_hwnd == Some(foreground) {
                        self.active_border_hwnd = None;
                    }
                    wins::set_border_color(foreground, wins::BorderColor::Default);
                    wins::set_corners(foreground, TileCorners::Default);
                    "Floating"
                };
                self.sync(cfg, accent, motion, wins, away, desktop_id, foreground);
                Some(msg)
            }
            keys::TileKey::Pin => {
                if foreground == 0 || wins::is_desktop(foreground) {
                    return None;
                }
                let msg = if self.pinned.remove(&foreground) {
                    self.floating.remove(&foreground);
                    wins::set_topmost(foreground, false);
                    self.sync(cfg, accent, motion, wins, away, desktop_id, foreground);
                    "Unpinned"
                } else {
                    self.pinned.insert(foreground);
                    self.floating.insert(foreground);
                    self.anims.remove(&foreground);
                    wins::set_topmost(foreground, true);
                    self.sync(cfg, accent, motion, wins, away, desktop_id, foreground);
                    wins::set_corners(foreground, cfg.tiling.corners);
                    if cfg.tiling.active_border {
                        wins::set_border_color(foreground, resolve_border(&cfg.tiling.active_border_colour, accent, true));
                    }
                    "Pinned to all workspaces"
                };
                Some(msg)
            }
            keys::TileKey::Retile => {
                self.sync(cfg, accent, motion, wins, away, desktop_id, foreground);
                Some("Retiled")
            }
            keys::TileKey::Focus(d) => {
                let dir = dir_from_u8(d);
                let mon = self.find_window(desktop_id, foreground).unwrap_or_else(|| wins::monitor_of(foreground));
                let target = wins::work_area(mon)
                    .and_then(|work| self.trees.get(&(desktop_id.to_string(), mon))?.neighbor(foreground, dir, work, inner, outer))
                    .or_else(|| self.cross_monitor_neighbor(desktop_id, mon, dir));
                if let Some(h) = target {
                    keys::reset_hover();
                    self.prepare_focus(cfg, accent, desktop_id, h);
                    wins::activate(h);
                    let pos = if cfg.tiling.warp_cursor {
                        wins::visible_rect(h).map(|r| {
                            wins::warp_cursor_to(r);
                            (r.cx().round() as i32, r.cy().round() as i32)
                        })
                    } else {
                        None
                    };
                    if cfg.tiling.hide_cursor_on_key {
                        let (x, y) = pos.unwrap_or_else(wins::cursor_pos);
                        keys::hide_cursor_at(x, y);
                    }
                }
                None
            }
            keys::TileKey::Swap(d) => {
                let dir = dir_from_u8(d);
                let mon = self.find_window(desktop_id, foreground)?;
                let work = wins::work_area(mon)?;
                let neighbor = self.trees.get(&(desktop_id.to_string(), mon))?.neighbor(foreground, dir, work, inner, outer);
                if let Some(target) = neighbor {
                    let tree = self.trees.get_mut(&(desktop_id.to_string(), mon))?;
                    if tree.swap(foreground, target) {
                        let new_rect = (cfg.tiling.warp_cursor || cfg.tiling.hide_cursor_on_key)
                            .then(|| tree.layout(work, inner, outer).into_iter().find(|(w, _)| *w == foreground).map(|(_, r)| r))
                            .flatten();
                        self.apply_monitor(cfg, motion, desktop_id, mon);
                        let pos = if cfg.tiling.warp_cursor {
                            new_rect.map(|r| {
                                wins::warp_cursor_to(r);
                                (r.cx().round() as i32, r.cy().round() as i32)
                            })
                        } else {
                            None
                        };
                        if cfg.tiling.hide_cursor_on_key {
                            let (x, y) = pos.unwrap_or_else(wins::cursor_pos);
                            keys::hide_cursor_at(x, y);
                        }
                    }
                } else if let Some(dest_mon) = monitor_in_dir(mon, dir) {
                    let new_rect = self.move_to_monitor(cfg, accent, motion, desktop_id, foreground, mon, dest_mon);
                    let pos = if cfg.tiling.warp_cursor {
                        new_rect.map(|r| {
                            wins::warp_cursor_to(r);
                            (r.cx().round() as i32, r.cy().round() as i32)
                        })
                    } else {
                        None
                    };
                    if cfg.tiling.hide_cursor_on_key {
                        let (x, y) = pos.unwrap_or_else(wins::cursor_pos);
                        keys::hide_cursor_at(x, y);
                    }
                }
                None
            }
            keys::TileKey::Resize(d) => {
                let dir = dir_from_u8(d);
                let mon = self.find_window(desktop_id, foreground)?;
                let tree = self.trees.get_mut(&(desktop_id.to_string(), mon))?;
                let step = (cfg.tiling.resize_step.clamp(Tiling::STEP_MIN, Tiling::STEP_MAX) as f32) / 100.0;
                if tree.resize(foreground, dir, step) {
                    self.apply_monitor(cfg, motion, desktop_id, mon);
                }
                None
            }
            keys::TileKey::ToggleSplit => {
                let mon = self.find_window(desktop_id, foreground)?;
                let tree = self.trees.get_mut(&(desktop_id.to_string(), mon))?;
                if tree.toggle_split(foreground) {
                    self.apply_monitor(cfg, motion, desktop_id, mon);
                    return Some("Split flipped");
                }
                None
            }
            keys::TileKey::Monocle => {
                let mon = self.find_window(desktop_id, foreground)?;
                let tree = self.trees.get_mut(&(desktop_id.to_string(), mon))?;
                if tree.toggle_monocle(foreground) {
                    let is_m = tree.is_monocle(foreground);
                    self.apply_monitor(cfg, motion, desktop_id, mon);
                    return Some(if is_m { "Monocle" } else { "Tiled" });
                }
                None
            }
        }
    }

    fn hit_any(&self, desktop_id: &str, x: f32, y: f32, inner: f32, outer: f32) -> Option<(isize, isize, Rect)> {
        for ((d, mon), tree) in &self.trees {
            if d != desktop_id {
                continue;
            }
            let Some(work) = wins::work_area(*mon) else { continue };
            if x >= work.x && x <= work.right() && y >= work.y && y <= work.bottom() {
                if let Some((h, r)) = tree.hit(x, y, work, inner, outer) {
                    return Some((*mon, h, r));
                }
            }
        }
        None
    }

    pub fn handle_mouse(&mut self, ev: keys::MouseTile, cfg: &Config, accent: Color, motion: Motion, desktop_id: &str) {
        if !cfg.tiling.enabled {
            self.drag = None;
            return;
        }
        let inner = cfg.tiling.inner_gap as f32;
        let outer = cfg.tiling.outer_gap as f32;
        match ev {
            keys::MouseTile::BeginResize(x, y) => {
                if let Some((mon, hwnd, r)) = self.hit_any(desktop_id, x as f32, y as f32, inner, outer) {
                    wins::activate(hwnd);
                    self.apply_styles(cfg, accent, desktop_id, hwnd, true);
                    self.drag = Some(MouseDrag::Resize {
                        desktop: desktop_id.into(),
                        monitor: mon,
                        hwnd,
                        right_side: (x as f32) >= r.cx(),
                        bottom_side: (y as f32) >= r.cy(),
                        last_x: x,
                        last_y: y,
                    });
                }
            }
            keys::MouseTile::BeginMove(x, y) => {
                if let Some((mon, hwnd, _)) = self.hit_any(desktop_id, x as f32, y as f32, inner, outer) {
                    wins::activate(hwnd);
                    self.apply_styles(cfg, accent, desktop_id, hwnd, true);
                    self.drag = Some(MouseDrag::Move { desktop: desktop_id.into(), monitor: mon, hwnd });
                }
            }
            keys::MouseTile::Drag(x, y) => {
                let Some(drag) = &mut self.drag else { return };
                match drag {
                    MouseDrag::Resize { desktop, monitor, hwnd, right_side, bottom_side, last_x, last_y } => {
                        let dx = (x - *last_x) as f32;
                        let dy = (y - *last_y) as f32;
                        *last_x = x;
                        *last_y = y;
                        let Some(work) = wins::work_area(*monitor) else { return };
                        let Some(tree) = self.trees.get_mut(&(desktop.clone(), *monitor)) else { return };
                        if tree.resize_by_pixels(*hwnd, dx, dy, *right_side, *bottom_side, work, inner, outer) {
                            let targets = tree.layout(work, inner, outer);
                            for &(h, _) in &targets {
                                self.anims.remove(&h);
                            }
                            wins::tile_batch(&targets);
                            self.last_applied = Some(Instant::now());
                        }
                    }
                    MouseDrag::Move { desktop, monitor, hwnd } => {
                        let (desktop, from_mon, hwnd) = (desktop.clone(), *monitor, *hwnd);
                        if let Some(dest_mon) = monitor_at_point(x, y) {
                            if dest_mon != from_mon {
                                if self.move_to_monitor(cfg, accent, motion, &desktop, hwnd, from_mon, dest_mon).is_some() {
                                    if let Some(MouseDrag::Move { monitor: m, .. }) = &mut self.drag {
                                        *m = dest_mon;
                                    }
                                }
                                return;
                            }
                        }
                        let Some(work) = wins::work_area(from_mon) else { return };
                        let targets = {
                            let Some(tree) = self.trees.get_mut(&(desktop, from_mon)) else { return };
                            let Some((target_h, _)) = tree.hit(x as f32, y as f32, work, inner, outer) else { return };
                            if target_h == hwnd || !tree.swap(hwnd, target_h) {
                                return;
                            }
                            tree.layout(work, inner, outer)
                        };
                        self.queue_layout(&targets, motion, &[]);
                    }
                }
            }
            keys::MouseTile::End(_, _) => {
                self.drag = None;
            }
        }
    }

    pub fn cleanup(&mut self) {
        self.drag = None;
        self.anims.clear();
        self.opacity_anims.clear();
        self.opacity_state.clear();
        self.last_focus.clear();
        for h in self.pinned.drain() {
            if wins::exists(h) {
                wins::set_topmost(h, false);
            }
        }
        self.reset_all_styles();
        keys::restore_cursor();
        keys::set_suppress_typing_vanish(false);
        keys::set_tiled_windows([]);
    }
}

fn resolve_focus(tree: &Tree, hwnds: &[isize], foreground: isize, prev_focus: Option<isize>, last_focus: Option<isize>) -> Option<isize> {
    if foreground != 0 && hwnds.contains(&foreground) && tree.contains(foreground) {
        Some(foreground)
    } else if let Some(f) = prev_focus.filter(|f| hwnds.contains(f) && tree.contains(*f)) {
        Some(f)
    } else {
        last_focus.filter(|f| hwnds.contains(f) && tree.contains(*f))
    }
}

#[derive(Clone, Debug, Default)]
struct Workspace {
    hidden: Vec<(isize, bool)>,
    last_focus: Option<isize>,
}

/// Instant native workspaces managed by hiding/showing windows directly with `SW_HIDE`/`SW_SHOWNA`,
/// avoiding Windows Virtual Desktop transition animations and `Alt` modifier conflicts.
pub struct Workspaces {
    list: Vec<Workspace>,
    active: usize,
    last_switch: Option<Instant>,
    /// Non-minimized windows we just called `ShowWindowAsync(SW_SHOWNA)` on that may still report
    /// `IsWindowVisible == false` for a few ms; protected from eviction from the BSP tree.
    pending_show: Vec<(isize, Instant)>,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self { list: vec![Workspace::default()], active: 0, last_switch: None, pending_show: Vec::new() }
    }
}

impl Workspaces {
    const HIDE_GRACE: Duration = Duration::from_millis(300);
    const SHOW_GRACE: Duration = Duration::from_millis(1000);

    pub fn active(&self) -> usize {
        self.active
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn desks(&self) -> desks::Desks {
        desks::Desks {
            all: (0..self.list.len()).map(|i| desks::Desk { id: format!("ws:{i}"), name: String::new() }).collect(),
            shown: self.active,
        }
    }

    fn note_pending_show(&mut self, hwnd: isize, now: Instant) {
        self.pending_show.retain(|(h, _)| *h != hwnd);
        self.pending_show.push((hwnd, now));
    }

    pub fn mark_visible(&mut self, visible_hwnds: &[isize], now: Instant) {
        self.pending_show
            .retain(|(h, t)| now.saturating_duration_since(*t) < Self::SHOW_GRACE && wins::exists(*h) && !visible_hwnds.contains(h));
    }

    pub fn pending_show(&self) -> Vec<isize> {
        self.pending_show.iter().map(|(h, _)| *h).collect()
    }

    pub fn is_just_hidden(&self, hwnd: isize, now: Instant) -> bool {
        let recent = self.last_switch.is_some_and(|t| now.saturating_duration_since(t) < Self::HIDE_GRACE);
        if !recent {
            return false;
        }
        self.list.iter().enumerate().any(|(i, ws)| i != self.active && ws.hidden.iter().any(|(h, _)| *h == hwnd))
    }

    pub fn reclaim_visible(&mut self, visible_hwnds: &[isize], now: Instant) -> bool {
        let recent = self.last_switch.is_some_and(|t| now.saturating_duration_since(t) < Self::HIDE_GRACE);
        if recent {
            return false;
        }
        let mut changed = false;
        for (i, ws) in self.list.iter_mut().enumerate() {
            if i == self.active {
                continue;
            }
            let before = ws.hidden.len();
            ws.hidden.retain(|(h, _)| !visible_hwnds.contains(h));
            if ws.hidden.len() != before {
                changed = true;
            }
        }
        changed
    }

    pub fn hidden_windows(&self) -> Vec<(isize, bool)> {
        self.list
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.active)
            .flat_map(|(_, ws)| ws.hidden.iter().copied())
            .filter(|(h, _)| wins::exists(*h))
            .collect()
    }

    fn ensure_len(&mut self, target: usize) {
        while self.list.len() <= target {
            self.list.push(Workspace::default());
        }
    }

    pub fn switch(&mut self, target: usize, current_wins: &[wins::Win], away: &[isize], foreground: isize, exclude: &[isize]) -> bool {
        let target = target.min(8);
        self.ensure_len(target);
        if target == self.active {
            return false;
        }
        let cur = self.active;
        let now = Instant::now();
        let visible_cur: Vec<&wins::Win> = current_wins.iter().filter(|w| !away.contains(&w.hwnd) && !exclude.contains(&w.hwnd)).collect();
        self.list[cur].last_focus = visible_cur.iter().find(|w| w.hwnd == foreground && !w.minimized).map(|w| w.hwnd);
        self.list[cur].hidden.clear();
        for w in visible_cur {
            self.pending_show.retain(|(h, _)| *h != w.hwnd);
            wins::hide(w.hwnd);
            self.list[cur].hidden.push((w.hwnd, w.minimized));
        }

        self.active = target;
        self.last_switch = Some(now);
        let to_show = std::mem::take(&mut self.list[target].hidden);
        let mut focus_candidates: Vec<isize> = Vec::new();
        for (h, min) in to_show {
            if !exclude.contains(&h) && wins::exists(h) {
                wins::show(h, min);
                if !min {
                    self.note_pending_show(h, now);
                    focus_candidates.push(h);
                }
            }
        }
        let next_focus = self.list[target]
            .last_focus
            .filter(|h| focus_candidates.contains(h))
            .or_else(|| focus_candidates.first().copied());
        if let Some(h) = next_focus {
            wins::activate(h);
        }
        true
    }

    pub fn move_window_to(&mut self, target: usize, hwnd: isize, current_wins: &[wins::Win], away: &[isize], exclude: &[isize]) -> bool {
        let target = target.min(8);
        if hwnd == 0 || away.contains(&hwnd) || exclude.contains(&hwnd) || !current_wins.iter().any(|w| w.hwnd == hwnd) {
            return false;
        }
        self.ensure_len(target);
        if target == self.active {
            return false;
        }
        let cur = self.active;
        let now = Instant::now();
        self.list[cur].hidden.clear();
        for w in current_wins.iter().filter(|w| !away.contains(&w.hwnd) && !exclude.contains(&w.hwnd) && w.hwnd != hwnd) {
            self.pending_show.retain(|(h, _)| *h != w.hwnd);
            wins::hide(w.hwnd);
            self.list[cur].hidden.push((w.hwnd, w.minimized));
        }
        if self.list[cur].last_focus == Some(hwnd) {
            self.list[cur].last_focus = None;
        }

        self.active = target;
        self.last_switch = Some(now);
        let to_show = std::mem::take(&mut self.list[target].hidden);
        for (h, min) in to_show {
            if h != hwnd && !exclude.contains(&h) && wins::exists(h) {
                wins::show(h, min);
                if !min {
                    self.note_pending_show(h, now);
                }
            }
        }
        self.list[target].last_focus = Some(hwnd);
        wins::activate(hwnd);
        true
    }

    pub fn add(&mut self, current_wins: &[wins::Win], away: &[isize], foreground: isize, exclude: &[isize]) -> bool {
        if self.list.len() >= 9 {
            return false;
        }
        self.switch(self.list.len(), current_wins, away, foreground, exclude)
    }

    pub fn close_current(&mut self, current_wins: &[wins::Win], away: &[isize]) -> bool {
        if self.list.len() <= 1 {
            return false;
        }
        self.list.remove(self.active);
        if self.active >= self.list.len() {
            self.active = self.list.len() - 1;
        }
        let now = Instant::now();
        self.last_switch = Some(now);
        let to_show = std::mem::take(&mut self.list[self.active].hidden);
        for (h, min) in to_show {
            if wins::exists(h) {
                wins::show(h, min);
                if !min {
                    self.note_pending_show(h, now);
                }
            }
        }
        // Keep current windows visible in the merged workspace.
        let _ = (current_wins, away);
        true
    }

    pub fn restore_all(&mut self) {
        for (i, ws) in self.list.iter_mut().enumerate() {
            if i == self.active {
                continue;
            }
            for (h, min) in ws.hidden.drain(..) {
                if wins::exists(h) {
                    wins::show(h, min);
                }
            }
        }
        self.list = vec![Workspace::default()];
        self.active = 0;
        self.last_switch = None;
        self.pending_show.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadMove {
    Added,
    Removed,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum PadState {
    #[default]
    Closed,
    Open {
        monitor: isize,
        overlay: Rect,
        work_top: f32,
    },
    Closing {
        restore_focus: bool,
    },
}

/// Omarchy/Hyprland-style drop-down Scratchpad overlay that floats above tiled windows across all
/// workspaces, smoothly slides down from the top edge with VSync springs, and auto-closes on click outside.
pub struct Scratchpad {
    windows: Vec<isize>,
    tree: Tree,
    anims: HashMap<isize, AnimRect>,
    state: PadState,
    before_focus: Option<isize>,
    last_focus: Option<isize>,
    opened_at: Option<Instant>,
    backdrop: Option<crate::backdrop::Backdrop>,
    backdrop_fade: Option<Animated>,
    backdrop_blur: winbar_core::config::ScratchpadBlur,
    backdrop_opacity: u8,
}

impl Default for Scratchpad {
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            tree: Tree::default(),
            anims: HashMap::new(),
            state: PadState::Closed,
            before_focus: None,
            last_focus: None,
            opened_at: None,
            backdrop: None,
            backdrop_fade: None,
            backdrop_blur: winbar_core::config::ScratchpadBlur::Acrylic,
            backdrop_opacity: 30,
        }
    }
}

impl Scratchpad {
    const OPEN_GRACE: Duration = Duration::from_millis(180);

    pub fn with_backdrop(backdrop: crate::backdrop::Backdrop) -> Self {
        Self { backdrop: Some(backdrop), ..Self::default() }
    }

    pub fn backdrop_hwnd(&self) -> isize {
        self.backdrop.as_ref().map_or(0, crate::backdrop::Backdrop::hwnd)
    }

    /// Updates backdrop appearance from config. Returns `true` when the backdrop was newly shown
    /// or moved to another monitor so callers can re-order overlays above it.
    pub fn refresh_backdrop(&mut self, cfg: &Config) -> bool {
        self.backdrop_blur = cfg.tiling.scratchpad_blur;
        self.backdrop_opacity = cfg.tiling.scratchpad_opacity;
        if let PadState::Open { monitor, .. } = self.state {
            if let Some(bd) = &mut self.backdrop {
                if cfg.tiling.scratchpad_backdrop {
                    let raised = bd.show(monitor, self.backdrop_blur, self.backdrop_opacity, 1.0);
                    if raised {
                        for &h in &self.windows {
                            if wins::exists(h) {
                                wins::set_topmost(h, true);
                            }
                        }
                        return true;
                    }
                } else {
                    bd.hide();
                    self.backdrop_fade = None;
                }
            }
        }
        false
    }

    pub fn overlay_rect(work: Rect) -> Rect {
        let w = (work.w * 0.76).clamp(480.0, (work.w - 32.0).max(320.0)).round();
        let h = (work.h * 0.68).clamp(320.0, (work.h - 40.0).max(240.0)).round();
        rect((work.x + (work.w - w) * 0.5).round(), (work.y + 14.0).round(), w, h)
    }

    pub fn animating(&self) -> bool {
        !self.anims.is_empty() || self.backdrop_fade.is_some()
    }

    pub fn is_open(&self) -> bool {
        matches!(self.state, PadState::Open { .. })
    }

    pub fn contains(&self, h: isize) -> bool {
        self.windows.contains(&h)
    }

    pub fn windows(&self) -> &[isize] {
        &self.windows
    }

    pub fn hidden_windows(&self) -> Vec<(isize, bool)> {
        if self.is_open() {
            return Vec::new();
        }
        self.windows.iter().copied().filter(|h| wins::exists(*h)).map(|h| (h, false)).collect()
    }

    pub fn should_auto_close(&self, foreground: isize, root_owner: isize, is_ours: bool, now: Instant) -> bool {
        if !self.is_open() || is_ours {
            return false;
        }
        if self.opened_at.is_some_and(|t| now.saturating_duration_since(t) < Self::OPEN_GRACE) {
            return false;
        }
        !self.windows.contains(&foreground) && !self.windows.contains(&root_owner)
    }

    pub fn prune(&mut self) {
        self.windows.retain(|h| wins::exists(*h));
        let keep = self.windows.clone();
        self.tree.sync(&keep, None, rect(0.0, 0.0, 1200.0, 800.0));
        self.anims.retain(|h, _| keep.contains(h));
        if self.last_focus.is_some_and(|h| !keep.contains(&h)) {
            self.last_focus = None;
        }
        if self.windows.is_empty() {
            self.state = PadState::Closed;
            self.anims.clear();
        }
    }

    fn apply_style(h: isize, cfg: &Config, accent: Color, active: bool) {
        wins::set_corners(h, cfg.tiling.corners);
        let border = if cfg.tiling.active_border {
            if active {
                resolve_border(&cfg.tiling.active_border_colour, accent, true)
            } else {
                resolve_border(&cfg.tiling.inactive_border_colour, accent, false)
            }
        } else {
            wins::BorderColor::Default
        };
        wins::set_border_color(h, border);
    }

    pub fn toggle(&mut self, monitor: isize, before_focus: isize, cfg: &Config, accent: Color, motion: Motion) -> bool {
        self.prune();
        if self.windows.is_empty() {
            return false;
        }
        if self.is_open() {
            self.close(true, motion);
            return true;
        }
        let Some(work) = wins::work_area(monitor) else {
            return false;
        };
        let overlay = Self::overlay_rect(work);
        let inner = cfg.tiling.inner_gap as f32;
        self.tree.sync(&self.windows, self.last_focus, overlay);
        let targets = self.tree.layout(overlay, inner, 0.0);

        self.before_focus = (before_focus != 0 && !self.windows.contains(&before_focus)).then_some(before_focus);
        let focus_h = self.last_focus.filter(|h| self.windows.contains(h)).or_else(|| self.windows.first().copied());
        let focus_target = focus_h.and_then(|fh| targets.iter().find(|(h, _)| *h == fh).map(|(_, r)| *r));
        let spring = motion.tile();
        let now = Instant::now();
        let was_closed = matches!(self.state, PadState::Closed);

        self.backdrop_blur = cfg.tiling.scratchpad_blur;
        self.backdrop_opacity = cfg.tiling.scratchpad_opacity;
        if let Some(bd) = &mut self.backdrop {
            if cfg.tiling.scratchpad_backdrop {
                if spring.is_some() {
                    let mut fade = Animated::new(if was_closed { 0.0 } else { self.backdrop_fade.map_or(0.0, |a| a.value(now)) });
                    fade.go(now, 1.0, spring);
                    bd.show(monitor, self.backdrop_blur, self.backdrop_opacity, fade.value(now));
                    self.backdrop_fade = Some(fade);
                } else {
                    self.backdrop_fade = None;
                    bd.show(monitor, self.backdrop_blur, self.backdrop_opacity, 1.0);
                }
            } else {
                self.backdrop_fade = None;
                bd.hide();
            }
        }

        for (h, target) in targets {
            wins::restore_if_zoomed(h);
            wins::set_topmost(h, true);
            Self::apply_style(h, cfg, accent, Some(h) == focus_h);
            if let Some(sp) = spring {
                let margins = wins::frame_margins(h);
                if was_closed {
                    let start = rect(target.x, (work.y - overlay.h - 16.0).round(), target.w, target.h);
                    wins::tile_batch_cached(&[(h, start, margins)]);
                    wins::show(h, false);
                    let mut a = AnimRect::new(start, margins);
                    a.last_sent = Some((start.x.round() as i32, start.y.round() as i32, start.right().round() as i32, start.bottom().round() as i32));
                    a.go(now, target, Some(sp));
                    self.anims.insert(h, a);
                } else {
                    let a = self.anims.entry(h).or_insert_with(|| {
                        let cur = wins::visible_rect(h).unwrap_or(target);
                        AnimRect::new(cur, margins)
                    });
                    a.go(now, target, Some(sp));
                    wins::show(h, false);
                }
            } else {
                wins::tile_batch(&[(h, target)]);
                wins::show(h, false);
                self.anims.remove(&h);
            }
        }
        if let Some(h) = focus_h {
            wins::activate(h);
        }
        if cfg.tiling.scratchpad_warp_cursor {
            if let Some(r) = focus_target {
                wins::warp_cursor_to(r);
            }
        }
        self.state = PadState::Open { monitor, overlay, work_top: work.y };
        self.opened_at = Some(now);
        true
    }

    pub fn close(&mut self, restore_focus: bool, motion: Motion) -> bool {
        match self.state {
            PadState::Closed => return false,
            PadState::Closing { restore_focus: prev } => {
                if !restore_focus && prev {
                    self.state = PadState::Closing { restore_focus: false };
                }
                return false;
            }
            PadState::Open { overlay, work_top, .. } => {
                let fg = wins::foreground();
                if self.windows.contains(&fg) {
                    self.last_focus = Some(fg);
                }
                if let Some(spring) = motion.retreat() {
                    let now = Instant::now();
                    if self.backdrop.is_some() {
                        let mut fade = self.backdrop_fade.unwrap_or_else(|| Animated::new(1.0));
                        fade.go(now, 0.0, Some(spring));
                        self.backdrop_fade = Some(fade);
                    }
                    let off_y = (work_top - overlay.h - 24.0).round();
                    for &h in &self.windows {
                        if !wins::exists(h) {
                            continue;
                        }
                        let cur = self.anims.get(&h).map(|a| a.target_rect()).or_else(|| wins::visible_rect(h)).unwrap_or(overlay);
                        let target = rect(cur.x, off_y, cur.w, cur.h);
                        let margins = wins::frame_margins(h);
                        let a = self.anims.entry(h).or_insert_with(|| AnimRect::new(cur, margins));
                        a.go(now, target, Some(spring));
                    }
                    self.state = PadState::Closing { restore_focus };
                } else {
                    self.finish_close(restore_focus);
                }
                true
            }
        }
    }

    fn finish_close(&mut self, restore_focus: bool) {
        self.anims.clear();
        self.backdrop_fade = None;
        if let Some(bd) = &mut self.backdrop {
            bd.hide();
        }
        for &h in &self.windows {
            if wins::exists(h) {
                wins::hide(h);
            }
        }
        self.state = PadState::Closed;
        if restore_focus {
            if let Some(prev) = self.before_focus.take().filter(|h| wins::exists(*h)) {
                wins::activate(prev);
            }
        }
    }

    pub fn toggle_window(&mut self, hwnd: isize, monitor: isize, cfg: &Config, accent: Color, motion: Motion) -> PadMove {
        self.prune();
        if hwnd == 0 {
            return PadMove::None;
        }
        if let Some(pos) = self.windows.iter().position(|h| *h == hwnd) {
            self.windows.remove(pos);
            self.tree.remove(hwnd);
            self.anims.remove(&hwnd);
            if self.last_focus == Some(hwnd) {
                self.last_focus = self.windows.first().copied();
            }
            wins::set_topmost(hwnd, false);
            wins::set_border_color(hwnd, wins::BorderColor::Default);
            wins::set_corners(hwnd, TileCorners::Default);
            wins::show(hwnd, false);
            if self.windows.is_empty() {
                self.backdrop_fade = None;
                if let Some(bd) = &mut self.backdrop {
                    bd.hide();
                }
                self.state = PadState::Closed;
            } else if let PadState::Open { overlay, .. } = self.state {
                self.relayout_open(overlay, cfg, accent, motion, self.last_focus);
            }
            PadMove::Removed
        } else {
            self.windows.push(hwnd);
            if let PadState::Open { overlay, .. } = self.state {
                wins::restore_if_zoomed(hwnd);
                wins::set_topmost(hwnd, true);
                self.tree.sync(&self.windows, Some(hwnd), overlay);
                self.relayout_open(overlay, cfg, accent, motion, Some(hwnd));
                wins::activate(hwnd);
            } else {
                let _ = monitor;
                wins::set_topmost(hwnd, false);
                wins::hide(hwnd);
                self.last_focus = Some(hwnd);
            }
            PadMove::Added
        }
    }

    fn relayout_open(&mut self, overlay: Rect, cfg: &Config, accent: Color, motion: Motion, focus_h: Option<isize>) {
        let inner = cfg.tiling.inner_gap as f32;
        self.tree.sync(&self.windows, focus_h, overlay);
        let targets = self.tree.layout(overlay, inner, 0.0);
        let now = Instant::now();
        let spring = motion.tile();
        for (h, target) in targets {
            Self::apply_style(h, cfg, accent, Some(h) == focus_h);
            if let Some(sp) = spring {
                let margins = wins::frame_margins(h);
                let a = self.anims.entry(h).or_insert_with(|| {
                    let cur = wins::visible_rect(h).unwrap_or(target);
                    AnimRect::new(cur, margins)
                });
                a.go(now, target, Some(sp));
            } else {
                wins::tile_batch(&[(h, target)]);
                self.anims.remove(&h);
            }
        }
    }

    /// Returns `(still_animating, finished_closing)`.
    pub fn step(&mut self, now: Instant) -> (bool, bool) {
        let mut fade_active = false;
        if let Some(fade) = self.backdrop_fade {
            let val = fade.value(now);
            if let Some(bd) = &self.backdrop {
                bd.set_progress(val);
            }
            if fade.settled(now) {
                self.backdrop_fade = None;
            } else {
                fade_active = true;
            }
        }
        if self.anims.is_empty() {
            if let PadState::Closing { restore_focus } = self.state {
                self.finish_close(restore_focus);
                return (false, true);
            }
            return (fade_active, false);
        }
        let mut moves: Vec<(isize, Rect, wins::FrameMargins)> = Vec::with_capacity(self.anims.len());
        let mut done: Vec<isize> = Vec::new();
        for (&h, a) in &mut self.anims {
            let (ints, r, finished) = a.sample(now);
            if a.last_sent != Some(ints) {
                moves.push((h, r, a.margins));
                a.last_sent = Some(ints);
            }
            if finished {
                done.push(h);
            }
        }
        if !moves.is_empty() {
            wins::tile_batch_cached(&moves);
        }
        for h in done {
            self.anims.remove(&h);
        }
        if self.anims.is_empty() {
            if let PadState::Closing { restore_focus } = self.state {
                self.finish_close(restore_focus);
                return (false, true);
            }
            (fade_active, false)
        } else {
            (true, false)
        }
    }

    pub fn snap_all(&mut self) {
        if self.anims.is_empty() {
            if let PadState::Closing { restore_focus } = self.state {
                self.finish_close(restore_focus);
            }
            return;
        }
        let moves: Vec<(isize, Rect, wins::FrameMargins)> = self.anims.drain().map(|(h, a)| (h, a.target_rect(), a.margins)).collect();
        wins::tile_batch_cached(&moves);
        if let PadState::Closing { restore_focus } = self.state {
            self.finish_close(restore_focus);
        }
    }

    pub fn restore_all(&mut self) {
        self.anims.clear();
        self.backdrop_fade = None;
        if let Some(bd) = &mut self.backdrop {
            bd.hide();
        }
        for h in self.windows.drain(..) {
            if wins::exists(h) {
                wins::set_topmost(h, false);
                wins::set_border_color(h, wins::BorderColor::Default);
                wins::set_corners(h, TileCorners::Default);
                wins::show(h, false);
            }
        }
        self.tree = Tree::default();
        self.state = PadState::Closed;
        self.before_focus = None;
        self.last_focus = None;
        self.opened_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn scratchpad_overlay_rect_and_auto_close() {
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let r = Scratchpad::overlay_rect(work);
        assert!(r.w > 1400.0 && r.w < 1500.0);
        assert!(r.h > 720.0 && r.h < 760.0);
        assert!((r.cx() - work.cx()).abs() <= 1.0);
        assert_eq!(r.y, 14.0);

        let now = Instant::now();
        let mut pad = Scratchpad::default();
        pad.windows = vec![101, 202];
        pad.state = PadState::Open { monitor: 1, overlay: r, work_top: 0.0 };
        pad.opened_at = Some(now);

        // Within open grace window, never auto-closes.
        assert!(!pad.should_auto_close(999, 999, false, now + Duration::from_millis(50)));
        let later = now + Scratchpad::OPEN_GRACE + Duration::from_millis(10);
        // Winbar's own windows and scratchpad member windows keep it open.
        assert!(!pad.should_auto_close(999, 999, true, later));
        assert!(!pad.should_auto_close(101, 101, false, later));
        assert!(!pad.should_auto_close(555, 202, false, later));
        // Clicking any external window auto-closes.
        assert!(pad.should_auto_close(999, 999, false, later));
    }

    #[test]
    fn workspaces_desks_auto_create_add_and_close() {
        let mut ws = Workspaces::default();
        assert_eq!((ws.active(), ws.len()), (0, 1));
        assert_eq!(ws.desks().all.len(), 1);
        assert_eq!(ws.desks().all[0].id, "ws:0");
        assert_eq!(ws.desks().shown, 0);

        // Switching to index 3 auto-creates workspaces 1..=3.
        assert!(ws.switch(3, &[], &[], 0, &[]));
        assert_eq!((ws.active(), ws.len()), (3, 4));
        assert_eq!(ws.desks().shown, 3);
        assert_eq!(ws.desks().all[3].id, "ws:3");
        // Switching to active workspace is a no-op.
        assert!(!ws.switch(3, &[], &[], 0, &[]));

        // Add creates workspace 5 (index 4).
        assert!(ws.add(&[], &[], 0, &[]));
        assert_eq!((ws.active(), ws.len()), (4, 5));

        // Close shrinks back to 4 and clamps active.
        assert!(ws.close_current(&[], &[]));
        assert_eq!((ws.active(), ws.len()), (3, 4));

        // Cannot close the last workspace.
        while ws.len() > 1 {
            assert!(ws.close_current(&[], &[]));
        }
        assert!(!ws.close_current(&[], &[]));
        assert_eq!((ws.active(), ws.len()), (0, 1));
    }

    #[test]
    fn pending_show_preserves_tree_layout_and_clears_when_visible() {
        let now = Instant::now();
        let mut ws = Workspaces::default();
        ws.note_pending_show(101, now);
        ws.note_pending_show(202, now);
        assert_eq!(ws.pending_show(), vec![101, 202]);
        // Duplicate note replaces without duplicating.
        ws.note_pending_show(101, now);
        assert_eq!(ws.pending_show(), vec![202, 101]);

        // After grace period elapses, entries clear automatically.
        ws.mark_visible(&[], now + Workspaces::SHOW_GRACE + Duration::from_millis(1));
        assert!(ws.pending_show().is_empty());

        // A tree synced while one window is preserved in `present` keeps exact leaf order, axes, and ratios.
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut tree = Tree::default();
        tree.insert(1, None, work);
        tree.insert(2, Some(1), work);
        tree.insert(3, Some(2), work);
        tree.resize(1, Dir::Right, 0.12);
        let before_tree = tree.clone();
        let before_layout = tree.layout(work, 10.0, 10.0);

        // Simulate syncing with window 2 temporarily still async-showing (kept in `present` via pending_show).
        assert!(!tree.sync(&[1, 3, 2], Some(1), work));
        assert_eq!(tree, before_tree);
        assert_eq!(tree.layout(work, 10.0, 10.0), before_layout);
    }

    #[test]
    fn shared_split_edge_preserves_exact_gap_every_frame() {
        let t0 = Instant::now();
        let spring = Motion::default().tile();
        let gap = 10.0;
        let m = wins::FrameMargins::default();
        // Start with split at x = 960; animate split to x = 1200.
        let mut left = AnimRect::new(rect(10.0, 10.0, 945.0, 1060.0), m);
        let mut right = AnimRect::new(rect(965.0, 10.0, 945.0, 1060.0), m);
        left.go(t0, rect(10.0, 10.0, 1185.0, 1060.0), spring);
        right.go(t0, rect(1205.0, 10.0, 705.0, 1060.0), spring);

        let mut settled = false;
        for ms in (0..=1000).step_by(8) {
            let now = t0 + Duration::from_millis(ms);
            let ((_, _, lr, _), _, ld) = left.sample(now);
            let ((rl, _, _, _), _, rd) = right.sample(now);
            assert_eq!(rl - lr, gap as i32, "gap drifted at {ms}ms: rl={rl} lr={lr}");
            if ld && rd {
                settled = true;
                break;
            }
        }
        assert!(settled, "expected both animations to settle within 1s");
    }

    #[test]
    fn anim_rect_settles_to_exact_integer_target() {
        let t0 = Instant::now();
        let spring = Motion::default().tile();
        let mut a = AnimRect::new(rect(25.0, 40.0, 600.0, 500.0), wins::FrameMargins::default());
        a.go(t0, rect(10.0, 10.0, 950.0, 1060.0), spring);
        let end = t0 + Duration::from_secs(2);
        let (ints, r, finished) = a.sample(end);
        assert!(finished);
        assert_eq!(ints, (10, 10, 960, 1070));
        assert_eq!(r, rect(10.0, 10.0, 950.0, 1060.0));
    }

    #[test]
    fn pinned_window_is_excluded_from_workspace_switch() {
        let mut ws = Workspaces::default();
        let w1 = wins::Win { hwnd: 101, title: "A".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 };
        let w2 = wins::Win { hwnd: 202, title: "Pinned".into(), aumid: String::new(), exe: String::new(), pid: 2, minimized: false, monitor: 1 };
        assert!(ws.switch(1, &[w1, w2], &[], 101, &[202]));
        assert_eq!(ws.active(), 1);
        assert_eq!(ws.list[0].hidden, vec![(101, false)]);
    }

    #[test]
    fn new_window_splits_last_selected_window_when_new_window_is_foreground() {
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut tree = Tree::default();
        tree.sync(&[1, 2], Some(1), work);
        // Window 1 is selected, then new window 3 arrives already as foreground.
        let focus_none_prev = resolve_focus(&tree, &[1, 2, 3], 3, None, Some(1));
        assert_eq!(focus_none_prev, Some(1));
        let focus_new_prev = resolve_focus(&tree, &[1, 2, 3], 3, Some(3), Some(1));
        assert_eq!(focus_new_prev, Some(1));
        tree.sync(&[1, 2, 3], focus_new_prev, work);
        let rects = tree.layout(work, 10.0, 10.0);
        let r = |h| rects.iter().find(|(w, _)| *w == h).unwrap().1;
        // Window 3 must split window 1 (left column), not window 2 (right column).
        assert_eq!(r(1).x, r(3).x);
        assert_eq!(r(3).y - r(1).bottom(), 10.0);
        assert_eq!(r(2).h, 1060.0);
    }

    #[test]
    fn opacity_anim_eases_out_and_settles_exact() {
        let t0 = Instant::now();
        let anim = OpacityAnim {
            from: 100.0,
            to: 80.0,
            blur_from: 0.0,
            blur_to: 1.0,
            blur_kind: WindowBlur::Acrylic,
            start: t0,
            duration: Duration::from_millis(160),
        };
        let (op0, b0, d0) = anim.sample(t0);
        assert!(!d0);
        assert_eq!(op0, 100.0);
        assert_eq!(b0, 0.0);

        let (op_mid, b_mid, d_mid) = anim.sample(t0 + Duration::from_millis(80));
        assert!(!d_mid);
        // Ease-out cubic at t=0.5 is 0.875.
        assert!((op_mid - 82.5).abs() < 0.01, "op_mid={op_mid}");
        assert!((b_mid - 0.875).abs() < 0.001, "b_mid={b_mid}");

        let (op_end, b_end, d_end) = anim.sample(t0 + Duration::from_millis(200));
        assert!(d_end);
        assert_eq!(op_end, 80.0);
        assert_eq!(b_end, 1.0);
    }

    #[test]
    fn border_anim_eases_out_and_settles_exact() {
        let t0 = Instant::now();
        let anim = BorderAnim { from: (0, 0, 0), to: (100, 200, 240), start: t0, duration: Duration::from_millis(140) };
        assert_eq!(anim.sample(t0), (wins::BorderColor::Rgb(0, 0, 0), false));
        // Ease-out cubic at t=0.5 is 0.875.
        assert_eq!(anim.sample(t0 + Duration::from_millis(70)), (wins::BorderColor::Rgb(88, 175, 210), false));
        assert_eq!(anim.sample(t0 + Duration::from_millis(140)), (wins::BorderColor::Rgb(100, 200, 240), true));
        assert_eq!(anim.sample(t0 + Duration::from_millis(300)), (wins::BorderColor::Rgb(100, 200, 240), true));
    }

    #[test]
    fn resolve_active_hwnd_prevents_transient_and_stale_flashes() {
        let t0 = Instant::now();
        let current: HashSet<isize> = [10, 20].into_iter().collect();

        // Owned popup keeps its parent tiled window active.
        assert_eq!(resolve_active_hwnd(&current, 999, 10, Some(20), None, t0), (10, None));
        // Unrelated window genuinely deactivates tiled borders.
        assert_eq!(resolve_active_hwnd(&current, 999, 999, Some(20), None, t0), (0, None));
        // Transient zero foreground preserves the last active tiled window.
        assert_eq!(resolve_active_hwnd(&current, 0, 0, Some(20), None, t0), (20, None));
        // Pending focus suppresses stale foreground for old window during grace window.
        let pending = Some((20, t0));
        assert_eq!(resolve_active_hwnd(&current, 10, 0, Some(10), pending, t0 + Duration::from_millis(40)), (20, pending));
        // Once target arrives, pending focus clears immediately.
        assert_eq!(resolve_active_hwnd(&current, 20, 0, Some(10), pending, t0 + Duration::from_millis(50)), (20, None));
        // After grace expires, pending focus clears and follows real foreground.
        assert_eq!(resolve_active_hwnd(&current, 10, 0, Some(20), pending, t0 + FOCUS_GRACE), (10, None));
    }
}
