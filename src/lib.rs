pub mod keyboard;
pub mod lighting;
pub mod preview;
pub mod valorant;

#[cfg(windows)]
mod audio;
#[cfg(windows)]
pub mod desktop;
#[cfg(windows)]
mod league;
#[cfg(windows)]
mod league_bindings;
#[cfg(windows)]
mod league_hud;
#[cfg(windows)]
mod league_lobby;
#[cfg(windows)]
mod league_palette;
#[cfg(windows)]
mod live;
#[cfg(any(windows, test))]
mod lobby;
#[cfg(windows)]
mod windows_instance;

#[derive(Default)]
pub struct RunOptions {
    pub preview: bool,
    pub agent: Option<lighting::GameLighting>,
    pub duration: Option<std::time::Duration>,
    pub cooldown_brightness: Option<u8>,
}

impl RunOptions {
    pub fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(windows)]
        return live::run(self);

        #[cfg(not(windows))]
        {
            let _ = self;
            Err("Live lighting uses Windows audio and game integration. Use demo to preview it here.".into())
        }
    }
}
