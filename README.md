# AULA F99 Pro Hub

A Windows RGB controller for the AULA F99 Pro. It discovers the keyboard over USB or the 2.4 GHz receiver and reconnects automatically. Per-key lighting runs over wired USB or the 2.4 GHz receiver. Wired needs a USB data cable. The wireless path switches the keyboard to custom per-key mode when it connects. [F99 Pro protocol notes](https://github.com/xx12ek/aula-f99-pro-hub/blob/main/docs/PROTOCOL.md)

## Run on Windows

Use stable Rust with the MSVC toolchain and Visual Studio Build Tools with Desktop development with C++. Run the hub from PowerShell in the project folder.

```powershell
cargo run --locked -- run
```

Leave the command running while you listen or play. Press **Ctrl+C** when you want to stop. While the hub streams lighting, it lights the numpad and the current game's keys. The rest of the keys are dark.

| Source | Lighting |
| --- | --- |
| Windows audio | Four bottom-up bars across the numpad. The columns show bass through treble from the default playback device. Quiet sounds light the bottom rows and louder sounds climb toward the top. |
| League of Legends | **Q W E R** use the champion's palette. Jax uses a purple palette. Other palettes come from loading portraits when their art is available. **D F** show spell colors, including yellow Flash, red Ignite, white Mark/Snowball, and purple Teleport. |
| VALORANT | **W A S D** use the agent's primary color. **Q E C X** use its accent color. The agent is detected after the match loads. |

The numpad adopts the current game's palette while it reacts to sound. Game keys stay lit in silence. League reads Riot's Live Client Data API and falls back to the default hub palette if the portrait cannot load. VALORANT reads local agent changes from the game log. Use `--agent Jett` after `run` to set the VALORANT palette manually while that game is running. VALORANT lighting uses the standard key bindings. In League, champion abilities, summoner spells, and the equipped trinket use the keyboard bindings saved in League. An ability or item with a visible countdown keeps a faint glow and returns to its full color when ready. The trinket key uses yellow for Stealth Ward, red for Oracle Lens, and blue for Farsight Alteration. Use `--cooldown-brightness N` after `run` to adjust cooldown brightness from 0 to 100 percent (default 35). Keep League focused in windowed or borderless mode and set Ability Cooldown Display to show numbers. The hub reads only your own visible HUD and Riot's local game API. It does not read game memory or send input to the game. [Riot Live Client Data API and Data Dragon](https://developer.riotgames.com/docs/lol) · [VALORANT roster](https://playvalorant.com/en-us/agents/)

## Preview and detect

Run `cargo run --locked -- run` to light the keyboard over USB. Use `run --preview` to see live desktop audio and game colors in the terminal, including when using the receiver. The commands below also work without launching a game.

```powershell
cargo run --locked -- detect
cargo run --locked -- demo
cargo run --locked -- demo Jett
```

The demo uses simulated audio and runs for four seconds. The first demo uses a League example and the second uses Jett.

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

