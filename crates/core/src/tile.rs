//! Pure Dwindle (BSP) tiling layout engine, independent of Windows.
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn flip(self) -> Self {
        match self {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Leaf(isize),
    Split { axis: Axis, ratio: f32, first: Box<Node>, second: Box<Node> },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    root: Option<Node>,
    monocle: Option<isize>,
}

const MIN_RATIO: f32 = 0.15;
const MAX_RATIO: f32 = 0.85;

impl Tree {
    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    pub fn contains(&self, h: isize) -> bool {
        self.root.as_ref().is_some_and(|n| contains_node(n, h))
    }

    pub fn windows(&self) -> Vec<isize> {
        let mut out = Vec::new();
        if let Some(n) = &self.root {
            collect_leaves(n, &mut out);
        }
        out
    }

    pub fn is_monocle(&self, h: isize) -> bool {
        self.monocle == Some(h) && self.contains(h)
    }

    pub fn insert(&mut self, h: isize, focus: Option<isize>, work: Rect) -> bool {
        if self.contains(h) {
            return false;
        }
        let Some(root) = self.root.as_mut() else {
            self.root = Some(Node::Leaf(h));
            return true;
        };
        let target = focus.filter(|f| contains_node(root, *f)).unwrap_or_else(|| last_leaf_node(root));
        let raw = self.layout_raw(work, 0.0, 0.0);
        let axis = raw
            .into_iter()
            .find(|(w, _)| *w == target)
            .map_or(Axis::Horizontal, |(_, r)| if r.w >= r.h { Axis::Horizontal } else { Axis::Vertical });
        if let Some(root) = self.root.as_mut() {
            split_leaf(root, target, h, axis);
        }
        true
    }

    pub fn remove(&mut self, h: isize) -> bool {
        let Some(root) = self.root.take() else {
            return false;
        };
        let (next, removed) = remove_node(root, h);
        self.root = next;
        if removed && self.monocle == Some(h) {
            self.monocle = None;
        }
        removed
    }

    fn layout_raw(&self, work: Rect, inner_gap: f32, outer_gap: f32) -> Vec<(isize, Rect)> {
        let mut out = Vec::new();
        let Some(root) = &self.root else {
            return out;
        };
        let area = rect(
            (work.x + outer_gap).round(),
            (work.y + outer_gap).round(),
            (work.w - 2.0 * outer_gap).max(1.0).round(),
            (work.h - 2.0 * outer_gap).max(1.0).round(),
        );
        layout_node(root, area, inner_gap.max(0.0), &mut out);
        out
    }

    pub fn layout(&self, work: Rect, inner_gap: f32, outer_gap: f32) -> Vec<(isize, Rect)> {
        let area = rect(
            (work.x + outer_gap).round(),
            (work.y + outer_gap).round(),
            (work.w - 2.0 * outer_gap).max(1.0).round(),
            (work.h - 2.0 * outer_gap).max(1.0).round(),
        );
        if let Some(m) = self.monocle.filter(|m| self.contains(*m)) {
            return vec![(m, area)];
        }
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            layout_node(root, area, inner_gap.max(0.0), &mut out);
        }
        out
    }

    pub fn neighbor(&self, h: isize, dir: Dir, work: Rect, inner_gap: f32, outer_gap: f32) -> Option<isize> {
        let rects = self.layout(work, inner_gap, outer_gap);
        let &(_, src) = rects.iter().find(|(w, _)| *w == h)?;
        let mut best: Option<(bool, f32, f32, f32, isize)> = None;
        for &(cand_h, cand) in &rects {
            if cand_h == h {
                continue;
            }
            let (valid, dist, overlap, perp_dist) = match dir {
                Dir::Right => {
                    let overlap = src.bottom().min(cand.bottom()) - src.y.max(cand.y);
                    (cand.x >= src.right() - 2.0, (cand.x - src.right()).max(0.0), overlap, (cand.cy() - src.cy()).abs())
                }
                Dir::Left => {
                    let overlap = src.bottom().min(cand.bottom()) - src.y.max(cand.y);
                    (cand.right() <= src.x + 2.0, (src.x - cand.right()).max(0.0), overlap, (cand.cy() - src.cy()).abs())
                }
                Dir::Down => {
                    let overlap = src.right().min(cand.right()) - src.x.max(cand.x);
                    (cand.y >= src.bottom() - 2.0, (cand.y - src.bottom()).max(0.0), overlap, (cand.cx() - src.cx()).abs())
                }
                Dir::Up => {
                    let overlap = src.right().min(cand.right()) - src.x.max(cand.x);
                    (cand.bottom() <= src.y + 2.0, (src.y - cand.bottom()).max(0.0), overlap, (cand.cx() - src.cx()).abs())
                }
            };
            if !valid {
                continue;
            }
            let has_overlap = overlap > 0.0;
            let better = match best {
                None => true,
                Some((b_ov, b_dist, b_overlap, b_perp, _)) => {
                    (has_overlap && !b_ov)
                        || (has_overlap == b_ov
                            && (dist < b_dist - 1.0
                                || ((dist - b_dist).abs() <= 1.0
                                    && (overlap > b_overlap + 1.0 || ((overlap - b_overlap).abs() <= 1.0 && perp_dist < b_perp)))))
                }
            };
            if better {
                best = Some((has_overlap, dist, overlap, perp_dist, cand_h));
            }
        }
        best.map(|b| b.4)
    }

    pub fn swap(&mut self, a: isize, b: isize) -> bool {
        if a == b || !self.contains(a) || !self.contains(b) {
            return false;
        }
        if let Some(root) = self.root.as_mut() {
            swap_leaves(root, a, b);
        }
        true
    }

    pub fn toggle_split(&mut self, h: isize) -> bool {
        self.root.as_mut().is_some_and(|root| toggle_parent_split(root, h))
    }

    pub fn resize(&mut self, h: isize, dir: Dir, delta: f32) -> bool {
        let axis = match dir {
            Dir::Left | Dir::Right => Axis::Horizontal,
            Dir::Up | Dir::Down => Axis::Vertical,
        };
        let sign = match dir {
            Dir::Right | Dir::Down => 1.0,
            Dir::Left | Dir::Up => -1.0,
        };
        self.root.as_mut().is_some_and(|root| resize_ancestor(root, h, axis, delta * sign))
    }

    pub fn toggle_monocle(&mut self, h: isize) -> bool {
        if !self.contains(h) {
            return false;
        }
        if self.monocle == Some(h) {
            self.monocle = None;
        } else {
            self.monocle = Some(h);
        }
        true
    }

    pub fn sync(&mut self, present: &[isize], focus: Option<isize>, work: Rect) -> bool {
        let mut changed = false;
        let current = self.windows();
        for h in current {
            if !present.contains(&h) {
                changed |= self.remove(h);
            }
        }
        for &h in present {
            if !self.contains(h) {
                changed |= self.insert(h, focus, work);
            }
        }
        changed
    }

    pub fn hit(&self, x: f32, y: f32, work: Rect, inner_gap: f32, outer_gap: f32) -> Option<(isize, Rect)> {
        let rects = self.layout(work, inner_gap, outer_gap);
        if let Some(hit) = rects.iter().find(|(_, r)| x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom()) {
            return Some(*hit);
        }
        let pad = inner_gap.max(0.0) * 0.5 + 4.0;
        let mut best: Option<(f32, isize, Rect)> = None;
        for &(h, r) in &rects {
            if x >= r.x - pad && x <= r.right() + pad && y >= r.y - pad && y <= r.bottom() + pad {
                let d = (x - r.cx()).hypot(y - r.cy());
                if best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, h, r));
                }
            }
        }
        best.map(|(_, h, r)| (h, r))
    }

    pub fn resize_by_pixels(&mut self, h: isize, dx: f32, dy: f32, right_side: bool, bottom_side: bool, work: Rect, inner_gap: f32, outer_gap: f32) -> bool {
        let area = rect(
            (work.x + outer_gap).round(),
            (work.y + outer_gap).round(),
            (work.w - 2.0 * outer_gap).max(1.0).round(),
            (work.h - 2.0 * outer_gap).max(1.0).round(),
        );
        let gap = inner_gap.max(0.0);
        let Some(root) = self.root.as_mut() else {
            return false;
        };
        let mut changed = false;
        if dx.abs() > 0.0 {
            let preferred = find_split_path(root, h, Axis::Horizontal, right_side, area, gap, true);
            let chosen = preferred.or_else(|| find_split_path(root, h, Axis::Horizontal, right_side, area, gap, false));
            if let Some((path, span)) = chosen {
                let delta = dx / (span - gap).max(1.0);
                changed |= apply_ratio_at_path(root, &path, delta);
            }
        }
        if dy.abs() > 0.0 {
            let preferred = find_split_path(root, h, Axis::Vertical, bottom_side, area, gap, true);
            let chosen = preferred.or_else(|| find_split_path(root, h, Axis::Vertical, bottom_side, area, gap, false));
            if let Some((path, span)) = chosen {
                let delta = dy / (span - gap).max(1.0);
                changed |= apply_ratio_at_path(root, &path, delta);
            }
        }
        changed
    }
}

fn contains_node(node: &Node, h: isize) -> bool {
    match node {
        Node::Leaf(w) => *w == h,
        Node::Split { first, second, .. } => contains_node(first, h) || contains_node(second, h),
    }
}

fn collect_leaves(node: &Node, out: &mut Vec<isize>) {
    match node {
        Node::Leaf(w) => out.push(*w),
        Node::Split { first, second, .. } => {
            collect_leaves(first, out);
            collect_leaves(second, out);
        }
    }
}

fn last_leaf_node(node: &Node) -> isize {
    match node {
        Node::Leaf(w) => *w,
        Node::Split { second, .. } => last_leaf_node(second),
    }
}

fn split_leaf(node: &mut Node, target: isize, new_h: isize, axis: Axis) -> bool {
    match node {
        Node::Leaf(w) if *w == target => {
            *node = Node::Split { axis, ratio: 0.5, first: Box::new(Node::Leaf(target)), second: Box::new(Node::Leaf(new_h)) };
            true
        }
        Node::Leaf(_) => false,
        Node::Split { first, second, .. } => split_leaf(first, target, new_h, axis) || split_leaf(second, target, new_h, axis),
    }
}

fn remove_node(node: Node, h: isize) -> (Option<Node>, bool) {
    match node {
        Node::Leaf(w) if w == h => (None, true),
        Node::Leaf(w) => (Some(Node::Leaf(w)), false),
        Node::Split { axis, ratio, first, second } => {
            let (new_first, removed_first) = remove_node(*first, h);
            if removed_first {
                let next = match new_first {
                    Some(f) => Node::Split { axis, ratio, first: Box::new(f), second },
                    None => *second,
                };
                return (Some(next), true);
            }
            let first = new_first.expect("unmodified branch stays Some");
            let (new_second, removed_second) = remove_node(*second, h);
            if removed_second {
                let next = match new_second {
                    Some(s) => Node::Split { axis, ratio, first: Box::new(first), second: Box::new(s) },
                    None => first,
                };
                return (Some(next), true);
            }
            let second = new_second.expect("unmodified branch stays Some");
            (Some(Node::Split { axis, ratio, first: Box::new(first), second: Box::new(second) }), false)
        }
    }
}

fn layout_node(node: &Node, area: Rect, gap: f32, out: &mut Vec<(isize, Rect)>) {
    match node {
        Node::Leaf(w) => out.push((*w, area)),
        Node::Split { axis, ratio, first, second } => {
            let r = ratio.clamp(MIN_RATIO, MAX_RATIO);
            let (a, b) = match axis {
                Axis::Horizontal => {
                    let usable = (area.w - gap).max(2.0);
                    let w1 = (usable * r).round().clamp(1.0, (usable - 1.0).max(1.0));
                    let x2 = (area.x + w1 + gap).round();
                    let w2 = (area.right() - x2).max(1.0);
                    (rect(area.x, area.y, w1, area.h), rect(x2, area.y, w2, area.h))
                }
                Axis::Vertical => {
                    let usable = (area.h - gap).max(2.0);
                    let h1 = (usable * r).round().clamp(1.0, (usable - 1.0).max(1.0));
                    let y2 = (area.y + h1 + gap).round();
                    let h2 = (area.bottom() - y2).max(1.0);
                    (rect(area.x, area.y, area.w, h1), rect(area.x, y2, area.w, h2))
                }
            };
            layout_node(first, a, gap, out);
            layout_node(second, b, gap, out);
        }
    }
}

fn swap_leaves(node: &mut Node, a: isize, b: isize) {
    match node {
        Node::Leaf(w) if *w == a => *w = b,
        Node::Leaf(w) if *w == b => *w = a,
        Node::Leaf(_) => {}
        Node::Split { first, second, .. } => {
            swap_leaves(first, a, b);
            swap_leaves(second, a, b);
        }
    }
}

fn toggle_parent_split(node: &mut Node, h: isize) -> bool {
    match node {
        Node::Leaf(_) => false,
        Node::Split { axis, first, second, .. } => {
            if matches!(first.as_ref(), Node::Leaf(w) if *w == h) || matches!(second.as_ref(), Node::Leaf(w) if *w == h) {
                *axis = axis.flip();
                return true;
            }
            toggle_parent_split(first, h) || toggle_parent_split(second, h)
        }
    }
}

fn resize_ancestor(node: &mut Node, h: isize, axis: Axis, delta: f32) -> bool {
    match node {
        Node::Leaf(_) => false,
        Node::Split { axis: node_axis, ratio, first, second } => {
            if !contains_node(first, h) && !contains_node(second, h) {
                return false;
            }
            if resize_ancestor(first, h, axis, delta) || resize_ancestor(second, h, axis, delta) {
                return true;
            }
            if *node_axis == axis {
                *ratio = (*ratio + delta).clamp(MIN_RATIO, MAX_RATIO);
                return true;
            }
            false
        }
    }
}

fn find_split_path(node: &Node, h: isize, target_axis: Axis, want_first: bool, area: Rect, gap: f32, match_side: bool) -> Option<(Vec<bool>, f32)> {
    let Node::Split { axis, ratio, first, second } = node else {
        return None;
    };
    let in_first = contains_node(first, h);
    let in_second = !in_first && contains_node(second, h);
    if !in_first && !in_second {
        return None;
    }
    let r = ratio.clamp(MIN_RATIO, MAX_RATIO);
    let (a, b) = match axis {
        Axis::Horizontal => {
            let usable = (area.w - gap).max(2.0);
            let w1 = (usable * r).round().clamp(1.0, (usable - 1.0).max(1.0));
            let x2 = (area.x + w1 + gap).round();
            let w2 = (area.right() - x2).max(1.0);
            (rect(area.x, area.y, w1, area.h), rect(x2, area.y, w2, area.h))
        }
        Axis::Vertical => {
            let usable = (area.h - gap).max(2.0);
            let h1 = (usable * r).round().clamp(1.0, (usable - 1.0).max(1.0));
            let y2 = (area.y + h1 + gap).round();
            let h2 = (area.bottom() - y2).max(1.0);
            (rect(area.x, area.y, area.w, h1), rect(area.x, y2, area.w, h2))
        }
    };
    let deeper = if in_first {
        find_split_path(first, h, target_axis, want_first, a, gap, match_side).map(|(mut p, s)| {
            p.insert(0, false);
            (p, s)
        })
    } else {
        find_split_path(second, h, target_axis, want_first, b, gap, match_side).map(|(mut p, s)| {
            p.insert(0, true);
            (p, s)
        })
    };
    if deeper.is_some() {
        return deeper;
    }
    if *axis == target_axis && (!match_side || in_first == want_first) {
        let span = if *axis == Axis::Horizontal { area.w } else { area.h };
        return Some((Vec::new(), span));
    }
    None
}

fn apply_ratio_at_path(node: &mut Node, path: &[bool], delta: f32) -> bool {
    match (path.split_first(), node) {
        (None, Node::Split { ratio, .. }) => {
            let next = (*ratio + delta).clamp(MIN_RATIO, MAX_RATIO);
            if (next - *ratio).abs() > 1e-5 {
                *ratio = next;
                true
            } else {
                false
            }
        }
        (Some((&go_second, rest)), Node::Split { first, second, .. }) => {
            if go_second {
                apply_ratio_at_path(second, rest, delta)
            } else {
                apply_ratio_at_path(first, rest, delta)
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(rects: &[(isize, Rect)], h: isize) -> Rect {
        rects.iter().find(|(w, _)| *w == h).unwrap().1
    }

    #[test]
    fn dwindle_spiral_progression_and_gaps() {
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut t = Tree::default();
        assert!(t.is_empty());

        // 1 window fills work area minus outer gaps
        assert!(t.insert(1, None, work));
        assert!(!t.insert(1, None, work));
        let l1 = t.layout(work, 10.0, 10.0);
        assert_eq!(find(&l1, 1), rect(10.0, 10.0, 1900.0, 1060.0));

        // 2 windows split horizontally (1920 >= 1080)
        assert!(t.insert(2, Some(1), work));
        let l2 = t.layout(work, 10.0, 10.0);
        let (r1, r2) = (find(&l2, 1), find(&l2, 2));
        assert_eq!(r1.x, 10.0);
        assert_eq!(r1.w, 945.0);
        assert_eq!(r2.x - r1.right(), 10.0);
        assert_eq!(r2.right(), 1910.0);
        assert_eq!(r1.h, 1060.0);
        assert_eq!(r2.h, 1060.0);

        // 3 windows: focused 2 is 945x1060 (taller than wide), so splits vertically
        assert!(t.insert(3, Some(2), work));
        let l3 = t.layout(work, 10.0, 10.0);
        let (r2, r3) = (find(&l3, 2), find(&l3, 3));
        assert_eq!(r2.x, r3.x);
        assert_eq!(r3.y - r2.bottom(), 10.0);
        assert_eq!(r3.bottom(), 1070.0);

        // 4 windows: focused 3 is 945x525 (wider than tall), so splits horizontally
        assert!(t.insert(4, Some(3), work));
        let l4 = t.layout(work, 10.0, 10.0);
        let (r3, r4) = (find(&l4, 3), find(&l4, 4));
        assert_eq!(r3.y, r4.y);
        assert_eq!(r4.x - r3.right(), 10.0);
        assert_eq!(r4.right(), 1910.0);
    }

    #[test]
    fn remove_collapses_parent_split() {
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut t = Tree::default();
        t.insert(1, None, work);
        t.insert(2, Some(1), work);
        t.insert(3, Some(2), work);
        assert!(t.remove(2));
        assert!(!t.contains(2));
        assert!(!t.remove(2));
        let l = t.layout(work, 10.0, 10.0);
        assert_eq!(l.len(), 2);
        let (r1, r3) = (find(&l, 1), find(&l, 3));
        assert_eq!(r1.h, 1060.0);
        assert_eq!(r3.h, 1060.0);

        assert!(t.remove(1));
        assert_eq!(t.layout(work, 10.0, 10.0), vec![(3, rect(10.0, 10.0, 1900.0, 1060.0))]);
        assert!(t.remove(3));
        assert!(t.is_empty());
    }

    #[test]
    fn neighbors_all_four_directions() {
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut t = Tree::default();
        t.insert(1, None, work);
        t.insert(2, Some(1), work);
        t.insert(3, Some(2), work);
        assert_eq!(t.neighbor(1, Dir::Right, work, 10.0, 10.0), Some(2));
        assert_eq!(t.neighbor(1, Dir::Left, work, 10.0, 10.0), None);
        assert_eq!(t.neighbor(2, Dir::Left, work, 10.0, 10.0), Some(1));
        assert_eq!(t.neighbor(2, Dir::Down, work, 10.0, 10.0), Some(3));
        assert_eq!(t.neighbor(3, Dir::Up, work, 10.0, 10.0), Some(2));
        assert_eq!(t.neighbor(3, Dir::Left, work, 10.0, 10.0), Some(1));
        assert_eq!(t.neighbor(2, Dir::Up, work, 10.0, 10.0), None);
        assert_eq!(t.neighbor(3, Dir::Down, work, 10.0, 10.0), None);
    }

    #[test]
    fn swap_toggle_resize_monocle_and_sync() {
        let work = rect(0.0, 0.0, 1000.0, 800.0);
        let mut t = Tree::default();
        assert!(t.sync(&[1, 2], Some(1), work));
        let before = t.layout(work, 0.0, 0.0);
        assert!(t.swap(1, 2));
        let after = t.layout(work, 0.0, 0.0);
        assert_eq!(find(&before, 1), find(&after, 2));
        assert_eq!(find(&before, 2), find(&after, 1));

        assert!(t.toggle_split(1));
        let flipped = t.layout(work, 0.0, 0.0);
        assert_eq!(find(&flipped, 2).w, 1000.0);
        assert_eq!(find(&flipped, 2).h, 400.0);

        for _ in 0..20 {
            t.resize(2, Dir::Down, 0.1);
        }
        let clamped = t.layout(work, 0.0, 0.0);
        assert_eq!(find(&clamped, 2).h, 680.0); // 85% of 800

        assert!(t.toggle_monocle(1));
        assert!(t.is_monocle(1));
        assert_eq!(t.layout(work, 10.0, 10.0), vec![(1, rect(10.0, 10.0, 980.0, 780.0))]);
        assert!(t.toggle_monocle(1));
        assert!(!t.is_monocle(1));

        assert!(t.sync(&[2, 3], Some(2), work));
        assert_eq!(t.windows(), vec![2, 3]);
    }

    #[test]
    fn hit_and_pixel_resize_track_both_axes_and_clamp() {
        let work = rect(0.0, 0.0, 1010.0, 800.0);
        let mut t = Tree::default();
        t.insert(1, None, work);
        t.insert(2, Some(1), work);
        t.insert(3, Some(2), work);
        // Hit inside tile 1 and inside the gap near tile 2 (closer to tile 2's center at y=100)
        assert_eq!(t.hit(100.0, 100.0, work, 10.0, 0.0).map(|x| x.0), Some(1));
        assert_eq!(t.hit(505.0, 100.0, work, 10.0, 0.0).map(|x| x.0), Some(2));
        // Dragging tile 2's right/bottom quadrant widens left split by ~100px and moves vertical split down
        assert!(t.resize_by_pixels(2, 100.0, 80.0, true, true, work, 10.0, 0.0));
        let l = t.layout(work, 10.0, 0.0);
        let (r1, r2, r3) = (find(&l, 1), find(&l, 2), find(&l, 3));
        assert!((r1.w - 600.0).abs() <= 1.0, "expected r1.w ~600, got {}", r1.w);
        assert!(r2.h > r3.h, "expected r2 taller than r3 after +80dy");
        // Huge drag clamps cleanly to MIN_RATIO / MAX_RATIO
        assert!(t.resize_by_pixels(1, 5000.0, 0.0, true, false, work, 10.0, 0.0));
        let clamped = find(&t.layout(work, 10.0, 0.0), 1);
        assert!((clamped.w - 850.0).abs() <= 1.0, "expected clamped ~850, got {}", clamped.w);
        assert!(!t.resize_by_pixels(1, 500.0, 0.0, true, false, work, 10.0, 0.0));
    }
}
