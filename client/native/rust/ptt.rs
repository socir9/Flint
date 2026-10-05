//! Focus-scoped PTT. Losing any safety condition always closes the gate.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub key: String,
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}
impl Default for Shortcut {
    fn default() -> Self {
        Self {
            key: "v".into(),
            control: false,
            shift: false,
            alt: false,
            meta: false,
        }
    }
}
impl Shortcut {
    pub fn valid(&self) -> bool {
        (self.key.len() == 1 && self.key.as_bytes()[0].is_ascii_alphanumeric())
            || self.key == "space"
            || self
                .key
                .strip_prefix('f')
                .and_then(|n| n.parse::<u8>().ok())
                .is_some_and(|n| (1..=12).contains(&n) && self.key == format!("f{n}"))
    }
}
#[derive(Default)]
pub struct Gate {
    held: bool,
}
impl Gate {
    pub fn key(
        &mut self,
        shortcut: &Shortcut,
        event: &Shortcut,
        pressed: bool,
        safe: bool,
    ) -> bool {
        self.key_event(shortcut, event, pressed, false, safe)
    }
    pub fn key_event(
        &mut self,
        shortcut: &Shortcut,
        event: &Shortcut,
        pressed: bool,
        repeat: bool,
        safe: bool,
    ) -> bool {
        if !safe || !shortcut.valid() {
            self.release();
            return false;
        }
        if !pressed && event.key.eq_ignore_ascii_case(&shortcut.key) {
            let held = self.held;
            self.release();
            return held;
        }
        if pressed && repeat {
            return self.held && event == shortcut;
        }
        if pressed && event == shortcut {
            self.held = true;
            return true;
        }
        false
    }
    pub fn held(&self) -> bool {
        self.held
    }
    pub fn release(&mut self) {
        self.held = false;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_physical_space_function_keys_and_repeat_after_reset() {
        for key in ["space", "f1", "f12"] {
            assert!(
                Shortcut {
                    key: key.into(),
                    ..Default::default()
                }
                .valid()
            );
        }
        for key in ["f0", "f13", "f01", "Escape"] {
            assert!(
                !Shortcut {
                    key: key.into(),
                    ..Default::default()
                }
                .valid()
            );
        }
        let shortcut = Shortcut::default();
        let mut gate = Gate::default();
        assert!(gate.key_event(&shortcut, &shortcut, true, false, true));
        gate.release();
        assert!(!gate.key_event(&shortcut, &shortcut, true, true, true));
        assert!(!gate.held(), "A held key repeat reopened after focus/reset");
    }
    #[test]
    fn exact_shortcut_press_release_repeats_and_focus_fail_closed() {
        let shortcut = Shortcut::default();
        let mut gate = Gate::default();
        let mut wrong = shortcut.clone();
        wrong.control = true;
        assert!(!gate.key(&shortcut, &wrong, true, true));
        assert!(!gate.held());
        assert!(!gate.key(&shortcut, &shortcut, true, false));
        assert!(gate.key(&shortcut, &shortcut, true, true));
        assert!(gate.held());
        assert!(gate.key(&shortcut, &shortcut, true, true));
        assert!(gate.held());
        // Releasing after a modifier change must still close the held key.
        assert!(gate.key(&shortcut, &wrong, false, true));
        assert!(!gate.held());
        gate.key(&shortcut, &shortcut, true, true);
        gate.release();
        assert!(!gate.held());
        gate.key(&shortcut, &shortcut, true, true);
        gate.key(&shortcut, &wrong, true, false);
        assert!(!gate.held());
        assert!(
            !Shortcut {
                key: "Escape".into(),
                ..shortcut
            }
            .valid()
        );
    }
}
