//! A WiFi network, as someone types it in the setup page.

use core::fmt;
use core::str;

/// Text of at most `N` bytes, without a heap.
#[derive(Clone, PartialEq, Eq)]
struct Text<const N: usize> {
    bytes: [u8; N],
    length: usize,
}

impl<const N: usize> Text<N> {
    const EMPTY: Self = Self {
        bytes: [0; N],
        length: 0,
    };

    fn new(text: &str) -> Option<Self> {
        let mut new = Self::EMPTY;
        text.bytes().try_for_each(|byte| new.push(byte))?;
        Some(new)
    }

    fn push(&mut self, byte: u8) -> Option<()> {
        *self.bytes.get_mut(self.length)? = byte;
        self.length = self.length.checked_add(1)?;
        Some(())
    }

    /// Reads a value of a web form, where a space is `+` and special bytes are `%` and two digits.
    fn from_form(value: &str) -> Option<Self> {
        let digit = |byte: Option<u8>| {
            let digit = char::from(byte?).to_digit(16)?;
            u8::try_from(digit).ok()
        };
        let mut new = Self::EMPTY;
        let mut bytes = value.bytes();
        while let Some(byte) = bytes.next() {
            new.push(match byte {
                b'+' => b' ',
                b'%' => digit(bytes.next())? << 4 | digit(bytes.next())?,
                other => other,
            })?;
        }
        str::from_utf8(new.bytes.get(..new.length)?).ok()?;
        Some(new)
    }

    fn as_str(&self) -> &str {
        // The constructors only let UTF-8 in.
        let bytes = self.bytes.get(..self.length).unwrap_or_default();
        str::from_utf8(bytes).unwrap_or_default()
    }
}

/// A WiFi network and its password.
#[derive(Clone, PartialEq, Eq)]
pub struct Network {
    name: Text<32>,
    password: Text<63>,
}

/// Why a network is not valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidNetwork {
    /// The name must have 1 to 32 bytes.
    Name,
    /// The password must have 8 to 63 bytes, or none in an open network.
    Password,
}

impl Network {
    /// Checks a name and a password. An open network has an empty one.
    ///
    /// # Errors
    ///
    /// If WiFi does not allow one of them.
    pub fn new(name: &str, password: &str) -> Result<Self, InvalidNetwork> {
        Self::check(Text::new(name), Text::new(password))
    }

    /// Reads the fields `name` and `password` of a web form.
    ///
    /// # Errors
    ///
    /// If one is missing, or WiFi does not allow it.
    pub fn from_form(form: &str) -> Result<Self, InvalidNetwork> {
        let field = |name| {
            form.split('&')
                .filter_map(|pair| pair.split_once('='))
                .find_map(|(key, value)| (key == name).then_some(value))
        };
        Self::check(
            field("name").and_then(Text::from_form),
            field("password").and_then(Text::from_form),
        )
    }

    fn check(name: Option<Text<32>>, password: Option<Text<63>>) -> Result<Self, InvalidNetwork> {
        let name = name
            .filter(|name| name.length > 0)
            .ok_or(InvalidNetwork::Name)?;
        let password = password
            .filter(|password| password.length == 0 || password.length >= 8)
            .ok_or(InvalidNetwork::Password)?;
        Ok(Self { name, password })
    }

    /// The name, or SSID.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// The password, empty in an open network. Never log it.
    #[must_use]
    pub fn password(&self) -> &str {
        self.password.as_str()
    }
}

/// Without the password, so that it cannot reach a log.
impl fmt::Debug for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Network")
            .field("name", &self.name())
            .finish_non_exhaustive()
    }
}

/// Shows a text as a JSON string. The names of networks come from strangers.
#[derive(Debug, Clone, Copy)]
pub struct JsonText<'a>(pub &'a str);

impl fmt::Display for JsonText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\"")?;
        for char in self.0.chars() {
            match char {
                '"' | '\\' => write!(f, "\\{char}")?,
                char if char.is_control() => write!(f, "\\u{:04x}", u32::from(char))?,
                char => write!(f, "{char}")?,
            }
        }
        f.write_str("\"")
    }
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use super::{InvalidNetwork, JsonText, Network};
    use alloc::format;
    use alloc::string::ToString;

    #[test]
    fn reads_a_form_with_special_characters() {
        let network = Network::from_form("name=Caf%C3%A9+%26+Co&password=a%2Bb%3Dc%25d+e").ok();
        assert_eq!(network, Network::new("Café & Co", "a+b=c%d e").ok());
    }

    #[test]
    fn rejects_what_wifi_does_not_allow() {
        let password = Err(InvalidNetwork::Password);
        let name = Err(InvalidNetwork::Name);
        assert_eq!(Network::new("home", "1234567"), password);
        assert_eq!(Network::new("home", &"1".repeat(64)), password);
        assert_eq!(Network::new("", "12345678"), name);
        assert_eq!(Network::new(&"n".repeat(33), "12345678"), name);
        assert!(Network::new(&"n".repeat(32), &"1".repeat(63)).is_ok());
        assert!(Network::new("open", "").is_ok());
    }

    #[test]
    fn rejects_broken_forms() {
        for form in [
            "",
            "password=12345678",
            "name=&password=",
            "name=%zz&password=",
        ] {
            assert_eq!(
                Network::from_form(form),
                Err(InvalidNetwork::Name),
                "{form}"
            );
        }
        for form in [
            "name=a",
            "name=a&password=1234567%",
            "name=a&password=%ff%ff%ff%ff%ff%ff%ff%ff",
        ] {
            assert_eq!(
                Network::from_form(form),
                Err(InvalidNetwork::Password),
                "{form}"
            );
        }
    }

    #[test]
    fn never_shows_the_password() {
        let network = Network::new("home", "secret-password");
        assert!(network.is_ok());
        assert!(!format!("{network:?}").contains("secret"));
    }

    #[test]
    fn escapes_json() {
        assert_eq!(JsonText("a\"b\\c\nñ").to_string(), r#""a\"b\\c\u000añ""#);
    }
}
