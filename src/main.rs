#![cfg_attr(windows, windows_subsystem = "windows")]

use numa_monitor::cli::{parse_args, run_report, Command};
use numa_monitor::i18n::{detect_lang, texts};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = parse_args(&args);
    if !matches!(cmd, Ok(Command::Gui { .. })) {
        attach_console();
    }
    let code = match cmd {
        Ok(Command::Gui { demo }) => {
            let _ = demo;
            eprintln!("La interfaz gráfica todavía no está lista; probá --report");
            0
        }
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
