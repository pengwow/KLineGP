---
title: Configuración y diseño
description: Cada campo de ChartConfig y su valor predeterminado, además del diseño de análisis predeterminado, los tipos de panel y las vinculaciones de indicadores.
---

# Configuración y diseño

`ChartConfig` es la configuración de construcción de `KLineChartView`. Contiene el estilo inicial del gráfico principal, la sustitución del modo de precio para el eje principal del panel principal, los parámetros del viewport, el diseño de paneles, las vinculaciones de indicadores, las opciones de visualización, la zona horaria del gráfico, la opción de eje de precio adaptable, las sobrescrituras de tema, los formateadores y los atajos de teclado. Esta página enumera cada campo con su valor predeterminado y después describe el diseño de análisis predeterminado y cómo se reparte la configuración entre el momento de construcción y los setters en tiempo de ejecución.

## Campos de ChartConfig

| Campo | Tipo | Predeterminado | Propósito |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | Forma de dibujo de la serie principal. |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | Sobrescribe el modo de escala de precio del eje principal del panel principal; los demás ejes conservan su propio `YAxis.mode`. |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH` (8.0) | Espaciado inicial de barras en px lógicos por barra. |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO` (0.08) | Relleno derecho como proporción del ancho del área de trazado. |
| `font_family` | `Option<SharedString>` | `None` | Familia de fuentes; `None` usa el valor predeterminado de GPUI `.SystemUIFont`. |
| `diagnostics` | `bool` | `false` | Imprime diagnósticos de renderizado del primer fotograma y de cada 60 fotogramas; no cambia la semántica de renderizado. |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | Diseño inicial de paneles, incluidos los ids de indicador referenciados por cada panel. |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | Vinculaciones iniciales de indicadores consumidas en la construcción. |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT` (500) | Número de barras solicitadas por `load_latest` y las solicitudes de páginas más antiguas. |
| `overlay_toolbar` | `bool` | `false` | Renderiza la barra de herramientas de Overlays con ajuste de línea sobre el gráfico cuando es `true`. |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | Precisión global de precio y volumen, agrupamiento, ceros finales y sufijo del tooltip; la precisión por símbolo es una sobrescritura de tiempo de ejecución, no un campo de `ChartConfig`. |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()` (`Fixed(TimeZoneOffset::UTC)`) | Zona horaria a nivel de gráfico para las etiquetas del eje temporal, burbujas del cursor, horas y sufijos del tooltip. Configúrala con `ChartTimeZone::fixed(offset)`, `ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)` o, con la feature `iana-timezone`, `ChartTimeZone::iana(identifier)`. |
| `theme_toggle` | `bool` | `false` | Añade un botón de tema cuando `overlay_toolbar` también es `true`. |
| `overlay_toolbar_groups` | `bool` | `false` | Pliega las 18 herramientas de dibujo en cuatro menús agrupados cuando se muestra la barra de herramientas. |
| `overlay_style_editor` | `bool` | `false` | Muestra el panel de estilo del Overlay seleccionado (`316 × 166`) arriba a la derecha del gráfico (8 muestras, Solid / Dashed / Dotted, anchos predefinidos, entrada de color hex, relleno, etiquetas, restablecer, cerrar). |
| `show_last_price_line` | `bool` | `false` | Dibuja una línea horizontal discontinua en el último cierre con una etiqueta de precio correspondiente en el eje derecho. |
| `responsive_price_axis` | `bool` | `false` | Activa el cambio adaptable del eje de precio según el ancho del viewport de la ventana. Cuando el ancho del viewport es inferior a `COMPACT_PRICE_AXIS_BREAKPOINT` (1280 px lógicos), el eje de precio usa el estilo compacto: `COMPACT_PRICE_AXIS_WIDTH` (56 px lógicos), texto de tick de precio y de globo de 11px, margen de etiqueta de 6px y altura de globo de 18px; en caso contrario se conservan `layout.y_axis_width` y el estilo estándar (12px/8px/20px). Solo cambian los ticks de precio, la etiqueta de último precio y el globo de precio de la retícula; el eje temporal, el tooltip OHLC, las líneas de cuadrícula y las demás primitivas quedan sin cambios. `layout.y_axis_width` sigue siendo la base para pantallas anchas, y `axis_layout_options()` devuelve el valor configurado en lugar del ancho compacto. |
| `locale` | `Locale` | `Locale::ZhCn` | Idioma de la interfaz. |
| `tick_formatters` | `AxisTickFormatters` | vacío | Callbacks opcionales para las etiquetas de ticks de los ejes de precio y temporales. |
| `tooltip_formatter` | `TooltipFormatter` | vacío | Callback opcional de líneas del tooltip OHLC. |
| `theme_overrides` | `ThemeOverrides` | vacío | Sobrescrituras parciales de tokens aplicadas sobre el tema base. |
| `hotkeys` | `HotkeyBindings` | default | Teclas de navegación integradas activas, sin reemplazos `with_binding` ni atajos de aplicación `with_custom_binding`. La capa predeterminada implícita incluye las teclas de navegación de marcadores `[` (PreviousMarker) y `]` (NextMarker) sin modificar; `with_builtin_enabled(false)` las desactiva junto con los demás valores predeterminados integrados, mientras que un `with_binding` explícito para esas teclas sigue prevaleciendo. |
| `zoom_enabled` | `bool` | `true` | Permite que los gestos y atajos del usuario hagan zoom (rueda, zoom de teclado y `ZoomIn`/`ZoomOut`); el `zoom_at_*` programático sigue disponible. |
| `scroll_enabled` | `bool` | `true` | Permite que los gestos y atajos del usuario desplacen (arrastre izquierdo, navegación por teclado y `Scroll*`); el `scroll_*` programático y `set_viewport` siguen disponibles. |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY` (100) | Capacidad del historial de edición de Overlays; `0` desactiva el registro del historial. Consulta [Dibujo y Overlays](overlays.md). |

`display` sigue siendo el respaldo global, también para `price_precision` y `volume_precision`. `SymbolMeta` no forma parte de `ChartConfig`; se instala en tiempo de ejecución con `set_symbol_meta(meta, cx)`. La precisión del símbolo sobrescribe la precisión global correspondiente, mientras que los campos del símbolo no definidos recurren a `display`.

## Constructores

| Constructor | Resultado |
|---|---|
| `ChartConfig::default()` | El diseño de análisis de cuatro paneles con las cinco vinculaciones predeterminadas de indicadores y todos los demás campos en su valor predeterminado. |
| `ChartConfig::single_pane()` | Un único panel principal sin indicadores; todos los demás campos igualan a `ChartConfig::default()`. |

## Diseño de análisis predeterminado

`ChartLayout` contiene `panes: Vec<Pane>` junto con los valores compartidos `x_axis_height`, `y_axis_width` y `gap`. Sus valores predeterminados son `DEFAULT_TIME_AXIS_HEIGHT` (28 px lógicos), `DEFAULT_PRICE_AXIS_WIDTH` (76 px lógicos) y `DEFAULT_PANE_GAP` (0 px lógico); `MIN_PANE_HEIGHT` es 60 px lógicos. `AxisLayoutOptions` usa los mismos tres valores predeterminados.

`ChartLayout::analysis_default()` construye cuatro paneles con proporciones de altura `[0.52, 0.16, 0.16, 0.16]`:

| Panel | Tipo | Proporción de altura | Indicadores | Ejes Y |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`, `IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` construye un panel principal `PaneId(0)` con proporción 1.0 y sin indicadores. `PaneKind` tiene tres variantes: `Main` para el panel de velas, `Volume` para el panel de volumen e `Indicator(IndicatorId)` para un subpanel de indicador que lleva su id de indicador principal.

Cada `Pane` tiene los siguientes campos:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `PaneId` | Identificador de panel basado en cero. |
| `kind` | `PaneKind` | Tipo semántico del panel. |
| `height_ratio` | `f64` | Peso de altura normalizado al resolver el diseño. |
| `y_axes` | `Vec<YAxis>` | Ejes de precio del panel; el primero es el eje principal. |
| `indicators` | `Vec<IndicatorId>` | Ids de instancias de indicador referenciadas por el panel, en orden de leyenda. |

`default_analysis_indicators()` devuelve las cinco entradas `IndicatorBinding` que usa el diseño predeterminado. Cada vinculación es `{ id, pane, key, y_axis_id }`; cada vinculación predeterminada tiene `y_axis_id = None`.

| Id de vinculación | Clave de indicador | Panel | Eje Y |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## Construcción frente a tiempo de ejecución

Algunos campos solo surten efecto en la construcción o deben cambiarse mediante un método dedicado:

- `font_family` no tiene setter en tiempo de ejecución; queda fijo durante la vida útil de la vista.
- `bar_width` y el viewport se actualizan mediante `set_viewport` y las API de zoom en lugar de volver a usar `ChartConfig`.
- `price_scale_mode` sobrescribe el modo del eje principal del panel principal; cada otro eje usa su propio `YAxis.mode`. Cambie otros ejes individualmente con `update_y_axis`.
- `responsive_price_axis` es una opción de construcción sin setter en tiempo de ejecución, así que elíjala al crear la vista.
- `load_page_size` lo consume el controlador de carga en la construcción.
- `layout` puede ajustarse en tiempo de ejecución con `add_y_axis`, `update_y_axis`, `remove_y_axis` y los métodos de creación/eliminación de indicadores.
- `chart_style`, `display`, `time_zone`, `locale`, `tick_formatters`, `tooltip_formatter`, `theme_overrides` y `hotkeys` tienen setters en tiempo de ejecución; consulte las tablas de métodos agrupadas en la [Referencia de la API de View](api-view.md). `set_time_zone(zone, cx)` invalida la escena y notifica solo cuando la zona cambia realmente.
- `zoom_enabled` y `scroll_enabled` pueden alternarse en tiempo de ejecución mediante los getters y setters de la vista (`zoom_enabled()`, `set_zoom_enabled(enabled)`, `scroll_enabled()`, `set_scroll_enabled(enabled)`); un cambio no repinta y solo condiciona gestos y atajos del usuario, dejando intactos las API programáticas, la retícula, la selección y la caché de escena.

## Marcadores y vinculación de vistas

`ChartConfig` no contiene ninguna lista de marcadores ni ningún grupo de vinculación; ambos son estado en tiempo de ejecución, propiedad del anfitrión y compartido entre vistas:

- Los marcadores se suministran con `view.replace_markers(list, cx)` y se borran con `clear_markers(cx)`; `ChartMarker::pane` tiene como valor predeterminado `PaneId(0)`, así que los anfitriones de un solo panel conservan el comportamiento de 0.7 sin campos adicionales. Las listas de marcadores no forman parte de `workspace_store` ni de `ChartConfig`; use `klinegp::marker_store` si se requiere la persistencia del anfitrión.
- `ChartLinkGroup` lo crea el anfitrión (`ChartLinkGroup::new()`) y se comparte clonando el handle para cada vista mediante `view.set_link_group(Some(group), cx)`; no es un campo de `ChartConfig`, no se serializa y no entra en las instantáneas del espacio de trabajo. Solo las vistas GPUI lo admiten.
- La navegación por teclado de marcadores usa la configuración de `hotkeys` anterior: las vinculaciones predeterminadas `[`/`]` pueden reemplazarse con `with_binding`, desactivarse con `with_builtin_enabled(false)` o cambiarse en tiempo de ejecución con `set_hotkeys`.

## Límites

- Los tipos de campo y los valores predeterminados siguen el código fuente; esta página no enumera las firmas de métodos de `KLineChartView`.
- `diagnostics` solo controla la impresión de diagnósticos y no cambia la semántica de renderizado.
- `load_page_size` afecta al controlador de carga propio de la vista; un anfitrión que aplica los resultados manualmente decide su propio tamaño de página.
- `single_pane()` solo cambia `layout` e `indicators`; todos los demás campos igualan a `ChartConfig::default()`.
- `theme_overrides` se superponen al tema pasado a `KLineChartView::new` y permanecen efectivos a través de `set_theme`.
- Las listas de marcadores, el estado de interacción de marcadores y la pertenencia al grupo de vinculación no son configuración y `workspace_store` no los restaura; consulte [Marcadores de eventos](markers.md) e [Interacción y atajos](interaction.md).

## Relacionado

- [Referencia de la API de View](api-view.md) — setters en tiempo de ejecución y las tablas completas de métodos.
- [Tipos de datos base](api-types.md) — referencia a nivel de campo de `ChartLayout`, `Pane`, `YAxis` y las vinculaciones de indicadores.
- [Ejes y formato](axes-and-formatting.md) — modos de ejes, opciones de diseño y opciones de visualización.
- [Temas y apariencia](theming.md) — tokens del tema, sobrescrituras y estilos de gráfico.
