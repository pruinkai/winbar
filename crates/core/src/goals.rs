//! Monetary goals, timeframes, pace tracking, and sub-goals that roll up into parent goal totals.
use crate::date::Date;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubGoal {
    pub id: u64,
    pub title: String,
    pub target_cents: i64,
    pub earned_cents: i64,
}

impl SubGoal {
    pub fn progress(&self) -> f32 {
        if self.target_cents > 0 {
            (self.earned_cents.max(0) as f32 / self.target_cents as f32).clamp(0.0, 1.0)
        } else if self.earned_cents > 0 {
            1.0
        } else {
            0.0
        }
    }

    pub fn is_done(&self) -> bool {
        if self.target_cents > 0 {
            self.earned_cents >= self.target_cents
        } else {
            self.earned_cents > 0
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goal {
    pub id: u64,
    pub title: String,
    pub target_cents: i64,
    /// Direct earnings logged on the goal itself (outside any sub-goal).
    pub direct_earned_cents: i64,
    pub start: Date,
    pub deadline: Date,
    pub subgoals: Vec<SubGoal>,
}

impl Goal {
    /// Total earned including direct entries and all sub-goal earnings.
    pub fn earned_cents(&self) -> i64 {
        self.direct_earned_cents.max(0) + self.subgoals.iter().map(|s| s.earned_cents.max(0)).sum::<i64>()
    }

    pub fn progress(&self) -> f32 {
        if self.target_cents > 0 {
            (self.earned_cents() as f32 / self.target_cents as f32).clamp(0.0, 1.0)
        } else if self.earned_cents() > 0 {
            1.0
        } else {
            0.0
        }
    }

    pub fn percent(&self) -> u32 {
        if self.target_cents > 0 {
            ((self.earned_cents() as f64 / self.target_cents as f64) * 100.0).round().max(0.0) as u32
        } else if self.earned_cents() > 0 {
            100
        } else {
            0
        }
    }

    pub fn remaining_cents(&self) -> i64 {
        (self.target_cents - self.earned_cents()).max(0)
    }

    /// Days remaining until `deadline` relative to `today` (negative if overdue).
    pub fn days_left(&self, today: Date) -> i64 {
        self.deadline.days() - today.days()
    }

    /// Fraction of the goal's timeframe that has elapsed (`0.0..=1.0`).
    pub fn time_progress(&self, today: Date) -> f32 {
        let total = (self.deadline.days() - self.start.days()).max(1);
        let elapsed = (today.days() - self.start.days()).clamp(0, total);
        elapsed as f32 / total as f32
    }

    /// Required earnings per remaining day to hit `target_cents` on time, or `None` if met or past deadline.
    pub fn per_day_needed_cents(&self, today: Date) -> Option<i64> {
        let rem = self.remaining_cents();
        let left = self.days_left(today);
        if rem <= 0 || left <= 0 {
            return None;
        }
        Some((rem + left - 1) / left)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoalStore {
    pub currency: String,
    pub next_id: u64,
    pub goals: Vec<Goal>,
}

impl Default for GoalStore {
    fn default() -> Self {
        Self { currency: "$".into(), next_id: 1, goals: Vec::new() }
    }
}

impl GoalStore {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    pub fn add_goal(&mut self, title: String, target_cents: i64, start: Date, deadline: Date) -> u64 {
        let id = self.alloc_id();
        let deadline = if deadline.days() < start.days() { start } else { deadline };
        self.goals.push(Goal { id, title, target_cents: target_cents.max(0), direct_earned_cents: 0, start, deadline, subgoals: Vec::new() });
        id
    }

    pub fn delete_goal(&mut self, goal_id: u64) -> bool {
        let before = self.goals.len();
        self.goals.retain(|g| g.id != goal_id);
        self.goals.len() != before
    }

    pub fn add_subgoal(&mut self, goal_id: u64, title: String, target_cents: i64) -> Option<u64> {
        let id = self.alloc_id();
        let goal = self.goals.iter_mut().find(|g| g.id == goal_id)?;
        goal.subgoals.push(SubGoal { id, title, target_cents: target_cents.max(0), earned_cents: 0 });
        Some(id)
    }

    pub fn delete_subgoal(&mut self, goal_id: u64, subgoal_id: u64) -> bool {
        let Some(goal) = self.goals.iter_mut().find(|g| g.id == goal_id) else { return false };
        let before = goal.subgoals.len();
        goal.subgoals.retain(|s| s.id != subgoal_id);
        goal.subgoals.len() != before
    }

    pub fn log_amount(&mut self, goal_id: u64, subgoal_id: Option<u64>, delta_cents: i64) -> bool {
        let Some(goal) = self.goals.iter_mut().find(|g| g.id == goal_id) else { return false };
        if let Some(sid) = subgoal_id {
            let Some(sub) = goal.subgoals.iter_mut().find(|s| s.id == sid) else { return false };
            sub.earned_cents = sub.earned_cents.saturating_add(delta_cents).max(0);
        } else {
            goal.direct_earned_cents = goal.direct_earned_cents.saturating_add(delta_cents).max(0);
        }
        true
    }

    pub fn toggle_subgoal_complete(&mut self, goal_id: u64, subgoal_id: u64) -> bool {
        let Some(goal) = self.goals.iter_mut().find(|g| g.id == goal_id) else { return false };
        let Some(sub) = goal.subgoals.iter_mut().find(|s| s.id == subgoal_id) else { return false };
        if sub.is_done() {
            sub.earned_cents = 0;
        } else {
            sub.earned_cents = sub.target_cents.max(100);
        }
        true
    }

    pub fn cycle_currency(&mut self) {
        self.currency = match self.currency.as_str() {
            "$" => "€".into(),
            "€" => "£".into(),
            _ => "$".into(),
        };
    }

    pub fn total_earned_cents(&self) -> i64 {
        self.goals.iter().map(Goal::earned_cents).sum()
    }

    pub fn total_target_cents(&self) -> i64 {
        self.goals.iter().map(|g| g.target_cents.max(0)).sum()
    }

    pub fn overall_progress(&self) -> f32 {
        let target = self.total_target_cents();
        if target > 0 {
            (self.total_earned_cents() as f32 / target as f32).clamp(0.0, 1.0)
        } else if self.total_earned_cents() > 0 {
            1.0
        } else {
            0.0
        }
    }
}

/// Parse user-entered money like `"10,000"`, `"$2.5k"`, `"-50"`, or `"125.50"` into cents and optional currency symbol.
pub fn parse_money(raw: &str) -> Option<(i64, Option<&'static str>)> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let mut sign = 1.0f64;
    let mut currency = None;
    loop {
        if let Some(rest) = s.strip_prefix('-') {
            sign = -1.0;
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix('+') {
            sign = 1.0;
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix('$') {
            currency = Some("$");
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix('€') {
            currency = Some("€");
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix('£') {
            currency = Some("£");
            s = rest.trim_start();
        } else {
            break;
        }
    }
    let mult = if let Some(rest) = s.strip_suffix(['k', 'K']) {
        s = rest.trim_end();
        1_000.0
    } else if let Some(rest) = s.strip_suffix(['m', 'M']) {
        s = rest.trim_end();
        1_000_000.0
    } else {
        1.0
    };
    let clean: String = s.chars().filter(|c| !matches!(c, ',' | ' ' | '_')).collect();
    if clean.is_empty() {
        return None;
    }
    let val: f64 = clean.parse().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some(((val * mult * 100.0 * sign).round() as i64, currency))
}

/// Parse a timeframe like `"30d"`, `"8w"`, `"3m"`, `"1y"`, `"month"`, `"quarter"`, `"year"`, or `"YYYY-MM-DD"`.
pub fn parse_timeframe(raw: &str, today: Date) -> Option<Date> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Some(d) = Date::parse(&s) {
        return Some(d);
    }
    match s.as_str() {
        "month" | "this month" | "eom" => return Some(Date::new(today.y, today.m, today.month_len())),
        "quarter" | "this quarter" | "eoq" => {
            let end_m = (((today.m - 1) / 3) + 1) * 3;
            let base = Date::new(today.y, end_m, 1);
            return Some(Date::new(today.y, end_m, base.month_len()));
        }
        "year" | "this year" | "eoy" => return Some(Date::new(today.y, 12, 31)),
        _ => {}
    }
    let (num_str, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit())?);
    let n: i64 = num_str.parse().ok()?;
    if n <= 0 {
        return None;
    }
    match unit.trim() {
        "d" | "day" | "days" => Some(today.add(n)),
        "w" | "wk" | "wks" | "week" | "weeks" => Some(today.add(n * 7)),
        "m" | "mo" | "mos" | "month" | "months" => Some(today.add_months(n.min(600) as i32)),
        "y" | "yr" | "yrs" | "year" | "years" => Some(today.add_months((n.min(50) * 12) as i32)),
        _ => None,
    }
}

/// Format cents with comma thousands separators, omitting `.00` for whole amounts.
pub fn format_money(cents: i64, currency: &str) -> String {
    let neg = cents < 0;
    let abs = cents.unsigned_abs();
    let whole = abs / 100;
    let rem = abs % 100;
    let w_str = whole.to_string();
    let mut grouped = String::with_capacity(w_str.len() + w_str.len() / 3);
    for (i, ch) in w_str.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    let sign = if neg { "-" } else { "" };
    if rem == 0 {
        format!("{sign}{currency}{grouped}")
    } else {
        format!("{sign}{currency}{grouped}.{rem:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_money_formats() {
        assert_eq!(parse_money("10,000"), Some((1_000_000, None)));
        assert_eq!(parse_money("$2.5k"), Some((250_000, Some("$"))));
        assert_eq!(parse_money("€125.50"), Some((12_550, Some("€"))));
        assert_eq!(parse_money("-50"), Some((-5_000, None)));
        assert_eq!(parse_money("£1.2M"), Some((120_000_000, Some("£"))));
        assert_eq!(parse_money("  "), None);
    }

    #[test]
    fn parses_timeframes() {
        let today = Date::new(2026, 2, 10);
        assert_eq!(parse_timeframe("30d", today), Some(today.add(30)));
        assert_eq!(parse_timeframe("2w", today), Some(today.add(14)));
        assert_eq!(parse_timeframe("3m", today), Some(Date::new(2026, 5, 10)));
        assert_eq!(parse_timeframe("1y", today), Some(Date::new(2027, 2, 10)));
        assert_eq!(parse_timeframe("month", today), Some(Date::new(2026, 2, 28)));
        assert_eq!(parse_timeframe("quarter", today), Some(Date::new(2026, 3, 31)));
        assert_eq!(parse_timeframe("year", today), Some(Date::new(2026, 12, 31)));
        assert_eq!(parse_timeframe("2026-12-31", today), Some(Date::new(2026, 12, 31)));
        assert_eq!(parse_timeframe("invalid", today), None);
    }

    #[test]
    fn formats_money_cleanly() {
        assert_eq!(format_money(1_000_000, "$"), "$10,000");
        assert_eq!(format_money(345_050, "€"), "€3,450.50");
        assert_eq!(format_money(-5_000, "£"), "-£50");
        assert_eq!(format_money(0, "$"), "$0");
    }

    #[test]
    fn subgoals_roll_up_into_parent_goal_and_pace_works() {
        let start = Date::new(2026, 1, 1);
        let deadline = Date::new(2026, 1, 31);
        let mut store = GoalStore::default();
        let gid = store.add_goal("Q1 Revenue".into(), 1_000_000, start, deadline);
        let s1 = store.add_subgoal(gid, "Client A".into(), 400_000).unwrap();
        let s2 = store.add_subgoal(gid, "Client B".into(), 600_000).unwrap();

        assert!(store.log_amount(gid, None, 100_000)); // $1,000 direct
        assert!(store.log_amount(gid, Some(s1), 200_000)); // $2,000 sub-goal 1
        assert!(store.toggle_subgoal_complete(gid, s2)); // $6,000 sub-goal 2

        let g = &store.goals[0];
        assert_eq!(g.earned_cents(), 900_000);
        assert_eq!(g.remaining_cents(), 100_000);
        assert_eq!(g.percent(), 90);
        let mid = Date::new(2026, 1, 21);
        assert_eq!(g.days_left(mid), 10);
        assert_eq!(g.per_day_needed_cents(mid), Some(10_000));
        assert!((g.time_progress(mid) - (20.0 / 30.0)).abs() < 0.01);

        // Toggle s2 back off resets to 0
        assert!(store.toggle_subgoal_complete(gid, s2));
        assert_eq!(store.goals[0].earned_cents(), 300_000);
    }
}
