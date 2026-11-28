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
    app_title,
    tab_summary,
    tab_history,
    tab_topology,
    tab_numastat,
    copy_report,
    copied,
    interval,
    always_on_top,
    record_csv,
    stop_csv,
    csv_folder,
    open_folder,
    recording_to,
    csv_error,
    updated_ago,
    waiting,
    read_error,
    start_error,
    legend_used,
    legend_cache,
    legend_free,
    legend_modified,
    legend_available,
    threads_n,
    cpu_avg,
    cpu_tooltip,
    memory_only_card,
    total_unknown,
    settings,
    language,
    lang_auto,
    theme,
    theme_dark,
    theme_light,
    history_window,
    minutes_n,
    about,
    project_page,
    detail_show,
    detail_hide,
    chart_mem,
    chart_cpu,
    chart_x,
    chart_show,
    collecting,
    topo_memory,
    topo_threads,
    topo_hint,
    distances_hint,
    no_distances,
    numastat_intro,
    ns_hit,
    ns_hit_help,
    ns_miss,
    ns_miss_help,
    ns_other,
    ns_other_help,
    ns_local,
    ns_local_help,
    start_error_hint,
    unknown,
    live_all_fast,
    live_mem_only_in_use,
    live_cpu_full,
    live_spilling,
    live_spilling_detail,
    live_mixed_numa_off,
    live_mixed_numa_off_detail,
    live_even,
    live_one_channel,
    live_busiest,
    live_desc_single_channel,
    live_desc_memory_only,
    mem_title,
    mem_empty,
    mem_size_unknown,
    mem_split,
    mem_needs_root,
    mem_not_supported,
    mem_error,
    mem_col_slot,
    mem_col_channel,
    mem_col_size,
    mem_col_type,
    mem_col_speed,
    mem_col_maker,
    mem_col_model,
    tab_memory,
    mem_expl_split,
    mem_expl_numa_off,
    mem_expl_mismatch,
    mem_expl_cannot_check,
    mem_expl_even,
    mem_expl_one_channel,
    mem_expl_many,
    mem_expl_unrecognized,
    legend_dual,
    legend_single,
    mem_source_smbios,
    mem_source_udev,
    mem_source_demo,
    mem_speed_max,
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
  --renderer=wgpu     Windows: dibuja con DirectX 12 en vez de OpenGL
  -V, --version       Muestra la versión
  -h, --help          Muestra esta ayuda",
    cli_unknown_arg: "Argumento desconocido: {arg}",
    cli_error: "Error",
    app_title: "Monitor NUMA",
    tab_summary: "Resumen",
    tab_history: "Historial",
    tab_topology: "Topología",
    tab_numastat: "Estadísticas NUMA",
    copy_report: "Copiar reporte",
    copied: "¡Copiado! Pegalo en un foro o issue",
    interval: "Intervalo",
    always_on_top: "Siempre visible",
    record_csv: "Grabar CSV",
    stop_csv: "Detener grabación",
    csv_folder: "Carpeta",
    open_folder: "Abrir carpeta",
    recording_to: "Grabando en {path}",
    csv_error: "No se pudo grabar el CSV: {err}",
    updated_ago: "Actualizado hace {s} s",
    waiting: "Esperando la primera medición…",
    read_error: "Error al leer los datos: {err}",
    start_error: "No se pudo iniciar el monitor",
    legend_used: "en uso",
    legend_cache: "caché",
    legend_free: "libre",
    legend_modified: "modificada",
    legend_available: "disponible",
    threads_n: "{n} hilos",
    cpu_avg: "Promedio",
    cpu_tooltip: "CPU {n}: {pct}",
    memory_only_card: "Nodo de solo memoria: no tiene núcleos propios. Los programas lo usan cuando se llena la memoria del nodo con núcleos.",
    total_unknown: "El sistema no informa el total de este nodo",
    settings: "Ajustes",
    language: "Idioma",
    lang_auto: "Automático (del sistema)",
    theme: "Tema",
    theme_dark: "Oscuro",
    theme_light: "Claro",
    history_window: "Ventana del historial",
    minutes_n: "{n} min",
    about: "Hecho por Braian Wolkowyski · licencia MIT",
    project_page: "Página del proyecto",
    detail_show: "Ver explicación",
    detail_hide: "Ocultar explicación",
    chart_mem: "Uso de RAM por nodo (%)",
    chart_cpu: "Uso de CPU por nodo (%)",
    chart_x: "segundos",
    chart_show: "Mostrar",
    collecting: "Juntando datos…",
    topo_memory: "Memoria",
    topo_threads: "Hilos",
    topo_hint: "Cada recuadro es un nodo NUMA: sus hilos de CPU y la memoria que tiene cerca. Los nodos con borde punteado son de solo memoria.",
    distances_hint: "10 es el acceso a la memoria del propio nodo. Cuanto más alto el número, más lento es llegar a esa memoria.",
    no_distances: "Windows no informa las distancias entre nodos.",
    numastat_intro: "Cómo reparte Linux la memoria entre nodos, por segundo. Si casi todo es local, los programas están usando la memoria más cercana.",
    ns_hit: "Aciertos/s",
    ns_hit_help: "Memoria que se pidió en este nodo y se consiguió en este nodo.",
    ns_miss: "Fallos/s",
    ns_miss_help: "Memoria que se quiso en otro nodo pero terminó acá porque allá no había lugar.",
    ns_other: "De otro nodo/s",
    ns_other_help: "Memoria de este nodo usada por procesos que corren en otro nodo.",
    ns_local: "% local",
    ns_local_help: "Parte de la memoria de este nodo que usan procesos del propio nodo.",
    start_error_hint: "Si estás en una máquina virtual o por escritorio remoto, puede faltar aceleración gráfica. El reporte por consola funciona igual: numa-monitor --report",
    unknown: "Desconocido",
    live_all_fast: "Ahora: todo entra en la RAM rápida (nodo {cpu_node} al {pct}). El nodo {mem_node} tiene {used} en uso.",
    live_mem_only_in_use: "Ahora: nodo {cpu_node} al {pct}. El nodo {mem_node}, {mem_desc}, tiene {used} en uso.",
    live_cpu_full: "Ahora: el nodo {cpu_node} está casi lleno ({pct}), pero todavía no usa el nodo {mem_node}.",
    live_spilling: "Ahora: el nodo {cpu_node} está casi lleno ({pct}) y los programas ya usan {used} del nodo {mem_node}, {mem_desc}.",
    live_spilling_detail: "El sistema usa primero la memoria del nodo {cpu_node} y pasa al nodo {mem_node} cuando se llena. Es normal con muchos programas abiertos; si pasa mientras jugás, cerrá lo que no uses.",
    live_mixed_numa_off: "Tenés RAM mezclada ({small} + {large}) y NUMA desactivado: {dual} corren en doble canal y {single} en un solo canal.",
    live_mixed_numa_off_detail: "Algunas placas permiten separar la parte de un solo canal como un nodo NUMA aparte, para que el sistema use primero la rápida. En placas AMD AM5 la opción se llama \"Mixed DIMM config extended NUMA domain\".",
    live_even: "Tu RAM es pareja: toda corre en doble canal y no hace falta NUMA.",
    live_one_channel: "Toda la RAM está en un solo canal. Con un módulo en cada canal rendiría más.",
    live_busiest: "Ahora: el nodo más cargado es el {node} ({pct}).",
    live_desc_single_channel: "de un solo canal",
    live_desc_memory_only: "de solo memoria",
    mem_title: "Módulos de RAM",
    mem_empty: "vacío",
    mem_size_unknown: "tamaño desconocido",
    mem_split: "Doble canal: {dual} · Un solo canal: {single}",
    mem_needs_root: "Linux solo deja leer los módulos de RAM a root. Para verlos: sudo numa-monitor --report",
    mem_not_supported: "Este sistema no informa los módulos de RAM.",
    mem_error: "No se pudieron leer los módulos de RAM: {err}",
    mem_col_slot: "Slot",
    mem_col_channel: "Canal",
    mem_col_size: "Tamaño",
    mem_col_type: "Tipo",
    mem_col_speed: "Velocidad",
    mem_col_maker: "Fabricante",
    mem_col_model: "Modelo",
    tab_memory: "Memoria",
    mem_expl_split: "De tus {total}, {dual} corren en doble canal y forman el nodo {cpu_node}, junto con los núcleos. Los {single} que sobran del canal más grande corren en un solo canal y forman el nodo {mem_node}, de solo memoria. El sistema usa primero el nodo {cpu_node}, que es el más rápido.",
    mem_expl_numa_off: "{dual} corren en doble canal y {single} en un solo canal. Con NUMA desactivado el sistema ve todo como un solo bloque y no sabe cuál parte es la rápida.",
    mem_expl_cannot_check: "Por los módulos, {dual} deberían correr en doble canal y {single} en un solo canal, pero no se pudo comparar con los nodos porque el sistema no informa su tamaño.",
    mem_expl_mismatch: "Por los módulos, {dual} deberían correr en doble canal y {single} en un solo canal, pero los nodos que ve el sistema no coinciden con ese reparto, así que no se afirma cuál nodo es cuál.",
    mem_expl_even: "Los dos canales tienen la misma capacidad, así que toda la RAM ({total}) corre en doble canal.",
    mem_expl_one_channel: "Todos los módulos están en el mismo canal: la RAM corre en un solo canal.",
    mem_expl_many: "Hay módulos en más de dos canales. El reparto entre doble canal y un solo canal solo se calcula con dos.",
    mem_expl_unrecognized: "Esta placa nombra los canales de una forma que la app todavía no interpreta con seguridad, así que muestra los módulos tal cual, sin sacar conclusiones.",
    legend_dual: "doble canal",
    legend_single: "un solo canal",
    mem_source_smbios: "Fuente: tabla SMBIOS del firmware",
    mem_source_udev: "Fuente: base de datos de udev",
    mem_source_demo: "Fuente: datos simulados (demo)",
    mem_speed_max: "máx. {v}",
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
  --renderer=wgpu     Windows: draw with DirectX 12 instead of OpenGL
  -V, --version       Show the version
  -h, --help          Show this help",
    cli_unknown_arg: "Unknown argument: {arg}",
    cli_error: "Error",
    app_title: "NUMA Monitor",
    tab_summary: "Summary",
    tab_history: "History",
    tab_topology: "Topology",
    tab_numastat: "NUMA statistics",
    copy_report: "Copy report",
    copied: "Copied! Paste it in a forum or issue",
    interval: "Interval",
    always_on_top: "Always on top",
    record_csv: "Record CSV",
    stop_csv: "Stop recording",
    csv_folder: "Folder",
    open_folder: "Open folder",
    recording_to: "Recording to {path}",
    csv_error: "Could not record the CSV: {err}",
    updated_ago: "Updated {s} s ago",
    waiting: "Waiting for the first reading…",
    read_error: "Error reading data: {err}",
    start_error: "Could not start the monitor",
    legend_used: "in use",
    legend_cache: "cache",
    legend_free: "free",
    legend_modified: "modified",
    legend_available: "available",
    threads_n: "{n} threads",
    cpu_avg: "Average",
    cpu_tooltip: "CPU {n}: {pct}",
    memory_only_card: "Memory-only node: it has no cores of its own. Programs use it once the memory of the node with cores fills up.",
    total_unknown: "The system does not report this node's total",
    settings: "Settings",
    language: "Language",
    lang_auto: "Automatic (system)",
    theme: "Theme",
    theme_dark: "Dark",
    theme_light: "Light",
    history_window: "History window",
    minutes_n: "{n} min",
    about: "Made by Braian Wolkowyski · MIT license",
    project_page: "Project page",
    detail_show: "Show explanation",
    detail_hide: "Hide explanation",
    chart_mem: "RAM use per node (%)",
    chart_cpu: "CPU use per node (%)",
    chart_x: "seconds",
    chart_show: "Show",
    collecting: "Collecting data…",
    topo_memory: "Memory",
    topo_threads: "Threads",
    topo_hint: "Each box is a NUMA node: its CPU threads and the memory close to it. Dashed nodes are memory-only.",
    distances_hint: "10 is access to the node's own memory. The higher the number, the slower it is to reach that memory.",
    no_distances: "Windows does not report distances between nodes.",
    numastat_intro: "How Linux places memory across nodes, per second. If almost everything is local, programs are using the closest memory.",
    ns_hit: "Hits/s",
    ns_hit_help: "Memory intended for this node that was allocated here.",
    ns_miss: "Misses/s",
    ns_miss_help: "Memory intended for another node that ended up here because that node was full.",
    ns_other: "From other node/s",
    ns_other_help: "Memory on this node used by processes running on another node.",
    ns_local: "% local",
    ns_local_help: "Share of this node's memory used by processes on the same node.",
    start_error_hint: "On a virtual machine or over remote desktop, graphics acceleration may be missing. The console report still works: numa-monitor --report",
    unknown: "Unknown",
    live_all_fast: "Now: everything fits in the fast RAM (node {cpu_node} at {pct}). Node {mem_node} has {used} in use.",
    live_mem_only_in_use: "Now: node {cpu_node} at {pct}. Node {mem_node}, {mem_desc}, has {used} in use.",
    live_cpu_full: "Now: node {cpu_node} is almost full ({pct}), but node {mem_node} is not in use yet.",
    live_spilling: "Now: node {cpu_node} is almost full ({pct}) and programs already use {used} of node {mem_node}, {mem_desc}.",
    live_spilling_detail: "The system uses the memory of node {cpu_node} first and moves to node {mem_node} when it fills up. This is normal with many programs open; if it happens while gaming, close what you are not using.",
    live_mixed_numa_off: "You have mixed RAM ({small} + {large}) and NUMA disabled: {dual} runs in dual channel and {single} in single channel.",
    live_mixed_numa_off_detail: "Some boards can split the single-channel part off as a separate NUMA node, so the system uses the fast part first. On AMD AM5 boards the option is called \"Mixed DIMM config extended NUMA domain\".",
    live_even: "Your RAM is balanced: all of it runs in dual channel and NUMA is not needed.",
    live_one_channel: "All the RAM is on a single channel. With one module in each channel it would perform better.",
    live_busiest: "Now: the busiest node is {node} ({pct}).",
    live_desc_single_channel: "the single-channel part",
    live_desc_memory_only: "which is memory-only",
    mem_title: "Memory modules",
    mem_empty: "empty",
    mem_size_unknown: "unknown size",
    mem_split: "Dual channel: {dual} · Single channel: {single}",
    mem_needs_root: "Linux only lets root read the RAM modules. To see them: sudo numa-monitor --report",
    mem_not_supported: "This system does not report the RAM modules.",
    mem_error: "Could not read the RAM modules: {err}",
    mem_col_slot: "Slot",
    mem_col_channel: "Channel",
    mem_col_size: "Size",
    mem_col_type: "Type",
    mem_col_speed: "Speed",
    mem_col_maker: "Manufacturer",
    mem_col_model: "Model",
    tab_memory: "Memory",
    mem_expl_split: "Of your {total}, {dual} run in dual channel and form node {cpu_node}, together with the cores. The {single} left over from the larger channel run in single channel and form node {mem_node}, which is memory-only. The system uses node {cpu_node} first, since it is the fastest.",
    mem_expl_numa_off: "{dual} run in dual channel and {single} in single channel. With NUMA disabled the system sees it all as one block and does not know which part is the fast one.",
    mem_expl_cannot_check: "From the modules, {dual} should run in dual channel and {single} in single channel, but this could not be compared with the nodes because the system does not report their size.",
    mem_expl_mismatch: "From the modules, {dual} should run in dual channel and {single} in single channel, but the nodes the system sees do not match that split, so no node is labeled.",
    mem_expl_even: "Both channels have the same capacity, so all the RAM ({total}) runs in dual channel.",
    mem_expl_one_channel: "All modules are on the same channel: the RAM runs in single channel.",
    mem_expl_many: "There are modules on more than two channels. The split between dual and single channel is only computed with two.",
    mem_expl_unrecognized: "This board names its channels in a way the app does not interpret safely yet, so it shows the modules as they are, without drawing conclusions.",
    legend_dual: "dual channel",
    legend_single: "single channel",
    mem_source_smbios: "Source: firmware SMBIOS table",
    mem_source_udev: "Source: udev database",
    mem_source_demo: "Source: simulated data (demo)",
    mem_speed_max: "max {v}",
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
