use aula_hub::{RunOptions, keyboard, preview, valorant};
use std::{env, process::ExitCode, time::Duration};

const HELP: &str = "AULA F99 Pro Hub

Usage
  aula-hub detect
  aula-hub wireless-probe
  aula-hub run [--preview] [--agent NAME] [--cooldown-brightness N] [--seconds N]
  aula-hub demo [AGENT]
  aula-hub --help

detect    Check for the keyboard over wired USB or 2.4 GHz (default).
wireless-probe   Test temporary per-key colors on F and J over 2.4 GHz (Windows).
run       Run live desktop audio and game lighting on Windows. Ctrl+C stops it.
--preview View the live frames in the terminal without sending RGB to the keyboard.
--agent   Override the detected VALORANT agent while the game is running.
--cooldown-brightness N   Percentage brightness of League keys on cooldown (default 35).
demo      Preview the combined lighting with simulated audio. Use an agent name
          such as Jett for VALORANT, or omit it for the League example.";

fn parse_run_options(args: &[String]) -> Result<RunOptions, String> {
        let mut options = RunOptions::default();
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--preview" => options.preview = true,
                "--agent" => {
                    let name = args.next().ok_or("--agent requires an agent name")?;
                    options.agent = Some(
                        valorant::lighting(name)
                            .ok_or_else(|| format!("Unknown VALORANT agent {name}"))?,
                    );
                }
                "--cooldown-brightness" => {
                    options.cooldown_brightness = Some(
                        args.next()
                            .and_then(|value| value.parse::<u8>().ok())
                            .filter(|&value| value <= 100)
                            .ok_or("--cooldown-brightness requires a percentage from 0 to 100")?,
                    );
                }
                "--seconds" => {
                    let seconds = args
                        .next()
                        .and_then(|value| value.parse::<u64>().ok())
                        .filter(|&value| value > 0)
                        .ok_or("--seconds requires a positive whole number")?;
                    options.duration = Some(Duration::from_secs(seconds));
                }
                _ => return Err(format!("Unknown option {flag}")),
            }
        }
        Ok(options)
    }

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let result: Result<(), Box<dyn std::error::Error>> = match args.as_slice() {
        [] => keyboard::detect().map_err(Into::into),
        [command] if command == "detect" => keyboard::detect().map_err(Into::into),
        #[cfg(windows)]
        [command] if command == "wireless-probe" => keyboard::wireless_probe(),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{HELP}");
            Ok(())
        }
        [command, rest @ ..] if command == "run" => match parse_run_options(rest) {
            Ok(options) => options.run(),
            Err(error) => {
                eprintln!("{error}\n\n{HELP}");
                return ExitCode::from(2);
            }
        },
        [command] if command == "demo" => preview::demo(None).map_err(Into::into),
        [command, agent] if command == "demo" => match valorant::lighting(agent) {
            Some(game) => preview::demo(Some(game)).map_err(Into::into),
            None => {
                eprintln!("Unknown VALORANT agent {agent}");
                return ExitCode::from(2);
            }
        },
        _ => {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
