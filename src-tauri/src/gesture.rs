#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Toggle,
    Start,
    Stop,
    Cancel,
}

#[derive(Default)]
pub struct Gesture {
    pressed: Option<u64>,
    tap: Option<u64>,
    blocked: bool,
    holding: bool,
    escaped: bool,
}

impl Gesture {
    pub fn observe(
        &mut self,
        now: u64,
        down: bool,
        other: bool,
        escape: bool,
        hold: bool,
    ) -> Option<Action> {
        if escape {
            let first = !self.escaped;
            *self = Self {
                escaped: true,
                blocked: down,
                ..Self::default()
            };
            return first.then_some(Action::Cancel);
        }
        self.escaped = false;
        if self.holding {
            if down {
                return None;
            }
            self.holding = false;
            self.pressed = None;
            return Some(Action::Stop);
        }
        if other || self.blocked {
            self.pressed = None;
            self.tap = None;
            self.blocked = down;
            return None;
        }
        if down {
            let start = *self.pressed.get_or_insert(now);
            if hold && now - start >= 400 {
                self.holding = true;
                self.tap = None;
                return Some(Action::Start);
            }
            return None;
        }
        // The key is released: a short press is a tap, a long one is not.
        if let Some(start) = self.pressed.take() {
            if now - start <= 300 {
                if self.tap.take().is_some_and(|last| now - last <= 450) {
                    // A second quick tap belongs to the same press group: one
                    // toggle, so double-tap habits keep working exactly once.
                    return Some(Action::Toggle);
                }
                self.tap = Some(now);
            } else {
                // A long press without hold mode is not a tap.
                self.tap = None;
            }
        }
        // A single tap toggles after the pairing window; a following quick
        // tap completes the pair earlier instead of toggling twice.
        if let Some(last) = self.tap {
            if now - last > 450 {
                self.tap = None;
                return Some(Action::Toggle);
            }
        }
        None
    }
}
