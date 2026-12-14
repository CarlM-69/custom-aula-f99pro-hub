use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::lighting::{DEFAULT_LEAGUE_BINDINGS, KeyboardKey, LeagueBindings};

const BIND_EVENTS: [&str; 7] = [
    "evtCastSpell1",
    "evtCastSpell2",
    "evtCastSpell3",
    "evtCastSpell4",
    "evtCastAvatarSpell1",
    "evtCastAvatarSpell2",
    "evtUseVisionItem",
];

pub struct BindingReader {
    config: Option<PathBuf>,
    current: LeagueBindings,
    next_read: Instant,
}

impl BindingReader {
    pub fn new() -> Self {
        Self {
            config: locate_config(),
            current: DEFAULT_LEAGUE_BINDINGS,
            next_read: Instant::now(),
        }
    }

    pub fn poll(&mut self) -> LeagueBindings {
        if Instant::now() >= self.next_read {
            self.next_read = Instant::now() + Duration::from_secs(3);
            if let Some(path) = self.config.as_deref().and_then(read_bindings) {
                self.current = path;
            }
        }
        self.current
    }
}

pub(crate) fn locate_config() -> Option<PathBuf> {
    let product_data = PathBuf::from(std::env::var_os("PROGRAMDATA")?).join("Riot Games");
    let registration = fs::read(product_data.join("RiotClientInstalls.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<RiotInstalls>(&bytes).ok());
    if let Some(registration) = registration {
        for install in registration.associated_client.keys() {
            let game = Path::new(install);
            if game
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("League of Legends"))
            {
                let config = game.join("Config");
                if config.is_dir() {
                    return Some(config);
                }
            }
        }
    }

    let config = PathBuf::from(r"C:\Riot Games\League of Legends\Config");
    config.is_dir().then_some(config)
}

fn read_bindings(config: &Path) -> Option<LeagueBindings> {
    let mut bindings = DEFAULT_LEAGUE_BINDINGS;
    let persisted = config.join("PersistedSettings.json");
    if persisted.exists() {
        let bytes = fs::read(persisted).ok()?;
        let saved = serde_json::from_slice::<PersistedSettings>(&bytes).ok()?;
        for file in saved
            .files
            .iter()
            .filter(|file| file.name.eq_ignore_ascii_case("Input.ini"))
        {
            for section in file
                .sections
                .iter()
                .filter(|section| section.name.eq_ignore_ascii_case("GameEvents"))
            {
                for binding in &section.settings {
                    apply_binding(&mut bindings, &binding.name, &binding.value);
                }
            }
        }
    }

    if let Ok(ini) = fs::read_to_string(config.join("input.ini")) {
        let mut game_events = false;
        for line in ini.lines().map(str::trim) {
            if line.starts_with('[') {
                game_events = line.eq_ignore_ascii_case("[GameEvents]");
            } else if game_events && let Some((event, value)) = line.split_once('=') {
                apply_binding(&mut bindings, event.trim(), value.trim());
            }
        }
    }
    Some(bindings)
}

fn apply_binding(bindings: &mut LeagueBindings, event: &str, value: &str) {
    let Some(index) = BIND_EVENTS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(event))
    else {
        return;
    };

    // Alternate bindings are comma-delimited. Modifier combos illuminate their main key.
    bindings[index] = value.split("],").find_map(|binding| {
        let binding = binding.trim().rsplit("]+[").next()?.trim();
        let binding = binding.strip_prefix('[').unwrap_or(binding);
        let binding = binding.strip_suffix(']').unwrap_or(binding).trim();
        KeyboardKey::named(binding).or_else(|| {
            let (_, key) = binding.rsplit_once('+')?;
            KeyboardKey::named(key.trim())
        })
    });
}

#[derive(Deserialize)]
struct RiotInstalls {
    associated_client: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
struct PersistedSettings {
    files: Vec<SettingsFile>,
}

#[derive(Deserialize)]
struct SettingsFile {
    name: String,
    sections: Vec<SettingsSection>,
}

#[derive(Deserialize)]
struct SettingsSection {
    name: String,
    settings: Vec<Binding>,
}

#[derive(Deserialize)]
struct Binding {
    name: String,
    #[serde(default)]
    value: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_vision_binding_and_skips_mouse_only_binds() {
        let mut bindings = DEFAULT_LEAGUE_BINDINGS;
        apply_binding(&mut bindings, "evtUseItem7", "[b]");
        assert_eq!(bindings[6], KeyboardKey::named("4"));
        apply_binding(&mut bindings, "evtUseVisionItem", "[Button 4],[Shift]+[v]");
        assert_eq!(bindings[6], KeyboardKey::named("V"));
        apply_binding(&mut bindings, "evtUseVisionItem", "[Button 4]");
        assert_eq!(bindings[6], None);
        apply_binding(&mut bindings, "evtCastAvatarSpell2", "[Num 5]");
        assert_eq!(bindings[5], KeyboardKey::named("Num 5"));
    }
}
