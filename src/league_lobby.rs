use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, de::DeserializeOwned};

use crate::league::{self, League};
use crate::league_bindings::locate_config;
use crate::league_palette;
use crate::lighting::Palette;
use crate::lobby::{LobbyLighting, READY_TIME, ReadyResponse, Timer};

const GAMEFLOW: &str = "/lol-gameflow/v1/gameflow-phase";
const READY_CHECK: &str = "/lol-matchmaking/v1/ready-check";
const CHAMP_SELECT: &str = "/lol-champ-select/v1/session";
const CHAMPIONS: &str = "/lol-game-data/assets/v1/champion-summary.json";
const POLL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Default)]
pub struct Lobby {
    lighting: Mutex<Option<LobbyLighting>>,
    request: Mutex<Option<(u32, String)>>,
    palette: Mutex<Option<(u32, Palette)>>,
}

impl Lobby {
    pub fn snapshot(&self) -> Option<(LobbyLighting, Option<(u32, Palette)>)> {
        let lighting = (*self.lighting.lock().unwrap())?;
        let palette = match lighting {
            LobbyLighting::Select {
                champion: Some(id), ..
            } => league_palette::by_id(id)
                .map(|palette| (id, palette))
                .or_else(|| {
                    self.palette
                        .lock()
                        .unwrap()
                        .filter(|(champion, _)| *champion == id)
                }),
            _ => None,
        };
        Some((lighting, palette))
    }

    pub fn follow(&self, stop: &AtomicBool) {
        let Ok(agent) = league::local_agent() else {
            return;
        };
        let mut lockfile = None;
        let mut next_lockfile_scan = Instant::now();
        let mut connection = None;
        let mut champions = HashMap::new();
        let mut next_catalog = Instant::now();
        let mut last_phase = Instant::now();
        let mut lighting = None;
        let mut draft_clock = None;

        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            if lockfile.is_none() && now >= next_lockfile_scan {
                lockfile = lockfile_path();
                next_lockfile_scan = now + Duration::from_secs(2);
            }
            let session = lockfile
                .as_ref()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|lock| Connection::from_lockfile(&lock));
            if session != connection {
                connection = session;
                lighting = None;
                draft_clock = None;
            }

            if let Some(client) = &connection {
                if let Ok(phase) = client.get::<String>(&agent, GAMEFLOW) {
                    last_phase = now;
                    if phase != "ChampSelect" {
                        draft_clock = None;
                    }
                    lighting = match phase.as_str() {
                        "ReadyCheck" => client
                            .get::<ReadyCheck>(&agent, READY_CHECK)
                            .ok()
                            .map(|check| check.lighting(Instant::now(), lighting))
                            .or_else(|| match lighting {
                                Some(LobbyLighting::Ready { .. }) => lighting,
                                _ => Some(ReadyCheck::default().lighting(now, None)),
                            }),
                        "ChampSelect" => client
                            .get::<ChampSelect>(&agent, CHAMP_SELECT)
                            .ok()
                            .map(|session| {
                                let age = timer_sample_age(
                                    session.timer.internal_now_in_epoch_ms,
                                    SystemTime::now(),
                                );
                                session.lighting(Instant::now(), &mut draft_clock, age)
                            })
                            .or_else(|| match lighting {
                                Some(LobbyLighting::Select { .. }) => lighting,
                                _ => None,
                            }),
                        _ => {
                            let starting_game =
                                matches!(phase.as_str(), "GameStart" | "InProgress");
                            lighting.filter(|frame| frame.finishes_after_draft(now, starting_game))
                        }
                    };
                } else if last_phase.elapsed() >= Duration::from_secs(2) {
                    lighting = None;
                    draft_clock = None;
                }
            }

            *self.lighting.lock().unwrap() = lighting;
            let unknown_champion = match lighting {
                Some(LobbyLighting::Select {
                    champion: Some(id), ..
                }) if league_palette::by_id(id).is_none() => Some(id),
                _ => None,
            };
            if unknown_champion.is_some() && champions.is_empty() && now >= next_catalog {
                if let Some(client) = &connection {
                    next_catalog = now + Duration::from_secs(2);
                    if let Ok(catalog) = client.get::<Vec<Champion>>(&agent, CHAMPIONS) {
                        champions = champion_aliases(catalog);
                    }
                }
            }
            let desired =
                unknown_champion.and_then(|id| champions.get(&id).map(|alias| (id, alias.clone())));
            *self.request.lock().unwrap() = desired;

            thread::sleep(POLL_INTERVAL);
        }
    }

    pub fn resolve_palettes(&self, stop: &AtomicBool) {
        let Ok(mut league) = League::new() else {
            return;
        };
        while !stop.load(Ordering::Relaxed) {
            let request = self.request.lock().unwrap().clone();
            let current = *self.palette.lock().unwrap();
            if let Some((id, alias)) = request {
                if current.is_none_or(|(current_id, _)| current_id != id) {
                    if let Some(palette) = league.try_palette_for(&alias, 0) {
                        if self
                            .request
                            .lock()
                            .unwrap()
                            .as_ref()
                            .is_some_and(|(latest, _)| *latest == id)
                        {
                            *self.palette.lock().unwrap() = Some((id, palette));
                        }
                    }
                }
            }
            thread::sleep(POLL_INTERVAL);
        }
    }
}

fn lockfile_path() -> Option<PathBuf> {
    Some(locate_config()?.parent()?.join("lockfile"))
}

#[derive(PartialEq, Eq)]
struct Connection {
    pid: u32,
    port: u16,
    auth: String,
}

impl Connection {
    fn from_lockfile(lock: &str) -> Option<Self> {
        let mut fields = lock.trim().split(':');
        let name = fields.next()?;
        let pid = fields.next()?.parse().ok()?;
        let port = fields.next()?.parse().ok()?;
        let password = fields.next()?;
        let scheme = fields.next()?;
        if name != "LeagueClient"
            || pid == 0
            || port == 0
            || password.is_empty()
            || scheme != "https"
            || fields.next().is_some()
        {
            return None;
        }
        Some(Self {
            pid,
            port,
            auth: format!("Basic {}", STANDARD.encode(format!("riot:{password}"))),
        })
    }

    fn get<T: DeserializeOwned>(&self, agent: &ureq::Agent, route: &str) -> Result<T, ureq::Error> {
        agent
            .get(format!("https://127.0.0.1:{}{route}", self.port))
            .header("Authorization", &self.auth)
            .call()?
            .into_body()
            .with_config()
            .limit(1024 * 1024)
            .read_json()
    }
}

#[derive(Deserialize)]
struct Champion {
    id: i32,
    alias: String,
}

fn champion_aliases(catalog: Vec<Champion>) -> HashMap<u32, String> {
    catalog
        .into_iter()
        .filter(|champion| champion.id > 0)
        .map(|champion| (champion.id as u32, champion.alias))
        .collect()
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadyCheck {
    #[serde(default)]
    timer: f64,
    #[serde(default)]
    player_response: String,
}

impl ReadyCheck {
    fn lighting(self, now: Instant, previous: Option<LobbyLighting>) -> LobbyLighting {
        // The LCU ready-check timer reports elapsed seconds.
        let elapsed = Duration::from_secs_f64(self.timer.clamp(0.0, READY_TIME.as_secs_f64()));
        let remaining = READY_TIME - elapsed;
        let (previous_timer, previous_response) = match previous {
            Some(LobbyLighting::Ready { timer, response }) => (Some(timer), response),
            _ => (None, ReadyResponse::Pending),
        };
        let timer = match previous_timer {
            // League repeats elapsed values at whole-second resolution. Keep the
            // earlier deadline so a repeated sample cannot relight drained keys.
            Some(timer) if timer.remaining(now) <= remaining => timer,
            _ => Timer::new(now, remaining, READY_TIME),
        };
        let response = match self.player_response.as_str() {
            "Accepted" => ReadyResponse::Accepted,
            "Declined" => ReadyResponse::Declined,
            _ => previous_response,
        };
        LobbyLighting::Ready { timer, response }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChampSelect {
    local_player_cell_id: i32,
    #[serde(default)]
    my_team: Vec<TeamMember>,
    #[serde(default)]
    actions: Vec<Vec<PickAction>>,
    timer: SelectTimer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TeamMember {
    cell_id: i32,
    #[serde(default)]
    champion_id: i32,
    #[serde(default)]
    champion_pick_intent: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PickAction {
    actor_cell_id: i32,
    #[serde(default)]
    id: i32,
    #[serde(default)]
    is_in_progress: bool,
    #[serde(default)]
    champion_id: i32,
    #[serde(default)]
    completed: bool,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SelectTimer {
    phase: String,
    internal_now_in_epoch_ms: Option<u64>,
    adjusted_time_left_in_phase: i64,
    total_time_in_phase: i64,
}

fn timer_sample_age(reported_epoch_ms: Option<u64>, received: SystemTime) -> Duration {
    reported_epoch_ms
        .filter(|&millis| millis != 0)
        .and_then(|millis| UNIX_EPOCH.checked_add(Duration::from_millis(millis)))
        .and_then(|sampled_at| received.duration_since(sampled_at).ok())
        .unwrap_or_default()
}

struct DraftClock {
    phase: String,
    active_actions: Vec<i32>,
    last_reported: Duration,
    timer: Timer,
}

impl ChampSelect {
    fn lighting(
        &self,
        now: Instant,
        clock: &mut Option<DraftClock>,
        sample_age: Duration,
    ) -> LobbyLighting {
        let member = self
            .my_team
            .iter()
            .find(|member| member.cell_id == self.local_player_cell_id);
        let player_pick = self.actions.iter().flatten().filter(|action| {
            action.actor_cell_id == self.local_player_cell_id
                && action.kind == "pick"
                && action.champion_id > 0
        });
        let chosen = member.map_or(0, |member| member.champion_id);
        let intent = member.map_or(0, |member| member.champion_pick_intent);
        let locked = player_pick.clone().find(|action| action.completed);
        let champion = if let Some(locked) = locked {
            [chosen, locked.champion_id, intent]
        } else {
            [
                player_pick.last().map_or(0, |action| action.champion_id),
                chosen,
                intent,
            ]
        };
        let reported = Duration::from_millis(self.timer.adjusted_time_left_in_phase.max(0) as u64);
        let total = Duration::from_millis(self.timer.total_time_in_phase.max(0) as u64);
        let remaining = reported.saturating_sub(sample_age);
        let active_actions: Vec<_> = self
            .actions
            .iter()
            .flatten()
            .filter(|action| action.is_in_progress)
            .map(|action| action.id)
            .collect();
        let timer = match clock {
            Some(clock)
                if clock.phase == self.timer.phase
                    && clock.active_actions == active_actions
                    && reported <= clock.last_reported + Duration::from_secs(1)
                    && clock.timer.remaining(now) <= remaining =>
            {
                // Practice Tool can repeat the phase's initial timer until it closes.
                clock.last_reported = reported;
                clock.timer
            }
            _ => {
                let timer = Timer::new(now, remaining, total);
                *clock = Some(DraftClock {
                    phase: self.timer.phase.clone(),
                    active_actions,
                    last_reported: reported,
                    timer,
                });
                timer
            }
        };
        LobbyLighting::Select {
            timer,
            champion: champion.into_iter().find(|&id| id > 0).map(|id| id as u32),
            finalizing: self.timer.phase == "FINALIZATION",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_check_reads_elapsed_seconds_and_retains_local_response() {
        let now = Instant::now();
        let parse = |json: &str| serde_json::from_str::<ReadyCheck>(json).unwrap();
        let ready = parse(r#"{"timer":8.0,"playerResponse":"None"}"#).lighting(now, None);
        let LobbyLighting::Ready { timer, response } = ready else {
            panic!("expected ready check")
        };
        assert_eq!(timer.remaining(now), Duration::from_secs(4));
        assert_eq!(response, ReadyResponse::Pending);
        let accepted =
            parse(r#"{"timer":9.0,"playerResponse":"Accepted"}"#).lighting(now, Some(ready));
        let next = parse(r#"{"timer":10.0,"playerResponse":"None"}"#).lighting(now, Some(accepted));
        assert_eq!(next.title(now), "League · Match accepted");
    }

    #[test]
    fn repeated_ready_check_second_cannot_extend_the_countdown() {
        let now = Instant::now();
        let check = |elapsed| ReadyCheck {
            timer: elapsed,
            ..ReadyCheck::default()
        };
        let start = check(0.0).lighting(now, None);
        let later = now + Duration::from_millis(850);
        let repeat = check(0.0).lighting(later, Some(start));
        assert_eq!(repeat.render(later, None), start.render(later, None));
        assert_ne!(repeat.render(later, None), start.render(now, None));
    }

    #[test]
    fn draft_jinx_turns_pink_without_waiting_for_artwork() {
        let lobby = Lobby::default();
        let now = Instant::now();
        let total = Duration::from_secs(30);
        *lobby.lighting.lock().unwrap() = Some(LobbyLighting::Select {
            timer: Timer::new(now, total, total),
            champion: Some(222),
            finalizing: false,
        });
        let (state, palette) = lobby.snapshot().unwrap();
        assert_eq!(
            state.render(now, palette)[0],
            crate::lighting::Rgb::hex(0xFF168C)
        );
    }

    #[test]
    fn champion_catalog_skips_the_client_placeholder() {
        let rows =
            serde_json::from_str(r#"[{"id":-1,"alias":"None"},{"id":24,"alias":"Jax"}]"#).unwrap();
        assert_eq!(
            champion_aliases(rows),
            HashMap::from([(24, String::from("Jax"))])
        );
    }

    #[test]
    fn repeated_practice_tool_finalization_timer_advances_the_row_fill() {
        let start = Instant::now();
        let mut session = serde_json::from_str::<ChampSelect>(
            r#"{
            "localPlayerCellId":0,
            "myTeam":[{"cellId":0,"championId":24}],
            "timer":{"phase":"BAN_PICK","adjustedTimeLeftInPhase":40000,"totalTimeInPhase":90000}
        }"#,
        )
        .unwrap();
        let mut clock = None;
        session.lighting(start, &mut clock, Duration::ZERO);
        session.timer = SelectTimer {
            phase: "FINALIZATION".into(),
            internal_now_in_epoch_ms: None,
            adjusted_time_left_in_phase: 10000,
            total_time_in_phase: 10000,
        };
        let finalization = start + Duration::from_secs(1);
        session.lighting(finalization, &mut clock, Duration::ZERO);
        for elapsed in 0..10 {
            let now = finalization + Duration::from_secs(elapsed);
            let state = session.lighting(now, &mut clock, Duration::ZERO);
            let LobbyLighting::Select { timer, .. } = state else {
                unreachable!()
            };
            assert_eq!(timer.remaining(now), Duration::from_secs(10 - elapsed));
            assert_eq!(state.title(now), "League · Champion select · Finalization");
            let frame = state.render(now, None);
            let first_row = if elapsed == 0 { 128 } else { 255 };
            assert_eq!(
                frame[5],
                crate::lighting::Rgb(first_row, first_row, first_row)
            );
            if elapsed == 9 {
                let full = state.render(now + Duration::from_secs(1), None);
                assert_ne!(full[0], crate::lighting::Rgb::BLACK);
            }
        }
    }

    #[test]
    fn pick_beats_use_the_age_of_the_league_timer_sample() {
        let now = Instant::now();
        let sample = UNIX_EPOCH + Duration::from_secs(10);
        let received = sample + Duration::from_millis(130);
        let age = timer_sample_age(Some(10_000), received);
        assert_eq!(age, Duration::from_millis(130));
        assert_eq!(timer_sample_age(Some(11_000), received), Duration::ZERO);
        assert_eq!(
            timer_sample_age(Some(1_000), received),
            Duration::from_millis(9130)
        );
        assert_eq!(timer_sample_age(Some(0), received), Duration::ZERO);

        let session = serde_json::from_str::<ChampSelect>(
            r#"{
            "localPlayerCellId":0,
            "timer":{"phase":"BAN_PICK","internalNowInEpochMs":10000,
                "adjustedTimeLeftInPhase":10130,"totalTimeInPhase":30000}
        }"#,
        )
        .unwrap();
        let state = session.lighting(now, &mut None, age);
        assert!(state.pick_beats_at(now));
        assert!(!state.pick_beats_at(now - Duration::from_millis(1)));
    }

    #[test]
    fn switching_to_another_players_pick_resets_the_pick_countdown() {
        let start = Instant::now();
        let mut session = serde_json::from_str::<ChampSelect>(
            r#"{
            "localPlayerCellId":0,
            "myTeam":[{"cellId":0,"championId":24}],
            "actions":[
                [{"id":5,"actorCellId":1,"type":"pick","isInProgress":true}],
                [{"id":6,"actorCellId":2,"type":"pick","isInProgress":false}]
            ],
            "timer":{"phase":"BAN_PICK","adjustedTimeLeftInPhase":12000,"totalTimeInPhase":30000}
        }"#,
        )
        .unwrap();
        let mut clock = None;
        let first = session.lighting(start, &mut clock, Duration::ZERO);
        let later = start + Duration::from_secs(3);
        assert_eq!(first.title(later), "League · Champion select · Pick beats");

        session.actions[0][0].is_in_progress = false;
        session.actions[1][0].is_in_progress = true;
        let next = session.lighting(later, &mut clock, Duration::ZERO);
        let LobbyLighting::Select {
            timer, champion, ..
        } = next
        else {
            unreachable!()
        };
        assert_eq!(timer.remaining(later), Duration::from_secs(12));
        assert_eq!(champion, Some(24));
        assert_eq!(next.title(later), "League · Champion select");
        assert_eq!(
            next.title(later + Duration::from_secs(2)),
            "League · Champion select · Pick beats"
        );
    }

    #[test]
    fn local_hover_and_locked_pick_ignore_bans_and_teammates() {
        let now = Instant::now();
        let mut session = serde_json::from_str::<ChampSelect>(
            r#"{
            "localPlayerCellId":3,
            "myTeam":[{"cellId":2,"championId":30},{"cellId":3,"championPickIntent":24}],
            "actions":[[{"actorCellId":3,"championId":42,"type":"ban","completed":true}],
            [{"actorCellId":2,"championId":30,"type":"pick","completed":true}]],
            "timer":{"phase":"BAN_PICK","adjustedTimeLeftInPhase":15000,"totalTimeInPhase":30000}
        }"#,
        )
        .unwrap();
        let selected =
            |session: &ChampSelect| match session.lighting(now, &mut None, Duration::ZERO) {
                LobbyLighting::Select { champion, .. } => champion,
                _ => unreachable!(),
            };
        assert_eq!(selected(&session), Some(24));
        session.actions[1].push(PickAction {
            actor_cell_id: 3,
            id: 1,
            is_in_progress: true,
            champion_id: 22,
            kind: "pick".into(),
            completed: false,
        });
        assert_eq!(selected(&session), Some(22));
        session.actions[1][1].completed = true;
        session.my_team[1].champion_pick_intent = 4;
        assert_eq!(selected(&session), Some(22));
        session.my_team[1].champion_id = 30;
        assert_eq!(selected(&session), Some(30));
    }
}
