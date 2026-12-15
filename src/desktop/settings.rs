use std::{env, ffi::OsString, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

use crate::lighting::{Palette, Rgb};
use crate::live::{DEFAULT_CYCLE_SPEED, DesktopPalette, MAX_CYCLE_SPEED, MIN_CYCLE_SPEED};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "AULA Hub";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct AudioColors {
    pub bottom: [u8; 3],
    pub top: [u8; 3],
    pub random: bool,
    pub cycle_speed: u16,
}

impl Default for AudioColors {
    fn default() -> Self {
        let Palette(Rgb(r, g, b), Rgb(rr, gg, bb)) = Palette::AUDIO;
        Self {
            bottom: [r, g, b],
            top: [rr, gg, bb],
            random: false,
            cycle_speed: DEFAULT_CYCLE_SPEED,
        }
    }
}

impl AudioColors {
    pub fn palette(self) -> Palette {
        let [r, g, b] = self.bottom;
        let [rr, gg, bb] = self.top;
        Palette(Rgb(r, g, b), Rgb(rr, gg, bb))
    }

    pub fn desktop_palette(self) -> DesktopPalette {
        if self.random {
            DesktopPalette::Random(self.cycle_speed)
        } else {
            DesktopPalette::Fixed(self.palette())
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Appearance {
    #[default]
    Dark,
    Light,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Preferences {
    #[serde(flatten)]
    pub colors: AudioColors,
    pub appearance: Appearance,
}

impl Preferences {
    pub fn load() -> io::Result<Self> {
        let path = settings_path()?;
        match fs::read(path) {
            Ok(bytes) => {
                let mut preferences: Self =
                    serde_json::from_slice(&bytes).map_err(io::Error::other)?;
                preferences.colors.cycle_speed = preferences
                    .colors
                    .cycle_speed
                    .clamp(MIN_CYCLE_SPEED, MAX_CYCLE_SPEED);
                Ok(preferences)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(self) -> io::Result<()> {
        let path = settings_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&self)?)?;
        fs::rename(temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_and_existing_color_settings_round_trip() {
        let mut settings: Preferences =
            serde_json::from_str(r#"{"bottom":[2,15,99],"top":[160,35,70]}"#).unwrap();
        assert_eq!(settings.appearance, Appearance::Dark);
        assert_eq!(settings.colors.bottom, [2, 15, 99]);
        assert!(!settings.colors.random);
        assert_eq!(settings.colors.cycle_speed, DEFAULT_CYCLE_SPEED);
        settings.appearance = Appearance::Light;
        settings.colors.random = true;
        settings.colors.cycle_speed = 175;
        let result: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(result.appearance, Appearance::Light);
        assert_eq!(result.colors, settings.colors);
    }
}

fn settings_path() -> io::Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|appdata| appdata.join("AULA Hub").join("settings.json"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Windows Local AppData is unavailable",
            )
        })
}

pub(super) fn startup_enabled() -> io::Result<bool> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    match user
        .open_subkey(RUN_KEY)
        .and_then(|key| key.get_value::<OsString, _>(RUN_VALUE))
    {
        Ok(command) => Ok(!command.is_empty()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn set_startup(enabled: bool) -> io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let mut command = OsString::from("\"");
        command.push(env::current_exe()?.as_os_str());
        command.push("\" --tray");
        let (key, _) = user.create_subkey(RUN_KEY)?;
        key.set_value(RUN_VALUE, &command)
    } else {
        match user
            .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
            .and_then(|key| key.delete_value(RUN_VALUE))
        {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}
