//! Browser key names to the app's keys.

use tudoku::keys::{KeyCode, KeyModifiers};

/// Turns a `KeyboardEvent.key` and its modifiers into the app's key. Anything with alt or meta
/// is left to the browser, and so is any key the app has no use for.
pub fn from_browser(
    key: &str,
    ctrl: bool,
    shift: bool,
    alt: bool,
    meta: bool,
) -> Option<(KeyCode, KeyModifiers)> {
    if alt || meta {
        return None;
    }
    let code = match key {
        "ArrowUp" => KeyCode::Up,
        "ArrowDown" => KeyCode::Down,
        "ArrowLeft" => KeyCode::Left,
        "ArrowRight" => KeyCode::Right,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        "Enter" => KeyCode::Enter,
        "Escape" => KeyCode::Esc,
        "Tab" if shift => KeyCode::BackTab,
        "Tab" => KeyCode::Tab,
        "Backspace" => KeyCode::Backspace,
        "Delete" => KeyCode::Delete,
        _ => match function_key(key) {
            Some(n) => KeyCode::F(n),
            None => {
                let mut chars = key.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => KeyCode::Char(c),
                    _ => return None,
                }
            }
        },
    };
    let mut mods = KeyModifiers::NONE;
    if ctrl {
        mods = mods | KeyModifiers::CONTROL;
    }
    if shift {
        mods = mods | KeyModifiers::SHIFT;
    }
    Some((code, mods))
}

/// `"F1"` to `"F12"` as 1 to 12.
fn function_key(key: &str) -> Option<u8> {
    let digits = key.strip_prefix('F')?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=12).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: KeyModifiers = KeyModifiers::NONE;

    fn plain(key: &str) -> Option<(KeyCode, KeyModifiers)> {
        from_browser(key, false, false, false, false)
    }

    #[test]
    fn browser_keys_become_the_app_s_keys() {
        assert_eq!(plain("a"), Some((KeyCode::Char('a'), NONE)));
        assert_eq!(
            from_browser("N", false, true, false, false),
            Some((KeyCode::Char('N'), KeyModifiers::SHIFT))
        );
        assert_eq!(plain("ArrowLeft"), Some((KeyCode::Left, NONE)));
        assert_eq!(plain("ArrowUp"), Some((KeyCode::Up, NONE)));
        assert_eq!(plain("ArrowDown"), Some((KeyCode::Down, NONE)));
        assert_eq!(plain("ArrowRight"), Some((KeyCode::Right, NONE)));
        assert_eq!(plain("Home"), Some((KeyCode::Home, NONE)));
        assert_eq!(plain("End"), Some((KeyCode::End, NONE)));
        assert_eq!(plain("PageUp"), Some((KeyCode::PageUp, NONE)));
        assert_eq!(plain("PageDown"), Some((KeyCode::PageDown, NONE)));
        assert_eq!(plain("Enter"), Some((KeyCode::Enter, NONE)));
        assert_eq!(plain("Escape"), Some((KeyCode::Esc, NONE)));
        assert_eq!(plain("Tab"), Some((KeyCode::Tab, NONE)));
        assert_eq!(
            from_browser("Tab", false, true, false, false),
            Some((KeyCode::BackTab, KeyModifiers::SHIFT))
        );
        assert_eq!(plain("F1"), Some((KeyCode::F(1), NONE)));
        assert_eq!(plain("F12"), Some((KeyCode::F(12), NONE)));
        assert_eq!(
            from_browser("r", true, false, false, false),
            Some((KeyCode::Char('r'), KeyModifiers::CONTROL))
        );
        assert_eq!(plain("Backspace"), Some((KeyCode::Backspace, NONE)));
        assert_eq!(plain("Delete"), Some((KeyCode::Delete, NONE)));
        assert_eq!(plain(" "), Some((KeyCode::Char(' '), NONE)));
        assert_eq!(plain("é"), Some((KeyCode::Char('é'), NONE)));
    }

    #[test]
    fn browser_keys_with_alt_or_meta_go_to_the_browser() {
        assert_eq!(from_browser("r", false, false, false, true), None);
        assert_eq!(from_browser("ArrowLeft", false, false, true, false), None);
    }

    #[test]
    fn unknown_browser_keys_are_ignored() {
        assert_eq!(plain("Insert"), None);
        assert_eq!(plain("Shift"), None);
        assert_eq!(plain("Unidentified"), None);
        assert_eq!(plain("F13"), None);
        assert_eq!(plain("F0"), None);
        assert_eq!(plain(""), None);
    }
}
