---
title: Ejes y formato
description: Varios ejes Y por panel, modos de escala de precio, opciones de diseño de ejes, precisión y zona horaria de visualización, y formateadores de ticks y tooltip.
---

# Ejes y formato

Cada panel posee una lista ordenada de ejes Y y un eje temporal inferior compartido. Un panel puede mostrar un eje principal más ejes externos o internos adicionales en cualquiera de los dos lados, cada uno con su propio modo de escala de precio, dirección y rango fijo. El formato se superpone: `DisplayOptions` controla la precisión, el agrupamiento y los ceros finales, el `ChartTimeZone` a nivel de gráfico controla por marca de tiempo las etiquetas del eje temporal, las burbujas y las horas del tooltip, y callbacks opcionales reemplazan las etiquetas de ticks de los ejes y las líneas del tooltip OHLC.

## Varios ejes Y

Un valor `YAxis` configura un eje. Los paneles los almacenan en `y_axes` en orden de dibujo.

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `YAxisId` | Identificador estable local al panel. `YAxisId::PRIMARY` es `YAxisId(0)` y es el predeterminado. |
| `side` | `YAxisSide` | `Left` o `Right`. En los ejes externos elige el lado; en los ejes internos elige el borde del área de trazado que lleva la banda de etiquetas. |
| `inside` | `bool` | Dibuja el eje en una banda de etiquetas dentro del área de trazado en lugar de reservar ancho externo. |
| `mode` | `PriceScaleMode` | Modo de asignación de precio: `Linear`, `Log` o `Percent`. |
| `reverse` | `bool` | Invierte la dirección vertical del precio cuando es `true` (los precios más altos aparecen más abajo). |
| `range` | `AxisRange` | `Auto` o un rango fijo de precios brutos. |

`YAxis::right_linear()` es el predeterminado y la plantilla usada por cada panel creado por los diseños predeterminados: id `YAxisId::PRIMARY`, lado `Right`, externo (`inside = false`), `Linear`, `reverse = false` y `AxisRange::Auto`. `YAxis::new(id, side, mode)` crea un eje adicional con los mismos valores predeterminados excepto el id, el lado y el modo indicados. Encadene `with_inside`, `with_reverse`, `with_range` y `with_auto_range` para ajustarlo.

## Semántica de ejes

- Dentro de un panel, la primera entrada de `y_axes` es el eje principal. Un indicador vinculado con `None`, o a un id inexistente, recurre a ese eje principal.
- Un eje con `inside = true` solo ocupa una banda de etiquetas dentro del área de trazado y no reduce el ancho de esta.
- Cada eje externo en el mismo lado toma su propia copia del ancho de eje Y configurado; los ejes externos izquierdo y derecho consumen ancho de su lado respectivo.
- El diseño de los ejes se resuelve de nuevo cada vez que cambian los ejes, las vinculaciones, los modos o las opciones de diseño; las vinculaciones de indicadores se guardan por separado de las definiciones de ejes.

## Rangos de ejes

- `AxisRange` tiene dos formas: `Auto` (la predeterminada) y `Fixed { min, max }`. Auto escala a partir de los datos vinculados visibles; Fixed usa el dominio de precio bruto dado y desactiva el cálculo automático de rango.
- Un rango fijo surte efecto solo cuando ambos límites son finitos y `min < max`. Cualquier otro rango fijo recurre a `Auto`.
- Combinar un rango fijo con `PriceScaleMode::Log` requiere además `min > 0`.
- `Percent` sigue ejecutando el escalado automático para obtener un precio de referencia positivo y luego aplica los límites inferior y superior fijos a la escala resultante.

## Modos de escala de precio

| Modo | Asignación y semántica de etiquetas |
|---|---|
| `PriceScaleMode::Linear` | Asigna el precio bruto linealmente a la altura del área de trazado. Los ticks y tooltips muestran los precios brutos. |
| `PriceScaleMode::Log` | Asigna linealmente el logaritmo natural del precio. Los precios en cero o por debajo no se pueden asignar y el rango fijo requiere `min > 0`. |
| `PriceScaleMode::Percent` | La asignación de posición es idéntica a `Linear`. `reference_price` es el cierre de la primera barra visible y se usa para las etiquetas en porcentaje y las conversiones. |

`ChartConfig.price_scale_mode` sobrescribe el modo del eje principal del panel principal; todos los demás ejes siguen usando su propio `YAxis.mode`. Use `update_y_axis` para cambiar un eje no principal o un eje de otro panel.

## API de la vista para ejes

| Método | Comportamiento |
|---|---|
| `y_axes(pane)` | Ejes Y configurados del panel en orden de dibujo; el primero es el eje principal. `None` para un panel desconocido. |
| `y_axis(pane, axis_id)` | Busca un eje configurado por su id estable. |
| `y_axis_layouts(pane)` | Rectángulos resueltos de cada eje del panel en el diseño más reciente; `None` antes del primer diseño o para un panel desconocido. |
| `axis_scales(pane)` | Escalas de precio resueltas por eje de la escena construida más recientemente; `None` cuando no se ha construido nada o la caché de la escena está obsoleta. |
| `price_scale(pane)` | `PriceScale` resuelta del eje principal del panel. |
| `add_y_axis(pane, axis, cx)` | Añade un eje en tiempo de ejecución. Un id duplicado o un panel desconocido devuelven `false`. Si `y_axes` estaba vacío, el nuevo eje pasa a ser el principal. |
| `update_y_axis(pane, axis, cx)` | Reemplaza el eje con el mismo id. Un id desconocido o un valor igual devuelven `false`. |
| `remove_y_axis(pane, axis_id, cx)` | Elimina un eje. Los indicadores vinculados explícitamente al eje eliminado se restablecen al eje principal (`None`). Cuando se elimina el eje principal, las vinculaciones `None` siguen automáticamente al nuevo primer eje; cuando no queda ningún eje, el panel vuelve a usar el `YAxisId::PRIMARY` implícito. |
| `set_indicator_axis(id, y_axis_id, cx)` | Vincula un indicador a un eje de su panel; `None` o un id desconocido significa el eje principal. Devuelve `false` cuando la vinculación no cambia. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Convierte un índice de datos continuo y un precio bruto a píxeles lógicos locales de la escena usando el eje dado. No hay recurso a un eje desconocido: un eje desconocido, una escena sin pintar, una caché invalidada o una entrada no finita devuelven `None`. |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | La misma conversión partiendo de un timestamp en milisegundos UTC en el eje dado. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversión inversa en el eje dado. |

Las conversiones `*_on_axis` usan la escala resuelta de ese eje, por lo que `reverse` y un rango fijo se reflejan en la coordenada y devuelta. Los métodos simples `convert_to_pixel` y `convert_from_pixel` usan siempre el eje principal del panel.

## Opciones de diseño de ejes

`AxisLayoutOptions` contiene las tres dimensiones compartidas que usa la resolución del diseño. Sus valores predeterminados son las constantes de diseño:

| Campo | Tipo | Constante predeterminada |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT` (28 px lógicos) |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH` (76 px lógicos) |
| `gap` | `f64` | `DEFAULT_PANE_GAP` (0 px lógico) |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` construye un valor sin validación; `is_valid()` exige que los tres valores sean finitos y no negativos (cero es válido).
- Encadene `with_x_axis_height`, `with_y_axis_width` y `with_gap` para ajustar campos individuales.
- `axis_layout_options()` lee las opciones actuales y `set_axis_layout_options(options, cx)` las reemplaza de forma atómica. Un valor inválido o sin cambios devuelve `false` sin modificar el diseño, la caché ni el estado; una llamada correcta resuelve de nuevo el diseño con el rectángulo disponible más reciente y solicita un repintado.
- `x_axis_height` lo comparte el eje temporal inferior, `y_axis_width` es el ancho de cada eje de precio externo y `gap` separa los paneles adyacentes.

## Opciones de visualización

`DisplayOptions` controla la presentación numérica y los sufijos de zona horaria y sigue siendo `Copy`. Sus valores predeterminados son `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true` y `show_timezone_suffix = false`. Las reglas de zona horaria viven en el `ChartTimeZone` a nivel de gráfico, no en `DisplayOptions`; el campo `timezone` y el método `format_tooltip_time` eliminados se describen en [Versiones y compatibilidad](migration.md).

| Campo | Tipo | Predeterminado | Significado |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` adapta 2..=12 decimales según el paso del tick o el valor del tooltip; `Some` fuerza ese número de decimales, limitado a `0..=MAX_PRICE_PRECISION`. |
| `volume_precision` | `Option<u8>` | `None` | `None` conserva el formato heredado de dos decimales para el volumen; `Some` fuerza esa cantidad de decimales, limitada a `0..=MAX_PRICE_PRECISION`. |
| `group_thousands` | `bool` | `true` | Inserta separadores de miles `,` solo en la parte entera. |
| `trim_trailing_zeros` | `bool` | `true` | Elimina los ceros fraccionarios finales y un punto decimal final. |
| `show_timezone_suffix` | `bool` | `false` | Añade a las horas del tooltip la etiqueta de zona horaria resuelta (por ejemplo ` UTC+8`, o ` UTC-5` / ` UTC-4` a ambos lados de un cambio de horario). |

Ambos campos de precisión se limitan a `0..=MAX_PRICE_PRECISION` (12): por ejemplo, `Some(255)` formatea con 12 decimales. `SymbolMeta` tiene prioridad sobre los `DisplayOptions` globales; una precisión por símbolo no definida recurre al valor global. `DisplayOptions::with_symbol_meta(meta)` es el único punto de fusión y aplica `meta.price_precision.or(display.price_precision)` y `meta.volume_precision.or(display.volume_precision)`. Las vistas fusionan los metadatos actuales del símbolo en sus opciones efectivas de visualización, por lo que los anfitriones normalmente definen uno u otro en lugar de combinarlos manualmente.

## Zonas horarias del gráfico

La zona horaria es un `ChartTimeZone` a nivel de gráfico, no un campo de `DisplayOptions`. `DisplayOptions` sigue siendo `Copy`; `ChartTimeZone` es `Clone` pero no `Copy` y tiene dos formas: un desplazamiento fijo (`ChartTimeZone::fixed(offset)`) o un resolutor del host (`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`). `ChartTimeZone::default()` es `ChartTimeZone::fixed(TimeZoneOffset::UTC)`.

| Método | Comportamiento |
|---|---|
| `fixed(offset)` | Envuelve un `TimeZoneOffset`; cada marca de tiempo se resuelve al mismo desplazamiento. |
| `resolver(Arc<dyn TimeZoneResolver>)` | Resuelve cada marca de tiempo mediante el resolutor del host. |
| `iana(identifier)` | Constructor condicionado por la feature que devuelve `Result<ChartTimeZone, IanaTimeZoneError>`; requiere la feature `iana-timezone`. |
| `offset_at(utc_ms)` | `TimeZoneOffset` resuelto en esa marca de tiempo UTC. |
| `label_at(utc_ms)` | Etiqueta de visualización para esa marca de tiempo: la del desplazamiento en zonas fijas o el `label_at` del resolutor. |
| `format_tooltip_time(ts_ms, show_suffix)` | Formatea `YYYY-MM-DD HH:mm` en la zona y añade un espacio más `label_at(ts_ms)` cuando `show_suffix` es verdadero. |
| `fixed_offset()` | Devuelve `Some(TimeZoneOffset)` para zonas fijas y `None` para resolutores. |
| `identifier()` | Devuelve el identificador IANA del resolutor cuando existe; `None` para zonas fijas y resolutores personalizados sin identificador. |

`TimeZoneResolver` es un trait implementado por el host (`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` es obligatorio, `label_at(&self, utc_ms: i64) -> String` devuelve por defecto la etiqueta del desplazamiento e `identifier(&self) -> Option<&str>` devuelve `None` por defecto. El resolutor se consulta una vez por cada marca de tiempo mostrada al formatear, así que debe ser determinista y barato; la biblioteca nunca lee la zona horaria del sistema ni la hora actual. `TimeZoneOffset` garantiza que el desplazamiento devuelto esté en `-840..=840`.

Las etiquetas de ticks del eje temporal, las burbujas temporales del cursor, las horas del tooltip OHLC, las etiquetas de `show_timezone_suffix` y `TimeLabelContext.timezone` se resuelven todas en la marca de tiempo de la barra o tick que muestran. Por tanto, un rango visible que cruza un cambio de horario formatea cada lado con su propio desplazamiento: para `America/New_York`, el 2024-03-10 a las 07:00Z pasa de `UTC-5` a `UTC-4` (las etiquetas locales muestran 01:xx y luego 03:xx, saltándose 02:xx), y el 2024-11-03 a las 06:00Z vuelve de `UTC-4` a `UTC-5` (la hora local 01:xx se repite durante dos horas UTC consecutivas; las barras conservan sus propias marcas de tiempo y no se deduplican ni reordenan). Las etiquetas de `Period::Day1` y superiores usan la fecha local de la marca de tiempo de cada barra.

### Zonas IANA y horario de verano

La feature opcional `iana-timezone` está desactivada por defecto en `klinegp-core`, `klinegp-gpui`, `klinegp-tui` y `klinegp`. Al activarla añade `IanaTimeZone`, `IanaTimeZoneError` y `ChartTimeZone::iana(identifier)` respaldados por la base de datos de zonas horarias incluida en `jiff 0.2.46`. No se usa zoneinfo del sistema ni acceso a la red, y las compilaciones por defecto no compilan ni dependen de `jiff`.

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# o solo para el núcleo de cálculo:
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = 01:45 local (UTC-5); 07:00Z = 03:00 local (UTC-4).
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// Cambio en tiempo de ejecución; devuelve false si la zona no cambia.
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)` y `ChartTimeZone::iana(identifier)` validan el nombre y devuelven `IanaTimeZoneError::UnknownIdentifier` para un identificador vacío o desconocido; `IanaTimeZone::identifier()` y `ChartTimeZone::identifier()` devuelven el nombre IANA.
- Las etiquetas por defecto son desplazamientos numéricos como `UTC-5` o `UTC+5:30`, no abreviaturas ambiguas como EST/EDT. Sobrescribe `TimeZoneResolver::label_at` en un resolutor personalizado si necesitas abreviaturas.
- `IanaTimeZone` trunca hacia cero los desplazamientos históricos con segundos (solo relevante para la hora local media del siglo XIX) y recurre a UTC para marcas de tiempo fuera del rango representable; nunca entra en pánico.
- La feature solo aporta reglas IANA. Calendarios personalizados, sesiones de negociación, alineación de barras a la hora local y actualizaciones en línea de tzdb quedan fuera de alcance; `Bar.ts` sigue en milisegundos UTC.

En GPUI, asigna `ChartConfig.time_zone` al construir o llama a `view.set_time_zone(zone, cx)` en tiempo de ejecución; la TUI expone `TuiApp::time_zone()` y `set_time_zone(zone)`. Ambos renderizadores resuelven la zona por marca de tiempo y ninguno añade un selector interactivo de zona horaria.

## Formateadores de ticks y tooltip

`AxisTickFormatters` transporta hasta dos callbacks opcionales y está vacío de forma predeterminada; los callbacks no configurados mantienen las etiquetas integradas. Los callbacks solo reemplazan el texto mostrado y nunca cambian las posiciones de los ticks, los rangos, las líneas de cuadrícula, la retícula ni los valores de datos.

- `AxisTickFormatters::with_price(F)` instala un callback `Fn(PriceLabelContext, &str) -> String` que recibe el contexto de solo lectura y el texto de la etiqueta integrada.
- `AxisTickFormatters::with_time(F)` instala un callback `Fn(TimeLabelContext, &str) -> String`.
- Un resultado de callback vacío, de solo espacios o que contenga caracteres de control recurre a la etiqueta integrada.

`PriceLabelContext` describe un tick de precio:

| Campo | Tipo | Significado |
|---|---|---|
| `pane` | `PaneId` | Panel al que pertenece el tick. |
| `axis_id` | `YAxisId` | Eje al que pertenece el tick; el eje principal implícito es `YAxisId::PRIMARY`. |
| `mode` | `PriceScaleMode` | Modo de escala final usado por ese eje. |
| `value` | `f64` | Valor de precio bruto; el modo `Percent` también pasa el precio bruto, no el porcentaje. |

`TimeLabelContext` describe un tick de tiempo:

| Campo | Tipo | Significado |
|---|---|---|
| `period` | `Period` | Período actual de la serie. |
| `index` | `usize` | Índice global de barra basado en cero del tick. |
| `timestamp_ms` | `i64` | Timestamp en milisegundos UTC de esa barra. |
| `timezone` | `TimeZoneOffset` | Desplazamiento local resuelto en la marca de tiempo de este tick según la zona horaria del gráfico. |

`TooltipFormatter` envuelve el callback de contenido del tooltip OHLC. `TooltipFormatter::new()` comienza vacío y conserva las siete líneas integradas; `with_lines(F)` instala un callback `Fn(TooltipContext, &[String]) -> Vec<String>` que recibe el contexto y las líneas integradas actuales.

| Campo | Tipo | Significado |
|---|---|---|
| `pane` | `PaneId` | Panel alcanzado; los constructores de un solo panel usan `PaneId(0)`. |
| `index` | `usize` | Índice basado en cero de la barra ajustada. |
| `period` | `Period` | Período actual de la serie. |
| `bar` | `Bar` | Barra ajustada con valores OHLCV brutos. |
| `previous_close` | `Option<f64>` | Cierre de la barra anterior cuando existe y es finito. |
| `change_percent` | `Option<f64>` | Porcentaje de cambio respecto al cierre anterior cuando es calculable y finito. |

- Un `Vec` vacío devuelto oculta el tooltip; un resultado no vacío conserva como máximo `MAX_TOOLTIP_LINES` (32) líneas.
- Si alguna línea conservada está en blanco o contiene caracteres de control, todo el resultado recurre a las siete líneas integradas.
- El formateador no cambia la retícula, los globos de los ejes, el panel alcanzado, los datos ni el viewport.

| Método de la vista | Comportamiento |
|---|---|
| `tick_formatters()` | Formateadores actuales de ticks de ejes. |
| `set_tick_formatters(formatters, cx)` | Reemplaza los formateadores de ticks; devuelve `false` para un valor igual o los mismos callbacks compartidos. |
| `tooltip_formatter()` | Formateador actual del tooltip OHLC. |
| `set_tooltip_formatter(formatter, cx)` | Reemplaza el formateador del tooltip; devuelve `false` para un valor igual o el mismo callback compartido. |
| `display_options()` | Opciones de visualización actuales. |
| `set_display_options(options, cx)` | Reemplaza las opciones de visualización; devuelve `false` cuando nada ha cambiado. |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## Formato de números grandes

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` abrevia valores grandes con sufijos según `BigNumberStyle::{International, Chinese}` (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`). `format_decimal` sigue siendo el formateador decimal fijo con agrupación/recorte opcionales.

- `decimals` se limita a `MAX_PRICE_PRECISION` (`12`). `NaN`, `inf` y `-inf` coinciden con `format_decimal` (`"NaN"`, `"inf"`, `"-inf"`). Cero, `-0.0` y negativos pequeños que redondean a cero salen sin signo menos y con decimales fijos (`"0.00"`), sin comas de millares.
- El sufijo solo aparece si el valor absoluto alcanza el umbral: `International` `K` (1e3) / `M` (1e6) / `B` (1e9) / `T` (1e12); `Chinese` `万` (1e4) / `亿` (1e8) / `万亿` (1e12). Por debajo del primer nivel sale el decimal fijo, p. ej. `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`.
- La subida de nivel se decide con el **valor redondeado mostrado** (razón vecina 1000 en `International` y 10000 en `Chinese`, pudiendo saltar varios niveles), y el nivel máximo no sube más: `99_999_996.0` (2, `Chinese`) da `"1.00亿"` y `1.5e16` (`Chinese`) da `"15000.00万亿"`. Los negativos conservan `-` y suben por valor absoluto (`-1234.5` -> `"-1.23K"`).

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## Límites

- Las zonas horarias no cambian los datos: `Bar.ts` siempre son milisegundos UTC, y las zonas solo afectan el texto mostrado, las burbujas del cursor, los tooltips y `TimeLabelContext.timezone`. El agrupamiento en barras, el orden y la semántica de `Period` siguen en UTC, y no se admiten patrones de fecha específicos de la configuración regional.
- La visualización IANA/DST requiere la feature `iana-timezone` o un `TimeZoneResolver` del host; las compilaciones por defecto solo admiten desplazamientos fijos. Las reglas DST históricas provienen de la tzdb incluida; no se usan zoneinfo del sistema, bases de zonas en línea, sesiones de negociación ni alineación de barras a la hora local. Al terminar el horario de verano se repite una hora local, por lo que dos barras UTC distintas pueden mostrar la misma etiqueta local; el posicionamiento del cursor y los índices de datos siguen usando marcas de tiempo UTC e índices de serie.
- Los formateadores solo reemplazan el texto mostrado; no pueden cambiar las posiciones de los ticks, las escalas, los rangos, las líneas de cuadrícula, la retícula, la prueba de impacto, los datos ni el viewport.
- Mientras una tarjeta de detalle de marcador está visible, se suprime el tooltip OHLC; el `TooltipFormatter` original vuelve tras cerrarse la tarjeta.
- `MAX_TOOLTIP_LINES` limita las líneas personalizadas del tooltip, y cualquier línea en blanco o con caracteres de control descarta todo el resultado personalizado en favor de las líneas integradas.
- `DisplayOptions.price_precision` está limitado por `MAX_PRICE_PRECISION`; una precisión forzada no puede superar los 12 decimales, y los ejes `Log` no pueden asignar precios en cero o por debajo.

## Relacionado

- [Referencia de la API de View](api-view.md) — tablas de métodos agrupadas para los setters de ejes, visualización y formateadores.
- [Configuración y diseño](api-config.md) — campos de `ChartConfig` y el diseño de paneles predeterminado.
- [Tipos de datos base](api-types.md) — referencia a nivel de campo de `YAxis`, `DisplayOptions`, `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` y los contextos de los formateadores.
- [Temas y apariencia](theming.md) — tokens del tema que colorean ejes, líneas de cuadrícula, tooltips y la retícula.
