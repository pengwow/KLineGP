---
title: Temas y apariencia
description: Tokens del tema, preajustes oscuro y claro, ThemeOverrides, selección de configuración regional y la separación entre colores del tema y estilos de gráfico.
---

# Temas y apariencia

El tematizado en KLineGP son datos, no estado global: el anfitrión inyecta un valor `Theme` al crear la vista y después puede reemplazarlo, alternar entre los dos preajustes o superponer `ThemeOverrides` parciales. El tema colorea ejes, líneas de cuadrícula, velas, tooltips y Overlays; no guarda relación con el tema de ningún sitio de documentación.

## Posicionamiento

- `Theme` lo inyecta el anfitrión y no es un singleton global. Dos vistas pueden usar temas distintos al mismo tiempo.
- `Theme::dark()` y `Theme::light()` son los dos preajustes integrados. Ambos usan rojo para subida y plana, y verde para bajada.
- El tema contiene solo datos de color. No controla la forma del gráfico, el diseño, los datos ni la configuración regional.

## Tokens del tema

`Theme` contiene exactamente doce tokens. Cada color es un `Color { r, g, b, a }` con canales en `0..=255` y alfa directo (no premultiplicado).

| Token | Tipo | Significado |
|---|---|---|
| `bg` | `Color` | Color de fondo del área de trazado. |
| `grid` | `Color` | Color de las líneas de cuadrícula. |
| `axis_line` | `Color` | Color de la línea del eje. |
| `axis_text` | `Color` | Color del texto de las etiquetas de los ejes. |
| `up` | `Color` | Color de las velas de subida y planas (rojo en los preajustes). |
| `down` | `Color` | Color de las velas de bajada (verde en los preajustes). |
| `volume_up` | `Color` | Color de las barras de volumen en subida. |
| `volume_down` | `Color` | Color de las barras de volumen en bajada. |
| `crosshair` | `Color` | Color de la retícula. |
| `tooltip_bg` | `Color` | Color de fondo del tooltip. |
| `tooltip_text` | `Color` | Color del texto del tooltip. |
| `series_palette` | `[Color; 8]` | Paleta de ocho colores usada por indicadores, Overlays y marcadores. |

`Color` es el tipo de color central compartido por temas, estilos de Overlay y estilos de marcador. `Theme::with_overrides(&ThemeOverrides) -> Theme` devuelve un tema nuevo con la capa de sobrescrituras aplicada; no modifica el tema base.

## Cambiar y sobrescribir

| Método de la vista | Comportamiento |
|---|---|
| `theme()` | Devuelve el tema actualmente efectivo: el tema base con la capa de sobrescrituras aplicada. |
| `base_theme()` | Devuelve el tema base sin sobrescrituras. |
| `theme_overrides()` | Devuelve la capa parcial de sobrescrituras actual. |
| `set_theme(theme, cx)` | Reemplaza el tema base y mantiene las sobrescrituras existentes aplicadas encima. Borra la caché de texto, invalida la caché de la escena y solicita un repintado sin reconstruir la entidad. |
| `set_theme_overrides(overrides, cx)` | Reemplaza la capa parcial de sobrescrituras. Devuelve `false` cuando el valor es igual; en caso contrario reconstruye el tema efectivo, borra las cachés y repinta. |
| `clear_theme_overrides(cx)` | Borra cada sobrescritura y restaura el tema base; devuelve `false` cuando no hay ninguna sobrescritura. |
| `toggle_theme(cx)` | Alterna entre los preajustes: oscuro pasa a claro, cualquier otro tema base pasa a oscuro. Devuelve si el tema cambió. |
| `is_light_theme()` | Si el tema base es igual a `Theme::light()`; las sobrescrituras no afectan a esta comprobación. |

`ThemeOverrides` refleja los doce tokens del tema como campos `Option`, incluido `series_palette: Option<[Color; 8]>`. `ThemeOverrides::new()` crea una capa vacía, `is_empty()` informa si todos los campos son `None` y `apply_to(&Theme)` produce un tema nuevo donde los tokens no establecidos conservan el valor base. Los constructores encadenados `with_*` establecen campos individuales; `series_palette` se reemplaza como un arreglo completo de ocho colores en lugar de parchearse por índice.

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

El adaptador de GPUI convierte los colores centrales a colores de GPUI en un solo lugar: `rgba(color: Color)` devuelve un `Rgba` de GPUI (canales 0.0..=1.0 sin premultiplicación) y `hsla(color: Color)` devuelve un `Hsla` de GPUI, que se usa para los colores de tramos de texto precalculados.

## Configuración regional y fuentes

- `Locale::{ZhCn, EnUs}` enumera los dos idiomas de interfaz compatibles. `Locale::ALL` devuelve ambos en orden estable y el predeterminado es `ZhCn`.
- `locale()` devuelve el idioma actual y `set_locale(locale, cx)` lo cambia. Un cambio real vuelve a traducir un diálogo de parámetros abierto, borra la caché de texto, invalida la escena y solicita un repintado; un valor igual devuelve `false`. `ChartConfig.locale` establece el idioma inicial.
- La configuración regional solo afecta al texto mostrado; los formatos numéricos los controla `DisplayOptions` y los formatos temporales la `ChartTimeZone` del gráfico (`DisplayOptions.show_timezone_suffix` controla el sufijo del tooltip), no la configuración regional.
- `font_family: Option<SharedString>` establece la familia de fuentes en `ChartConfig`. `None` usa el valor predeterminado de GPUI `.SystemUIFont`. No hay un setter en tiempo de ejecución para `font_family`.

## Colores del tema frente a estilo del gráfico

`ChartStyle` selecciona cómo se dibuja la serie principal y está separado de los colores del tema. `ChartConfig.chart_style` establece la forma inicial, `chart_style()` la lee y `set_chart_style(style, cx)` la cambia en tiempo de ejecución; un cambio real solo invalida la caché de la escena y solicita un repintado.

| Estilo | Dibujo |
|---|---|
| `ChartStyle::CandleSolid` | Velas sólidas con mechas de altura completa; el predeterminado y el renderizado histórico. |
| `ChartStyle::CandleStroke` | Todas las velas son contornos huecos con mechas dibujadas alrededor del cuerpo. |
| `ChartStyle::CandleUpStroke` | Las velas de subida (`close > open`) son huecas, el resto son sólidas. |
| `ChartStyle::CandleDownStroke` | Las velas de bajada (`close < open`) son huecas, el resto son sólidas. |
| `ChartStyle::Ohlc` | Barras verticales de máximo-mínimo con ticks de apertura a la izquierda y cierre a la derecha, sin relleno del cuerpo. |
| `ChartStyle::Area` | Línea de cierre con relleno translúcido hasta la parte inferior del área de trazado; los puntos aislados dibujan un pequeño punto. |

El tema suministra los colores: `up` y `down` colorean las velas (`close >= open` se trata como subida, incluidas las barras planas), y `Area` usa `series_palette[0]` para su línea. El estilo del gráfico solo afecta a la serie principal, no a las salidas de los indicadores, los ejes, el panel de volumen ni los datos.

## Límites

- Solo existen los doce tokens de `Theme` / `ThemeOverrides`; no hay tokens de tema adicionales arbitrarios.
- El tema no es global; lo posee cada vista y lo inyecta el anfitrión.
- Tanto `OverlayStyle.color` como `MarkerStyle.color` usan `OverlayColor`: `Palette(index)` para la `series_palette` de 8 colores (`0..8`) o `Custom(Color)` para cualquier RGBA; `MarkerStyle` además lleva `shape: MarkerShape`.
- `set_theme` y `toggle_theme` conservan la capa de sobrescrituras actual. Para volver completamente a un preajuste, borre las sobrescrituras por separado con `clear_theme_overrides`.
- `is_light_theme()` compara el tema base con `Theme::light()`; los temas base personalizados se tratan como oscuros en `toggle_theme`.

## Relacionado

- [Configuración y diseño](api-config.md) — campos de `ChartConfig`, incluidos `chart_style`, `locale`, `theme_overrides` y `font_family`.
- [Dibujo y Overlays](overlays.md) — estilos de Overlay con la paleta del tema o colores RGBA personalizados.
- [Marcadores de eventos](markers.md) — estilos de marcador que indexan la paleta del tema.
- [Ejes y formato](axes-and-formatting.md) — formato de visualización separado de los colores del tema.
