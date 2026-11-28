#![cfg_attr(windows, windows_subsystem = "windows")]

use numa_monitor::cli::{fallback_args, parse_args, run_report, Command};
use numa_monitor::i18n::{detect_lang, texts};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = parse_args(&args);
    if !matches!(cmd, Ok(Command::Gui { .. })) {
        attach_console();
    }
    let code = match cmd {
        Ok(Command::Gui { demo, renderer }) => match numa_monitor::ui::run_gui(demo, renderer) {
            Ok(()) => 0,
            Err(e) => {
                // Sin OpenGL 2 (máquinas virtuales, escritorio remoto): reintentar con wgpu
                // en un proceso nuevo, porque la ventana no se puede crear dos veces.
                if cfg!(windows) {
                    if let Some(retry) = fallback_args(&args) {
                        let relaunched = std::env::current_exe()
                            .and_then(|exe| std::process::Command::new(exe).args(&retry).spawn());
                        if relaunched.is_ok() {
                            std::process::exit(0);
                        }
                    }
                }
                let t = texts(detect_lang());
                show_fatal(t.start_error, &format!("{e:#}\n\n{}", t.start_error_hint));
                1
            }
        },
        Ok(Command::Report { json, demo }) => run_report(json, demo),
        Ok(Command::Version) => {
            println!("numa-monitor {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(Command::Help) => {
            println!("{}", texts(detect_lang()).cli_help);
            0
        }
        Err(msg) => {
            eprintln!("{msg}\n\n{}", texts(detect_lang()).cli_help);
            2
        }
    };
    std::process::exit(code);
}

/// El .exe de Windows es de subsistema gráfico: para que se vea el texto cuando
/// se corre desde una terminal, se engancha a la consola que lo lanzó.
#[cfg(windows)]
fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

/// Si la ventana no puede abrirse (por ejemplo, sin OpenGL), en Windows no hay
/// consola donde ver el error: se muestra un cuadro de diálogo.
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
