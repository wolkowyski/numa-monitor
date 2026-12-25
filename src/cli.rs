//! Command line arguments and the modes that print and exit.

use std::io::{ErrorKind, Write};

use crate::i18n::{detect_lang, texts, Lang};
use crate::provider::demo::DemoProfile;
use crate::provider::{create_provider, scan_programs};
use crate::report;

/// What draws the window: OpenGL (light, the default) or wgpu (DirectX 12 on Windows,
/// which also works in virtual machines and remote desktop without OpenGL 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Renderer {
    #[default]
    Glow,
    Wgpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Gui { renderer: Renderer },
    Report { json: bool },
    Programs { json: bool },
    Version,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    pub demo: Option<DemoProfile>,
    /// `None` = the language of the system, or the one chosen in the window.
    pub lang: Option<Lang>,
}

/// `args` without the program name. The error is the argument that is not understood.
pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let (mut report, mut programs, mut json) = (false, false, false);
    let mut renderer = Renderer::Glow;
    let mut out = Args {
        command: Command::Help,
        demo: None,
        lang: None,
    };
    for a in args {
        match a.as_str() {
            "--report" => report = true,
            "--programs" => programs = true,
            "--json" => json = true,
            "--demo" => out.demo = Some(DemoProfile::Mixed),
            "--lang=es" => out.lang = Some(Lang::Es),
            "--lang=en" => out.lang = Some(Lang::En),
            "--renderer=glow" => renderer = Renderer::Glow,
            "--renderer=wgpu" => renderer = Renderer::Wgpu,
            "-V" | "--version" => {
                out.command = Command::Version;
                return Ok(out);
            }
            "-h" | "--help" => return Ok(out),
            other => {
                let profile = other.strip_prefix("--demo=").and_then(DemoProfile::parse);
                out.demo = Some(profile.ok_or(other)?);
            }
        }
    }
    out.command = match (report, programs) {
        (true, true) => return Err("--programs".into()),
        (true, false) => Command::Report { json },
        (false, true) => Command::Programs { json },
        (false, false) if json => return Err("--json".into()),
        (false, false) => Command::Gui { renderer },
    };
    Ok(out)
}

/// If the window did not open with OpenGL, the arguments to launch it again with wgpu.
/// `None` if wgpu was already tried (no endless relaunch) or if it was not the window.
pub fn fallback_args(args: &[String]) -> Option<Vec<String>> {
    let Command::Gui {
        renderer: Renderer::Glow,
    } = parse_args(args).ok()?.command
    else {
        return None;
    };
    let mut out: Vec<String> = args
        .iter()
        .filter(|a| !a.starts_with("--renderer="))
        .cloned()
        .collect();
    out.push("--renderer=wgpu".into());
    Some(out)
}

/// Runs a command that prints and exits. Returns the exit code.
pub fn run(args: &Args) -> i32 {
    let lang = args.lang.unwrap_or_else(detect_lang);
    let output = match args.command {
        Command::Report { json } => report(args.demo, json, lang),
        Command::Programs { json } => programs(args.demo, json, lang),
        Command::Version => Ok(format!("numa-monitor {}", report::VERSION)),
        Command::Help | Command::Gui { .. } => Ok(texts(lang).cli_help.to_string()),
    };
    match output {
        Ok(text) => print(&text),
        Err(e) => {
            eprintln!("{}: {e:#}", texts(lang).cli_error);
            1
        }
    }
}

/// Whoever reads the output can close it early (`| head`): that is not a failure.
fn print(text: &str) -> i32 {
    match writeln!(std::io::stdout(), "{text}") {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => 1,
        _ => 0,
    }
}

fn report(demo: Option<DemoProfile>, json: bool, lang: Lang) -> anyhow::Result<String> {
    let mut p = create_provider(demo)?;
    let t = p.topology()?;
    // Two samples apart, to be able to work out the CPU use.
    p.sample()?;
    std::thread::sleep(std::time::Duration::from_millis(500));
    let s = p.sample()?;
    if json {
        report::to_json(&t, &s)
    } else {
        Ok(report::to_text(&t, &s, lang))
    }
}

fn programs(demo: Option<DemoProfile>, json: bool, lang: Lang) -> anyhow::Result<String> {
    let scan = scan_programs(demo)?;
    if json {
        Ok(serde_json::to_string_pretty(&scan)?)
    } else {
        let t = create_provider(demo)?.topology()?;
        Ok(report::programs_to_text(&t, &scan, lang))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    fn p(args: &[&str]) -> Result<Args, String> {
        parse_args(&v(args))
    }

    #[test]
    fn valid_forms() {
        let glow = Command::Gui {
            renderer: Renderer::Glow,
        };
        let wgpu = Command::Gui {
            renderer: Renderer::Wgpu,
        };
        let cases = [
            (&[][..], glow, None),
            (&["--renderer=glow"], glow, None),
            (&["--demo"], glow, Some(DemoProfile::Mixed)),
            (&["--demo=server"], glow, Some(DemoProfile::Server)),
            (
                &["--renderer=wgpu", "--demo"],
                wgpu,
                Some(DemoProfile::Mixed),
            ),
            (&["--report"], Command::Report { json: false }, None),
            (
                &["--json", "--report"],
                Command::Report { json: true },
                None,
            ),
            (
                &["--report", "--demo=single"],
                Command::Report { json: false },
                Some(DemoProfile::Single),
            ),
            (&["--programs"], Command::Programs { json: false }, None),
            (&["--version"], Command::Version, None),
            (&["-V"], Command::Version, None),
            (&["--help"], Command::Help, None),
            (&["-h"], Command::Help, None),
        ];
        for (args, command, demo) in cases {
            let lang = None;
            assert_eq!(
                p(args),
                Ok(Args {
                    command,
                    demo,
                    lang
                }),
                "{args:?}"
            );
        }
        assert_eq!(p(&["--lang=es"]).unwrap().lang, Some(Lang::Es));
        assert_eq!(p(&["--lang=en"]).unwrap().lang, Some(Lang::En));
    }

    #[test]
    fn invalid_forms_name_the_argument() {
        for bad in [
            "--demo=xx",
            "--nothing",
            "--json",
            "--renderer=vulkan",
            "--lang=pt",
        ] {
            assert_eq!(p(&[bad]), Err(bad.to_string()));
        }
        assert!(p(&["--report", "--programs"]).is_err());
    }

    #[test]
    fn relaunches_with_wgpu_only_once() {
        assert_eq!(fallback_args(&v(&[])), Some(v(&["--renderer=wgpu"])));
        assert_eq!(
            fallback_args(&v(&["--demo=server"])),
            Some(v(&["--demo=server", "--renderer=wgpu"]))
        );
        assert_eq!(
            fallback_args(&v(&["--renderer=glow"])),
            Some(v(&["--renderer=wgpu"]))
        );
        assert_eq!(fallback_args(&v(&["--renderer=wgpu"])), None);
        assert_eq!(fallback_args(&v(&["--report"])), None);
        assert_eq!(fallback_args(&v(&["--nothing"])), None);
    }
}
