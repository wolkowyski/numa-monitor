#![cfg_attr(windows, windows_subsystem = "windows")]

use numa_monitor::cli::{self, fallback_args, parse_args, Command};
use numa_monitor::i18n::{detect_lang, texts};
use numa_monitor::ui::run_gui;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(match parse_args(&args) {
        Ok(parsed) => match parsed.command {
            Command::Gui { renderer } => match run_gui(parsed.demo, renderer, parsed.lang) {
                Ok(()) => 0,
                Err(e) => window_failed(&args, &e),
            },
            _ => {
                attach_console();
                cli::run(&parsed)
            }
        },
        Err(unknown) => {
            attach_console();
            let t = texts(detect_lang());
            let error = t.cli_unknown_arg.replace("{arg}", &unknown);
            eprintln!("{error}\n\n{}", t.cli_help);
            2
        }
    });
}

/// No OpenGL 2 (virtual machines, remote desktop): try again with wgpu in a new
/// process, because the window cannot be created twice.
fn window_failed(args: &[String], error: &anyhow::Error) -> i32 {
    if cfg!(windows) {
        if let Some(retry) = fallback_args(args) {
            let relaunched = std::env::current_exe()
                .and_then(|exe| std::process::Command::new(exe).args(&retry).spawn());
            if relaunched.is_ok() {
                return 0;
            }
        }
    }
    let t = texts(detect_lang());
    show_fatal(
        t.start_error,
        &format!("{error:#}\n\n{}", t.start_error_hint),
    );
    1
}

/// The Windows .exe belongs to the graphical subsystem: to show text when it runs
/// from a terminal, it attaches to the console that launched it.
#[cfg(windows)]
fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

/// When the window cannot open (no OpenGL, for example), Windows has no console
/// to show the error: a dialog box does it.
#[cfg(windows)]
fn show_fatal(title: &str, msg: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(msg),
            &HSTRING::from(title),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_fatal(title: &str, msg: &str) {
    eprintln!("{title}: {msg}");
}
