//! Incrusta el ícono y los datos de versión en el .exe de Windows.
//! `build.rs` corre en la máquina que compila: solo se hace cuando esa máquina es
//! Windows y el destino también (en Linux no hace nada).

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
