# Guía de BIOS: dónde están las opciones NUMA

[English](bios-guide.md) | **Español**

Los nombres y los menús cambian según el fabricante de la placa y la versión de la BIOS. Esta guía indica qué
buscar y dónde suele estar. **Antes de tocar nada, guardá tu configuración actual en un perfil de la BIOS**,
así podés volver atrás en un clic.

## AMD con RAM mezclada (Ryzen AM5/AM4)

Caso típico: un módulo de 32 GB y otro de 16 GB. La parte que comparten los dos módulos funciona en doble canal
y el resto en un solo canal.

- **Opción:** `Mixed DIMM config extended NUMA domain`
- **Dónde suele estar:** `Settings → AMD CBS → SOC Miscellaneous Control` (Gigabyte y MSI) o un menú `AMD CBS`
  equivalente en otras marcas.
- **Valor:** `Enabled`.
- **Resultado esperado:** dos nodos. El nodo 0 tiene todos los núcleos y la memoria en doble canal, y el nodo 1
  es de **solo memoria**, con la zona de un canal.

Monitor NUMA debería mostrar: *"NUMA activo: el nodo 1 es de solo memoria"*.

## AMD Threadripper y EPYC

- **Opción:** `NUMA nodes per socket` (NPS): `NPS0`, `NPS1`, `NPS2` o `NPS4`.
- **Dónde suele estar:** `AMD CBS → DF Common Options → Memory Addressing`.
- `NPS1` es un nodo por socket. `NPS2` y `NPS4` dividen el procesador en 2 o 4 nodos, cada uno con sus núcleos
  y sus canales de memoria.
- Algunas placas tienen además `ACPI SRAT L3 Cache as NUMA Domain`, que crea un nodo por cada bloque de caché L3.

## Intel Xeon (y algunos Core de servidor)

- **Opción:** `Sub-NUMA Clustering` (SNC), con valores `SNC2` o `SNC4`.
- **Dónde suele estar:** `Socket Configuration → Uncore Configuration` o `Memory Configuration`.

## Servidores de varios sockets

- **Opción:** `Node Interleaving` o `Memory Interleaving`.
- Con **Disabled**, el sistema ve un nodo por socket. Con **Enabled**, la memoria se mezcla y se ve un solo nodo.

## Si sigue apareciendo un solo nodo

- Verificá que guardaste con **Save & Exit** (F10 en muchas placas).
- Algunas opciones solo aparecen en el **modo avanzado** de la BIOS (F2 en Gigabyte).
- Con RAM mezclada, la opción solo tiene sentido si los módulos son de distinto tamaño.
- Si tu placa no tiene ninguna de estas opciones, el equipo funciona con un solo nodo y no hay nada que activar.
