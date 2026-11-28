//! Fuentes de datos: cada sistema operativo implementa [`NumaProvider`].

pub mod demo;
pub mod linux;
pub mod win;

use crate::model::{Sample, Topology};

pub trait NumaProvider: Send {
    /// Nodos, CPUs de cada nodo y datos fijos del equipo.
    fn topology(&self) -> anyhow::Result<Topology>;
    /// Una medición. El uso de CPU y las tasas salen del delta con la muestra anterior,
    /// así que en la primera llamada valen `None`.
    fn sample(&mut self) -> anyhow::Result<Sample>;
}

/// El proveedor del sistema operativo actual, o el demo si se pidió.
pub fn create_provider(demo: Option<demo::DemoProfile>) -> anyhow::Result<Box<dyn NumaProvider>> {
    if let Some(profile) = demo {
        return Ok(Box::new(demo::DemoProvider::new(profile, seed())));
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(linux::LinuxProvider::new()))
    }
    #[cfg(windows)]
    {
        Ok(Box::new(win::WindowsProvider::new()?))
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        anyhow::bail!("este sistema operativo todavía no está soportado")
    }
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}
