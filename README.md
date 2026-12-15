# AULA F99 Pro Hub

A Windows RGB controller for the AULA F99 Pro. It discovers the keyboard over USB or the 2.4 GHz receiver and reconnects automatically. Live effects can stream over USB or the 2.4 GHz receiver. Wireless frames use up to 17 distinct colors per update to fit the receiver protocol. [F99 Pro protocol notes](https://github.com/xx12ek/aula-f99-pro-hub/blob/main/docs/PROTOCOL.md)

## Windows app

Open **AulaHub.exe**. The app starts on **Device** and detects the keyboard over USB or the 2.4 GHz receiver. Once it connects, **Desktop audio** lets you set and preview the bottom and top colors of the numpad bars. **Apply colors** saves the desktop palette. League and VALORANT use their game palettes.

Use the sun or moon button in the header to switch themes. In **Settings**, enable **Run when I sign in to Windows** to launch in the system tray. Closing the window keeps lighting running. Click the tray icon to reopen the window, or choose **Quit AULA Hub** from its menu to exit.

Build the windowed executable on Windows with stable Rust and Visual Studio Build Tools with Desktop development with C++.

```powershell
cargo build --release --locked --bin AulaHub
```

The result is `target\release\AulaHub.exe`. Put it in its permanent location before enabling Windows startup.

## Command-line tools

The original CLI is available from PowerShell in the project folder. Exit the tray app first when using a CLI command that sends lighting.

```powershell
cargo run --locked -- run
```

Leave the command running while you listen or play. Press **Ctrl+C** when you want to stop. The hub lights the audio bars on the numpad alongside the current game's keys during a match.

| Source | Lighting |
| --- | --- |
| Windows audio | Four bottom-up bars across the numpad. The columns show bass through treble from the default playback device. Quiet sounds light the bottom rows and louder sounds climb toward the top. |
| League of Legends | **Q W E R** use the champion's theme colors. Jinx uses pink and Jax uses purple across skins. **D F** show spell colors, including yellow Flash, red Ignite, white Mark/Snowball, and purple Teleport. |
| VALORANT | **W A S D** use the agent's primary color. **Q E C X** use its accent color. The agent is detected after the match loads. |

The numpad adopts the current game's palette while it reacts to sound. Game keys stay lit in silence. League reads Riot's Live Client Data API and uses the same champion theme in champion select and in a match. Champions without a bundled theme can use a loading portrait as a fallback. VALORANT reads local agent changes from the game log. Use `--agent Jett` after `run` to set the VALORANT palette manually while that game is running. VALORANT lighting uses the standard key bindings. In League, champion abilities, summoner spells, and the equipped trinket use the keyboard bindings saved in League. An ability or item with a visible countdown keeps a faint glow and returns to its full color when ready. The trinket key uses yellow for Stealth Ward, red for Oracle Lens, and blue for Farsight Alteration. Use `--cooldown-brightness N` after `run` to adjust cooldown brightness from 0 to 100 percent (default 35). Keep League focused in windowed or borderless mode and set Ability Cooldown Display to show numbers. The hub reads only your own visible HUD and Riot's local game API. It does not read game memory or send input to the game. [Riot Live Client Data API and Data Dragon](https://developer.riotgames.com/docs/lol) · [VALORANT roster](https://playvalorant.com/en-us/agents/)

## League queue and champion select

- **Match found** fills the keyboard with white and fades each column to black from right to left. Accepting fills it light blue. Declining or missing fills it dark red. The result stays lit until the ready-check dialog closes.
- **Champion select** fades each column from right to left using the champion's colors, or white before a selection. Changing champions recolors the remaining keys while the countdown continues. Each new draft timer refills the board.
- **Pick countdown** pulses the whole keyboard once per second for the last ten seconds of each pick turn. Each pulse hits at full brightness, fades, and leaves a short dark pause before the next beat.
- **After everyone locks in**, the keyboard fills from bottom to top on the ten countdown ticks. Four rows first appear at 50% or 75% brightness and go full on the next tick. The other two light fully on their tick. At zero the full keyboard holds for 1.5 seconds, then fades out together before audio and gameplay lighting resume.

The hub reads queue and draft state automatically from the running [League client](https://developer.riotgames.com/docs/lol#league-client-api). The full-keyboard effects work through the same USB and 2.4 GHz outputs as the in-game lighting.

## Preview and detect

Run `cargo run --locked -- run` to light the keyboard over USB or 2.4 GHz. Use `run --preview` to see live desktop audio and game colors in the terminal, including when using the receiver. The commands below also work without launching a game.

```powershell
cargo run --locked -- detect
cargo run --locked -- demo
cargo run --locked -- demo Jett
```

The demo uses simulated audio and runs for four seconds. The first demo uses a League example and the second uses Jett.

## Wireless RGB test

Switch the keyboard to 2.4 GHz and close any other keyboard lighting app. Run the probe from PowerShell.

```powershell
cargo run --locked -- wireless-probe
```

Watch F and J for 12 seconds. They should swap red and blue every two seconds if the keyboard applies the experimental live reports. The test sends temporary lighting frames without saving a profile. A successful HID write confirms that Windows accepted the report. The visible key colors confirm whether the keyboard applied it. [F99 Pro OpenRGB protocol](https://github.com/witchbladeq/AULA-F99-PRO-OpenRGB/blob/main/protocol.md)

## Docker development

With Docker Desktop running in Linux container mode, use Compose to build the project and see the CLI help.

```powershell
docker compose run --build --rm dev
```

The same image runs the hardware-independent tests and the preview demo.

```powershell
docker compose run --rm dev cargo test --locked
docker compose run --rm dev ./target/debug/aula-hub demo
```

Use the native Windows command for live audio, game integration, and keyboard lighting.

