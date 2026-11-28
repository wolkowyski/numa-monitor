//! Fuentes de datos: cada sistema operativo implementa [`NumaProvider`].

pub mod demo;
pub mod linux;

use crate::model::{Sample, Topology};

pub trait NumaProvider: Send {
    /// Nodos, CPUs de cada nodo y datos fijos del equipo.
    fn topology(&self) -> anyhow::Result<Topology>;
    /// Una medición. El uso de CPU y las tasas salen del delta con la muestra anterior,
    /// así que en la primera llamada valen `None`.
    fn sample(&mut self) -> anyhow::Result<Sample>;
}
