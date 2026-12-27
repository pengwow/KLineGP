---
title: Versiones y compatibilidad
description: Política de versiones, los cambios disruptivos de ChartEvent y Layer en 0.2.0, las nuevas API de marcadores de eventos y los pasos de actualización.
---

# Versiones y compatibilidad

KLineGP sigue el versionado semántico. La versión actual es `0.2.0` (2026-12-25); la primera versión pública fue `0.1.0` (2026-12-22). Como la versión sigue por debajo de 1.0, una versión menor puede incluir cambios disruptivos de API. Esta página enumera lo que cambió en `0.2.0`, qué cambios rompen el código fuente y cómo actualizar un anfitrión.

## Política de versiones

- Las versiones siguen `SemVer`. Antes de `1.0.0`, las versiones menores pueden incluir cambios disruptivos de API, y las versiones de parche se reservan para correcciones.
- La versión actual es `0.2.0` (publicada el 2026-12-25); la primera versión pública es `0.1.0` (publicada el 2026-12-22).
- El historial de versiones y las notas por versión están en el [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) del repositorio.
- Las firmas de API de la versión publicada se publican en [docs.rs/klinegp](https://docs.rs/klinegp) y [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Cambios disruptivos en 0.2.0

La versión `0.2.0` añade la capa de marcadores de eventos de solo lectura, lo que introduce dos cambios disruptivos a nivel de código fuente para el código descendente que hace coincidir de forma exhaustiva:

- `ChartEvent` gana dos variantes nuevas, `MarkersChanged` y `MarkerInteractionChanged`. Un `match` exhaustivo descendente sobre `ChartEvent` debe añadir ramas para ambas variantes o una rama comodín.
- `Layer` gana una variante nueva `Marker`. Un `match` exhaustivo descendente sobre `Layer` debe añadir una rama `Layer::Marker`. Los globos de marcador se dibujan en `Layer::Marker`, mientras que las líneas guía permanecen en `Layer::Overlay` y las tarjetas de detalle en `Layer::Tooltip`.
- El orden de despacho de eventos se extiende, no se reordena: los cinco tipos de evento originales conservan su orden relativo, y los dos eventos de marcadores se añaden después de `OverlayToolChanged`, primero `MarkersChanged` y luego `MarkerInteractionChanged`. La instantánea de eventos solo guarda la revisión de marcadores y los ids de interacción de marcadores.

## Añadido en 0.2.0

- Tipos y ayudantes de marcadores de solo lectura exportados tanto desde `klinegp-core` como desde la fachada `klinegp`: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` y `Point`), `MarkerSide` (`Above` y `Below`), `MarkerStyle` (índice de paleta del tema 0..8), `MarkerDetail` y `MarkerError`, además de `validate_markers` y los ayudantes de diseño y prueba de impacto para globos, tarjetas y fotogramas.
- Nuevas API de marcadores de la vista:

| Método de la vista | Comportamiento |
|---|---|
| `markers` | Devuelve los marcadores actuales en el orden del anfitrión; vacío hasta que el anfitrión envía una lista. |
| `replace_markers` | Valida y reemplaza de forma transaccional la lista completa de marcadores; una lista idéntica no hace nada. |
| `clear_markers` | Borra los marcadores junto con el estado de paso del puntero y de detalle fijado. |
| `hovered_marker` | Id del marcador que muestra actualmente un resumen al pasar el puntero, si existe. |
| `active_marker` | Id del marcador cuya tarjeta de detalle está fijada, si existe. |
| `dismiss_marker_detail` | Cierra solo la tarjeta de detalle fijada sin cambiar la lista de marcadores. |

- El banco de trabajo de gráfico único de `preview-web` muestra marcadores de ejemplo sintéticos propiedad del anfitrión, etiquetados como «Example markers · not strategy signals» / «示例标记，非策略信号». La vista matricial y la vista previa de escritorio no cambian.
- `0.2.0` también añade elementos públicos del eje de precio para viewports estrechos, incluidos `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` y ayudantes de construcción de escena con el sufijo `_with_style`. La lista completa está en el CHANGELOG y en docs.rs.

## Pasos de actualización

1. Actualice las versiones de dependencia. Use `klinegp = "0.2.0"` y fije `gpui = "=0.3.0"`; un anfitrión que solo necesite el núcleo de cálculo puede depender únicamente de `klinegp-core = "0.2.0"`.
2. Corrija las coincidencias exhaustivas sobre `ChartEvent` añadiendo las dos variantes de marcadores (o una rama comodín), y añada una rama `Layer::Marker` a cualquier coincidencia exhaustiva sobre `Layer`.
3. Si no usa marcadores de eventos, no se requieren otros cambios: no recibe eventos ni primitivas de escena nuevos, y el comportamiento existente de `SimpleAnnotation` / `SimpleTag`, las herramientas de dibujo, el editor de estilo, la barra de herramientas agrupada, el JSON de `overlay_store` v1 y `TooltipFormatter` permanece sin cambios.
4. Si desea adoptar los marcadores, lea [Marcadores de eventos](markers.md) y [Eventos](events.md), envíe los datos con `replace_markers` y recuerde que los marcadores son datos de visualización de solo lectura que no se escriben en `overlay_store`.
5. Consulte el CHANGELOG y docs.rs para la lista completa de adiciones. El JSON de `overlay_store` v1 no requiere migración.

La corrección de la coincidencia exhaustiva para `ChartEvent` tiene este aspecto:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilidad y plataforma

- Conjunto de herramientas: Rust 1.100.0 con edition 2024. GPUI está fijado a `gpui = "=0.3.0"`.
- Verificación del entorno de publicación: solo macOS arm64; otras plataformas no se han verificado.
- Licencia: Apache-2.0.
- Persistencia: el JSON de `overlay_store` v1 no cambia y no requiere migración.

## Antes de 0.1.0

No existía una API pública anterior, por lo que no hay compromiso de migración para versiones anteriores a `0.1.0`.

## Relacionado

- [Primeros pasos](getting-started.md) — instalar `0.2.0` y coincidir con el conjunto de herramientas fijado.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites conocidos.
- [Marcadores de eventos](markers.md) — modelo de datos, validación, interacción y límites de los marcadores.
- [Eventos](events.md) — cargas útiles de `ChartEvent`, orden de despacho y suscripciones.
