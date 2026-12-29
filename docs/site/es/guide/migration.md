---
title: Versiones y compatibilidad
description: Política de versiones y guía de actualización del anfitrión que cubre los cambios de 0.3.0 y 0.2.0, notas de compatibilidad y pasos de migración.
---

# Versiones y compatibilidad

KLineGP sigue el versionado semántico. La versión actual es `0.3.0`; la primera versión pública fue `0.1.0` (2026-12-22). Como la versión sigue por debajo de 1.0, una versión menor puede incluir cambios disruptivos de API. Esta página explica la política de versiones y los cambios a nivel de código fuente introducidos por las versiones menores recientes.

Los pines de instalación de la versión actual están en [Primeros pasos](getting-started.md) y se mantienen alineados con el manifiesto Cargo del workspace. Las secciones siguientes se conservan como notas de versión permanentes para que los anfitriones puedan actualizar desde la versión menor anterior o desde versiones más antiguas.

## Política de versiones

- Las versiones siguen `SemVer`. Antes de `1.0.0`, las versiones menores pueden incluir cambios disruptivos de API, y las versiones de parche se reservan para correcciones.
- La versión actual es `0.3.0`; la primera versión pública es `0.1.0` (publicada el 2026-12-22).
- La versión `0.2.0` (2026-12-25) añadió la capa de marcadores de eventos de solo lectura; sus cambios se documentan abajo para los anfitriones que actualizan desde versiones anteriores.
- El historial de versiones y las notas por versión están en el [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) del repositorio.
- Las firmas de API de la versión publicada se publican en [docs.rs/klinegp](https://docs.rs/klinegp) y [docs.rs/klinegp-core](https://docs.rs/klinegp-core).
- Las versiones de los crates siguen SemVer de forma independiente de la versión del formato JSON de `overlay_store`; una versión de formato sin cambios significa que los Overlays guardados no necesitan migración.
- GPUI está fijado de forma exacta; al actualizar KLineGP, usa el pin de GPUI correspondiente indicado en Primeros pasos en lugar de mezclar versiones de GPUI.

Cada sección de versión a continuación es un registro permanente agrupado por la versión que introdujo un cambio. Las notas de actualización publicadas no se reescriben cuando salen versiones nuevas.

Cuando omitas una o más versiones menores durante una actualización, lee cada sección intermedia en orden para no perderte ningún paso de migración de dependencias, enums o structs.

## Cambios disruptivos y adiciones en 0.3.0

0.3.0 se publicó el 2026-12-28; actualizar desde 0.2.0 introduce los siguientes cambios a nivel de código fuente.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` y `Period` ahora son `#[non_exhaustive]`. Las coincidencias exhaustivas en código descendente deben añadir una rama comodín (`_`).
- `Period` añade `Second1`, `Second5`, `Second15`, `Second30`, `Year1` y `Custom(PeriodSpec)`, junto con los nuevos tipos públicos `PeriodSpec { unit: PeriodUnit, span: u32 }` y `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Los valores JSON de período existentes como `"Min1"` siguen siendo legibles; los períodos personalizados usan la forma etiquetada externa `{"Custom":{"unit":"Minute","span":2}}`. Como `Custom(PeriodSpec)` transporta datos, `Period` ya no es un enum sin campos: las conversiones enteras como `period as u8` dejan de compilar. Sustitúyelas por un `match` explícito (como el mapeo `tag` de abajo), `label()` o serde.
- `DisplayOptions` añade `volume_precision: Option<u8>` entre `price_precision` y `group_thousands`. Cualquier literal de estructura completo debe añadir el campo o usar `..Default::default()`. Lo mismo se aplica a los patrones de desestructuración exhaustivos: añade el campo o usa `..`.
- `SymbolMeta` se exporta desde el crate core y la fachada, y la vista añade `set_symbol_meta(meta, cx)` y `symbol_meta()`. `set_symbol_meta` limita ambos campos de precisión a `0..=12`; un valor normalizado igual devuelve `false` sin invalidar la caché de escena, incrementar `ui_revision` ni notificar. Un cambio invalida la caché, incrementa `ui_revision` y notifica. `set_data` y un `switch_symbol` exitoso borran los metadatos, `switch_period` los conserva y un cambio de símbolo fallido por falta de cargador los deja intactos. `SymbolMeta::display_name` solo afecta al resumen de accesibilidad. `DisplayOptions::with_symbol_meta` es el único punto de fusión: la precisión del símbolo tiene prioridad y las opciones globales sirven de respaldo.
- `ChartConfig` añade dos campos `bool` al final: `zoom_enabled` y `scroll_enabled`, ambos con valor predeterminado `true`. Los literales de estructura completos deben añadir ambos campos o usar `..Default::default()` (u otra base como `ChartConfig::single_pane()`); los patrones de desestructuración exhaustivos deben añadirlos o usar `..`. Ambos pueden alternarse en tiempo de ejecución mediante los getters y setters de la vista sin repintar. `PaneInsert` y los nuevos métodos de panel, Overlay y ventana de visualización son API aditivas; la versión JSON de `overlay_store` no cambia.
- `ChartEvent` (ya `#[non_exhaustive]`) añade cuatro variantes después de `RealtimeStatusChanged`: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` y `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, junto con el nuevo tipo público `ViewportActionKind { Zoom, Scroll }`. Las coincidencias existentes con una rama comodín siguen compilando, y los siete tipos de evento existentes más `RealtimeStatusChanged` conservan su semántica y orden relativo. `set_pane_height_ratio` ahora emite `PanesChanged` con éxito. Las llamadas programáticas `zoom_at_*` y `scroll_*` (incluida `scroll_to_real_time`) ahora emiten `ViewportAction` después de `VisibleRangeChanged` cuando el viewport cambia realmente; `set_viewport` sigue emitiendo solo `VisibleRangeChanged`. Sin cambios en Cargo, versión ni `overlay_store`.

Ejemplo de migración:

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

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

1. Actualiza las versiones de dependencia. Usa `klinegp = "0.3.0"` y fija `gpui = "=0.3.0"`; un anfitrión que solo necesite el núcleo de cálculo puede depender únicamente de `klinegp-core = "0.3.0"`.
2. Añade ramas comodín (`_`) a las coincidencias exhaustivas en código descendente sobre los enums `#[non_exhaustive]`: `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` y `Period`.
3. Sustituye las conversiones enteras sobre `Period` como `period as u8` por un `match` explícito, `label()` o serde. Los períodos personalizados usan `PeriodSpec` (`unit: PeriodUnit, span`) y la forma JSON etiquetada externa `{"Custom": ...}`, mientras que valores existentes como `"Min1"` siguen siendo legibles.
4. Actualiza los literales de estructura completos y la desestructuración exhaustiva: añade `volume_precision` en `DisplayOptions` y `zoom_enabled` junto con `scroll_enabled` en `ChartConfig`, o usa `..Default::default()` (o una base como `ChartConfig::single_pane()`) y `..` en los patrones. El nuevo `SymbolMeta` y los métodos de la vista son opcionales.
5. Si actualizas desde una versión anterior a `0.2.0` (como `0.1.0`), aplica también la sección `0.2.0` de arriba: maneja `Layer::Marker` en coincidencias explícitas de `Layer` y cubre `MarkersChanged` y `MarkerInteractionChanged` en `ChartEvent` (ramas explícitas o rama comodín). Consulta [Marcadores de eventos](markers.md) para `replace_markers` y el modelo de marcadores de solo lectura.
6. Los anfitriones que no llaman a las nuevas API no necesitan cambios de comportamiento, y el JSON v1 de `overlay_store` no requiere migración. Consulta el CHANGELOG y docs.rs para la lista completa de adiciones, incluidas las nuevas variantes de `ChartEvent` y las API de paneles, Overlays y viewport.

Para manejar explícitamente los eventos de marcadores de 0.2.0 y al mismo tiempo tolerar variantes adicionales de `ChartEvent`, conserva una rama comodín como esta:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilidad y plataforma

- Conjunto de herramientas: Rust 1.100.0 con edition 2024. GPUI está fijado a `gpui = "=0.3.0"`.
- Verificación del entorno de publicación: los artefactos de publicación se verifican en macOS arm64; la CI ejecuta compilaciones del workspace y pruebas headless de `klinegp-core` y GPUI en Linux x86_64 y Windows x86_64; las líneas base de presupuesto de rendimiento solo se miden en macOS arm64.
- Licencia: Apache-2.0.
- Persistencia: el JSON de `overlay_store` v1 no cambia y no requiere migración.

## Antes de 0.1.0

No existía una API pública anterior, por lo que no hay compromiso de migración para versiones anteriores a `0.1.0`.

## Relacionado

- [Primeros pasos](getting-started.md) — instalar la versión actual y coincidir con el conjunto de herramientas fijado.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites conocidos.
- [Marcadores de eventos](markers.md) — modelo de datos, validación, interacción y límites de los marcadores.
- [Eventos](events.md) — cargas útiles de `ChartEvent`, orden de despacho y suscripciones.
