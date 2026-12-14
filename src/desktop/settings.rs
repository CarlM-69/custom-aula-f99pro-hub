use std::{env, ffi::OsString, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

use crate::lighting::{Palette, Rgb};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "AULA Hub";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct AudioColors {
    pub bottom: [u8; 3],
    pub top: [u8; 3],
}

impl Default for AudioColors {
    fn default() -> Self {
        let Palette(Rgb(r, g, b), Rgb(rr, gg, bb)) = Palette::AUDIO;
        Self {
            bottom: [r, g, b],
            top: [rr, gg, bb],
        }
    }
}

impl AudioColors {
    pub fn palette(self) -> Palette {
        let [r, g, b] = self.bottom;
        let [rr, gg, bb] = self.top;
        Palette(Rgb(r, g, b), Rgb(rr, gg, bb))
    }

    pub fn load() -> io::Result<Self> {
        let path = settings_path()?;
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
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
