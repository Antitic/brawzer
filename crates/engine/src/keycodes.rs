//! Codes de touche de Ladybird (`Web::UIEvents::KeyCode`), copiés de
//! `Libraries/LibWebCommon/UIEvents/KeyCode.h`. Le pont les passe tels quels au moteur.

/// Code Ladybird d'une touche, à partir de son nom (noms de `KeyCode.h`).
/// Renvoie `None` pour une touche inconnue, qui n'est alors pas transmise.
pub fn from_name(name: &str) -> Option<u32> {
    let code = match name {
        "Backspace" => 0x08,
        "Tab" => 0x09,
        "Return" => 0x0D,
        "LeftShift" => 0x10,
        "RightShift" => 0xB0,
        "LeftControl" => 0x11,
        "RightControl" => 0xB1,
        "LeftAlt" => 0x12,
        "RightAlt" => 0xB2,
        "AltGr" => 0xE1,
        "PauseBreak" => 0x13,
        "CapsLock" => 0x14,
        "Escape" => 0x1B,
        "Space" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Left" => 0x25,
        "Up" => 0x26,
        "Right" => 0x27,
        "Down" => 0x28,
        "PrintScreen" => 0x2A,
        "Delete" => 0x2E,
        "Insert" => 0x7E,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        "NumLock" => 0x90,
        "ScrollLock" => 0x91,
        "LeftSuper" => 0x92,
        "RightSuper" => 0xAC,
        "Menu" => 0xAB,
        _ => return None,
    };
    Some(code)
}

/// Code Ladybird de la touche qui produit ce caractère (clavier US, comme Ladybird).
pub fn from_char(c: char) -> Option<u32> {
    let code = match c.to_ascii_uppercase() {
        c @ '0'..='9' => 0x30 + (c as u32 - '0' as u32),
        c @ 'A'..='Z' => 0x41 + (c as u32 - 'A' as u32),
        ' ' => 0x20,
        ')' => 0x60,
        '!' => 0x61,
        '@' => 0x62,
        '#' => 0x63,
        '$' => 0x64,
        '%' => 0x65,
        '^' => 0x66,
        '&' => 0x67,
        '*' => 0x68,
        '(' => 0x69,
        '+' => 0x6A,
        '-' => 0x6B,
        '/' => 0x6C,
        ',' => 0x6D,
        '.' => 0x6E,
        ':' => 0x6F,
        '\'' => 0x7D,
        ';' => 0x7F,
        '<' => 0x80,
        '=' => 0x81,
        '>' => 0x82,
        '?' => 0x83,
        '[' => 0x84,
        ']' => 0x85,
        '\\' => 0x86,
        '_' => 0x87,
        '{' => 0x88,
        '}' => 0x89,
        '|' => 0x8A,
        '~' => 0x8B,
        '`' => 0x8C,
        _ => return None,
    };
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_ladybird() {
        assert_eq!(from_char('a'), Some(0x41));
        assert_eq!(from_char('Z'), Some(0x5A));
        assert_eq!(from_char('7'), Some(0x37));
        assert_eq!(from_char('-'), Some(0x6B));
        assert_eq!(from_char('é'), None);
        assert_eq!(from_name("Return"), Some(0x0D));
        assert_eq!(from_name("F9"), Some(0x78));
        assert_eq!(from_name("Nope"), None);
    }
}
