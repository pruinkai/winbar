//! Shell-side controller for Hyprland-style Dwindle (BSP) tiling.
use smooth_core::color::Color;
use smooth_core::config::{Config, TileCorners, Tiling};
use smooth_core::tile::{Dir, Tree};
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Motion, Spring};
use smooth_platform::{desks, keys, util, wins};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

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
            let (r, g, b) = color_rgb(accent.mix(smooth_core::color::rgb(0x1e1e2e), 0.65));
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
    x: Animated,
    y: Animated,
    w: Animated,
    h: Animated,
}

impl AnimRect {
    fn new(r: Rect) -> Self {
        Self { x: Animated::new(r.x), y: Animated::new(r.y), w: Animated::new(r.w), h: Animated::new(r.h) }
    }

    fn target_rect(&self) -> Rect {
        rect(self.x.target(), self.y.target(), self.w.target().max(1.0), self.h.target().max(1.0))
    }

    fn matches_target(&self, r: Rect) -> bool {
        close_rect(self.target_rect(), r, 1.0)
    }

    fn go(&mut self, now: Instant, target: Rect, spring: Option<Spring>) {
        self.x.go(now, target.x, spring);
        self.y.go(now, target.y, spring);
        self.w.go(now, target.w.max(1.0), spring);
        self.h.go(now, target.h.max(1.0), spring);
    }

    fn sample(&self, now: Instant) -> (Rect, bool) {
        let (x, vx) = self.x.at(now);
        let (y, vy) = self.y.at(now);
        let (w, vw) = self.w.at(now);
        let (h, vh) = self.h.at(now);
        let target = self.target_rect();
        let all_settled = self.x.settled(now) && self.y.settled(now) && self.w.settled(now) && self.h.settled(now);
        let near = (x - target.x).abs() < 0.75
            && (y - target.y).abs() < 0.75
            && (w - target.w).abs() < 0.75
            && (h - target.h).abs() < 0.75
            && vx.abs() < 5.0
            && vy.abs() < 5.0
            && vw.abs() < 5.0
            && vh.abs() < 5.0;
        if all_settled || near {
            (target, true)
        } else {
            (rect(x, y, w.max(1.0), h.max(1.0)), false)
        }
    }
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
    /// Active spring animations keyed by window handle.
    anims: HashMap<isize, AnimRect>,
    /// Active Alt+mouse drag operation.
    drag: Option<MouseDrag>,
    /// Windows whose DWM border colour or corner preference we customised.
    styled: HashSet<isize>,
    /// When the last tiling pass was applied.
    pub last_applied: Option<Instant>,
}

impl Tiler {
    pub fn animating(&self) -> bool {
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
        if self.anims.is_empty() {
            return false;
        }
        let mut moves: Vec<(isize, Rect)> = Vec::with_capacity(self.anims.len());
        let mut done: Vec<isize> = Vec::new();
        for (&h, a) in &self.anims {
            let (r, finished) = a.sample(now);
            moves.push((h, r));
            if finished {
                done.push(h);
            }
        }
        wins::tile_batch(&moves);
        for h in done {
            self.anims.remove(&h);
        }
        self.last_applied = Some(now);
        !self.anims.is_empty()
    }

    fn queue_layout(&mut self, targets: &[(isize, Rect)], motion: Motion) -> bool {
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
            if let Some(a) = self.anims.get_mut(&h) {
                if !a.matches_target(target) {
                    a.go(now, target, spring);
                }
            } else {
                match wins::visible_rect(h) {
                    Some(cur) if !close_rect(cur, target, 2.0) => {
                        let mut a = AnimRect::new(cur);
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
        }
        self.step(now)
    }

    fn publish_tiled(&self, desktop_id: &str) {
        let hwnds = self.trees.iter().filter(|((d, _), _)| d == desktop_id).flat_map(|(_, t)| t.windows());
        keys::set_tiled_windows(hwnds);
    }

    pub fn sync(&mut self, cfg: &Config, accent: Color, motion: Motion, wins: &[wins::Win], away: &[isize], desktop_id: &str, foreground: isize) {
        if !cfg.tiling.enabled {
            self.drag = None;
            self.anims.clear();
            self.reset_all_styles();
            keys::set_tiled_windows([]);
            return;
        }
        if self.drag.is_some() {
            return;
        }
        self.floating.retain(|h| wins::exists(*h));
        let mut by_monitor: HashMap<isize, Vec<isize>> = HashMap::new();
        for w in wins {
            if w.minimized || away.contains(&w.hwnd) || self.floating.contains(&w.hwnd) {
                continue;
            }
            if wins::tileable(w.hwnd, &w.exe, &cfg.tiling.float_apps) {
                let mon = if self.anims.contains_key(&w.hwnd) { self.find_window(desktop_id, w.hwnd).unwrap_or(w.monitor) } else { w.monitor };
                by_monitor.entry(mon).or_default().push(w.hwnd);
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
        let mut targets: Vec<(isize, Rect)> = Vec::new();
        for monitor in monitors {
            let key = (desktop_id.to_string(), monitor);
            let Some(hwnds) = by_monitor.get(&monitor) else {
                self.trees.remove(&key);
                continue;
            };
            let Some(work) = wins::work_area(monitor) else {
                continue;
            };
            let focus = hwnds.contains(&foreground).then_some(foreground);
            let tree = self.trees.entry(key).or_default();
            tree.sync(hwnds, focus, work);
            targets.extend(tree.layout(work, inner, outer));
        }
        self.queue_layout(&targets, motion);
        self.publish_tiled(desktop_id);
        self.apply_styles(cfg, accent, desktop_id, foreground);
    }

    pub fn on_foreground(&mut self, cfg: &Config, accent: Color, desktop_id: &str, foreground: isize) {
        self.apply_styles(cfg, accent, desktop_id, foreground);
    }

    fn apply_styles(&mut self, cfg: &Config, accent: Color, desktop_id: &str, foreground: isize) {
        if !cfg.tiling.enabled {
            self.reset_all_styles();
            return;
        }
        let current: HashSet<isize> = self.trees.iter().filter(|((d, _), _)| d == desktop_id).flat_map(|(_, t)| t.windows()).collect();
        for h in self.styled.difference(&current) {
            wins::set_border_color(*h, wins::BorderColor::Default);
            wins::set_corners(*h, TileCorners::Default);
        }
        for &h in &current {
            wins::set_corners(h, cfg.tiling.corners);
            let border = if cfg.tiling.active_border {
                if h == foreground {
                    resolve_border(&cfg.tiling.active_border_colour, accent, true)
                } else {
                    resolve_border(&cfg.tiling.inactive_border_colour, accent, false)
                }
            } else {
                wins::BorderColor::Default
            };
            wins::set_border_color(h, border);
        }
        self.styled = current;
    }

    fn reset_all_styles(&mut self) {
        for h in self.styled.drain() {
            wins::set_border_color(h, wins::BorderColor::Default);
            wins::set_corners(h, TileCorners::Default);
        }
    }

    fn apply_monitor(&mut self, cfg: &Config, motion: Motion, desktop_id: &str, monitor: isize) {
        let Some(work) = wins::work_area(monitor) else { return };
        let Some(tree) = self.trees.get(&(desktop_id.to_string(), monitor)) else { return };
        let inner = cfg.tiling.inner_gap as f32;
        let outer = cfg.tiling.outer_gap as f32;
        let targets = tree.layout(work, inner, outer);
        self.queue_layout(&targets, motion);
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
        self.queue_layout(&targets, motion);
        self.publish_tiled(desktop_id);
        self.apply_styles(cfg, accent, desktop_id, hwnd);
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
            keys::TileKey::Workspace(idx) => {
                let target = idx as usize;
                if target < desks.all.len() && target != desks.shown {
                    desks::go(target as isize - desks.shown as isize);
                }
                None
            }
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
                    "Tiled"
                } else {
                    self.floating.insert(foreground);
                    self.anims.remove(&foreground);
                    self.styled.remove(&foreground);
                    wins::set_border_color(foreground, wins::BorderColor::Default);
                    wins::set_corners(foreground, TileCorners::Default);
                    "Floating"
                };
                self.sync(cfg, accent, motion, wins, away, desktop_id, foreground);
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
                    wins::activate(h);
                    self.apply_styles(cfg, accent, desktop_id, h);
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
                    self.apply_styles(cfg, accent, desktop_id, hwnd);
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
                    self.apply_styles(cfg, accent, desktop_id, hwnd);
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
                        self.queue_layout(&targets, motion);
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
        self.reset_all_styles();
        keys::restore_cursor();
        keys::set_suppress_typing_vanish(false);
        keys::set_tiled_windows([]);
    }
}
