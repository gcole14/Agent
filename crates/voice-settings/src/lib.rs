use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub profile: usize,
    pub name: String,
    pub primary_shortcut: String,
    pub alternate_shortcut: String,
    pub toggle: bool,
    pub output: Option<String>,
    pub thinking: Provider,
    pub decision: Provider,
    #[serde(rename = "shortcut", skip_serializing)]
    legacy_shortcut: Option<usize>,
}

pub const DEEPSEEK_ENDPOINT: &str = "https://api.deepseek.com/chat/completions";
pub const JEV_ENDPOINT: &str = "https://api.typesafe.ai/v1/systemone";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Provider {
    pub endpoint: String,
    pub model: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            profile: 0,
            name: String::new(),
            primary_shortcut: String::new(),
            alternate_shortcut: String::new(),
            toggle: false,
            output: None,
            thinking: Provider {
                endpoint: DEEPSEEK_ENDPOINT.into(),
                model: "deepseek-flash".into(),
            },
            decision: Provider {
                endpoint: JEV_ENDPOINT.into(),
                model: "jev-latest".into(),
            },
            legacy_shortcut: None,
        }
    }
}

impl Preferences {
    pub fn normalize(&mut self) {
        self.name = clean_name(&self.name);
        let legacy = ["Ctrl+Space", "F8", "F9", "F10"];
        let primary = self
            .primary_shortcut
            .parse::<Binding>()
            .unwrap_or_else(|_| {
                legacy[self
                    .legacy_shortcut
                    .filter(|&index| index < legacy.len())
                    .unwrap_or(0)]
                .parse()
                .expect("valid legacy shortcut")
            });
        let alternate = self
            .alternate_shortcut
            .parse::<Binding>()
            .ok()
            .filter(|binding| *binding != primary)
            .unwrap_or_else(|| {
                if primary.to_string() == "F8" {
                    "Ctrl+Space"
                } else {
                    "F8"
                }
                .parse()
                .expect("valid alternate shortcut")
            });
        self.primary_shortcut = primary.to_string();
        self.alternate_shortcut = alternate.to_string();
        self.legacy_shortcut = None;
    }
}

pub fn clean_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Space,
    Function(u8),
    Character(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub modifiers: Modifiers,
    pub key: Key,
}

impl FromStr for Binding {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        const INVALID: &str = "Use F1-F24 or a shortcut like Ctrl+Shift+R or Alt+Space.";
        let mut parts = text.split('+').map(str::trim);
        let raw_key = parts.next_back().unwrap_or_default().to_ascii_uppercase();
        let mut modifiers = Modifiers::default();
        for part in parts {
            let flag = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut modifiers.ctrl,
                "alt" => &mut modifiers.alt,
                "shift" => &mut modifiers.shift,
                _ => return Err(INVALID),
            };
            if *flag {
                return Err(INVALID);
            }
            *flag = true;
        }

        let key = match raw_key.as_str() {
            "SPACE" => Key::Space,
            _ if raw_key.len() == 1 && raw_key.as_bytes()[0].is_ascii_alphanumeric() => {
                Key::Character(char::from(raw_key.as_bytes()[0]))
            }
            _ => Key::Function(
                raw_key
                    .strip_prefix('F')
                    .and_then(|n| n.parse().ok())
                    .filter(|n| (1..=24).contains(n))
                    .ok_or(INVALID)?,
            ),
        };
        match key {
            Key::Function(2 | 11) => return Err("F2 and F11 are reserved by Studio."),
            Key::Function(4) if modifiers.alt => return Err("Alt+F4 is reserved by Windows."),
            Key::Space | Key::Character(_) if !modifiers.ctrl && !modifiers.alt => {
                return Err("Add Ctrl or Alt so the shortcut leaves ordinary typing available.");
            }
            _ => {}
        }
        Ok(Self { modifiers, key })
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (enabled, modifier) in [
            (self.modifiers.ctrl, "Ctrl+"),
            (self.modifiers.alt, "Alt+"),
            (self.modifiers.shift, "Shift+"),
        ] {
            if enabled {
                f.write_str(modifier)?;
            }
        }
        match self.key {
            Key::Space => f.write_str("Space"),
            Key::Function(n) => write!(f, "F{n}"),
            Key::Character(c) => write!(f, "{c}"),
        }
    }
}
