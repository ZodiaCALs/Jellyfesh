//! Which key presses the app sees before the focused control does
//! (docs/shortcut-keys.md, "Acting on a key").

use jf_core::PressedKey;

/// What has the focus, as far as a key press goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Focus {
    /// The keyboard moved it there; else a click did, or the app.
    pub by_keyboard: bool,
    /// It is in a menu or a dialog, which have keys of their own.
    pub in_menu: bool,
    /// It is on a row of a long list, where GTK takes Space to select the row,
    /// and nothing is selected.
    pub on_a_list_row: bool,
}

impl Focus {
    /// Whether what has the focus does something with Space that the person
    /// asked for: GTK gives the focus to what is clicked too, and after a
    /// click on Shuffle Space is to play and pause.
    fn keeps_space(self) -> bool {
        self.in_menu || (self.by_keyboard && !self.on_a_list_row)
    }
}

/// Whether the app sees a key before the focused control does: with Ctrl, Alt
/// or Super, an F key, an arrow with Shift, and Space where the control does
/// not keep it.
pub fn before_the_control(press: &PressedKey, focus: Focus) -> bool {
    let f_key = press
        .key
        .strip_prefix('F')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    press.ctrl
        || press.alt
        || press.cmd
        || f_key
        || (press.shift && arrow(press))
        || (!press.shift && is_space(press) && !focus.keeps_space())
}

/// Whether a key moves the focus from one control to the next.
pub fn moves_the_focus(press: &PressedKey) -> bool {
    let plain = !press.ctrl && !press.alt && !press.cmd;
    plain && (press.key == "Tab" || (!press.shift && arrow(press)))
}

/// Whether a key presses the focused button: held down, it does it once.
pub fn presses_a_button(press: &PressedKey) -> bool {
    is_space(press) || matches!(press.key.as_str(), "Enter" | "Return")
}

fn arrow(press: &PressedKey) -> bool {
    matches!(press.key.as_str(), "Left" | "Right" | "Up" | "Down")
}

fn is_space(press: &PressedKey) -> bool {
    matches!(press.key.as_str(), " " | "Space")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: &str) -> PressedKey {
        PressedKey {
            key: key.into(),
            ..PressedKey::default()
        }
    }

    fn shift(key: &str) -> PressedKey {
        PressedKey {
            key: key.into(),
            shift: true,
            ..PressedKey::default()
        }
    }

    fn ctrl(key: &str) -> PressedKey {
        PressedKey {
            key: key.into(),
            ctrl: true,
            ..PressedKey::default()
        }
    }

    const CLICKED: Focus = Focus {
        by_keyboard: false,
        in_menu: false,
        on_a_list_row: false,
    };
    const TABBED: Focus = Focus {
        by_keyboard: true,
        ..CLICKED
    };

    #[test]
    fn the_app_sees_its_own_keys_first() {
        for press in [
            ctrl("k"),
            ctrl("Right"),
            ctrl(" "),
            key("F5"),
            key("F12"),
            shift("Left"),
        ] {
            for focus in [CLICKED, TABBED] {
                assert!(before_the_control(&press, focus), "{press:?}");
            }
        }
        // What a control may want: a letter, F itself, an arrow, Escape, Enter.
        for press in [
            key("f"),
            key("F"),
            key("Left"),
            key("Escape"),
            key("Enter"),
            shift("k"),
            shift(" "),
        ] {
            for focus in [CLICKED, TABBED] {
                assert!(!before_the_control(&press, focus), "{press:?}");
            }
        }
    }

    #[test]
    fn space_is_the_buttons_only_when_the_keyboard_went_there() {
        for space in [key(" "), key("Space")] {
            assert!(before_the_control(&space, CLICKED));
            assert!(!before_the_control(&space, TABBED));
            // The item of a menu the pointer opened, and a dialog's button.
            let menu = Focus {
                in_menu: true,
                ..CLICKED
            };
            assert!(!before_the_control(&space, menu));
            // The arrows went to a row of the songs: Enter plays it.
            let row = Focus {
                on_a_list_row: true,
                ..TABBED
            };
            assert!(before_the_control(&space, row));
            assert!(!before_the_control(&key("Enter"), row));
        }
    }

    #[test]
    fn tab_and_the_arrows_move_the_focus() {
        for press in [
            key("Tab"),
            shift("Tab"),
            key("Up"),
            key("Down"),
            key("Left"),
            key("Right"),
        ] {
            assert!(moves_the_focus(&press), "{press:?}");
        }
        // Skip Forward and the volume leave it where it is, and so does typing.
        for press in [
            shift("Right"),
            ctrl("Up"),
            ctrl("Tab"),
            key(" "),
            key("s"),
            key("Enter"),
        ] {
            assert!(!moves_the_focus(&press), "{press:?}");
        }
    }

    #[test]
    fn a_held_space_presses_once() {
        for press in [key(" "), key("Space"), key("Enter"), key("Return")] {
            assert!(presses_a_button(&press));
        }
        assert!(!presses_a_button(&key("Down")));
    }
}
