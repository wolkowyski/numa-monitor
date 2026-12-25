//! Embeds the icon and the version data in the Windows .exe.
//! `build.rs` runs on the machine that compiles: it only acts when that machine is
//! Windows and so is the target (on Linux it does nothing).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("FileDescription", "Monitor NUMA");
        res.set("ProductName", "Monitor NUMA");
        res.set("LegalCopyright", "© 2026 Braian Wolkowyski · MIT");
        if let Err(e) = res.compile() {
            println!("cargo:warning=no se pudo incrustar el ícono: {e}");
        }
    }
}
