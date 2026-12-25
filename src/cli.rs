//! Command line arguments and the `--report` mode.

use crate::i18n::{detect_lang, texts};
use crate::provider::create_provider;
use crate::provider::demo::DemoProfile;
use crate::report;

/// What draws the window: OpenGL (light, the default) or wgpu (DirectX 12 on Windows,
/// which also works in virtual machines and remote desktop without OpenGL 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Renderer {
    #[default]
    Glow,
    Wgpu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Gui {
        demo: Option<DemoProfile>,
        renderer: Renderer,
    },
    Report {
        json: bool,
        demo: Option<DemoProfile>,
    },
    Version,
    Help,
}

/// `args` without the program name.
pub fn parse_args(args: &[String]) -> Result<Command, String> {
    let mut report = false;
    let mut json = false;
    let mut demo = None;
    let mut renderer = Renderer::Glow;
    for a in args {
        match a.as_str() {
            "--report" => report = true,
            "--json" => json = true,
            "--demo" => demo = Some(DemoProfile::Mixed),
            "-V" | "--version" => return Ok(Command::Version),
            "-h" | "--help" => return Ok(Command::Help),
            "--renderer=glow" => renderer = Renderer::Glow,
            "--renderer=wgpu" => renderer = Renderer::Wgpu,
            other => match other.strip_prefix("--demo=").map(DemoProfile::parse) {
                Some(Some(p)) => demo = Some(p),
                _ => return Err(texts(detect_lang()).cli_unknown_arg.replace("{arg}", other)),
            },
        }
    }
    if json && !report {
        return Err(texts(detect_lang())
            .cli_unknown_arg
            .replace("{arg}", "--json"));
    }
    Ok(if report {
        Command::Report { json, demo }
    } else {
        Command::Gui { demo, renderer }
    })
}

/// If the window did not open with OpenGL, the arguments to launch it again with wgpu.
/// `None` if wgpu was already tried (no endless relaunch) or if it was not the window.
pub fn fallback_args(args: &[String]) -> Option<Vec<String>> {
    match parse_args(args) {
        Ok(Command::Gui {
            renderer: Renderer::Glow,
            ..
        }) => {
            let mut out: Vec<String> = args
                .iter()
                .filter(|a| !a.starts_with("--renderer="))
                .cloned()
                .collect();
            out.push("--renderer=wgpu".into());
            Some(out)
        }
        _ => None,
    }
}

/// Prints the report and returns the exit code.
pub fn run_report(json: bool, demo: Option<DemoProfile>) -> i32 {
    let lang = detect_lang();
    let result = (|| -> anyhow::Result<String> {
        let mut p = create_provider(demo)?;
        let t = p.topology()?;
        // Two samples apart, to be able to work out the CPU use.
        p.sample()?;
        std::thread::sleep(std::time::Duration::from_millis(500));
        let s = p.sample()?;
        Ok(if json {
            report::to_json(&t, &s)
        } else {
            report::to_text(&t, &s, lang)
        })
    })();
    match result {
        Ok(out) => {
            println!("{out}");
            0
        }
        Err(e) => {
            eprintln!("{}: {e:#}", texts(lang).cli_error);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, String> {
        parse_args(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn no_arguments_open_the_window() {
        assert_eq!(
            p(&[]),
            Ok(Command::Gui {
                demo: None,
                renderer: Renderer::Glow
            })
        );
    }

    #[test]
    fn valid_forms() {
        assert_eq!(
            p(&["--report"]),
            Ok(Command::Report {
                json: false,
                demo: None
            })
        );
        assert_eq!(
            p(&["--report", "--json"]),
            Ok(Command::Report {
                json: true,
                demo: None
            })
        );
        assert_eq!(
            p(&["--json", "--report"]),
            Ok(Command::Report {
                json: true,
                demo: None
            })
        );
        assert_eq!(
            p(&["--demo"]),
            Ok(Command::Gui {
                demo: Some(DemoProfile::Mixed),
                renderer: Renderer::Glow
            })
        );
        assert_eq!(
            p(&["--demo=server"]),
            Ok(Command::Gui {
                demo: Some(DemoProfile::Server),
                renderer: Renderer::Glow
            })
        );
        assert_eq!(
            p(&["--report", "--demo=single"]),
            Ok(Command::Report {
                json: false,
                demo: Some(DemoProfile::Single)
            })
        );
        assert_eq!(p(&["--version"]), Ok(Command::Version));
        assert_eq!(p(&["-V"]), Ok(Command::Version));
        assert_eq!(p(&["--help"]), Ok(Command::Help));
        assert_eq!(p(&["-h"]), Ok(Command::Help));
    }

    #[test]
    fn invalid_forms() {
        assert!(p(&["--demo=xx"]).is_err());
        assert!(p(&["--nada"]).is_err());
        assert!(
            p(&["--json"]).is_err(),
            "--json solo tiene sentido con --report"
        );
    }

    #[test]
    fn choosing_a_renderer() {
        assert_eq!(
            p(&[]),
            Ok(Command::Gui {
                demo: None,
                renderer: Renderer::Glow
            })
        );
        assert_eq!(
            p(&["--renderer=wgpu", "--demo"]),
            Ok(Command::Gui {
                demo: Some(DemoProfile::Mixed),
                renderer: Renderer::Wgpu
            })
        );
        assert_eq!(
            p(&["--renderer=glow"]),
            Ok(Command::Gui {
                demo: None,
                renderer: Renderer::Glow
            })
        );
        assert!(p(&["--renderer=vulkan"]).is_err());
    }

    fn v(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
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
        assert_eq!(fallback_args(&v(&["--nada"])), None);
    }

    #[test]
    fn demo_report_works() {
        assert_eq!(run_report(false, Some(DemoProfile::Mixed)), 0);
        assert_eq!(run_report(true, Some(DemoProfile::Server)), 0);
    }
}
