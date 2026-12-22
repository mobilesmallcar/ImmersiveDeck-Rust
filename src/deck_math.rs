use crate::config::ScrollMode;

pub fn effective_scroll_mode(len: usize, requested: ScrollMode) -> ScrollMode {
    if len < 4 {
        ScrollMode::Bounded
    } else {
        requested
    }
}

pub fn step_index(current: i32, delta: i32, len: usize, mode: ScrollMode) -> i32 {
    if len == 0 {
        return 0;
    }
    let n = len as i32;
    match effective_scroll_mode(len, mode) {
        ScrollMode::Loop => (current + delta).rem_euclid(n),
        ScrollMode::Bounded => (current + delta).clamp(0, n - 1),
    }
}

pub fn signed_offset(item_idx: usize, anim_pos: f64, len: usize, mode: ScrollMode) -> f64 {
    if len == 0 {
        return 0.0;
    }
    let eff = effective_scroll_mode(len, mode);
    let mut d = item_idx as f64 - anim_pos;
    if eff == ScrollMode::Loop {
        let n = len as f64;
        d = ((d % n) + n) % n;
        if d > n * 0.5 {
            d -= n;
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_mode_wraps_smoothly_for_4_or_more_and_falls_back_below_4() {
        assert_eq!(effective_scroll_mode(0, ScrollMode::Loop), ScrollMode::Bounded);
        assert_eq!(effective_scroll_mode(3, ScrollMode::Loop), ScrollMode::Bounded);
        assert_eq!(effective_scroll_mode(4, ScrollMode::Loop), ScrollMode::Loop);
        assert_eq!(step_index(0, -1, 6, ScrollMode::Loop), 5);
        assert_eq!(step_index(5, 1, 6, ScrollMode::Loop), 0);
        assert_eq!(step_index(0, -1, 6, ScrollMode::Bounded), 0);
        assert_eq!(step_index(5, 1, 6, ScrollMode::Bounded), 5);
        assert!((signed_offset(5, 0.0, 6, ScrollMode::Loop) - (-1.0)).abs() < 1e-6);
    }
}
