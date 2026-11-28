//! Textos de la app en español e inglés.
//!
//! `Texts` se arma con una macro para que el compilador exija cada texto en los
//! dos idiomas y para poder recorrerlos todos en los tests.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Es,
    En,
}

/// Idioma a partir de un locale tipo `es-AR` o `en_US.UTF-8`.
pub fn lang_from_locale(locale: &str) -> Lang {
    if locale
        .get(..2)
        .is_some_and(|p| p.eq_ignore_ascii_case("es"))
    {
        Lang::Es
    } else {
        Lang::En
    }
}

/// Idioma del sistema: español si el locale empieza con `es`, si no inglés.
pub fn detect_lang() -> Lang {
    sys_locale::get_locale()
        .map(|l| lang_from_locale(&l))
        .unwrap_or(Lang::En)
}

macro_rules! texts {
    ($($field:ident),* $(,)?) => {
        pub struct Texts {
            $(pub $field: &'static str,)*
        }

        impl Texts {
            /// Todos los textos, para los tests.
            pub fn all(&self) -> Vec<(&'static str, &'static str)> {
                vec![$((stringify!($field), self.$field),)*]
            }
        }
    };
}

texts! {
    verdict_memory_only_one,
    verdict_memory_only_many,
    verdict_memory_only_detail,
    verdict_multi,
    verdict_multi_detail,
    verdict_single,
    verdict_single_detail,
    warn_cpus_no_memory,
    warn_cpus_no_memory_detail,
    report_title,
    label_os,
    label_cpu,
    label_threads,
    label_verdict,
    label_node,
    label_nodes,
    col_threads,
    col_total,
    col_used,
    col_available,
    col_cached,
    label_distances,
    memory_only,
    generated_by,
    col_cpu,
    cli_help,
    cli_unknown_arg,
    cli_error,
}

pub const ES: Texts = Texts {
    verdict_memory_only_one: "NUMA activo: el nodo {nodes} es de solo memoria",
    verdict_memory_only_many: "NUMA activo: los nodos {nodes} son de solo memoria",
    verdict_memory_only_detail: "El sistema ve {n} nodos. Los nodos de solo memoria no tienen núcleos propios: es lo típico de la RAM mezclada (por ejemplo 32 + 16 GB) con la opción de BIOS activada. El sistema usa primero la memoria del nodo con núcleos, que es la más rápida, y deja la otra para cuando haga falta.",
    verdict_multi: "NUMA activo: {n} nodos con CPU y memoria",
    verdict_multi_detail: "Cada nodo tiene sus propios núcleos y su propia memoria. Es lo típico de servidores de varios sockets, de Threadripper/EPYC con NPS y de Intel con SNC.",
    verdict_single: "El sistema ve un solo nodo",
    verdict_single_detail: "La opción NUMA está desactivada o tu equipo no la tiene. Para activarla, buscá en la BIOS \"Mixed DIMM config extended NUMA domain\" (AMD con RAM mezclada), \"NPS\" (Threadripper/EPYC) o \"SNC\" (Intel), o desactivá \"Node interleaving\" (servidores).",
    warn_cpus_no_memory: "Nodos con núcleos pero sin memoria: {nodes}",
    warn_cpus_no_memory_detail: "Es una configuración poco común: puede ser un módulo de RAM que no se detectó o una opción de BIOS que separa núcleos sin memoria. Esos núcleos siempre usan la memoria de otro nodo, que es más lenta.",
    report_title: "Reporte de Monitor NUMA",
    label_os: "Sistema",
    label_cpu: "Procesador",
    label_threads: "Hilos lógicos",
    label_verdict: "Veredicto",
    label_node: "Nodo",
    label_nodes: "Nodos",
    col_threads: "Hilos",
    col_total: "Total",
    col_used: "En uso",
    col_available: "Disponible",
    col_cached: "Caché",
    label_distances: "Distancias NUMA (10 = local)",
    memory_only: "solo memoria",
    generated_by: "Generado por Monitor NUMA",
    col_cpu: "CPU prom.",
    cli_help: "Monitor NUMA: nodos NUMA, RAM y CPU por nodo en vivo.

Uso: numa-monitor [opciones]

Sin opciones abre la ventana.

Opciones:
  --report            Imprime un reporte de la PC y sale
  --report --json     Lo mismo, en JSON
  --demo[=perfil]     Usa datos simulados: mixed (por defecto), single, server
  -V, --version       Muestra la versión
  -h, --help          Muestra esta ayuda",
    cli_unknown_arg: "Argumento desconocido: {arg}",
    cli_error: "Error",
};

pub const EN: Texts = Texts {
    verdict_memory_only_one: "NUMA active: node {nodes} is memory-only",
    verdict_memory_only_many: "NUMA active: nodes {nodes} are memory-only",
    verdict_memory_only_detail: "The system sees {n} nodes. Memory-only nodes have no cores of their own: this is typical of mixed RAM (for example 32 + 16 GB) with the BIOS option enabled. The system fills the memory of the node with cores first, which is the fastest, and keeps the rest for when it is needed.",
    verdict_multi: "NUMA active: {n} nodes with CPU and memory",
    verdict_multi_detail: "Each node has its own cores and its own memory. This is typical of multi-socket servers, Threadripper/EPYC with NPS and Intel with SNC.",
    verdict_single: "The system sees a single node",
    verdict_single_detail: "NUMA is disabled or your machine does not support it. To enable it, look in the BIOS for \"Mixed DIMM config extended NUMA domain\" (AMD with mixed RAM), \"NPS\" (Threadripper/EPYC) or \"SNC\" (Intel), or disable \"Node interleaving\" (servers).",
    warn_cpus_no_memory: "Nodes with cores but no memory: {nodes}",
    warn_cpus_no_memory_detail: "This is an unusual setup: a RAM module may not have been detected, or a BIOS option splits cores without memory. Those cores always use another node's memory, which is slower.",
    report_title: "NUMA Monitor report",
    label_os: "System",
    label_cpu: "Processor",
    label_threads: "Logical threads",
    label_verdict: "Verdict",
    label_node: "Node",
    label_nodes: "Nodes",
    col_threads: "Threads",
    col_total: "Total",
    col_used: "In use",
    col_available: "Available",
    col_cached: "Cache",
    label_distances: "NUMA distances (10 = local)",
    memory_only: "memory only",
    generated_by: "Generated by NUMA Monitor",
    col_cpu: "Avg CPU",
    cli_help: "NUMA Monitor: live NUMA nodes, RAM and CPU per node.

Usage: numa-monitor [options]

With no options it opens the window.

Options:
  --report            Print a report of this PC and exit
  --report --json     The same, as JSON
  --demo[=profile]    Use simulated data: mixed (default), single, server
  -V, --version       Show the version
  -h, --help          Show this help",
    cli_unknown_arg: "Unknown argument: {arg}",
    cli_error: "Error",
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::Es => &ES,
        Lang::En => &EN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textos_completos() {
        for t in [&ES, &EN] {
            for (name, value) in t.all() {
                assert!(!value.trim().is_empty(), "texto vacío: {name}");
            }
        }
    }

    #[test]
    fn idioma_desde_locale() {
        assert_eq!(lang_from_locale("es-AR"), Lang::Es);
        assert_eq!(lang_from_locale("es_ES.UTF-8"), Lang::Es);
        assert_eq!(lang_from_locale("ES"), Lang::Es);
        assert_eq!(lang_from_locale("en-US"), Lang::En);
        assert_eq!(lang_from_locale("pt-BR"), Lang::En);
        assert_eq!(lang_from_locale(""), Lang::En);
    }
}
