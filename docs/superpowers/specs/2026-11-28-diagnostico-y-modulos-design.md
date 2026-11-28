# Monitor NUMA 1.1 — Diagnóstico en vivo y módulos de RAM

Fecha: 2026-11-28 · Autor: Braian Wolkowyski · Estado: aprobado

## 1. Qué es y por qué

La 1.0 responde *"¿NUMA está activo?"* mirando solo la **topología**: cuántos nodos hay y cuáles tienen
núcleos. No dice **qué está pasando ahora** ni **qué RAM tiene instalada la PC**, y eso es justo lo que
completa la explicación del estado de la BIOS y de los nodos.

La 1.1 suma dos cosas:

1. **Diagnóstico en vivo ("Ahora mismo")**: una línea dentro del cartel del veredicto que se actualiza
   con cada muestra y explica en lenguaje simple el estado actual. Por ejemplo, *"Todo entra en la RAM
   rápida: el nodo 0 está al 49 %"*, o *"El nodo 0 se llenó y los programas ya usan el nodo 1 (un solo
   canal)"*.
2. **Módulos de RAM**: qué módulos hay en cada slot y canal, de qué tamaño, tipo y velocidad. Con eso se
   explica el **reparto exacto** de la RAM mezclada (cuánto va en doble canal y cuánto en un solo canal)
   y se habilitan recomendaciones con datos reales, como *"tenés RAM mezclada y NUMA desactivado"*.

**Para quién:** el mismo público de la 1.0, que es quien activó (o puede activar) una opción NUMA y
quiere entender qué hace su PC. Braian lo pidió así: no una prueba que se corre una vez, sino ver en
tiempo real y con una explicación más completa cómo está su BIOS y sus nodos. La app hoy le gusta como
está, así que la 1.1 **suma sin desarmar**.

**Éxito se ve así:** en la PC de Braian (Ryzen 5 7600, 16 GB en el canal A + 32 GB en el canal B,
NUMA activado), la app dice en vivo que todo entra en la RAM rápida y, en la pestaña Memoria, muestra
los dos módulos y explica que 16 + 16 GB van en doble canal (nodo 0) y los 16 GB que sobran del canal B
quedan en un solo canal (nodo 1). Con NUMA desactivado, recomienda la opción de la BIOS por su nombre.

### Datos reales de la PC de referencia

Lo que informa Windows (`Win32_PhysicalMemory`, que lee la misma tabla SMBIOS):

| BankLabel | DeviceLocator | Tamaño | Speed | ConfiguredClockSpeed | Fabricante | PartNumber | Tipo |
|---|---|---|---|---|---|---|---|
| P0 CHANNEL A | DIMM 1 | 16 GB | 6400 | 6400 | Kingston | KF556C40-16 | 34 (DDR5) |
| P0 CHANNEL B | DIMM 1 | 32 GB | 6400 | 6400 | Kingston | KF564C32-32 | 34 (DDR5) |

Nodos que ve la app: nodo 0 = 31,6 GiB (12 hilos), nodo 1 = 16,0 GiB (solo memoria).

Ojo: el módulo `KF556…` es de 5600 y la tabla informa 6400 como su velocidad "máxima". Por eso **no se
puede detectar de forma confiable si EXPO/XMP está apagado** (ver no-objetivos).

## 2. Objetivos, no-objetivos y anti-objetivos

**Objetivos**
- Leer los módulos de RAM **sin permisos de administrador** en Windows, y en Linux cuando el sistema lo
  permita sin root.
- Mostrar por módulo: slot, canal, tamaño, tipo (DDR4/DDR5/…), velocidad configurada, fabricante y
  modelo (part number). Mostrar también los slots vacíos.
- Explicar el reparto doble canal / un solo canal cuando los datos lo permiten **y coinciden** con los
  nodos que ve el sistema.
- Línea "Ahora mismo" en vivo, con recomendaciones basadas en topología + muestra actual + módulos.
- Sumar los módulos y la línea "Ahora mismo" al reporte (texto, Markdown y JSON).
- Perfiles demo con módulos, para probar la interfaz y los tests sin hardware.

**No-objetivos**
- Prueba de velocidad (ancho de banda/latencia): descartada, la app es un monitor en vivo.
- Detectar si EXPO/XMP está apagado, o comparar con la velocidad "nominal" del kit: SMBIOS no lo
  informa de forma confiable (ver la tabla de arriba).
- Decodificar part numbers para deducir la velocidad del kit: depende de cada fabricante, sería adivinar.
- Leer el SPD de los módulos (timings, perfiles): necesita drivers o permisos de administrador.
- Notificaciones del sistema o ícono en la bandeja: quedan para después.
- Bajar el consumo de RAM de la app (ver §9).

**Anti-objetivos (aunque funcione, sería un fracaso si…)**
- **Adivina**: afirma un reparto de canales o una recomendación que los datos no sostienen. Si algo no
  cierra, se muestran los datos crudos sin conclusión.
- Pide administrador o root, o se rompe/queda en blanco cuando no puede leer los módulos.
- Ensucia el Resumen: la pantalla principal tiene que verse casi igual que en la 1.0.
- La línea "Ahora mismo" parpadea entre dos estados cuando un valor ronda un umbral.
- Publica datos privados: los fixtures de tests no pueden llevar números de serie, UUID ni nada que
  identifique la PC de Braian.

## 3. Restricciones

- Mismo stack que la 1.0: Rust estable, `eframe`/`egui` 0.37, `windows` 0.62. **Sin dependencias nuevas**
  para leer SMBIOS.
- Windows 10/11 x64 sin admin. Linux x64 sin root.
- Todo lo que no toca hardware es lógica pura con tests, como en la 1.0 (parsers con buffers sintéticos,
  diagnóstico con topologías y muestras armadas a mano).
- Textos en español e inglés con la macro `texts!` existente (el compilador exige los dos idiomas).
- Desarrollo: esta vez se compila y testea **en la PC de Braian** (Windows 11), con Rust instalado por
  rustup en su carpeta de usuario y el compilador de Visual Studio que ya tiene. Linux sigue cubierto por
  la CI y por la prueba manual en CachyOS.
- Versión: **1.1.0**, con su entrada en `CHANGELOG.md` y la lista de pruebas manuales actualizada.

## 4. Enfoques considerados

**De dónde salen los datos de los módulos**

| Enfoque | A favor | En contra | Decisión |
|---|---|---|---|
| **A. Tabla SMBIOS leída y decodificada por la app** (`GetSystemFirmwareTable('RSMB')` en Windows; `/sys/firmware/dmi/tables/DMI` en Linux) | Sin dependencias, milisegundos, mismo decodificador en los dos sistemas, testeable con bytes reales | Hay que escribir y testear el decodificador del tipo 17 | **Elegido** |
| B. WMI (`Win32_PhysicalMemory`) | Menos código propio | Dependencia pesada (COM), más lento, solo Windows | Descartado |
| C. Llamar a PowerShell/`dmidecode` | Rápido de escribir | Lento, frágil, parece malware, `dmidecode` pide root | Descartado |

**Dónde se muestra**

| Enfoque | A favor | En contra | Decisión |
|---|---|---|---|
| **1. "Ahora mismo" dentro del cartel del veredicto + pestaña nueva "Memoria"** | El Resumen queda casi igual; lo detallado va aparte | Los módulos están a un clic | **Elegido** |
| 2. Todo en el Resumen | Todo de un vistazo | El gráfico se achica, el Resumen se recarga | Descartado |
| 3. Todo en una pestaña "Diagnóstico" | Resumen intacto | El estado en vivo queda escondido, va contra la idea | Descartado |

Braian eligió **A + 1**, por recomendación.

## 5. Arquitectura

Se mantiene la de la 1.0 (proveedor → sampler en su hilo → estado compartido → interfaz). Lo nuevo:

```
provider::topology()  ──►  Topology { …, memory: MemoryInfo }       (se lee una vez, al arrancar)
                                │
smbios::parse(raw) ─────────────┘   (lógica pura, compartida por Windows y Linux)

channels::split(&MemoryInfo, &Topology) ─► Option<ChannelSplit>     (lógica pura)

diagnose::live(&Topology, &Sample, &MemoryInfo, prev) ─► LiveStatus (lógica pura, con histéresis)
```

### 5.1 Modelo de datos

```rust
pub struct MemoryModule {
    pub device_locator: String,      // "DIMM 1"
    pub bank_locator: String,        // "P0 CHANNEL A"
    pub size: Option<u64>,           // bytes; None = slot vacío
    pub mem_type: Option<String>,    // "DDR5", "DDR4", … (del código SMBIOS)
    pub speed_mts: Option<u32>,      // velocidad informada como máxima
    pub configured_mts: Option<u32>, // velocidad a la que corre
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
}

pub enum MemorySource { Smbios, Udev, Demo }

pub enum MemoryInfo {
    Known { modules: Vec<MemoryModule>, source: MemorySource },
    /// No se pudo leer. `reason` es un texto técnico corto para el detalle.
    Unavailable { reason: MemoryUnavailable },
}

pub enum MemoryUnavailable { NeedsRoot, NotSupported, Error(String) }
```

`Topology` suma el campo `memory: MemoryInfo` (serializable, va en el JSON). **No se guardan números de
serie, asset tags ni UUID**: el decodificador ni los lee.

### 5.2 Decodificador SMBIOS (`src/smbios.rs`)

- Entrada: la tabla cruda (sin el encabezado de 8 bytes de `RawSMBIOSData` de Windows; el proveedor de
  Windows lo saca antes de llamar).
- Recorre las estructuras (tipo, largo, handle + sección de strings terminada en doble cero) y decodifica
  solo el **tipo 17 (Memory Device)**:
  - Tamaño: `Size` (offset 0x0C); `0xFFFF` = desconocido, `0` = slot vacío, bit 15 = unidades de KB;
    `0x7FFF` = usar `Extended Size` (offset 0x1C, en MB).
  - Tipo: `Memory Type` (0x12) → tabla de nombres (DDR3=0x18, DDR4=0x1A, LPDDR4=0x1E, DDR5=0x22,
    LPDDR5=0x23, etc.; otros → `None`).
  - Velocidades: `Speed` (0x15) y `Configured Memory Speed` (0x20); si valen `0xFFFF`, usar los campos
    extendidos de SMBIOS 3.3 (0x54 y 0x58). `0` = desconocido.
  - Strings: `Device Locator` (0x10), `Bank Locator` (0x11), `Manufacturer` (0x17), `Part Number` (0x1A).
    Recortar espacios; strings vacíos o de relleno conocidos (`"Unknown"`, `"NO DIMM"`, `"Not Specified"`)
    → `None`.
  - Leer cada campo **solo si el largo de la estructura lo incluye** (versiones viejas de SMBIOS son más
    cortas).
- Nunca entra en pánico: datos truncados o raros → se saltean esa estructura y siguen.

### 5.3 Fuentes por sistema

- **Windows:** `GetSystemFirmwareTable` con la firma `'RSMB'` (dos llamadas: tamaño y datos). Funciona
  sin admin y existe desde Windows Vista, así que cubre Windows 10.
- **Linux**, en este orden:
  1. `/sys/firmware/dmi/tables/DMI` (tabla cruda, el mismo decodificador). Normalmente solo root.
  2. Base de datos de udev: systemd guarda los datos de los módulos como propiedades `MEMORY_DEVICE_<n>_*`
     del dispositivo `/sys/devices/virtual/dmi/id`, legibles sin root en `/run/udev/data/+dmi:id`.
     **A verificar en CachyOS** (ver §8): si el archivo o los nombres difieren, se ajusta o se descarta
     esta fuente.
  3. Si nada funciona: `Unavailable { NeedsRoot }`, y la pestaña Memoria lo explica (ver §6).
- **Demo:** cada perfil trae módulos coherentes con sus nodos: `mixed` = 16 GB en canal A + 32 GB en
  canal B, DDR5; `single` = 2 × 16 GB pareja; `server` = 8 módulos repartidos en 4 nodos (sin reparto de
  canales, ver §5.4).

### 5.4 Reparto de canales (`channels::split`)

Para afirmar *"16 + 16 GB en doble canal y 16 GB en un solo canal"* hacen falta tres cosas:

1. **Canal de cada módulo**, deducido de `bank_locator`. **Solo se reconocen formatos confirmados con una
   tabla real**; hoy, el de AMD: `"P<n> CHANNEL <letra>"` (por ejemplo `"P0 CHANNEL A"`, visto en la PC
   de Braian). La identidad del canal es el texto completo normalizado (`"P0 CHANNEL A"`), no solo la
   letra. Los formatos de Intel (`"Controller0-ChannelA-DIMM1"`, etc.) **no se interpretan**: en DDR5 la
   letra puede ser un subcanal y el canal real es el controlador, así que adivinar podría dar una
   recomendación falsa. Si algún módulo instalado no tiene canal reconocible → no hay reparto ni
   recomendaciones de canales; se muestra la tabla cruda. Sumar un formato nuevo requiere una tabla real
   (por ejemplo, la salida de `--report` que alguien pegue en un issue) y su test. *(Decisión del diseño,
   a partir de la revisión.)*
2. **Exactamente dos canales con módulos.** Con un canal, es "un solo canal" (se explica distinto); con
   tres o más (servidores, Threadripper) → no se calcula reparto.
3. **Coincidencia con los nodos:** con capacidades por canal `a ≤ b`, la parte doble es `2a` y la simple
   `b − a`. Si `b − a > 0`, el reparto solo se afirma si la topología tiene un nodo de solo memoria cuyo
   total está dentro de un **5 %** de `b − a`, y el resto de los nodos suma dentro de un 5 % de `2a`
   (el sistema reserva un poco: 31,6 GiB contra 32). Si no coincide, se muestran los módulos sin
   conclusión.

Resultado: `ChannelSplit { per_channel: Vec<(String, u64)>, dual: u64, single: u64, matches_nodes: bool }`.
Con NUMA desactivado (un solo nodo) se calcula igual, pero `matches_nodes` es `false` y sirve para la
recomendación de activar la opción.

Los totales por nodo salen de la **muestra** (`Sample`), no de la topología, y en Windows pueden faltar
(`None`). Por eso el cálculo recibe también la última muestra: sin muestra o sin totales, `matches_nodes`
es `false` y no se afirma el reparto.

### 5.5 Diagnóstico en vivo (`diagnose::live`)

Función pura que devuelve **una** línea (la de mayor prioridad) con su nivel (`Ok`/`Info`/`Warn`) y un
detalle opcional. Recibe el estado anterior para aplicar **histéresis**: se entra a un estado al cruzar
un umbral y se sale recién al volver por debajo de otro, así no parpadea.

"En uso" = total − disponible (la caché no cuenta: se libera sola). Valores en GiB con un decimal.

| Situación | Línea (es) | Nivel |
|---|---|---|
Con nodos de solo memoria hay dos condiciones, cada una con su histéresis: **nodo con CPU lleno**
(entra ≥ 90 %, sale < 85 %) y **nodo de solo memoria en uso** (entra > 1 GiB, sale < 0,75 GiB). Las
cuatro combinaciones:

| Nodo con CPU lleno | Solo memoria en uso | Línea (es) | Nivel |
|---|---|---|---|
| no | no | *"Ahora: todo entra en la RAM rápida (nodo 0 al 49 %). El nodo 1 tiene 0,4 GB en uso."* | Ok |
| no | sí | *"Ahora: nodo 0 al 49 %. El nodo 1, de un solo canal, tiene 3,2 GB en uso."* (dato neutro, sin explicar la causa) | Info |
| sí | no | *"Ahora: el nodo 0 está casi lleno (93 %), pero todavía no usa el nodo 1."* | Info |
| sí | sí | *"Ahora: el nodo 0 está casi lleno (93 %) y los programas ya usan 3,2 GB del nodo 1, que es de un solo canal."* + detalle: es normal con muchos programas abiertos; si pasa jugando, cerrar lo que no se usa | Warn |

Con varios nodos con CPU o varios de solo memoria, se toma el más cargado de cada grupo y se lo nombra.

El resto de las situaciones:

| Situación | Línea (es) | Nivel |
|---|---|---|
| Un solo nodo; módulos con canal reconocido (§5.4) en dos canales de distinto tamaño | *"Tenés RAM mezclada (16 GB + 32 GB) y NUMA desactivado: 32 GB corren en doble canal y 16 GB en un solo canal."* + detalle: algunas placas permiten separar la parte de un solo canal como nodo NUMA para que el sistema use primero la rápida; en placas AMD AM5 la opción se llama "Mixed DIMM config extended NUMA domain" | Info |
| Un solo nodo; dos canales iguales | *"Tu RAM es pareja: toda corre en doble canal y no hace falta NUMA."* | Ok |
| Un solo nodo; un solo canal con módulos | *"Toda la RAM está en un solo canal. Con un módulo en cada canal rendiría más."* | Info |
| Varios nodos con CPU | *"Ahora: el nodo más cargado es el 2 (78 %)."* | Ok |
| Sin datos suficientes (primera muestra, módulos desconocidos en un solo nodo) | sin línea | — |

Las recomendaciones de "un solo nodo" que dependen de canales (mezclada, pareja, un solo canal) solo
aparecen si el canal de **todos** los módulos instalados se reconoció (§5.4).

La recomendación de AMD **no detecta la plataforma** por el nombre del procesador: el detalle dice *"en
placas AMD AM5 la opción se llama…"*, que es cierto sin adivinar qué placa tiene el usuario. El texto del
veredicto de la 1.0 (`verdict_single_detail`) **no se toca**; la línea nueva es más concreta porque usa los
módulos, y su detalle no repite la lista de opciones del veredicto. *(Decisiones del diseño, a partir de
la revisión.)*

Los umbrales (90/85 %, 1/0,75 GiB, 5 %) son constantes con nombre, fáciles de ajustar.

## 6. Interfaz

### 6.1 Cartel del veredicto (Resumen y todas las pestañas)

Debajo del titular, siempre visible, la línea "Ahora mismo" con un punto del color del nivel. El cartel
mantiene su color según el veredicto; si la línea es `Warn`, se ve en el color de advertencia del tema. El
detalle de la línea aparece con **Mostrar explicación**, junto al detalle del veredicto.

```
● NUMA activo: el nodo 1 es de solo memoria          [Mostrar explicación] [Copiar reporte]
  ● Ahora: todo entra en la RAM rápida (nodo 0 al 49 %). El nodo 1 tiene 0,4 GB en uso.
AMD Ryzen 5 7600 · Windows 11 Pro 25H2                                        [Ajustes]
Resumen | Historial | Topología | Memoria
```

### 6.2 Pestaña nueva "Memoria"

Entre Topología y Estadísticas NUMA. De arriba hacia abajo:

1. **Explicación del estado** (2–4 oraciones armadas con los datos): el reparto si se pudo afirmar, o
   por qué no; qué significa para esta PC.
2. **Diagrama de canales** (solo si hay reparto con dos canales): una barra por canal, proporcional a su
   capacidad, pintada con el color del nodo 0 en la parte de doble canal y con el del nodo de solo memoria
   en la parte simple, con las etiquetas en GB.
   ```
   Canal A  [■■■■■■■■ 16 GB doble canal ]
   Canal B  [■■■■■■■■ 16 GB doble canal ][□□□□□□□□ 16 GB un solo canal]
            ■ nodo 0 (31,6 GB visibles)    □ nodo 1
   ```
3. **Tabla de módulos**: Slot · Canal · Tamaño · Tipo · Velocidad (configurada; si la máxima informada
   es distinta, entre paréntesis) · Fabricante · Modelo. Los slots vacíos aparecen atenuados como
   "vacío".
4. **Fuente** en letra chica (SMBIOS, udev o demo).

Si `Unavailable`: un mensaje en lugar de todo lo anterior. En Linux con `NeedsRoot`: explica que el
sistema solo deja leer los módulos a root y que `sudo numa-monitor --report` los muestra en la terminal
(**no** recomendar abrir la ventana con sudo).

### 6.3 Reporte

- Texto y Markdown: debajo del veredicto, la línea "Ahora mismo"; al final, una tabla de módulos y, si
  hay reparto confirmado, una línea *"Doble canal: 32 GB · Un solo canal: 16 GB"*.
- JSON: `topology.memory` (lo serializa el modelo) y un campo `live` con la línea, el nivel y los valores.

## 7. Testeo

- **Decodificador SMBIOS:** con buffers sintéticos (estructuras armadas en el test) y con un **fixture
  real de la PC de Braian reducido a las estructuras tipo 17** y la de fin (tipo 127), sin números de
  serie, asset tags ni ninguna otra estructura. Casos: tamaño extendido, unidades en KB, slot vacío,
  velocidades extendidas, estructura truncada, strings vacíos y de relleno, SMBIOS viejo (estructura corta).
- **Canales:** cada formato de locator de §5.4; caso de Braian (reparto confirmado); NUMA desactivado
  con RAM mezclada; RAM pareja; un solo canal; tres o más canales; nodos que no coinciden (no se afirma).
- **Diagnóstico:** cada fila de la tabla de §5.5, y que la histéresis no cambie de estado en 89 ↔ 91 %.
- **Textos:** el test existente de `Texts::all()` cubre los nuevos (los dos idiomas, sin vacíos).
- **Reporte:** el texto/Markdown incluye la tabla y la línea; el JSON trae `memory` y `live`.
- **Manual (en `docs/testing.md`):** Braian en Windows con NUMA en Enabled y Disabled; CachyOS con y sin
  sudo para `--report`; perfiles demo.

## 8. Lo que hay que verificar antes de confiar en un supuesto

- **udev en CachyOS:** que `udevadm info -q property -p /sys/devices/virtual/dmi/id | grep MEMORY_DEVICE`
  muestre los módulos sin root, y cuál es el archivo en `/run/udev/data/`. Lo corre Braian.
- **SMBIOS real de Windows — verificado el 2026-11-28:** `GetSystemFirmwareTable('RSMB')` funciona sin
  admin en la PC de Braian (SMBIOS 3.8, 2506 bytes). Hay 4 estructuras tipo 17 de largo `0x64`: dos slots
  vacíos (`DIMM 0` de cada canal, tamaño 0, tipo `0x02`, fabricante y modelo `"Unknown"`) y los dos
  módulos (`DIMM 1`): 16 GB con `Size = 0x4000`, y 32 GB con `Size = 0x7FFF` y `Extended Size = 32768`
  MB. Los dos con `Speed = Configured = 6400`, tipo `0x22` (DDR5). Falta sacar de ahí el fixture limpio.

## 9. Fuera de alcance, anotado

La 1.0 se puso como meta usar menos de 40 MB de RAM. En la PC de Braian (RTX 3090) la versión oficial
usa unos **70 MB de working set y 94 MB privados** con OpenGL, y casi 0 % de CPU; con DirectX 12, 158 MB.
El proceso carga el driver OpenGL de NVIDIA (`nvoglv64.dll`), pero no está medido cuánto es del driver y
cuánto de la app. Investigarlo es una tarea aparte; la 1.1 no debe empeorarlo (los módulos se leen una
sola vez al arrancar).

## 10. Decisiones de diseño revisables

- Nombre de la pestaña: "Memoria" / "Memory".
- Umbrales del diagnóstico: 90 % para entrar en "casi lleno", 85 % para salir, 1 GiB de uso en el nodo de
  solo memoria, 5 % de tolerancia para confirmar el reparto.
- "En uso" excluye la caché, igual que el resto de la app.
- La línea "Ahora mismo" muestra una sola situación, la de mayor prioridad.
- El fabricante y el modelo se muestran tal cual los informa SMBIOS, sin traducir códigos.

## 11. Lo que queda a criterio del que construye

- Nombres de módulos, tipos y funciones internas; cómo se pasa el estado anterior a `diagnose::live`.
- Estilo visual exacto del diagrama y de la tabla, dentro del tema existente.
- Cómo se arman los buffers sintéticos de SMBIOS en los tests.
- La redacción final de los textos, respetando el tono de la 1.0 (simple, sin jerga, voseo en español).
