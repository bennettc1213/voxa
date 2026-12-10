// Pure hold-to-talk logic, ported from the C# hook + PowerShell loop in index.html (HOLD_PS).

/// Device-dependent modifier flag bit for a mac keycode (NX_DEVICE*KEYMASK).
pub fn mod_bit(kc: u16) -> Option<u64> {
    Some(match kc {
        59 => 0x01,
        62 => 0x2000,
        56 => 0x02,
        60 => 0x04,
        55 => 0x08,
        54 => 0x10,
        58 => 0x20,
        61 => 0x40,
        63 => 0x80_0000,
        _ => return None,
    })
}

pub enum Ev {
    Down,
    Up,
    Flags,
}

#[derive(Default)]
pub struct Keys {
    pub keys: Vec<u16>,
    down: Vec<u16>,
    swallowed: Vec<u16>,
}

impl Keys {
    /// Feeds one key event; returns true when the event must be swallowed.
    pub fn event(&mut self, ev: Ev, kc: u16, flags: u64) -> bool {
        // Modifier state always comes from the event flags, so a missed modifier event self-corrects.
        for k in self.keys.clone() {
            if let Some(b) = mod_bit(k) {
                self.set(k, flags & b != 0);
            }
        }
        if !self.keys.contains(&kc) || mod_bit(kc).is_some() {
            return false;
        }
        match ev {
            Ev::Down => {
                self.set(kc, true);
                let others = self.keys.iter().all(|&k| k == kc || self.down.contains(&k));
                if others && !self.swallowed.contains(&kc) {
                    self.swallowed.push(kc);
                }
                others
            }
            Ev::Up => {
                self.set(kc, false);
                let was = self.swallowed.contains(&kc);
                self.swallowed.retain(|&k| k != kc);
                was
            }
            Ev::Flags => false,
        }
    }
    fn set(&mut self, k: u16, on: bool) {
        self.down.retain(|&d| d != k);
        if on {
            self.down.push(k);
        }
    }
    pub fn active(&self) -> bool {
        !self.keys.is_empty() && self.keys.iter().all(|k| self.down.contains(k))
    }
    pub fn reset(&mut self) {
        self.down.clear();
        self.swallowed.clear();
    }
}

#[derive(Debug, PartialEq)]
pub enum Act {
    Start,
    Stop,
}

#[derive(Default)]
pub struct Machine {
    pub lock: bool,
    on: bool,
    locked: bool,
    stop_next: bool,
    prev: bool,
    t0: u64,
    last_tap: Option<u64>,
}

impl Machine {
    /// Call on every key change and periodically; `now` in ms.
    pub fn update(&mut self, a: bool, now: u64) -> Option<Act> {
        let mut act = None;
        if a && !self.prev {
            if self.locked {
                self.stop_next = true;
            } else {
                self.on = true;
                self.t0 = now;
                act = Some(Act::Start);
            }
        } else if !a && self.prev {
            if self.locked {
                if self.stop_next {
                    act = self.fin();
                }
            } else if self.on {
                let held = now.saturating_sub(self.t0);
                if self.lock && held < 300 && self.last_tap.is_some_and(|t| now - t < 700) {
                    self.locked = true;
                    self.last_tap = None;
                } else {
                    if held < 300 {
                        self.last_tap = Some(now);
                    }
                    act = self.fin();
                }
            }
        }
        if self.locked && !self.stop_next && now.saturating_sub(self.t0) > 600_000 {
            act = self.fin();
        }
        self.prev = a;
        act
    }
    /// Drops any hold/lock in progress; keeps the lock setting and the last key state.
    pub fn reset(&mut self) {
        *self = Machine { lock: self.lock, prev: self.prev, ..Default::default() };
    }
    fn fin(&mut self) -> Option<Act> {
        self.on = false;
        self.locked = false;
        self.stop_next = false;
        Some(Act::Stop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut Machine, steps: &[(bool, u64)]) -> Vec<(u64, Act)> {
        steps.iter().filter_map(|&(a, t)| m.update(a, t).map(|x| (t, x))).collect()
    }

    #[test]
    fn hold_and_release() {
        let mut m = Machine { lock: true, ..Default::default() };
        assert_eq!(run(&mut m, &[(true, 1000), (true, 1500), (false, 3000)]), vec![(1000, Act::Start), (3000, Act::Stop)]);
    }

    #[test]
    fn double_tap_locks_then_press_release_stops() {
        let mut m = Machine { lock: true, ..Default::default() };
        let r = run(&mut m, &[(true, 1000), (false, 1100), (true, 1300), (false, 1400), (false, 5000), (true, 9000), (false, 9100)]);
        assert_eq!(r, vec![(1000, Act::Start), (1100, Act::Stop), (1300, Act::Start), (9100, Act::Stop)]);
    }

    #[test]
    fn slow_second_tap_does_not_lock() {
        let mut m = Machine { lock: true, ..Default::default() };
        let r = run(&mut m, &[(true, 1000), (false, 1100), (true, 1900), (false, 2000)]);
        assert_eq!(r, vec![(1000, Act::Start), (1100, Act::Stop), (1900, Act::Start), (2000, Act::Stop)]);
    }

    #[test]
    fn long_hold_does_not_arm_tap() {
        let mut m = Machine { lock: true, ..Default::default() };
        let r = run(&mut m, &[(true, 1000), (false, 1400), (true, 1500), (false, 1600)]);
        assert_eq!(r, vec![(1000, Act::Start), (1400, Act::Stop), (1500, Act::Start), (1600, Act::Stop)]);
    }

    #[test]
    fn lock_disabled() {
        let mut m = Machine { lock: false, ..Default::default() };
        let r = run(&mut m, &[(true, 1000), (false, 1100), (true, 1300), (false, 1400)]);
        assert_eq!(r, vec![(1000, Act::Start), (1100, Act::Stop), (1300, Act::Start), (1400, Act::Stop)]);
    }

    #[test]
    fn locked_auto_stops_after_ten_minutes() {
        let mut m = Machine { lock: true, ..Default::default() };
        let r = run(&mut m, &[(true, 1000), (false, 1100), (true, 1300), (false, 1400), (false, 601_300), (false, 601_301)]);
        assert_eq!(r, vec![(1000, Act::Start), (1100, Act::Stop), (1300, Act::Start), (601_301, Act::Stop)]);
        // Back to normal hold afterwards.
        assert_eq!(run(&mut m, &[(true, 700_000), (false, 702_000)]), vec![(700_000, Act::Start), (702_000, Act::Stop)]);
    }

    #[test]
    fn reset_while_locked_returns_to_plain_hold() {
        let mut m = Machine { lock: true, ..Default::default() };
        assert_eq!(run(&mut m, &[(true, 1000), (false, 1100), (true, 1300), (false, 1400)]), vec![(1000, Act::Start), (1100, Act::Stop), (1300, Act::Start)]);
        m.reset();
        assert!(m.lock);
        // No auto-stop for the discarded lock, and the next press starts a fresh hold.
        assert_eq!(run(&mut m, &[(false, 700_000), (true, 700_100), (false, 702_000)]), vec![(700_100, Act::Start), (702_000, Act::Stop)]);
    }

    #[test]
    fn reset_while_key_held_does_not_restart() {
        let mut m = Machine { lock: true, ..Default::default() };
        assert_eq!(m.update(true, 1000), Some(Act::Start));
        m.reset(); // e.g. the mic failed to open
        assert_eq!(run(&mut m, &[(true, 1033), (true, 1066), (false, 2000)]), vec![]);
        assert_eq!(run(&mut m, &[(true, 3000), (false, 4000)]), vec![(3000, Act::Start), (4000, Act::Stop)]);
    }

    const LCTRL: u16 = 59;
    const LOPT: u16 = 58;
    const SPACE: u16 = 49;

    #[test]
    fn mod_bits() {
        assert_eq!(mod_bit(59), Some(0x01));
        assert_eq!(mod_bit(62), Some(0x2000));
        assert_eq!(mod_bit(56), Some(0x02));
        assert_eq!(mod_bit(60), Some(0x04));
        assert_eq!(mod_bit(55), Some(0x08));
        assert_eq!(mod_bit(54), Some(0x10));
        assert_eq!(mod_bit(58), Some(0x20));
        assert_eq!(mod_bit(61), Some(0x40));
        assert_eq!(mod_bit(63), Some(0x80_0000));
        assert_eq!(mod_bit(0), None); // keycode 0 is 'A'
    }

    #[test]
    fn modifier_only_combo() {
        let mut k = Keys { keys: vec![LCTRL, LOPT], ..Default::default() };
        assert!(!k.event(Ev::Flags, LCTRL, 0x01));
        assert!(!k.active());
        assert!(!k.event(Ev::Flags, LOPT, 0x21));
        assert!(k.active());
        // Right Option instead of left does not count.
        k.event(Ev::Flags, LOPT, 0x01);
        k.event(Ev::Flags, 61, 0x41);
        assert!(!k.active());
    }

    #[test]
    fn normal_key_swallowed_only_with_combo() {
        let mut k = Keys { keys: vec![LCTRL, SPACE], ..Default::default() };
        // Space alone types normally.
        assert!(!k.event(Ev::Down, SPACE, 0));
        assert!(!k.active());
        assert!(!k.event(Ev::Up, SPACE, 0));
        // Ctrl down, then Space: swallowed, autorepeat swallowed, keyUp swallowed.
        k.event(Ev::Flags, LCTRL, 0x01);
        assert!(k.event(Ev::Down, SPACE, 0x01));
        assert!(k.active());
        assert!(k.event(Ev::Down, SPACE, 0x01));
        assert!(k.event(Ev::Up, SPACE, 0x01));
        assert!(!k.active());
        // Unrelated keys pass.
        assert!(!k.event(Ev::Down, 0, 0x01));
    }

    #[test]
    fn modifier_state_follows_flags_and_reset() {
        let mut k = Keys { keys: vec![LCTRL, SPACE], ..Default::default() };
        k.event(Ev::Flags, LCTRL, 0x01);
        k.event(Ev::Down, SPACE, 0x01);
        assert!(k.active());
        // A missed Ctrl-up is corrected by the flags on the next event.
        k.event(Ev::Down, 0, 0);
        assert!(!k.active());
        k.reset();
        assert!(!k.event(Ev::Up, SPACE, 0));
        let empty = Keys::default();
        assert!(!empty.active());
    }
}
