use std::collections::HashMap;
use std::time::{Duration, Instant};

use image::{ImageFormat, RgbImage};
use serde::Deserialize;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

use crate::league_bindings::BindingReader;
use crate::league_palette;
use crate::lighting::{GameKeys, GameLighting, KeyboardKey, Palette, Rgb};

const LIVE_API: &str = "https://127.0.0.1:2999/liveclientdata";
const DATA_DRAGON: &str = "https://ddragon.leagueoflegends.com";
const RETRY_ART_AFTER: Duration = Duration::from_secs(30);

pub struct League {
    local: ureq::Agent,
    bindings: BindingReader,
    art: ureq::Agent,
    recent: HashMap<(String, u32), Palette>,
    retry_art_at: Instant,
}

pub(crate) fn local_agent() -> Result<ureq::Agent, ureq::Error> {
    let cert = Certificate::from_pem(include_bytes!("riotgames.pem"))?;
    Ok(ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_millis(550)))
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::new_with_certs(&[cert]))
                .build(),
        )
        .build()
        .into())
}

impl League {
    pub fn new() -> Result<Self, ureq::Error> {
        let local = local_agent()?;
        let art = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .into();
        Ok(Self {
            local,
            bindings: BindingReader::new(),
            art,
            recent: HashMap::new(),
            retry_art_at: Instant::now(),
        })
    }

    pub fn poll(&mut self) -> Result<Option<GameLighting>, ureq::Error> {
        let active: String = self
            .local
            .get(format!("{LIVE_API}/activeplayername"))
            .call()?
            .into_body()
            .with_config()
            .limit(1024)
            .read_json()?;
        let players: Vec<Player> = self
            .local
            .get(format!("{LIVE_API}/playerlist"))
            .call()?
            .into_body()
            .with_config()
            .limit(1024 * 1024)
            .read_json()?;
        Ok(active_player(&active, &players).map(|player| {
            let palette = self.palette(player);
            let bindings = self.bindings.poll();
            let spells = &player.summoner_spells;
            let trinket = player
                .items
                .iter()
                .find(|item| item.slot == 6)
                .and_then(|item| trinket_profile(item.item_id));
            let spell_label = |index: usize, name: &str| {
                bindings[index].map_or_else(String::new, |KeyboardKey(key, _)| {
                    format!(" · {key} {name}")
                })
            };
            let trinket_label = trinket.map_or_else(String::new, |(name, _)| spell_label(6, name));
            GameLighting {
                title: format!(
                    "League · {}{}{}{}",
                    player.champion_name,
                    spell_label(4, spells.one.label()),
                    spell_label(5, spells.two.label()),
                    trinket_label,
                ),
                palette,
                keys: GameKeys::League {
                    bindings,
                    spells: [spell_color(&spells.one), spell_color(&spells.two)],
                    trinket: trinket.map(|(_, color)| color),
                },
            }
        }))
    }

    fn palette(&mut self, player: &Player) -> Palette {
        let Some(champion) = player.champion_id() else {
            return Palette::AUDIO;
        };
        self.try_palette_for(champion, player.skin_id)
            .unwrap_or(Palette::AUDIO)
    }

    pub(crate) fn try_palette_for(&mut self, champion: &str, skin_id: u32) -> Option<Palette> {
        if champion.is_empty() || !champion.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return None;
        }
        if let Some(theme) = league_palette::by_name(champion) {
            return Some(theme);
        }
        let key = (champion.to_owned(), skin_id);
        if let Some(&palette) = self.recent.get(&key) {
            return Some(palette);
        }
        if Instant::now() < self.retry_art_at {
            return None;
        }

        let palette = load_art_palette(&self.art, champion, skin_id);
        if let Some(palette) = palette {
            self.recent.insert(key, palette);
        } else {
            self.retry_art_at = Instant::now() + RETRY_ART_AFTER;
        }
        palette
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    #[serde(default)]
    champion_name: String,
    #[serde(default)]
    raw_champion_name: String,
    #[serde(default, rename = "skinID", alias = "skinId")]
    skin_id: u32,
    #[serde(default)]
    riot_id: String,
    #[serde(default)]
    summoner_name: String,
    #[serde(default)]
    riot_id_game_name: String,
    #[serde(default)]
    summoner_spells: SummonerSpells,
    #[serde(default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "itemID")]
    item_id: u32,
    slot: i32,
}

fn trinket_profile(item_id: u32) -> Option<(&'static str, Rgb)> {
    let (name, color) = match item_id {
        3340 => ("Stealth Ward", 0xFFB000),
        3364 => ("Oracle Lens", 0xFF0000),
        3363 => ("Farsight Alteration", 0x166BFF),
        _ => return None,
    };
    Some((name, Rgb::hex(color)))
}

impl Player {
    fn champion_id(&self) -> Option<&str> {
        let raw = self
            .raw_champion_name
            .strip_prefix("game_character_displayname_")
            .unwrap_or(&self.champion_name);
        let id = match raw {
            "Wukong" => "MonkeyKing",
            "FiddleSticks" => "Fiddlesticks",
            _ => raw,
        };
        (!id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric())).then_some(id)
    }
}

fn active_player<'a>(active: &str, players: &'a [Player]) -> Option<&'a Player> {
    if active.is_empty() {
        return None;
    }

    players
        .iter()
        .find(|player| player.riot_id.eq_ignore_ascii_case(active))
        .or_else(|| {
            let mut matches = players.iter().filter(|player| {
                player.summoner_name.eq_ignore_ascii_case(active)
                    || player.riot_id_game_name.eq_ignore_ascii_case(active)
            });
            let player = matches.next()?;
            matches.next().is_none().then_some(player)
        })
}

#[derive(Default, Deserialize)]
struct SummonerSpells {
    #[serde(default, rename = "summonerSpellOne")]
    one: Spell,
    #[serde(default, rename = "summonerSpellTwo")]
    two: Spell,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Spell {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    raw_display_name: String,
}

impl Spell {
    fn label(&self) -> &str {
        if self.display_name.is_empty() {
            "—"
        } else {
            &self.display_name
        }
    }
}

fn spell_color(spell: &Spell) -> Rgb {
    // Raw identifiers keep the mapping independent of the game's display language.
    let raw = spell.raw_display_name.to_ascii_lowercase();
    let display = spell.display_name.to_ascii_lowercase();
    let has = |identifier: &str, name: &str| raw.contains(identifier) || display == name;
    let color = if has("flash", "flash") {
        0xFFB000
    } else if has("summonerdot", "ignite") {
        0xFF0000
    } else if has("snowball", "mark") || display == "snowball" {
        0xFFFFFF
    } else if has("teleport", "teleport") {
        0xAB47FF
    } else if has("smite", "smite") {
        0xFF861F
    } else if has("heal", "heal") {
        0x31E765
    } else if has("summonerhaste", "ghost") {
        0x36D8FF
    } else if has("barrier", "barrier") {
        0xFFBF58
    } else if has("exhaust", "exhaust") {
        0xD68937
    } else if has("summonerboost", "cleanse") {
        0x84FFDE
    } else if has("summonermana", "clarity") {
        0x488DFF
    } else if has("cherryhold", "flee") {
        0xFB8FCA
    } else if has("porothrow", "poro toss") {
        0xFFD9E9
    } else if has("pororecall", "to the king!") {
        0xE9ADFF
    } else {
        0x777777
    };
    Rgb::hex(color)
}

fn load_art_palette(agent: &ureq::Agent, champion: &str, skin_id: u32) -> Option<Palette> {
    let skin_number = skin_id % 1000;
    for skin in [skin_number, 0]
        .into_iter()
        .take(if skin_number == 0 { 1 } else { 2 })
    {
        let url = format!("{DATA_DRAGON}/cdn/img/champion/loading/{champion}_{skin}.jpg");
        let Ok(response) = agent.get(&url).call() else {
            continue;
        };
        let bytes = response
            .into_body()
            .with_config()
            .limit(2 * 1024 * 1024)
            .read_to_vec()
            .ok()?;
        let image = image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg)
            .ok()?
            .into_rgb8();
        return Some(art_palette(&image));
    }
    None
}

#[derive(Clone, Copy, Default)]
struct HueBucket {
    score: f32,
    rgb: [f32; 3],
}

impl HueBucket {
    fn color(self) -> Rgb {
        let peak = self.rgb.into_iter().fold(0.0, f32::max);
        let factor = (self.score.recip()).max(180.0 / peak);
        let [r, g, b] = self.rgb.map(|channel| (channel * factor).round() as u8);
        Rgb(r, g, b)
    }
}

fn art_palette(image: &RgbImage) -> Palette {
    let mut buckets = [HueBucket::default(); 12];
    let (width, height) = image.dimensions();
    for y in (height / 8..height * 3 / 4).step_by(3) {
        for x in (width / 5..width * 4 / 5).step_by(3) {
            let [r, g, b] = image.get_pixel(x, y).0.map(f32::from);
            let max = r.max(g).max(b);
            let chroma = max - r.min(g).min(b);
            if max < 35.0 || chroma < 20.0 {
                continue;
            }
            let hue = if max == r {
                (g - b) / chroma
            } else if max == g {
                (b - r) / chroma + 2.0
            } else {
                (r - g) / chroma + 4.0
            };

            let index = ((hue * 2.0).round() as i32).rem_euclid(12) as usize;
            let score = chroma * (0.3 + max / 255.0);
            let bucket = &mut buckets[index];
            bucket.score += score;
            for (sum, channel) in bucket.rgb.iter_mut().zip([r, g, b]) {
                *sum += channel * score;
            }
        }
    }

    let (main, &primary) = buckets
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.score.total_cmp(&b.score))
        .expect("12 hue buckets");
    if primary.score == 0.0 {
        return Palette::hex(0xBBC6D4, 0xEBEEF6);
    }

    let secondary = buckets
        .iter()
        .enumerate()
        .filter(|(index, bucket)| {
            let distance = main.abs_diff(*index);
            (2..=10).contains(&distance) && bucket.score >= primary.score * 0.20
        })
        .map(|(_, bucket)| *bucket)
        .max_by(|a, b| a.score.total_cmp(&b.score));
    let primary = primary.color();
    let accent = secondary.map_or_else(|| primary.mix(Rgb(255, 255, 255), 0.42), HueBucket::color);
    Palette(primary, accent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riot_id_wins_and_spells_use_localization_independent_ids() {
        let data = br#"[
            {"riotId":"Same#Other","championName":"Ashe"},
            {"riotId":"Same#Team","championName":"Annie","skinID":2,"summonerSpells":{
                "summonerSpellOne":{"displayName":"Saut","rawDisplayName":"GeneratedTip_SummonerSpell_SummonerFlash_DisplayName"},
                "summonerSpellTwo":{"displayName":"Combustion","rawDisplayName":"GeneratedTip_SummonerSpell_SummonerDot_DisplayName"}
            }}
        ]"#;
        let players: Vec<Player> = serde_json::from_slice(data).unwrap();
        let player = active_player("Same#Team", &players).unwrap();
        assert_eq!(player.champion_id(), Some("Annie"));
        assert_eq!(player.skin_id, 2);
        assert_eq!(spell_color(&player.summoner_spells.one), Rgb(255, 176, 0));
        assert_eq!(spell_color(&player.summoner_spells.two), Rgb(255, 0, 0));
    }

    #[test]
    fn live_jinx_uses_her_theme_even_when_a_skin_is_equipped() {
        let mut league = League::new().unwrap();
        let player: Player = serde_json::from_str(
            r#"{"rawChampionName":"game_character_displayname_Jinx","skinID":222015}"#,
        )
        .unwrap();
        assert_eq!(league.palette(&player), Palette::hex(0xFF168C, 0xFF54B2));
    }

    #[test]
    fn picks_a_dominant_hue_and_different_accent() {
        let image = RgbImage::from_fn(120, 100, |x, _| {
            if x < 64 {
                image::Rgb([230, 18, 18])
            } else {
                image::Rgb([35, 35, 200])
            }
        });
        let Palette(primary, accent) = art_palette(&image);
        assert!(primary.0 > primary.2);
        assert!(accent.2 > accent.0);
    }

    #[test]
    fn every_supported_trinket_uses_its_vision_color() {
        assert_eq!(
            trinket_profile(3340),
            Some(("Stealth Ward", Rgb::hex(0xFFB000)))
        );
        assert_eq!(
            trinket_profile(3364),
            Some(("Oracle Lens", Rgb::hex(0xFF0000)))
        );
        assert_eq!(
            trinket_profile(3363),
            Some(("Farsight Alteration", Rgb::hex(0x166BFF)))
        );
        assert_eq!(trinket_profile(2055), None);
    }
}
