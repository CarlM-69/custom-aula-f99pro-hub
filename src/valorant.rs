use crate::lighting::{GameKeys, GameLighting, Palette};

struct Agent {
    name: &'static str,
    code: &'static str,
    palette: Palette,
}

const fn agent(name: &'static str, code: &'static str, primary: u32, accent: u32) -> Agent {
    Agent {
        name,
        code,
        palette: Palette::hex(primary, accent),
    }
}

const AGENTS: [Agent; 30] = [
    agent("Astra", "Rift", 0x9944F5, 0xE4AC3D),
    agent("Breach", "Breach", 0xF36B25, 0xA7C143),
    agent("Brimstone", "Sarge", 0xE74533, 0xFFA734),
    agent("Chamber", "Deadeye", 0xF6C250, 0x3869D7),
    agent("Clove", "Smonk", 0xEE70C5, 0x8E58F1),
    agent("Cypher", "Gumshoe", 0xE8D9AB, 0x46BCE9),
    agent("Deadlock", "Cable", 0xA9D7E0, 0x5FD8AE),
    agent("Fade", "BountyHunter", 0x675BCA, 0xB62D64),
    agent("Gekko", "AggroBot", 0xA8EE44, 0x8D63F9),
    agent("Harbor", "Mage", 0x27BCAD, 0xE5AA49),
    agent("Hush", "Paprika", 0xC943E2, 0xF13C66),
    agent("Iso", "Sequoia", 0x8C65ED, 0xE83C8A),
    agent("Jett", "Wushu", 0x4BCDE9, 0xCCF4FF),
    agent("KAY/O", "Grenadier", 0x41C2EE, 0x8D64EF),
    agent("Killjoy", "Killjoy", 0xFFD842, 0x9D63EC),
    agent("Miks", "Iris", 0xF27E43, 0x61DCC5),
    agent("Neon", "Sprinter", 0x24C6FF, 0xFCEA51),
    agent("Omen", "Wraith", 0x5443D1, 0x4C96EE),
    agent("Phoenix", "Phoenix", 0xFF681A, 0xFFE059),
    agent("Raze", "Clay", 0xFF8831, 0xA8CD45),
    agent("Reyna", "Vampire", 0xA92BF1, 0xF94CC7),
    agent("Sage", "Thorne", 0x42D8AA, 0xB1FBEA),
    agent("Skye", "Guide", 0x8BCE44, 0xE7AD4F),
    agent("Sova", "Hunter", 0x4B8BEE, 0xB8E5FF),
    agent("Tejo", "Cashew", 0xE1A523, 0x69C8BA),
    agent("Veto", "Pine", 0xC855D9, 0x74DE7D),
    agent("Viper", "Pandemic", 0x71ED2C, 0x21A978),
    agent("Vyse", "Nox", 0x765CE0, 0xE5A550),
    agent("Waylay", "Terra", 0xFFE44F, 0xFF91CB),
    agent("Yoru", "Stealth", 0x3C75FF, 0xFF7835),
];

pub fn lighting(name: &str) -> Option<GameLighting> {
    let agent = AGENTS.iter().find(|agent| {
        agent.name.eq_ignore_ascii_case(name) || agent.code.eq_ignore_ascii_case(name)
    })?;
    Some(GameLighting {
        title: format!("VALORANT · {}", agent.name),
        palette: agent.palette,
        keys: GameKeys::Valorant,
    })
}

#[cfg(any(windows, test))]
fn update_from_log(current: &mut Option<GameLighting>, line: &str) {
    let Some((_, entry)) = line.split_once("]Log") else {
        return;
    };
    if entry.starts_with("TravelManager: Beginning travel to /Game/Maps/Menu/")
        || entry.starts_with("TravelManager: Beginning travel to /Game/Maps/Pregame")
        || entry.starts_with("Exit: Preparing to exit")
    {
        *current = None;
    }

    for event in ["received PlayerState", "Reapplying Bindings"] {
        let Some(character) = entry
            .strip_prefix("ShooterPlayerController: Warning: Shooter Player Controller ")
            .and_then(|entry| entry.strip_prefix(event))
            .and_then(|entry| entry.strip_prefix(". Current character: Default__"))
            .and_then(|entry| entry.trim_end().strip_suffix("_PC_C"))
        else {
            continue;
        };

        // Drone and other alternate viewpoints have no entry in the agent roster.
        if let Some(agent) = lighting(character) {
            *current = Some(agent);
        }
    }
}

#[cfg(windows)]
pub struct LogWatch {
    path: std::path::PathBuf,
    pid: Option<u32>,
    offset: u64,
    pending: Vec<u8>,
    current: Option<GameLighting>,
}

#[cfg(windows)]
impl LogWatch {
    pub fn new() -> Option<Self> {
        let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("VALORANT")
            .join("Saved")
            .join("Logs")
            .join("ShooterGame.log");
        Some(Self {
            path,
            pid: None,
            offset: 0,
            pending: Vec::new(),
            current: None,
        })
    }

    pub fn poll(&mut self, pid: Option<u32>) -> Option<GameLighting> {
        use std::fs::File;
        use std::io::{Read, Seek, SeekFrom};

        const MAX_BACKLOG: u64 = 16 * 1024 * 1024;

        if self.pid != pid {
            self.pid = pid;
            self.offset = 0;
            self.pending.clear();
            self.current = None;
        }
        self.pid?;
        let mut file = File::open(&self.path).ok()?;
        let len = file.metadata().ok()?.len();
        if len < self.offset || len - self.offset > MAX_BACKLOG {
            self.offset = len.saturating_sub(MAX_BACKLOG);
            self.pending.clear();
            self.current = None;
        }

        file.seek(SeekFrom::Start(self.offset)).ok()?;
        let mut chunk = Vec::new();
        let read = file.take(MAX_BACKLOG).read_to_end(&mut chunk).ok()?;
        self.offset += read as u64;
        self.pending.extend_from_slice(&chunk);

        if let Some(end) = self.pending.iter().rposition(|&byte| byte == b'\n') {
            for line in self.pending[..end].split(|&byte| byte == b'\n') {
                if let Ok(line) = std::str::from_utf8(line) {
                    update_from_log(&mut self.current, line);
                }
            }
            self.pending.drain(..=end);
        }
        if self.pending.len() > 8192 {
            self.pending.clear();
        }
        self.current.clone()
    }
}

#[cfg(windows)]
pub fn running_pid() -> Option<u32> {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    // A ToolHelp snapshot exposes process names and IDs without opening the game process.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..std::mem::zeroed()
        };
        let mut result = None;
        let mut present = Process32FirstW(snapshot, &mut entry);
        while present != 0 {
            let end = entry
                .szExeFile
                .iter()
                .position(|&char| char == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if name.eq_ignore_ascii_case("VALORANT-Win64-Shipping.exe") {
                result = Some(entry.th32ProcessID);
                break;
            }
            present = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_is_taken_from_the_local_controller_and_cleared_in_menu() {
        let mut current = None;
        update_from_log(
            &mut current,
            "[000][  0]LogShooterPlayerController: Warning: Shooter Player Controller received PlayerState. Current character: Default__Pine_PC_C",
        );
        assert_eq!(current, lighting("Veto"));

        update_from_log(&mut current, "[000][  1]LogAbilitySystem: Clay_PC_C");
        update_from_log(
            &mut current,
            "[000][  1]LogShooterPlayerController: Warning: Shooter Player Controller Reapplying Bindings. Current character: Default__Drone_PC_C",
        );
        assert_eq!(current, lighting("Veto"));

        update_from_log(
            &mut current,
            "[000][  2]LogTravelManager: Beginning travel to /Game/Maps/Menu/MainMenuV2",
        );
        assert_eq!(current, None);
    }
}
