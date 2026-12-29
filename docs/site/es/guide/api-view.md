---
title: Referencia de la API de View
description: Referencia rápida agrupada de los métodos de KLineChartView, desde la carga de datos y el control de la ventana de visualización hasta indicadores, Overlays, marcadores, eventos y exportación.
---

# Referencia de la API de View

Esta página es una referencia rápida agrupada de los métodos públicos de `KLineChartView` en la versión actual. Cada tabla enumera un nombre de método con una nota de comportamiento de una línea; los tipos de parámetros completos, los tipos de retorno y los comentarios de documentación están en [docs.rs/klinegp](https://docs.rs/klinegp). Los métodos se agrupan por área funcional en lugar de por orden de código fuente, y cada método listado aquí se puede llamar desde el código del anfitrión. Para recorridos guiados, consulta [Integración de datos](data-integration.md), [Indicadores](indicators.md), [Dibujo y Overlays](overlays.md) y [Capacidades](capabilities.md).

Una secuencia típica del anfitrión toca varios grupos seguidos:

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

Los métodos que devuelven `bool` indican si el estado cambió realmente (un valor igual, un identificador desconocido o una acción no disponible devuelven `false`); los métodos que asignan una instancia o aceptan una lista completa devuelven `Option`, `Result` o un identificador nuevo. Los métodos mutadores que necesitan un redibujo toman el contexto `cx` de GPUI y notifican a la vista por sí mismos, excepto `push_tick` y `push_bar`, que solo marcan la vista como sucia y delegan en el anfitrión para desencadenar el redibujo.

## Constructores y consultas de estado

| Método | Comportamiento |
|---|---|
| `new(series, config, theme, cx)` | Crea la entidad de la vista a partir de una serie inicial, `ChartConfig` y un tema base; no crea ventana ni raíz. |
| `layout()` | Configuración actual de los paneles (arrastrar los separadores actualiza de inmediato las proporciones de altura de los paneles). |
| `solved_layout()` | Disposición resuelta a partir de la trama más reciente; `None` antes del primer pintado. |
| `maximized_pane()` | Panel maximizado actualmente, o `None` cuando se muestra la disposición completa. |
| `axis_layout_options()` | Altura actual del eje de tiempo, anchos de ejes externos y espaciado entre paneles en px lógicos. |
| `set_axis_layout_options(options, cx)` | Reemplaza esas opciones de disposición de ejes de forma atómica; devuelve si algo cambió. |
| `state()` | Estado actual del núcleo del gráfico: ventana de visualización, seguimiento automático, retícula y revisión. |
| `viewport()` | Instantánea actual de la ventana de visualización en px lógicos. |
| `interaction()` | Estado actual de interacción del núcleo (desplazamiento pendiente, desplazando, retícula, dibujando, ...). |
| `resizing_divider()` | Índice del separador de panel que se está arrastrando; 0 está entre los paneles 0 y 1. |
| `frame_stats()` | Estadísticas del último pintado completado (tiempos de trama, consumo de la marca de sucio, actualizaciones en tiempo real). |
| `text_cache_stats()` | Estadísticas acumuladas de la caché de texto. |
| `accessibility_summary()` | Resumen de accesibilidad localizado: símbolo, período, recuento de barras, recuento de Overlays, selección, herramienta activa y tema. |

## Paneles

| Método | Comportamiento |
|---|---|
| `create_indicator_pane(key, insert, cx)` | Crea de forma atómica un nuevo panel de indicador y su instancia integrada; `insert: PaneInsert` es `After(PaneId)` o `End`. Devuelve `None` para una clave inválida, un destino `After` desconocido o identificadores de panel/indicador agotados, sin cambiar la disposición ni el estado. |
| `create_registered_indicator_pane(key, insert, cx)` | La misma creación atómica desde una definición personalizada registrada; devuelve `Result<(PaneId, IndicatorId), IndicatorBuildError>`, con `Invalid` para un destino desconocido o identificadores agotados. |
| `remove_pane(pane, cx)` | Elimina un panel no principal y sus indicadores; `false` para el panel principal o un identificador desconocido. Los identificadores restantes no se renumeran; eliminar el panel maximizado restaura primero la disposición completa. |
| `set_pane_height_ratio(pane, ratio, cx)` | Solo escribe el peso de altura configurado; exige un ratio finito `> 0`, devuelve si cambió, emite `PanesChanged` con éxito y no resuelve la geometría ni reinicia la interacción. |
| `set_pane_maximized(pane, cx)` | Maximiza un panel (`Some`) o restaura la disposición completa (`None`); solo se resuelve una disposición temporal de un único panel, por lo que `layout()` conserva la configuración completa. Devuelve `false` si no cambia o para un panel desconocido. |

`maximized_pane()` informa del panel maximizado activo, o `None`.

## Datos y carga

| Método | Comportamiento |
|---|---|
| `set_data(series, cx)` | Reemplaza la serie: restablece el cargador a `Idle`, reconstruye los indicadores, borra las cachés y la retícula, y notifica. El seguimiento automático decide si la ventana de visualización vuelve al borde derecho. |
| `set_turnover(turnover, cx)` | Establece o borra la columna de importe de la serie actual y reconstruye los indicadores; devuelve `Result<(), SeriesError>`. |
| `push_tick(tick)` | Aplica un tick alineado con el intervalo a la barra en formación; las actualizaciones válidas solo marcan la vista como sucia y nunca notifican. |
| `push_bar(bar, turnover)` | Aplica una barra completa en tiempo real mediante `Series::apply_bar`; las actualizaciones válidas solo marcan la vista como sucia y nunca notifican. Devuelve `Result<BarOutcome, SeriesError>`. |
| `realtime_status()` | `RealtimeStatus` actual: `Idle`, `Unsupported`, `Subscribing`, `Subscribed` o `Error`. |
| `restart_realtime(cx)` | Desmonta la sesión actual e inicia una suscripción para el símbolo y el período actuales; devuelve si el cargador la aceptó. Sin cargador o con una serie vacía termina en `Idle` y devuelve `false`; un cargador no compatible pasa a `Unsupported` y devuelve `false`. |
| `stop_realtime(cx)` | Detiene la sesión de suscripción actual y devuelve si se liberaron realmente estado o recursos; el estado vuelve a `Idle`. |
| `series()` | Referencia a la `Series` actual. |
| `set_loader(loader)` | Instala el `DataLoader` asíncrono que usan las API de carga. |
| `load_latest(cx)` | Solicita la página más reciente; devuelve `false` sin cargador. |
| `load_older(cx)` | Solicita una página más antigua; devuelve `true` solo cuando está cargada, existe más histórico, la serie no está vacía (tiene una primera barra) y no hay ninguna solicitud antigua en curso. |
| `retry_load(cx)` | Reintenta el último fallo reintentable; devuelve `false` sin cargador o cuando el error no es reintentable. |
| `switch_symbol(symbol, cx)` | Cambia de símbolo: limpia la serie, reconstruye los indicadores, restablece la ventana de visualización e inicia una solicitud Latest; devuelve `false` sin cargador. |
| `switch_period(period, cx)` | Cambia de período con la misma secuencia de reinicio; devuelve `false` sin cargador. |
| `apply_load_result(ticket, result, cx)` | Aplica un resultado del cargador contra su `RequestTicket` y devuelve el resultado `LoadApply` (`Stale`, `Ignored`, `Replaced`, `Prepended` o `Failed`). |
| `load_status()` | `LoadStatus` actual (`Idle`, `Loading`, `Loaded` o `Error`). |
| `loader_generation()` | Generación de carga actual; avanza al refrescar, cambiar y en el reintento de Latest. |
| `has_more_older()` | Indica si hay histórico más antiguo disponible para paginar. |
| `is_loading_latest()` | Indica si hay una solicitud Latest en curso. |
| `is_loading_older()` | Indica si hay una solicitud de página más antigua en curso. |
| `is_realtime_dirty()` | Indica si hay actualizaciones de ticks o barras en tiempo real esperando el próximo prepaint. |
| `load_retry_rect()` | Área de clic de reintento en caché del cartel de carga, si el cartel es válido actualmente. |
| `load_banner_layout()` | Disposición en caché del cartel de carga, o `None` si aún no se ha dibujado o está obsoleta. |

`push_bar` sigue la misma regla que `push_tick`: las actualizaciones válidas solo marcan la vista como sucia y cuentan una actualización pendiente; el anfitrión programa la siguiente trama. Una carga Latest correcta inicia automáticamente una suscripción en tiempo real cuando el cargador implementa `subscribe` y la serie cargada no está vacía: `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, un `retry_load` Latest y destruir la vista desmontan primero la sesión actual; `load_older` y un reintento Older la dejan intacta. Una suscripción fallida o no admitida nunca cambia `LoadStatus` ni la serie. Los cambios de suscripción se notifican mediante el evento `RealtimeStatusChanged` después de los demás tipos de evento.

## Ventana de visualización y coordenadas

| Método | Comportamiento |
|---|---|
| `set_viewport(viewport, cx)` | Actualización programática de la ventana de visualización, limitada a los límites legales cuando se conoce el ancho del trazado; actualiza el seguimiento automático y puede desencadenar la carga automática de una página más antigua. Emite solo `VisibleRangeChanged`, nunca `ViewportAction`. |
| `scroll_by_distance(pane, distance_px, cx)` | Desplaza horizontalmente una distancia en píxeles; los valores positivos van hacia datos más recientes y los negativos hacia datos más antiguos. |
| `scroll_to_data_index(pane, data_index, cx)` | Desplaza un índice de datos continuo (se admiten fracciones) hasta el centro horizontal manteniendo el nivel de zoom. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | Desplaza una marca de tiempo en milisegundos UTC (se permite entre barras) hasta el centro horizontal. |
| `scroll_to_real_time(cx)` | Vuelve a los datos más recientes y reactiva el seguimiento automático. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | Hace zoom en el panel alrededor de una coordenada x en px lógicos local a la escena; `factor > 1` acerca. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | Hace zoom alrededor de un índice de datos continuo; `factor > 1` acerca. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | Hace zoom alrededor de una marca de tiempo en milisegundos UTC; `factor > 1` acerca. |
| `convert_to_pixel(pane, data_index, price)` | Convierte un índice de datos continuo y un precio a píxeles lógicos locales a la escena usando la última escena construida. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | Misma conversión partiendo de una marca de tiempo en milisegundos UTC. |
| `convert_from_pixel(pane, position)` | Conversión inversa de píxeles lógicos locales a la escena a un índice de datos continuo y un precio. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Convierte usando un eje Y concreto; los identificadores de eje desconocidos devuelven `None` (sin respaldo al eje principal). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Misma conversión por marca de tiempo sobre un eje Y concreto. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversión inversa sobre un eje Y concreto. |
| `visible_range(pane)` | Rango de índices de datos visibles del panel, incluida una barra adicional dibujada a cada lado. |
| `zoom_enabled()` | Si los gestos y atajos del usuario pueden hacer zoom; valor predeterminado `true`. |
| `scroll_enabled()` | Si los gestos y atajos del usuario pueden desplazar; valor predeterminado `true`. |
| `set_zoom_enabled(enabled)` | Activa o desactiva el zoom del usuario con rueda/teclado y las acciones `ZoomIn`/`ZoomOut`; un valor igual devuelve `false`, y no repinta ni borra la retícula ni la selección. El `zoom_at_*` programático sigue disponible. |
| `set_scroll_enabled(enabled)` | Activa o desactiva el desplazamiento del usuario con arrastre/teclado y las acciones `Scroll*`; un valor igual devuelve `false`, y no repinta ni borra la retícula ni la selección. El `scroll_*` programático y `set_viewport` siguen disponibles. |

Cada método `scroll_*` / `zoom_at_*` emite una `ViewportAction` después de `VisibleRangeChanged` cuando devuelve `true` y el viewport cambió realmente: `zoom_at_*` usa el kind `Zoom`, mientras que `scroll_*` y `scroll_to_real_time` usan `Scroll`; el panel es el indicado explícitamente, o el primer panel visible de la disposición efectiva para `scroll_to_real_time`. `set_viewport` emite solo `VisibleRangeChanged`, nunca `ViewportAction`. Consulte [Eventos](events.md) para todos los eventos y el orden fijo de despacho.

## Indicadores

| Método | Comportamiento |
|---|---|
| `indicators()` | `IndicatorSet` actual (entradas, claves de parámetros, salidas y visibilidad por salida). |
| `create_indicator(pane, key, cx)` | Crea una instancia de indicador integrado en el eje principal del panel; `None` para una clave inválida o un panel desconocido. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | Crea una instancia integrada vinculada a un eje Y concreto; un identificador de eje desconocido se normaliza al eje principal. |
| `remove_indicator(id, cx)` | Elimina la instancia; un panel no principal que se queda sin indicadores también se elimina. |
| `toggle_indicator_output(id, output_index, cx)` | Invierte la visibilidad de una salida (mismo efecto que hacer clic en ella en la leyenda). |
| `set_indicator_key(id, key, cx)` | Reemplaza la clave de parámetros de una instancia integrada fuera del diálogo; conserva la visibilidad de las salidas y deja intacta la instancia anterior si falla. |
| `open_param_dialog(id, cx)` | Abre el diálogo de parámetros de una instancia; `false` para un identificador desconocido o un indicador sin parámetros. |
| `confirm_param_dialog(cx)` | Valida y aplica los valores del diálogo; una entrada inválida deja el diálogo abierto con un error. |
| `cancel_param_dialog(cx)` | Cierra el diálogo sin cambiar los parámetros. |
| `param_dialog()` | Estado actual del diálogo de parámetros, o `None`. |
| `register_indicator(definition)` | Registra una `IndicatorDefinition` de Rust en el registro de esta vista; rechaza identificadores duplicados y metadatos inválidos. |
| `indicator_registry()` | Registro de indicadores personalizados de la vista (los integrados no se listan). |
| `create_registered_indicator(pane, key, cx)` | Crea una instancia a partir de una definición registrada en el eje principal del panel. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | Crea una instancia registrada vinculada a un eje Y concreto (un identificador de eje desconocido vuelve al eje principal). |
| `set_registered_indicator_params(id, key, cx)` | Reemplaza los parámetros de una instancia registrada (solo la misma definición); un fallo conserva la instancia anterior. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | Monta/desmonta un catálogo compartido de solo lectura (`true` solo si cambia el `Arc`, sin reconstruir ni `notify`) o lo consulta. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | Fija/limpia/lee `IndicatorOutputStyle` por salida; valor inválido o igual devuelve `false` sin notify y un cambio limpia la caché de escena y notifica. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | Captura de solo lectura en orden de inserción de `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` (sin efectos en `notify`/caché; solo captura). |

## Ejes Y

| Método | Comportamiento |
|---|---|
| `y_axes(pane)` | Ejes Y configurados en el panel en orden de dibujo; el primero es el eje principal. |
| `y_axis(pane, axis_id)` | Busca un eje Y configurado por su identificador estable. |
| `y_axis_layouts(pane)` | Rectángulos resueltos de los ejes del panel en la disposición más reciente. |
| `axis_scales(pane)` | Escalas de precio resueltas por eje a partir de la última escena construida. |
| `price_scale(pane)` | Escala resuelta del eje principal del panel a partir de la última escena construida. |
| `add_y_axis(pane, axis, cx)` | Añade una instancia de eje Y en tiempo de ejecución; rechaza identificadores duplicados y paneles desconocidos. |
| `update_y_axis(pane, axis, cx)` | Reemplaza una configuración de eje Y existente por identificador. |
| `remove_y_axis(pane, axis_id, cx)` | Elimina un eje Y; los indicadores vinculados explícitamente a él se restablecen al eje principal. |
| `set_indicator_axis(id, y_axis_id, cx)` | Vincula una instancia de indicador a un eje Y de su panel; `None` o un identificador desconocido significa el eje principal. |

## Overlays y barras de herramientas

| Método | Comportamiento |
|---|---|
| `overlays()` | Todos los Overlays en orden de dibujo. |
| `overlay(id)` | Busca un Overlay por identificador. |
| `selected_overlay()` | Identificador del Overlay seleccionado actualmente, o `None`. |
| `active_overlay_tool()` | Herramienta de dibujo de un solo uso activa, o `None` en modo de selección. |
| `set_overlay_tool(tool, cx)` | Activa una herramienta de dibujo o vuelve al modo de selección; restablece el estado transitorio de interacción y borra la retícula. |
| `select_overlay(id, cx)` | Selecciona un Overlay visible. |
| `delete_selected_overlay(cx)` | Elimina el Overlay seleccionado a menos que esté bloqueado. |
| `remove_overlay(id, cx)` | Elimina el Overlay con ese identificador si no está bloqueado; un identificador desconocido o un objeto bloqueado devuelve `false` sin efectos secundarios. Eliminar el Overlay seleccionado borra la selección; la herramienta de dibujo activa se conserva, cualquier borrador de dibujo se descarta y se restablecen los estados transitorios del puntero y la retícula. A diferencia de este método, `clear_overlays` sigue eliminando objetos bloqueados y borra la herramienta activa. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | Lista ids coincidentes o elimina ids deduplicados, poniendo los bloqueados en `skipped_locked` (nunca forzados) y los desconocidos en `skipped_unknown`. Solo si hay borrados emite un `OverlaysChanged` y como mucho un `SelectionChanged`; si no, cero efectos. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | Consulta y luego elimina; pasa `locked: Some(false)` para excluir los bloqueados. A diferencia de `clear_overlays`, nunca fuerza su borrado. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | Aplica `#RRGGBB`/`#RRGGBBAA` al Overlay seleccionado no bloqueado (`Err` si formato inválido, `Ok(false)` sin selección/bloqueado/igual). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | Lecturas `Option<Rect>` y `Option<(&str, bool)>` de la caja hex (`None` con panel oculto). |
| `set_overlay_locked(id, locked, cx)` | Establece el estado de bloqueo. |
| `set_overlay_visible(id, visible, cx)` | Establece la visibilidad; ocultar el objeto seleccionado también borra la selección. |
| `clear_overlays(cx)` | Elimina todos los Overlays (incluidos los bloqueados) y borra la selección y la herramienta activa. |
| `replace_overlays(overlays, cx)` | Reemplaza toda la lista de forma atómica; un fallo de validación deja el estado actual sin cambios. |
| `create_overlay(kind, anchors, cx)` | Crea un Overlay terminado con anclas de datos y devuelve su nuevo identificador. |
| `set_overlay_style(id, style, cx)` | Reemplaza el estilo de un Overlay; `false` para estilos inválidos, identificadores desconocidos u objetos bloqueados. |
| `set_overlay_text(id, text, cx)` | Actualiza el texto de un Overlay textual desbloqueado (una sola línea no vacía, como máximo 160 caracteres). |
| `overlay_hit_at(position)` | Prueba un punto lógico local a la escena contra manejadores y cuerpos de Overlays. |
| `overlay_handle_rects()` | Rectángulos de manejadores del Overlay visible seleccionado en px lógicos locales a la escena. |
| `overlay_toolbar_layout()` | Disposición de solo lectura de la barra de herramientas Overlay plana en px lógicos locales a la ventana; `None` cuando está desactivada o aún no se ha dibujado. |
| `overlay_toolbar_button_rect(action)` | Rectángulo de un botón de la barra de herramientas en la disposición más reciente. |
| `expanded_overlay_tool_group()` | Grupo de la barra de herramientas expandido actualmente, si el modo agrupado está activado y hay un menú abierto. |
| `toggle_overlay_tool_group(group, cx)` | Abre, cierra o cambia el menú de la barra de herramientas agrupada. |
| `close_overlay_tool_group(cx)` | Cierra el menú abierto de la barra de herramientas agrupada. |
| `overlay_grouped_toolbar_layout()` | Disposición de solo lectura de la barra de herramientas agrupada y su menú abierto. |
| `overlay_style_editor_layout()` | Disposición de solo lectura del panel de estilo del Overlay seleccionado cuando es visible. |
| `overlay_style_editor_control_rect(action)` | Rectángulo de un control del panel de estilo. |
| `apply_overlay_style_editor_action(action, cx)` | Aplica una acción del panel de estilo mediante `set_overlay_style`. |
| `apply_overlay_toolbar_action(action, cx)` | Aplica una acción de la barra de herramientas (Seleccionar, Herramienta, Eliminar, alternar Bloqueo, alternar Tema) mediante las API públicas de Overlay. |

## Marcadores de eventos

| Método | Comportamiento |
|---|---|
| `markers()` | Marcadores de eventos actuales en el orden del anfitrión. |
| `replace_markers(markers, cx)` | Valida y reemplaza de forma transaccional la lista completa de marcadores; una lista idéntica no hace nada y un fallo deja intactas la lista anterior y el estado de interacción. |
| `clear_markers(cx)` | Borra los marcadores y el estado de resaltado y detalle fijado. |
| `hovered_marker()` | Identificador del marcador que muestra actualmente un resumen al pasar el cursor, si existe. |
| `active_marker()` | Identificador del marcador cuya tarjeta de detalle está fijada, si existe. |
| `dismiss_marker_detail(cx)` | Cierra solo la tarjeta de detalle fijada, conservando la lista de marcadores. |

Los marcadores son datos de solo visualización y están separados de los Overlays; consulta [Capacidades](capabilities.md) para la semántica y los límites de los marcadores.

## Tema, idioma y visualización

| Método | Comportamiento |
|---|---|
| `theme()` | Tema efectivo actual (tema base más sobreescrituras). |
| `base_theme()` | Tema base sin sobreescrituras. |
| `theme_overrides()` | Capa actual de sobreescrituras parciales. |
| `set_theme(theme, cx)` | Reemplaza el tema base; las sobreescrituras existentes se conservan y se aplican encima. |
| `toggle_theme(cx)` | Alterna oscuro/claro (oscuro pasa a claro, cualquier otro tema base pasa a oscuro). |
| `is_light_theme()` | Indica si el tema base es el predefinido claro (las sobreescrituras no lo afectan). |
| `set_theme_overrides(overrides, cx)` | Reemplaza las sobreescrituras parciales de tokens; devuelve `false` para un valor igual. |
| `clear_theme_overrides(cx)` | Borra todas las sobreescrituras y restaura el tema base. |
| `locale()` | Idioma actual de la interfaz. |
| `set_locale(locale, cx)` | Cambia el idioma de la interfaz, retraduce un diálogo de parámetros abierto y borra las cachés de texto/escena. |
| `display_options()` | Opciones globales de visualización: precisión de precio, precisión de volumen, agrupamiento de miles, plegado de ceros finales, desplazamiento de zona horaria y sufijo del tooltip. Las sobrescrituras por símbolo las expone `symbol_meta()`. |
| `set_display_options(options, cx)` | Reemplaza las opciones de visualización; devuelve `false` para un valor igual. |
| `symbol_meta()` | Metadatos actuales de visualización por símbolo, o `None`. |
| `set_symbol_meta(meta, cx)` | Reemplaza o borra los metadatos por símbolo. Ambos campos de precisión se limitan a `0..=MAX_PRICE_PRECISION`; un valor normalizado igual devuelve `false` sin invalidar la caché de escena, incrementar `ui_revision` ni notificar. Un cambio invalida la caché, incrementa `ui_revision`, notifica y devuelve `true` sin cambiar la serie, los indicadores, el viewport ni los overlays. |
| `chart_style()` | Estilo actual del gráfico principal. |
| `set_chart_style(style, cx)` | Cambia el estilo del gráfico principal (velas, OHLC, área, ...); devuelve `false` para un valor igual. |
| `tick_formatters()` | Formateadores actuales de graduaciones de los ejes de precio y tiempo. |
| `set_tick_formatters(formatters, cx)` | Reemplaza los formateadores de graduaciones de ejes; los ejes no definidos conservan las etiquetas integradas. |
| `tooltip_formatter()` | Formateador actual de la información sobre herramientas OHLC. |
| `set_tooltip_formatter(formatter, cx)` | Reemplaza el formateador de la información sobre herramientas OHLC; sin definir conserva las siete filas integradas. |
| `hotkeys()` | Enlaces de teclas de acceso rápido actuales. |
| `set_hotkeys(hotkeys)` | Reemplaza los enlaces de teclas de acceso rápido; devuelve `false` para enlaces iguales. |

`set_data` y un `switch_symbol` exitoso borran `symbol_meta`; `switch_period` lo conserva, y un cambio de símbolo rechazado por falta de cargador lo deja intacto. La escena usa `DisplayOptions::with_symbol_meta` para fusionar la precisión del símbolo con las opciones globales. `SymbolMeta::display_name` solo alimenta `accessibility_summary()`; las etiquetas de eje y los tooltips siguen usando el formato numérico.

## Suscripciones a eventos

| Método | Comportamiento |
|---|---|
| `event_listener()` | Oyente de eventos del anfitrión actual. |
| `set_event_listener(listener)` | Establece, reemplaza o elimina el oyente; un oyente recién instalado parte del estado actual como base. |
| `subscribe_chart_events(handler)` | Añade una devolución de llamada y devuelve un identificador de suscripción; las devoluciones se ejecutan de forma síncrona y no deben modificar la vista. |
| `unsubscribe_chart_events(id)` | Elimina una suscripción; devuelve `false` para un identificador desconocido. |
| `clear_chart_event_subscriptions()` | Elimina todas las devoluciones de llamada y devuelve cuántas se eliminaron. |
| `chart_event_subscription_count()` | Número de devoluciones de llamada registradas actualmente en la vista. |

## Entrada y exportación

| Método | Comportamiento |
|---|---|
| `handle_input_event(event, cx)` | Pasa un `InputEvent` del núcleo por la máquina de estados de interacción multipanel; devuelve si el evento se consumió. |
| `export_svg(options)` | Exporta la última escena construida como cadena SVG independiente; devuelve `NotRendered` si aún no se ha pintado ninguna escena. |

## Límites

- Esta página cubre solo `KLineChartView`. Los tipos y métodos del crate `klinegp-core` (datos, indicadores, Overlays, disposición, escena) se documentan en [docs.rs/klinegp-core](https://docs.rs/klinegp-core) y en las guías enlazadas abajo.
- Los ayudantes `*_for_tests` solo para pruebas se compilan detrás de una característica de prueba y se omiten deliberadamente aquí.
- Las firmas no se desarrollan en línea; cuando un tipo de parámetro no esté claro, consulta docs.rs para la firma exacta en la versión actual.
- La configuración se realiza normalmente en la construcción mediante `ChartConfig`; los definidores en tiempo de ejecución (`set_theme_overrides`, `set_locale`, `set_display_options`, `set_chart_style`, `set_hotkeys`, ...) devuelven `false` cuando el valor no cambia realmente.
- `push_tick`, `push_bar` y `set_hotkeys` no solicitan un redibujo por sí mismos; el anfitrión programa la siguiente trama para ticks en tiempo real o barras completas y configura la coincidencia de teclas para los atajos.

## Relacionado

- [Integración de datos](data-integration.md) — comportamiento del cargador, los ticks y el cambio detrás de los métodos de datos.
- [Indicadores](indicators.md) — catálogo integrado, leyendas y diálogos de parámetros.
- [Dibujo y Overlays](overlays.md) — herramientas Overlay, estilo y persistencia de `overlay_store`.
- [Capacidades](capabilities.md) — la superficie completa de funciones y los límites conocidos.
