//! Raccourcis clavier : conversion d'un événement iced en texte (`Ctrl+Shift+T`), comparé aux
//! raccourcis de about:settings.

use iced::keyboard::{Key, Modifiers, key::Named};

/// Nom d'une touche, tel qu'il s'écrit dans un raccourci.
pub fn key_name(key: &Key) -> Option<String> {
    let name = match key.as_ref() {
        Key::Character(c) => match c {
            "," => "Comma".to_owned(),
            "." => "Period".to_owned(),
            "+" => "Plus".to_owned(),
            "-" => "Minus".to_owned(),
            c => c.to_uppercase(),
        },
        Key::Named(named) => match named {
            Named::ArrowLeft => "Left",
            Named::ArrowRight => "Right",
            Named::ArrowUp => "Up",
            Named::ArrowDown => "Down",
            Named::Tab => "Tab",
            Named::Enter => "Enter",
            Named::Escape => "Escape",
            Named::Space => "Space",
            Named::Backspace => "Backspace",
            Named::Delete => "Delete",
            Named::Home => "Home",
            Named::End => "End",
            Named::PageUp => "PageUp",
            Named::PageDown => "PageDown",
            Named::F1 => "F1",
            Named::F2 => "F2",
            Named::F3 => "F3",
            Named::F4 => "F4",
            Named::F5 => "F5",
            Named::F6 => "F6",
            Named::F7 => "F7",
            Named::F8 => "F8",
            Named::F9 => "F9",
            Named::F10 => "F10",
            Named::F11 => "F11",
            Named::F12 => "F12",
            _ => return None,
        }
        .to_owned(),
        Key::Unidentified => return None,
    };
    Some(name)
}

/// `Ctrl+Shift+T`, ou `None` pour une touche de modification seule.
pub fn chord(key: &Key, modifiers: Modifiers) -> Option<String> {
    let name = key_name(key)?;
    let mut parts = Vec::new();
    if modifiers.control() {
        parts.push("Ctrl");
    }
    if modifiers.alt() {
        parts.push("Alt");
    }
    if modifiers.shift() {
        parts.push("Shift");
    }
    if modifiers.logo() {
        parts.push("Super");
    }
    parts.push(&name);
    Some(parts.join("+"))
}

/// Affichage d'un raccourci dans about:settings : `Ctrl Maj T`.
pub fn display(chord: &str) -> Vec<String> {
    chord
        .split('+')
        .map(|p| match p {
            "Shift" => "Maj".to_owned(),
            "Comma" => ",".to_owned(),
            "Left" => "←".to_owned(),
            "Right" => "→".to_owned(),
            other => other.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_chords() {
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(chord(&Key::Character("t".into()), ctrl_shift).as_deref(), Some("Ctrl+Shift+T"));
        assert_eq!(chord(&Key::Named(Named::ArrowLeft), Modifiers::ALT).as_deref(), Some("Alt+Left"));
        assert_eq!(chord(&Key::Character(",".into()), Modifiers::CTRL).as_deref(), Some("Ctrl+Comma"));
        assert_eq!(chord(&Key::Named(Named::Shift), Modifiers::SHIFT), None);
        assert_eq!(display("Ctrl+Shift+T"), ["Ctrl", "Maj", "T"]);
    }
}
