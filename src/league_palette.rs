use crate::lighting::Palette;

// Theme colors for the Data Dragon roster, sorted by stable champion ID.
// Primary and accent are chosen for the character, independent of skin art.
const THEMES: &[(u32, &str, Palette)] = &[
    (1, "Annie", Palette::hex(0xF03526, 0xFF8432)),
    (2, "Olaf", Palette::hex(0x2A79C7, 0x75BCFB)),
    (3, "Galio", Palette::hex(0xDDB44A, 0xF1DB90)),
    (4, "TwistedFate", Palette::hex(0xDC993C, 0xF4C861)),
    (5, "XinZhao", Palette::hex(0x417ACD, 0xD4A648)),
    (6, "Urgot", Palette::hex(0x55A242, 0x93D657)),
    (7, "Leblanc", Palette::hex(0x8C41BC, 0xC27BE4)),
    (8, "Vladimir", Palette::hex(0xCA2346, 0xF15C75)),
    (9, "Fiddlesticks", Palette::hex(0xCA3436, 0xF2803A)),
    (10, "Kayle", Palette::hex(0xEFA833, 0xFFE082)),
    (11, "MasterYi", Palette::hex(0x79BE35, 0xBEDB4E)),
    (12, "Alistar", Palette::hex(0x8542D1, 0xC183FF)),
    (13, "Ryze", Palette::hex(0x6256E6, 0x79A2FF)),
    (14, "Sion", Palette::hex(0xD32A41, 0xEF6466)),
    (15, "Sivir", Palette::hex(0xD69D47, 0xEBCD7A)),
    (16, "Soraka", Palette::hex(0x8566D6, 0x7DE0AE)),
    (17, "Teemo", Palette::hex(0x87B34F, 0xCFBD6E)),
    (18, "Tristana", Palette::hex(0x8C53D0, 0xBC8AE9)),
    (19, "Warwick", Palette::hex(0x74AA2D, 0xB9D145)),
    (20, "Nunu", Palette::hex(0x52A6E5, 0xA1DFFF)),
    (21, "MissFortune", Palette::hex(0xE52D41, 0xFF6B56)),
    (22, "Ashe", Palette::hex(0x398FEF, 0x85D7FF)),
    (23, "Tryndamere", Palette::hex(0xC63838, 0xEB7354)),
    (24, "Jax", Palette::hex(0x711DFF, 0xB530F5)),
    (25, "Morgana", Palette::hex(0x8332C0, 0xC65DE7)),
    (26, "Zilean", Palette::hex(0x557FCD, 0xD4B573)),
    (27, "Singed", Palette::hex(0x82BB36, 0xC2DF56)),
    (28, "Evelynn", Palette::hex(0x9A3DE8, 0xDF52CF)),
    (29, "Twitch", Palette::hex(0x76A73C, 0xB4C95E)),
    (30, "Karthus", Palette::hex(0x6177BB, 0x8FB0EA)),
    (31, "Chogath", Palette::hex(0x8C287E, 0xE04B86)),
    (32, "Amumu", Palette::hex(0x80BD24, 0xC7E052)),
    (33, "Rammus", Palette::hex(0x659A42, 0xB9AC63)),
    (34, "Anivia", Palette::hex(0x53BBFF, 0x95DDFF)),
    (35, "Shaco", Palette::hex(0xC22845, 0xDF6380)),
    (36, "DrMundo", Palette::hex(0x9C4ACC, 0xCF7CF8)),
    (37, "Sona", Palette::hex(0x367BC5, 0x62DAC0)),
    (38, "Kassadin", Palette::hex(0x803FD1, 0xB25CF8)),
    (39, "Irelia", Palette::hex(0x574FE0, 0xA2A9FA)),
    (40, "Janna", Palette::hex(0x51B6E2, 0x95DBFF)),
    (41, "Gangplank", Palette::hex(0xD96834, 0xF5AA51)),
    (42, "Corki", Palette::hex(0xC77B3E, 0xF3B75D)),
    (43, "Karma", Palette::hex(0x34AE70, 0x91D380)),
    (44, "Taric", Palette::hex(0x6C57DC, 0xB896FA)),
    (45, "Veigar", Palette::hex(0x802FC8, 0xB95AFF)),
    (48, "Trundle", Palette::hex(0x3E99CF, 0x7FD4ED)),
    (50, "Swain", Palette::hex(0xC62841, 0xE96967)),
    (51, "Caitlyn", Palette::hex(0x743CC3, 0xA77DE4)),
    (53, "Blitzcrank", Palette::hex(0xE9AB35, 0xF1D65D)),
    (54, "Malphite", Palette::hex(0xA07754, 0xD8AC72)),
    (55, "Katarina", Palette::hex(0xE22342, 0xFF5B63)),
    (56, "Nocturne", Palette::hex(0x6250C1, 0x9875EC)),
    (57, "Maokai", Palette::hex(0x588843, 0xA8C76A)),
    (58, "Renekton", Palette::hex(0x618C34, 0xC1AD49)),
    (59, "JarvanIV", Palette::hex(0xD0A43D, 0x5889D9)),
    (60, "Elise", Palette::hex(0xC51E35, 0xEE426C)),
    (61, "Orianna", Palette::hex(0xE1AE62, 0xEBD196)),
    (62, "MonkeyKing", Palette::hex(0xDC8D34, 0xFFBA56)),
    (63, "Brand", Palette::hex(0xF84820, 0xFFB02A)),
    (64, "LeeSin", Palette::hex(0xCF3640, 0xFC7C56)),
    (67, "Vayne", Palette::hex(0x7B4AB8, 0xB879DC)),
    (68, "Rumble", Palette::hex(0xD65B36, 0xF7AF43)),
    (69, "Cassiopeia", Palette::hex(0xC7A02D, 0x65BD54)),
    (72, "Skarner", Palette::hex(0xB07643, 0x6BC9D8)),
    (74, "Heimerdinger", Palette::hex(0xEA9E25, 0xFCE16B)),
    (75, "Nasus", Palette::hex(0xC59836, 0xE8BE5C)),
    (76, "Nidalee", Palette::hex(0x71A846, 0xD6AB54)),
    (77, "Udyr", Palette::hex(0xC58140, 0x7ABE6D)),
    (78, "Poppy", Palette::hex(0xD8AE33, 0x5F9CEE)),
    (79, "Gragas", Palette::hex(0xB96837, 0xECB068)),
    (80, "Pantheon", Palette::hex(0xD29843, 0xEED075)),
    (81, "Ezreal", Palette::hex(0xEAB140, 0x68C7FF)),
    (82, "Mordekaiser", Palette::hex(0x19BA98, 0x48E3BC)),
    (83, "Yorick", Palette::hex(0x347B9D, 0x50BFA8)),
    (84, "Akali", Palette::hex(0x22BD74, 0x57ECA8)),
    (85, "Kennen", Palette::hex(0x8351CC, 0xC495F3)),
    (86, "Garen", Palette::hex(0x2B6BCE, 0xE4AE4A)),
    (89, "Leona", Palette::hex(0xFFB800, 0xFFC600)),
    (90, "Malzahar", Palette::hex(0x8D35C6, 0xBE64F5)),
    (91, "Talon", Palette::hex(0x3D569E, 0x7598D8)),
    (92, "Riven", Palette::hex(0x49C265, 0x9BE2A2)),
    (96, "KogMaw", Palette::hex(0x78B72D, 0xBED44A)),
    (98, "Shen", Palette::hex(0x6952D0, 0xAC83F7)),
    (99, "Lux", Palette::hex(0xEDA83B, 0xFFE17A)),
    (101, "Xerath", Palette::hex(0x1B9DE6, 0x64D4FF)),
    (102, "Shyvana", Palette::hex(0xC6344D, 0xF26C58)),
    (103, "Ahri", Palette::hex(0xE93E57, 0xFF9AB2)),
    (104, "Graves", Palette::hex(0xB97843, 0xED9D43)),
    (105, "Fizz", Palette::hex(0x2C9FD5, 0x58DDD4)),
    (106, "Volibear", Palette::hex(0x4A9BDE, 0x95D7FA)),
    (107, "Rengar", Palette::hex(0xBC944D, 0xE2C891)),
    (110, "Varus", Palette::hex(0x932D89, 0xD851A9)),
    (111, "Nautilus", Palette::hex(0xB2863A, 0xE3B751)),
    (112, "Viktor", Palette::hex(0x497BBF, 0x78BAEC)),
    (113, "Sejuani", Palette::hex(0x458CC8, 0x87CDF3)),
    (114, "Fiora", Palette::hex(0xD63161, 0xDC83AF)),
    (115, "Ziggs", Palette::hex(0xD88C35, 0xF6BC54)),
    (117, "Lulu", Palette::hex(0xA848DA, 0xE776EF)),
    (119, "Draven", Palette::hex(0xBC3650, 0xF18442)),
    (120, "Hecarim", Palette::hex(0x20BBA5, 0x5EEEDD)),
    (121, "Khazix", Palette::hex(0x843ED1, 0xBD59E2)),
    (122, "Darius", Palette::hex(0xD21F30, 0xFF4D51)),
    (126, "Jayce", Palette::hex(0xE2A73A, 0x53AEF0)),
    (127, "Lissandra", Palette::hex(0x2C8FC9, 0x78CEF3)),
    (131, "Diana", Palette::hex(0x6277DA, 0xB5BFF7)),
    (133, "Quinn", Palette::hex(0x3976BB, 0xC1A059)),
    (134, "Syndra", Palette::hex(0x852FC5, 0xC35DFF)),
    (136, "AurelionSol", Palette::hex(0x266BEF, 0xAB6CFF)),
    (141, "Kayn", Palette::hex(0x4170E0, 0x8F72EC)),
    (142, "Zoe", Palette::hex(0xE670B5, 0xF8A26E)),
    (143, "Zyra", Palette::hex(0xD43B64, 0x6EC165)),
    (145, "Kaisa", Palette::hex(0x8742CE, 0xCF62E3)),
    (147, "Seraphine", Palette::hex(0xEF4CB2, 0x9F73EC)),
    (150, "Gnar", Palette::hex(0xE98137, 0xFFB568)),
    (154, "Zac", Palette::hex(0x5FC82E, 0xA6E954)),
    (157, "Yasuo", Palette::hex(0x3C89CF, 0x80B8EB)),
    (161, "Velkoz", Palette::hex(0x933DC7, 0xD369EF)),
    (163, "Taliyah", Palette::hex(0xCF7442, 0xE9A95E)),
    (164, "Camille", Palette::hex(0x287ECD, 0x69E0E9)),
    (166, "Akshan", Palette::hex(0xCDA145, 0x6ADA7F)),
    (200, "Belveth", Palette::hex(0x9439C6, 0xE675DE)),
    (201, "Braum", Palette::hex(0x5DA3DA, 0xA3E0FF)),
    (202, "Jhin", Palette::hex(0xB42C46, 0xE2817A)),
    (203, "Kindred", Palette::hex(0x5772D7, 0xA6BCF4)),
    (221, "Zeri", Palette::hex(0x62C72C, 0xB6EF4B)),
    (222, "Jinx", Palette::hex(0xFF168C, 0xFF54B2)),
    (223, "TahmKench", Palette::hex(0x6F9C4E, 0xBFB778)),
    (233, "Briar", Palette::hex(0xDB2950, 0xFF657F)),
    (234, "Viego", Palette::hex(0x1AC3A1, 0x66E9CB)),
    (235, "Senna", Palette::hex(0x1ABA9F, 0x7FE3CD)),
    (236, "Lucian", Palette::hex(0xE1AA55, 0xA2C6F3)),
    (238, "Zed", Palette::hex(0xCB253C, 0xFA5B58)),
    (240, "Kled", Palette::hex(0xCE6835, 0xEEA749)),
    (245, "Ekko", Palette::hex(0x19BB8E, 0x5EE9C2)),
    (246, "Qiyana", Palette::hex(0xD69B36, 0x5FCFA9)),
    (254, "Vi", Palette::hex(0xEF3186, 0xF965AD)),
    (266, "Aatrox", Palette::hex(0xE01D38, 0xFF583E)),
    (267, "Nami", Palette::hex(0x27C1BA, 0x77E3CB)),
    (268, "Azir", Palette::hex(0xE5A925, 0xFFD168)),
    (350, "Yuumi", Palette::hex(0xC675EA, 0xF4C45D)),
    (360, "Samira", Palette::hex(0xE63B3C, 0xFF824B)),
    (412, "Thresh", Palette::hex(0x0BC822, 0x65F32E)),
    (420, "Illaoi", Palette::hex(0x27B989, 0x6BD6A7)),
    (421, "RekSai", Palette::hex(0x853BB6, 0xC45BDF)),
    (427, "Ivern", Palette::hex(0x6CB74D, 0xA4D569)),
    (429, "Kalista", Palette::hex(0x18BA96, 0x5DE7B9)),
    (432, "Bard", Palette::hex(0xE99D36, 0xFAD58B)),
    (497, "Rakan", Palette::hex(0xE99B36, 0xFB6547)),
    (498, "Xayah", Palette::hex(0x972F91, 0xE65DAB)),
    (516, "Ornn", Palette::hex(0xDA4833, 0xFF8250)),
    (517, "Sylas", Palette::hex(0x4C93DB, 0x91CDF4)),
    (518, "Neeko", Palette::hex(0x37BE99, 0xE474C8)),
    (523, "Aphelios", Palette::hex(0x634ADA, 0x65B4F1)),
    (526, "Rell", Palette::hex(0xC38D44, 0xE1B77D)),
    (555, "Pyke", Palette::hex(0x1BAA9E, 0x5CD8BD)),
    (711, "Vex", Palette::hex(0x4963AA, 0x8570CD)),
    (777, "Yone", Palette::hex(0xD12B42, 0xFC6A71)),
    (799, "Ambessa", Palette::hex(0xC32632, 0xE09850)),
    (800, "Mel", Palette::hex(0xE8A838, 0xFAD981)),
    (804, "Yunara", Palette::hex(0xB654DF, 0xE485FA)),
    (805, "Locke", Palette::hex(0xA42D4E, 0xE7768B)),
    (875, "Sett", Palette::hex(0xE85A33, 0xFBA845)),
    (876, "Lillia", Palette::hex(0x9373E9, 0xBF9CFF)),
    (887, "Gwen", Palette::hex(0x416BE7, 0x79C6FF)),
    (888, "Renata", Palette::hex(0xA337B9, 0xEB65AC)),
    (893, "Aurora", Palette::hex(0xE351AF, 0x8CD2F7)),
    (895, "Nilah", Palette::hex(0x327BE3, 0x53CFF0)),
    (897, "KSante", Palette::hex(0xC6823F, 0xF8B76A)),
    (901, "Smolder", Palette::hex(0xE66C30, 0xFFAC57)),
    (902, "Milio", Palette::hex(0xF87936, 0xFFC159)),
    (904, "Zaahen", Palette::hex(0xDCA43D, 0xE65A56)),
    (910, "Hwei", Palette::hex(0x5775EF, 0xC350E1)),
    (950, "Naafiri", Palette::hex(0xD52B36, 0xFF5944)),
];

pub fn by_id(champion_id: u32) -> Option<Palette> {
    THEMES
        .binary_search_by_key(&champion_id, |entry| entry.0)
        .ok()
        .map(|index| THEMES[index].2)
}

pub fn by_name(alias: &str) -> Option<Palette> {
    THEMES
        .iter()
        .find(|(_, name, _)| name.eq_ignore_ascii_case(alias))
        .map(|entry| entry.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_champion_shade_limits_the_shared_white_component() {
        for &(_, name, palette) in THEMES {
            for step in 0..=100 {
                let crate::lighting::Rgb(red, green, blue) =
                    palette.champion_shade(step as f32 / 100.0);
                let peak = red.max(green).max(blue);
                let white = red.min(green).min(blue);
                assert!(
                    white <= peak / 5,
                    "{name} has a washed-out shade at {step}%"
                );
            }
        }
        let leona = by_name("Leona").unwrap();
        for step in 0..=11 {
            let crate::lighting::Rgb(red, green, blue) = leona.champion_shade(step as f32 / 11.0);
            assert_eq!(red, 255);
            assert!((184..=198).contains(&green));
            assert_eq!(blue, 0);
        }
    }

    #[test]
    fn theme_ids_are_unique_and_look_up_the_same_colors_by_name() {
        assert!(THEMES.windows(2).all(|two| two[0].0 < two[1].0));
        for &(id, name, theme) in THEMES {
            assert_eq!(by_id(id), Some(theme));
            assert_eq!(by_name(name), Some(theme));
        }
        assert_eq!(by_id(222), Some(Palette::hex(0xFF168C, 0xFF54B2)));
        assert_eq!(by_name("jinx"), by_id(222));
        assert_eq!(by_id(24), Some(Palette::hex(0x711DFF, 0xB530F5)));
        assert_eq!(by_id(412), Some(Palette::hex(0x0BC822, 0x65F32E)));
        assert_eq!(by_id(0), None);
    }
}
