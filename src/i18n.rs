//! The texts of the app, in Spanish and English.
//!
//! Each entry has both languages side by side: the compiler rejects one without the other.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Es,
    En,
}

/// Language from a locale such as `es-AR` or `en_US.UTF-8`.
fn lang_from_locale(locale: &str) -> Lang {
    match locale.get(..2) {
        Some(code) if code.eq_ignore_ascii_case("es") => Lang::Es,
        _ => Lang::En,
    }
}

/// Language of the system: Spanish if the locale starts with `es`, English otherwise.
pub fn detect_lang() -> Lang {
    sys_locale::get_locale().map_or(Lang::En, |l| lang_from_locale(&l))
}

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::Es => &ES,
        Lang::En => &EN,
    }
}

macro_rules! texts {
    ($($name:ident: $es:literal, $en:literal;)*) => {
        pub struct Texts {
            $(pub $name: &'static str,)*
        }

        const ES: Texts = Texts { $($name: $es,)* };
        const EN: Texts = Texts { $($name: $en,)* };

        #[cfg(test)]
        const PAIRS: &[(&str, &str, &str)] = &[$((stringify!($name), $es, $en),)*];
    };
}

texts! {
    app_title: "Monitor NUMA", "NUMA Monitor";
    unknown: "Desconocido", "Unknown";

    // Verdict
    verdict_memory_only_one:
        "NUMA activo: el nodo {nodes} es de solo memoria",
        "NUMA active: node {nodes} is memory-only";
    verdict_memory_only_many:
        "NUMA activo: los nodos {nodes} son de solo memoria",
        "NUMA active: nodes {nodes} are memory-only";
    verdict_memory_only_detail:
        "El sistema ve {n} nodos. Los de solo memoria no tienen núcleos propios: es lo típico de la RAM mezclada (por ejemplo 32 + 16 GB) con la opción de BIOS activada. El sistema usa primero la memoria del nodo que tiene los núcleos y deja la otra para cuando haga falta.",
        "The system sees {n} nodes. Memory-only nodes have no cores of their own: this is typical of mixed RAM (for example 32 + 16 GB) with the BIOS option enabled. The system uses the memory of the node with the cores first and keeps the rest for when it is needed.";
    verdict_multi:
        "NUMA activo: {n} nodos con CPU y memoria",
        "NUMA active: {n} nodes with CPU and memory";
    verdict_multi_detail:
        "Cada nodo tiene sus propios núcleos y su propia memoria. Es lo típico de servidores de varios sockets, de Threadripper y EPYC con NPS y de Intel con SNC.",
        "Each node has its own cores and its own memory. This is typical of multi-socket servers, Threadripper and EPYC with NPS and Intel with SNC.";
    verdict_uneven:
        "NUMA activo: {n} nodos con CPU",
        "NUMA active: {n} nodes with CPU";
    verdict_uneven_detail:
        "Cada nodo tiene sus propios núcleos, pero no todos tienen memoria.",
        "Each node has its own cores, but not all of them have memory.";
    verdict_single:
        "El sistema ve un solo nodo",
        "The system sees a single node";
    verdict_single_detail:
        "La opción NUMA está desactivada o tu equipo no la tiene. Para activarla, buscá en la BIOS \"Mixed DIMM config extended NUMA domain\" (AMD con RAM mezclada), \"NPS\" (Threadripper y EPYC) o \"SNC\" (Intel), o desactivá \"Node interleaving\" (servidores).",
        "NUMA is disabled or your machine does not have it. To enable it, look in the BIOS for \"Mixed DIMM config extended NUMA domain\" (AMD with mixed RAM), \"NPS\" (Threadripper and EPYC) or \"SNC\" (Intel), or disable \"Node interleaving\" (servers).";
    warn_cpus_no_memory:
        "Nodos con núcleos pero sin memoria: {nodes}",
        "Nodes with cores but no memory: {nodes}";
    warn_cpus_no_memory_detail:
        "Es poco común: puede ser un módulo de RAM que no se detectó o una opción de BIOS que separa núcleos sin memoria. Esos núcleos siempre usan la memoria de otro nodo, que les queda más lejos.",
        "This is unusual: a RAM module may not have been detected, or a BIOS option splits cores without memory. Those cores always use the memory of another node, which is farther away.";

    // Right now
    live_all_fast:
        "Todo entra en la RAM rápida: el nodo {cpu_node} está al {pct}. El nodo {mem_node} tiene {used} en uso.",
        "Everything fits in the fast RAM: node {cpu_node} is at {pct}. Node {mem_node} has {used} in use.";
    live_all_near:
        "Todo entra en el nodo {cpu_node}, el que tiene los núcleos: está al {pct}. El nodo {mem_node} tiene {used} en uso.",
        "Everything fits in node {cpu_node}, the one with the cores: it is at {pct}. Node {mem_node} has {used} in use.";
    live_mem_only_in_use:
        "El nodo {cpu_node} está al {pct}. El nodo {mem_node}, {mem_desc}, tiene {used} en uso.",
        "Node {cpu_node} is at {pct}. Node {mem_node}, {mem_desc}, has {used} in use.";
    live_cpu_full:
        "El nodo {cpu_node} está casi lleno ({pct}), pero todavía no se usa el nodo {mem_node}.",
        "Node {cpu_node} is almost full ({pct}), but node {mem_node} is not in use yet.";
    live_spilling:
        "El nodo {cpu_node} está casi lleno ({pct}) y ya hay {used} en el nodo {mem_node}, {mem_desc}.",
        "Node {cpu_node} is almost full ({pct}) and {used} already went to node {mem_node}, {mem_desc}.";
    live_spilling_detail:
        "El sistema usa primero la memoria del nodo {cpu_node} y pasa al nodo {mem_node} cuando se llena. Es normal con muchos programas abiertos. Si pasa mientras jugás, cerrá lo que no uses: la pestaña Programas muestra qué ocupa cada nodo.",
        "The system uses the memory of node {cpu_node} first and moves on to node {mem_node} when it fills up. This is normal with many programs open. If it happens while gaming, close what you are not using: the Programs tab shows what fills each node.";
    live_mixed_numa_off:
        "Tenés RAM mezclada ({small} + {large}) y NUMA desactivado: {dual} corren en doble canal y {single} en un solo canal.",
        "You have mixed RAM ({small} + {large}) and NUMA disabled: {dual} run in dual channel and {single} in single channel.";
    live_mixed_numa_off_detail:
        "Algunas placas permiten separar la parte de un solo canal como un nodo NUMA aparte, para que el sistema use primero la rápida. En placas AMD AM5 la opción se llama \"Mixed DIMM config extended NUMA domain\".",
        "Some boards can split the single-channel part off as a separate NUMA node, so the system uses the fast part first. On AMD AM5 boards the option is called \"Mixed DIMM config extended NUMA domain\".";
    live_even:
        "Tu RAM es pareja: toda corre en doble canal y no hace falta NUMA.",
        "Your RAM is balanced: all of it runs in dual channel and NUMA is not needed.";
    live_one_channel:
        "Toda la RAM está en un solo canal. Con un módulo en cada canal rendiría más.",
        "All the RAM is on a single channel. With a module in each channel it would perform better.";
    live_busiest:
        "El nodo más cargado es el {node}, al {pct}.",
        "The busiest node is {node}, at {pct}.";
    live_desc_single_channel: "de un solo canal", "the single-channel part";
    live_desc_memory_only: "de solo memoria", "which is memory-only";

    // Report
    report_title: "Reporte de Monitor NUMA", "NUMA Monitor report";
    label_os: "Sistema", "System";
    label_cpu: "Procesador", "Processor";
    label_threads: "Hilos lógicos", "Logical threads";
    label_node: "Nodo", "Node";
    label_distances: "Distancias NUMA (10 = local)", "NUMA distances (10 = local)";
    col_threads: "Hilos", "Threads";
    col_total: "Total", "Total";
    col_used: "En uso", "In use";
    col_available: "Disponible", "Available";
    col_cached: "Caché", "Cache";
    col_free: "Libre", "Free";
    col_modified: "Modificada", "Modified";
    col_peak: "Pico", "Peak";
    col_cpu: "CPU promedio", "Average CPU";
    memory_only: "solo memoria", "memory only";
    generated_by: "Generado por Monitor NUMA", "Generated by NUMA Monitor";

    // Command line
    cli_help:
"Monitor NUMA: nodos NUMA, con la RAM y el CPU de cada uno en vivo.

Uso: numa-monitor [opciones]

Sin opciones abre la ventana.

Opciones:
  --report            Imprime un reporte de la PC y sale
  --programs          Imprime cuánta memoria tiene cada programa en cada nodo y sale
  --json              Con --report o --programs: lo mismo, en JSON
  --demo[=perfil]     Usa datos simulados: mixed (por defecto), single, server
  --lang=es|en        Idioma (por defecto, el del sistema)
  --renderer=wgpu     Windows: dibuja con DirectX 12 en vez de OpenGL
  -V, --version       Muestra la versión
  -h, --help          Muestra esta ayuda",
"NUMA Monitor: NUMA nodes, with the RAM and CPU of each one, live.

Usage: numa-monitor [options]

With no options it opens the window.

Options:
  --report            Print a report of this PC and exit
  --programs          Print how much memory each program has on each node and exit
  --json              With --report or --programs: the same, as JSON
  --demo[=profile]    Use simulated data: mixed (default), single, server
  --lang=es|en        Language (by default, the one of the system)
  --renderer=wgpu     Windows: draw with DirectX 12 instead of OpenGL
  -V, --version       Show the version
  -h, --help          Show this help";
    cli_unknown_arg: "Argumento desconocido: {arg}", "Unknown argument: {arg}";
    cli_error: "Error", "Error";

    // Window
    tab_nodes: "Nodos", "Nodes";
    tab_history: "Historial", "History";
    tab_modules: "Módulos", "Modules";
    tab_programs: "Programas", "Programs";
    tab_traffic: "Accesos", "Accesses";
    copy_report: "Copiar reporte", "Copy report";
    copied: "Reporte copiado", "Report copied";
    mini_open: "Vista mini", "Mini view";
    mini_close: "Ventana completa", "Full window";
    verdict_help: "Qué significa", "What it means";
    interval: "Medir cada", "Measure every";
    always_on_top: "Siempre visible", "Always on top";
    record_csv: "Grabar CSV", "Record CSV";
    stop_csv: "Detener grabación", "Stop recording";
    open_folder: "Abrir carpeta", "Open folder";
    recording_to: "Grabando en {path}", "Recording to {path}";
    csv_error:
        "No se pudo grabar. Elegí otra carpeta en Ajustes. {err}",
        "Could not record. Choose another folder in Settings. {err}";
    updated_ago: "Actualizado hace {s}\u{a0}s", "Updated {s}\u{a0}s ago";
    stale: "Sin datos nuevos desde hace {s}\u{a0}s", "No new data for {s}\u{a0}s";
    waiting: "Leyendo los nodos…", "Reading the nodes…";
    read_error: "No se pudo leer: {err}", "Could not read: {err}";
    start_error: "No se pudo iniciar el monitor", "Could not start the monitor";
    start_error_hint:
        "Si estás en una máquina virtual o por escritorio remoto, puede faltar aceleración gráfica. El reporte por consola funciona igual: numa-monitor --report",
        "On a virtual machine or over remote desktop, graphics acceleration may be missing. The console report still works: numa-monitor --report";

    // Settings
    settings: "Ajustes", "Settings";
    language: "Idioma", "Language";
    theme: "Tema", "Theme";
    from_system: "Del sistema", "System";
    theme_dark: "Oscuro", "Dark";
    theme_light: "Claro", "Light";
    node_colors: "Colores de los nodos", "Node colors";
    colors_original: "Originales", "Original";
    csv_folder: "Carpeta de los CSV", "CSV folder";
    about: "Hecho por Braian Wolkowyski, licencia MIT", "Made by Braian Wolkowyski, MIT license";
    project_page: "Página del proyecto", "Project page";

    // Nodes
    view_board: "Placa", "Board";
    view_cards: "Tarjetas", "Cards";
    details: "Más info", "More info";
    cpu_average: "Promedio: {pct}", "Average: {pct}";
    legend_chip: "Cada chip: {size}", "Each chip: {size}";
    legend_threads: "Hilos: de 0 a 100 %", "Threads: 0 to 100 %";
    legend_row: "Cada fila: un canal", "Each row: one channel";
    legend_used: "en uso", "in use";
    legend_cache: "caché", "cache";
    legend_free: "libre", "free";
    legend_available: "disponible", "available";
    used_of: "{used} de {total} en uso", "{used} of {total} in use";
    threads_use: "{n} hilos, al {pct}", "{n} threads, at {pct}";
    threads_count: "{n} hilos", "{n} threads";
    threads_list: "hilos {list}", "threads {list}";
    no_cores: "sin núcleos", "no cores";
    memory_only_help:
        "No tiene núcleos propios: los programas lo usan cuando se llena el nodo con núcleos.",
        "It has no cores of its own: programs use it once the node with cores fills up.";
    no_memory: "sin memoria", "no memory";
    dual_channel: "doble canal", "dual channel";
    single_channel: "un solo canal", "single channel";
    from_both:
        "{each} del canal {a} y {each} del canal {b}",
        "{each} of channel {a} and {each} of channel {b}";
    from_one: "lo que sobra del canal {a}", "what is left of channel {a}";
    thread_tooltip: "Hilo {n}: {pct}", "Thread {n}: {pct}";
    total_unknown: "El sistema no informa el total de este nodo", "The system does not report the total of this node";

    // History
    chart_mem: "RAM en uso", "RAM in use";
    chart_cpu: "Uso de CPU", "CPU use";
    chart_now: "ahora", "now";
    chart_ago: "hace {t}", "{t} ago";
    chart_window: "Últimos", "Last";
    minutes: "{n} min", "{n} min";
    collecting: "El gráfico empieza con la segunda medición.", "The chart starts with the second reading.";

    // Modules
    mem_title: "Módulos de RAM", "RAM modules";
    mem_empty: "vacío", "empty";
    mem_size_unknown: "tamaño desconocido", "unknown size";
    mem_split: "Doble canal: {dual} · Un solo canal: {single}", "Dual channel: {dual} · Single channel: {single}";
    mem_needs_root:
        "Linux solo deja leer los módulos de RAM a root. Para verlos: sudo numa-monitor --report",
        "Linux only lets root read the RAM modules. To see them: sudo numa-monitor --report";
    mem_not_supported: "Este sistema no informa los módulos de RAM.", "This system does not report the RAM modules.";
    mem_no_modules:
        "El firmware no informa ningún módulo de RAM. Es normal en una máquina virtual.",
        "The firmware does not list any RAM module. This is normal in a virtual machine.";
    mem_error: "No se pudieron leer los módulos de RAM: {err}", "Could not read the RAM modules: {err}";
    mem_col_slot: "Slot", "Slot";
    mem_col_channel: "Canal", "Channel";
    mem_col_size: "Tamaño", "Size";
    mem_col_type: "Tipo", "Type";
    mem_col_speed: "Velocidad", "Speed";
    mem_col_maker: "Fabricante", "Manufacturer";
    mem_col_model: "Modelo", "Model";
    mem_speed_max: "máx. {v}", "max {v}";
    mem_expl_split:
        "De tus {total}, {dual} corren en doble canal y forman el nodo {cpu_node}, junto con los núcleos. Los {single} que sobran del canal más grande corren en un solo canal y forman el nodo {mem_node}: no están más lejos, son más lentos porque usan un canal en vez de dos.",
        "Of your {total}, {dual} run in dual channel and form node {cpu_node}, together with the cores. The {single} left over from the larger channel run in single channel and form node {mem_node}: they are not farther away, they are slower because they use one channel instead of two.";
    mem_expl_numa_off:
        "{dual} corren en doble canal y {single} en un solo canal. Con NUMA desactivado el sistema ve todo como un solo bloque y no sabe cuál parte es la rápida.",
        "{dual} run in dual channel and {single} in single channel. With NUMA disabled the system sees it all as one block and does not know which part is the fast one.";
    mem_expl_cannot_check:
        "Por los módulos, {dual} deberían correr en doble canal y {single} en un solo canal, pero no se pudo comparar con los nodos porque el sistema no informa su tamaño.",
        "From the modules, {dual} should run in dual channel and {single} in single channel, but this could not be compared with the nodes because the system does not report their size.";
    mem_expl_mismatch:
        "Por los módulos, {dual} deberían correr en doble canal y {single} en un solo canal, pero los nodos que ve el sistema no coinciden con ese reparto, así que no se afirma cuál nodo es cuál.",
        "From the modules, {dual} should run in dual channel and {single} in single channel, but the nodes the system sees do not match that split, so no node is labeled.";
    mem_expl_even:
        "Los dos canales tienen la misma capacidad, así que toda la RAM ({total}) corre en doble canal.",
        "Both channels have the same capacity, so all the RAM ({total}) runs in dual channel.";
    mem_expl_one_channel:
        "Todos los módulos están en el mismo canal: la RAM corre en un solo canal.",
        "All the modules are on the same channel: the RAM runs in single channel.";
    mem_expl_many:
        "Hay módulos en más de dos canales. El reparto entre doble canal y un solo canal solo se calcula con dos.",
        "There are modules on more than two channels. The split between dual and single channel is only worked out for two.";
    mem_expl_unrecognized:
        "Con lo que informa esta placa no se puede saber con seguridad qué parte corre en doble canal, así que los módulos se muestran tal cual.",
        "What this board reports is not enough to be sure which part runs in dual channel, so the modules are shown as they are.";
    mem_source_smbios: "Fuente: tabla SMBIOS del firmware", "Source: SMBIOS table of the firmware";
    mem_source_demo: "Fuente: datos simulados (demo)", "Source: simulated data (demo)";

    // Programs
    prog_name: "Programa", "Program";
    prog_processes: "Procesos", "Processes";
    prog_on_node: "{used} de tus programas están en el nodo {node}.", "{used} of your programs are on node {node}.";
    prog_none_on_node: "Ninguno de tus programas usa el nodo {node}.", "None of your programs uses node {node}.";
    prog_intro:
        "Memoria propia de cada programa, sin contar lo que comparte con otros. Se mide de nuevo cada {s}\u{a0}s mientras esta pestaña está abierta.",
        "Memory that belongs to each program, without what it shares with others. It is measured again every {s}\u{a0}s while this tab is open.";
    prog_unreadable:
        "{n} procesos del sistema o de otro usuario no se pueden leer sin permisos de administrador.",
        "{n} processes of the system or of another user cannot be read without administrator rights.";
    prog_scanning: "Midiendo los programas…", "Measuring the programs…";
    prog_error: "Este sistema no informa la memoria de los programas por nodo: {err}", "This system does not report the memory of the programs by node: {err}";

    // Accesses
    numastat_intro:
        "Páginas de memoria que Linux entrega por segundo. Si casi todo es local, los programas usan la memoria más cercana.",
        "Memory pages Linux hands out per second. If almost everything is local, programs are using the closest memory.";
    ns_hit: "Aciertos/s", "Hits/s";
    ns_hit_help: "Se pidieron en este nodo y salieron de este nodo.", "Asked for on this node and served from it.";
    ns_miss: "Fallos/s", "Misses/s";
    ns_miss_help: "Se querían en otro nodo, pero no había lugar y salieron de este.", "Wanted on another node, but it was full and this one served them.";
    ns_other: "De otro nodo/s", "From another node/s";
    ns_other_help: "Las usa un programa que corre en otro nodo.", "Used by a program running on another node.";
    ns_local: "Local", "Local";
    ns_local_help: "Parte que usan los programas del propio nodo.", "Share used by the programs of the node itself.";
    distances_hint:
        "10 es la memoria del propio nodo. Cuanto más alto el número, más se tarda en llegar.",
        "10 is the memory of the node itself. The higher the number, the longer it takes to reach.";
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `{…}` of a text, sorted.
    fn placeholders(text: &str) -> Vec<&str> {
        let mut found: Vec<&str> = text
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn both_languages_have_text_and_the_same_placeholders() {
        for (name, es, en) in PAIRS {
            assert!(!es.trim().is_empty() && !en.trim().is_empty(), "{name}");
            assert_eq!(placeholders(es), placeholders(en), "{name}");
        }
    }

    #[test]
    fn language_from_locale() {
        for es in ["es-AR", "es_ES.UTF-8", "ES"] {
            assert_eq!(lang_from_locale(es), Lang::Es);
        }
        for en in ["en-US", "pt-BR", "", "C"] {
            assert_eq!(lang_from_locale(en), Lang::En);
        }
    }
}
