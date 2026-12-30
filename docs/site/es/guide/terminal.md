---
title: TUI de terminal
description: "Análisis de terminal en solo lectura con klinegp-tui y la CLI klinegp: instalación, controles, Overlays y Marker aportados por el host, actualizaciones tick/bar, compatibilidad y límites."
---

# TUI de terminal

`klinegp-tui` es el segundo renderizador: asigna la misma escena de `klinegp-core` a un `ratatui_core::Buffer`. Activa la característica `app` para `TuiApp`, `Input`, `PointerInput`, estado de reproducción y ayudantes de datos deterministas; el crate `klinegp-cli` del repositorio envuelve ese estado en un bucle de terminal crossterm instalado como el binario `klinegp`. No se reimplementa semántica de gráficos en la terminal: viewport, escalas de eje, leyendas, cruz, Overlays, Marker y pruebas de impacto proceden de `ChartState`, `compose_chart_scene` y las funciones de impacto del core.

## Matriz de soporte en solo lectura

| Área | Compatible | Límite |
| --- | --- | --- |
| Renderizado de escena | Misma escena core: dos paneles (principal + volumen), MA(20)/MA(60)/VOL, velas, ejes, leyendas, LOD, paletas truecolor/256/16/mono y texto compatible con CJK | Renderizador en solo lectura; sin semántica de gráficos específica de terminal |
| Cruz e infotip | Teclado `H`/`L`/`K`/`J` y `c`, hover del puntero; valores de leyenda e infotip vienen de la escena compartida | Solo lectura; sin infotip fijado |
| Overlays | Lista aportada por el host mediante `replace_overlays`; selección con clic o `set_selected_overlay` | Sin crear, arrastrar, editar anclas o texto ni persistir en la terminal |
| Marker de evento | Lista aportada por el host mediante `replace_markers`; vista previa al pasar el ratón para Marker con `detail` | Sin tarjeta de detalle fija, sin edición, sin navegación de Marker por teclado |
| Ratón | Mover pasa sobre la cruz o una burbuja Marker; clic izquierdo selecciona un Overlay | Sin edición por arrastre, zoom con rueda ni interacción completa de ratón |
| Controles | Reproducir/pausar, velocidad 1×/4×/16×, tema oscuro/claro, ciclo de nueve periodos, restablecer, desplazar, ampliar, seguir | Reproducción sintética solo en la CLI; el host posee los datos reales |
| Actualizaciones del host | `apply_tick` y `apply_bar` delegan en `Series` y resincronizan indicadores | El host alinea los ticks con los cubos de barra y posee el flujo |
| Instantáneas | `--once` y `--ansi` conservan los bytes de 0.5.0 con las opciones predeterminadas | `--play`/`--speed` se rechazan con `--csv` |

## Instalación y ejecución

`klinegp-tui` se publica en crates.io. `klinegp-cli` tiene `publish = false`; ejecútalo desde un clon del repositorio (binario `klinegp`).

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` elige el tema del gráfico; `--color` elige de forma independiente la paleta de terminal. `--play` y `--speed <1x|4x|16x>` solo se aplican a datos sintéticos y se rechazan junto con `--csv`; `--once` y `--ansi` siguen imprimiendo solo el fotograma inicial. Una sesión interactiva solo comienza cuando stdin y stdout son ambos terminales.

## Teclas y ratón

- `Space` alterna la reproducción sintética; `s` recorre 1× → 4× → 16×; `t` alterna oscuro/claro; `p` recorre los nueve periodos de visualización; `r` restablece datos y viewport.
- `h`/`l`, `a`/`d` o las flechas desplazan; `+`/`=` y `-`/`_` amplían en pasos de una celda; `f` sigue la última barra; `q`, `Esc` o `Ctrl-C` sale.
- `H`/`L`/`K`/`J` mueven la cruz una barra visible a izquierda/derecha o una celda arriba/abajo; `c` la borra. Desplazar, ampliar, restablecer, cambiar de periodo y las actualizaciones del host borran el foco obsoleto.
- El movimiento del ratón asigna el centro de la celda al panel principal: una burbuja Marker con `detail` gana a la cruz; si no, la cruz se ajusta a la barra más cercana. El clic izquierdo selecciona el Overlay más alto bajo el puntero y un clic en espacio vacío borra la selección. Salir del área o perder el foco de la terminal borra el estado del puntero.

## Overlays y Marker aportados por el host

El host posee ambas listas; la app de terminal solo las valida, guarda y renderiza. `replace_overlays` delega en `ChartState` y `replace_markers` valida con `validate_markers`; una entrada rechazada deja intactas la lista anterior y el estado de hover. Al reemplazar una lista de Marker se descarta el hover de un id que ya no existe o no tiene `detail`.

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle,
    Overlay, OverlayId, OverlayKind, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color_index: 0 },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## Actualizaciones dirigidas por el host

El host impulsa datos en vivo sin flujo integrado. `apply_tick` acepta un `Tick` ya alineado con un cubo de barra, y `apply_bar` reemplaza o hace rodar la barra en formación con un `Bar` OHLCV completo; ambos devuelven sin cambios el resultado `Series` del core. Solo un cambio real pausa la reproducción sintética, resincroniza indicadores y borra la cruz y el hover de Marker, conservando los Overlays, los Marker y el Overlay seleccionado del host. Los errores y los resultados `Dropped` dejan intactos la revisión de la serie, los indicadores, el foco y el estado de reproducción. La CLI no añade entrada por stdin, FIFO o red, y `playback.ticks`/`rolled_bars` solo cuentan ticks sintéticos.

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## Tamaño, paletas y compatibilidad

- El tamaño mínimo de terminal es `30x12`; las áreas menores muestran `terminal too small (need at least 30x12)` en lugar de dibujar. Las etiquetas CJK anchas se truncan en el borde de recorte y las celdas de continuación de glifos anchos se omiten en las instantáneas de texto y ANSI.
- `TuiApp` nunca crea una terminal, lee eventos ni toca archivos, y nunca depende de GPUI ni de crossterm. Solo `klinegp-cli` posee el ciclo de vida de la terminal, la captura del ratón y el bucle de eventos de crossterm.
- Compatibilidad: `Input` ahora es `#[non_exhaustive]` y añade `CursorLeft`, `CursorRight`, `CursorUp`, `CursorDown`, `ClearCursor`, `TogglePlayback`, `CycleSpeed`, `ToggleTheme` y `CyclePeriod`; `PointerInput` es una nueva enumeración pública. Un `match` posterior sobre `Input` necesita una rama comodín. Los bytes de salida predeterminados de `--once`/`--ansi` siguen siendo idénticos a 0.5.0.

## No compatible (fuera de objetivo)

- Sin creación, arrastre, tiradores, edición de anclas o texto ni persistencia de Overlays en la terminal; los Overlays siguen siendo propiedad del host y los persiste el host.
- Sin diálogo de parámetros, sin tarjeta de detalle de Marker fijada, sin navegación de Marker por teclado, sin interacción completa de arrastre/rueda y sin paridad de píxeles con GPUI.
- Sin datos de mercado integrados, sin flujo en tiempo real ni protocolo de trading y sin cambio de símbolo en tiempo de ejecución en la CLI. La demo TUI de navegador expone el mismo estado de aplicación en solo lectura mediante su propio puente de host.

Relacionado: [Capacidades](capabilities.md), [Primeros pasos](getting-started.md), [Dibujo y Overlays](overlays.md), [Marcadores de evento](markers.md), [Interacción y atajos](interaction.md), [Versiones y compatibilidad](migration.md), [Demo web](web-demo.md).
