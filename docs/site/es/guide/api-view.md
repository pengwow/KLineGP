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

Los métodos que devuelven `bool` informan de si el estado cambió realmente (un valor igual, un id desconocido o una acción no disponible devuelven `false`); los métodos que asignan una instancia o aceptan una lista completa devuelven `Option`, `Result` o un id nuevo. Los métodos mutadores que necesitan un repintado toman el contexto `cx` de GPUI y notifican ellos mismos a la vista, excepto `push_tick` y `push_bar`, que solo marcan la vista como sucia y confían en que el anfitrión dispare el redibujado.

## Constructores y consultas de estado

| Método | Comportamiento |
|---|---|
| `new(series, config, theme, cx)` | Crea la entidad de vista a partir de una serie inicial, `ChartConfig` y tema base; no crea ventana ni raíz. |
| `layout()` | Configuración actual de paneles (los arrastres de separadores actualizan las proporciones de altura de inmediato). |
| `solved_layout()` | Diseño resuelto del fotograma más reciente; `None` antes del primer pintado. |
| `maximized_pane()` | Panel maximizado actualmente, o `None` cuando se muestra el diseño completo. |
| `axis_layout_options()` | Altura actual del eje de tiempo, anchos de ejes externos y espaciado entre paneles en px lógicos. |
| `set_axis_layout_options(options, cx)` | Reemplaza esas opciones de diseño de ejes de forma atómica; devuelve si algo cambió. |
| `state()` | Estado actual del core del gráfico: viewport, seguimiento automático, retícula y revisión. |
| `viewport()` | Instantánea actual del viewport en px lógicos. |
| `interaction()` | Estado actual de interacción del core (desplazamiento pendiente, desplazando, retícula, dibujando, ...). |
| `resizing_divider()` | Índice del separador de panel que se está arrastrando; 0 está entre los paneles 0 y 1. |
| `frame_stats()` | Estadísticas del último pintado completado (tiempos de fotograma, consumo de marca de sucio, actualizaciones en tiempo real). |
| `marker_layout_stats()` | `MarkerLayoutStats` de la escena construida más recientemente; valores predeterminados antes de que exista alguna caché de escena. Los cambios de marcador/viewport lo actualizan tras el siguiente prepintado correcto, y limpiar la caché de escena devuelve los valores predeterminados hasta que se reconstruya la escena. |
| `text_cache_stats()` | Estadísticas acumuladas de la caché de texto. |
| `accessibility_summary()` | Resumen accesible localizado: símbolo, período, número de barras, número de Overlays, selección, herramienta activa y tema. |

## Paneles

| Método | Comportamiento |
|---|---|
| `create_indicator_pane(key, insert, cx)` | Crea de forma atómica un nuevo panel de indicador y su instancia integrada; `insert: PaneInsert` es `After(PaneId)` o `End`. Devuelve `None` para una clave inválida, un objetivo `After` desconocido o ids de panel/indicador agotados, dejando el diseño y el estado sin cambios. |
| `create_registered_indicator_pane(key, insert, cx)` | Misma creación atómica a partir de una definición personalizada registrada; devuelve `Result<(PaneId, IndicatorId), IndicatorBuildError>`, con `Invalid` para un objetivo desconocido o ids agotados. |
| `remove_pane(pane, cx)` | Elimina un panel que no es el principal y sus indicadores; `false` para el panel principal o un id desconocido. Los ids de los paneles restantes no se renumeran, y eliminar el panel maximizado restaura primero el diseño completo. |
| `set_pane_height_ratio(pane, ratio, cx)` | Escribe solo el peso de altura configurado; exige una proporción finita `> 0`, devuelve si cambió, emite `PanesChanged` con éxito y no resuelve la geometría ni restablece la interacción. |
| `set_pane_maximized(pane, cx)` | Maximiza un panel (`Some`) o restaura el diseño completo (`None`); solo se resuelve un diseño temporal de un panel, así que `layout()` conserva la configuración completa. Devuelve `false` si no hay cambios o para un panel desconocido. |

`maximized_pane()` informa del panel maximizado activo, o `None`.

## Datos y carga

| Método | Comportamiento |
|---|---|
| `set_data(series, cx)` | Reemplaza la serie: restablece el cargador a `Idle`, reconstruye los indicadores, limpia las cachés y la retícula y notifica. El seguimiento automático decide si el viewport salta de vuelta al borde derecho. |
| `set_turnover(turnover, cx)` | Establece o borra la columna de turnover de la serie actual y reconstruye los indicadores; devuelve `Result<(), SeriesError>`. |
| `push_tick(tick)` | Aplica un tick alineado al bucket a la barra en formación; las actualizaciones válidas solo marcan la vista como sucia y nunca notifican. |
| `push_bar(bar, turnover)` | Aplica una barra en tiempo real completa mediante `Series::apply_bar`; las actualizaciones válidas solo marcan la vista como sucia y nunca notifican. Devuelve `Result<BarOutcome, SeriesError>`. |
| `realtime_status()` | `RealtimeStatus` actual: `Idle`, `Unsupported`, `Subscribing`, `Subscribed` o `Error`. |
| `restart_realtime(cx)` | Desmonta la sesión actual e inicia una suscripción para el símbolo y período actuales; devuelve si el cargador la aceptó. Sin cargador o con una serie vacía termina en `Idle` y devuelve `false`; un cargador no compatible pasa a `Unsupported` y devuelve `false`. |
| `stop_realtime(cx)` | Detiene la sesión de suscripción actual y devuelve si realmente se liberaron estado o recursos; el estado vuelve a `Idle`. |
| `series()` | Referencia a la `Series` actual. |
| `set_loader(loader)` | Instala el `DataLoader` asíncrono usado por las API de carga. |
| `load_latest(cx)` | Solicita la página más reciente; devuelve `false` sin cargador. |
| `load_older(cx)` | Solicita una página más antigua; devuelve `true` solo cuando hay una carga en curso, existe más historial, la serie no está vacía (tiene primera barra) y no hay otra solicitud de historial anterior en vuelo. |
| `retry_load(cx)` | Reintenta el último fallo reintentable; devuelve `false` sin cargador o cuando el error no es reintentable. |
| `switch_symbol(symbol, cx)` | Cambia de símbolo: borra la serie, reconstruye los indicadores, restablece el viewport e inicia una solicitud Latest; devuelve `false` sin cargador. |
| `switch_period(period, cx)` | Cambia de período con la misma secuencia de restablecimiento; devuelve `false` sin cargador. |
| `apply_load_result(ticket, result, cx)` | Aplica el resultado de un cargador frente a su `RequestTicket` y devuelve el resultado `LoadApply` (`Stale`, `Ignored`, `Replaced`, `Prepended` o `Failed`). |
| `load_status()` | `LoadStatus` actual (`Idle`, `Loading`, `Loaded` o `Error`). |
| `loader_generation()` | Generación de carga actual; avanza en refresco, cambio y reintento de Latest. |
| `has_more_older()` | Si hay historial más antiguo disponible para paginar. |
| `is_loading_latest()` | Si hay una solicitud Latest en vuelo. |
| `is_loading_older()` | Si hay una solicitud de página antigua en vuelo. |
| `is_realtime_dirty()` | Si hay actualizaciones en tiempo real de tick o barra esperando el siguiente prepintado. |
| `load_retry_rect()` | Área de acierto de reintento en caché del banner de carga, si el banner es válido actualmente. |
| `load_banner_layout()` | Diseño en caché del banner de carga, o `None` si aún no se ha dibujado o está obsoleto. |

`push_bar` sigue la misma regla que `push_tick`: las actualizaciones válidas solo marcan la vista como sucia y cuentan una actualización pendiente; el anfitrión programa el siguiente fotograma. Una carga Latest correcta inicia automáticamente una suscripción en tiempo real cuando el cargador implementa `subscribe` y la serie cargada no está vacía: `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, un `retry_load` de Latest y descartar la vista desmontan primero la sesión actual; `load_older` y un reintento de Older la dejan intacta. Una suscripción fallida o no compatible nunca cambia `LoadStatus` ni la serie. Los cambios de suscripción se informan mediante el evento `RealtimeStatusChanged` después de los demás tipos de evento.

## Ventana de visualización y coordenadas

| Método | Comportamiento |
|---|---|
| `set_viewport(viewport, cx)` | Actualización programática del viewport, limitada a los límites legales cuando se conoce el ancho del trazado; actualiza el seguimiento automático y puede disparar la carga automática de páginas antiguas. Emite solo `VisibleRangeChanged`, nunca `ViewportAction`. |
| `scroll_by_distance(pane, distance_px, cx)` | Desplaza horizontalmente una distancia en píxeles; los valores positivos van hacia datos más nuevos y los negativos hacia datos más antiguos. |
| `scroll_to_data_index(pane, data_index, cx)` | Desplaza un índice de datos continuo (se permiten fracciones) al centro horizontal, conservando el nivel de zoom. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | Desplaza una marca de tiempo en milisegundos UTC (se permiten valores entre barras) al centro horizontal. |
| `scroll_to_real_time(cx)` | Vuelve a los datos más recientes y reactiva el seguimiento automático. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | Hace zoom en el panel alrededor de una coordenada x en px lógicos locales a la escena; `factor > 1` acerca el zoom. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | Hace zoom alrededor de un índice de datos continuo; `factor > 1` acerca el zoom. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | Hace zoom alrededor de una marca de tiempo en milisegundos UTC; `factor > 1` acerca el zoom. |
| `convert_to_pixel(pane, data_index, price)` | Convierte un índice de datos continuo y un precio a píxeles lógicos locales a la escena usando la última escena construida. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | Misma conversión partiendo de una marca de tiempo en milisegundos UTC. |
| `convert_from_pixel(pane, position)` | Conversión inversa de píxeles lógicos locales a la escena a un índice de datos continuo y un precio. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Convierte usando un eje Y específico; los ids de eje desconocidos devuelven `None` (sin recurso al primario). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Misma conversión por marca de tiempo en un eje Y específico. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversión inversa en un eje Y específico. |
| `visible_range(pane)` | Rango de índices de datos visibles del panel, incluido el overscan de una barra dibujado en cada lado. |
| `zoom_enabled()` | Si los gestos y atajos del usuario pueden hacer zoom; por defecto `true`. |
| `scroll_enabled()` | Si los gestos y atajos del usuario pueden desplazar; por defecto `true`. |
| `set_zoom_enabled(enabled)` | Habilita o deshabilita el zoom del usuario con rueda/teclado y las acciones `ZoomIn`/`ZoomOut`; un valor igual devuelve `false`, y no repinta ni borra la retícula o la selección. `zoom_at_*` programático sigue disponible. |
| `set_scroll_enabled(enabled)` | Habilita o deshabilita el desplazamiento del usuario con arrastre/teclado y las acciones `Scroll*`; un valor igual devuelve `false`, y no repinta ni borra la retícula o la selección. `scroll_*` programático y `set_viewport` siguen disponibles. |

Cada método `scroll_*` / `zoom_at_*` emite un `ViewportAction` después de `VisibleRangeChanged` cuando devuelve `true` y el viewport cambió realmente: `zoom_at_*` usa el tipo `Zoom`, mientras que `scroll_*` y `scroll_to_real_time` usan `Scroll`; el panel es el pasado explícitamente o, para `scroll_to_real_time`, el primer panel visible del diseño efectivo. `set_viewport` emite solo `VisibleRangeChanged`, nunca `ViewportAction`. Consulta [Eventos](events.md) para cada evento y el orden fijo de despacho.

Cuando la vista pertenece a un `ChartLinkGroup` (consulte [Vinculación de vistas](#vinculacion-de-vistas-gpui)), cualquier cambio local en la ventana de tiempo visible o la retícula del panel principal —incluidos gestos, estos métodos de viewport, actualizaciones de datos/tiempo real, cambio de tamaño, maximizar/restaurar, cambio al eje de precio compacto y reubicación por seguimiento automático— se difunde después de la actualización del estado local y de los eventos locales. Los pares aplican el estado vinculado en silencio mediante una ruta interna y emiten sus propios eventos `VisibleRangeChanged`/`CrosshairChanged` existentes; una aplicación vinculada nunca emite `ViewportAction` ni reenvía.

## Indicadores

| Método | Comportamiento |
|---|---|
| `indicators()` | `IndicatorSet` actual (entradas, claves de parámetros, salidas y visibilidad por salida). |
| `create_indicator(pane, key, cx)` | Crea una instancia de indicador integrado en el eje primario del panel; `None` para una clave inválida o un panel desconocido. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | Crea una instancia integrada vinculada a un eje Y específico; un id de eje desconocido se normaliza al eje primario. |
| `remove_indicator(id, cx)` | Elimina la instancia; un panel que no es el principal y se queda sin indicadores también se elimina. |
| `toggle_indicator_output(id, output_index, cx)` | Alterna la visibilidad de una salida (mismo efecto que hacer clic en ella en la leyenda). |
| `set_indicator_key(id, key, cx)` | Reemplaza la clave de parámetros de una instancia integrada fuera del diálogo; conserva la visibilidad de las salidas y deja la instancia antigua intacta si falla. |
| `open_param_dialog(id, cx)` | Abre el diálogo de parámetros de una instancia; `false` para un id desconocido o un indicador sin parámetros. |
| `confirm_param_dialog(cx)` | Valida y aplica los valores del diálogo; una entrada inválida mantiene el diálogo abierto con un error. |
| `cancel_param_dialog(cx)` | Cierra el diálogo sin cambiar los parámetros. |
| `param_dialog()` | Estado actual del diálogo de parámetros, o `None`. |
| `register_indicator(definition)` | Registra un `IndicatorDefinition` de Rust en el registro de esta vista; rechaza ids duplicados y metadatos inválidos. |
| `indicator_registry()` | Registro de indicadores personalizados de la vista (los integrados no se listan). |
| `create_registered_indicator(pane, key, cx)` | Crea una instancia a partir de una definición registrada en el eje primario del panel. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | Crea una instancia registrada vinculada a un eje Y específico (un id de eje desconocido recurre al eje primario). |
| `set_registered_indicator_params(id, key, cx)` | Reemplaza los parámetros de una instancia registrada (solo de la misma definición); un fallo conserva la instancia antigua. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | Monta/desmonta el catálogo compartido de solo lectura (`true` solo si el `Arc` cambió; sin reconstrucción ni `notify`) o lo lee. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | Establece/limpia/lee `IndicatorOutputStyle` por salida; los valores inválidos o sin cambios devuelven `false` sin notificar, los cambios limpian la caché de escena y notifican. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | Captura de solo lectura en orden de inserción de `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` (sin efectos secundarios de `notify`/caché; solo captura). |

## Ejes Y

| Método | Comportamiento |
|---|---|
| `y_axes(pane)` | Ejes Y configurados en el panel en orden de dibujo; el primero es el eje primario. |
| `y_axis(pane, axis_id)` | Busca un eje Y configurado por su id estable. |
| `y_axis_layouts(pane)` | Rectángulos resueltos de los ejes del panel en el diseño más reciente. |
| `axis_scales(pane)` | Escalas de precio resueltas por eje de la escena construida más recientemente. |
| `price_scale(pane)` | Escala resuelta del eje primario del panel de la escena construida más recientemente. |
| `add_y_axis(pane, axis, cx)` | Añade una instancia de eje Y en tiempo de ejecución; rechaza ids duplicados y paneles desconocidos. |
| `update_y_axis(pane, axis, cx)` | Reemplaza una configuración de eje Y existente por id. |
| `remove_y_axis(pane, axis_id, cx)` | Elimina un eje Y; los indicadores vinculados explícitamente a él se restablecen al eje primario. |
| `set_indicator_axis(id, y_axis_id, cx)` | Vincula una instancia de indicador a un eje Y de su panel; `None` o un id desconocido significa el eje primario. |

## Overlays y barras de herramientas

| Método | Comportamiento |
|---|---|
| `overlays()` | Todos los Overlays en orden de dibujo. |
| `overlay(id)` | Busca un Overlay por id. |
| `selected_overlay()` | Id del Overlay seleccionado principal, o `None`. |
| `selected_overlays()` | Todos los ids seleccionados en orden de dibujo; los objetos ocultos se excluyen. |
| `select_overlay(id, cx)` | Selecciona un Overlay visible. |
| `select_overlays(ids, primary, cx)` | Reemplaza de forma atómica la selección con ids visibles deduplicados y un id principal (recurre al último seleccionado o a `None`). |
| `toggle_overlay_selection(id, cx)` | Alterna un objeto visible en la selección; al añadirlo lo convierte en principal. |
| `clear_overlay_selection(cx)` | Borra toda la selección. |
| `select_all_overlays(cx)` | Selecciona todos los Overlays visibles en orden de dibujo. |
| `active_overlay_tool()` | Herramienta de dibujo de un solo uso activa, o `None` en modo de selección. |
| `set_overlay_tool(tool, cx)` | Activa una herramienta de dibujo o vuelve al modo de selección; restablece el estado transitorio de interacción y borra la retícula. |
| `delete_selected_overlay(cx)` | Elimina el Overlay seleccionado principal a menos que esté bloqueado (API heredada de un solo objetivo). |
| `delete_selected_overlays(cx)` | Elimina todos los Overlays seleccionados y desbloqueados en una sola entrada de historial; las selecciones bloqueadas permanecen. |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | Edición masiva de bloqueo o visibilidad sobre la selección; devuelve `true` cuando algo cambió. |
| `apply_overlay_style_patch_to_selected(patch, cx)` | Aplica un `OverlayStylePatch` a cada Overlay seleccionado y desbloqueado; solo cambian los campos proporcionados. |
| `remove_overlay(id, cx)` | Elimina el Overlay con ese id a menos que esté bloqueado; un id desconocido o un objeto bloqueado devuelve `false` sin efectos secundarios. Eliminar el Overlay seleccionado borra la selección; la herramienta de dibujo activa se conserva, cualquier borrador de dibujo se descarta, y los transitorios del puntero y la retícula se restablecen. A diferencia de este método, `clear_overlays` sigue eliminando los objetos bloqueados y borrando la herramienta activa. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | Consulta ids o elimina ids deduplicados, omitiendo los bloqueados (`skipped_locked`, nunca a la fuerza) y los desconocidos (`skipped_unknown`). Solo una eliminación no vacía emite un `OverlaysChanged` y luego como mucho un `SelectionChanged`; en caso contrario, cero efectos secundarios. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | Consulta y luego elimina; pasa `locked: Some(false)` para evitar objetos bloqueados coincidentes. A diferencia de `clear_overlays`, nunca elimina a la fuerza los objetos bloqueados. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | Aplica `#RRGGBB`/`#RRGGBBAA` al Overlay seleccionado y desbloqueado (`Err` en error de formato; `Ok(false)` si no hay selección/bloqueado/sin cambios). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | Caja de entrada hex de solo lectura `Option<Rect>` y `Option<(&str, bool)>` (`None` cuando el panel está oculto). |
| `set_overlay_locked(id, locked, cx)` | Establece el estado de bloqueo. |
| `set_overlay_visible(id, visible, cx)` | Establece la visibilidad; ocultar el objeto seleccionado también borra la selección. |
| `clear_overlays(cx)` | Elimina todos los Overlays (incluidos los bloqueados) y borra la selección y la herramienta activa. |
| `replace_overlays(overlays, cx)` | Reemplaza toda la lista de forma atómica; un fallo de validación deja el estado actual intacto. |
| `create_overlay(kind, anchors, cx)` | Crea un Overlay terminado con anclas de datos y devuelve su nuevo id. |
| `set_overlay_style(id, style, cx)` | Reemplaza el estilo de un Overlay; `false` para estilos inválidos, ids desconocidos u objetos bloqueados. |
| `set_overlay_text(id, text, cx)` | Actualiza el texto de un Overlay textual desbloqueado (una sola línea no vacía, como máximo 160 escalares Unicode). |
| `editing_overlay_text()` | Id del Overlay textual que espera actualmente la escritura de retorno del modal del anfitrión, o `None`. |
| `begin_overlay_text_edit(id, cx)` | Entra en el estado de edición con modal del anfitrión para un Overlay textual existente, visible y desbloqueado, bloquea deshacer/rehacer y los gestos, y emite `OverlayTextEditRequested`. |
| `commit_overlay_text_edit(id, text, cx)` | Valida y escribe el texto del anfitrión mediante `ChartState::set_overlay_text` (una entrada de historial), limpia el estado de edición y emite `OverlaysChanged` y luego `OverlayTextEditClosed { committed: true }`; los casos inválidos/sin cambios/ocultos/bloqueados siguen la guía de Overlays. |
| `cancel_overlay_text_edit(cx)` | Limpia el estado de edición sin escribir y emite `OverlayTextEditClosed { committed: false }`. |
| `copy_selected_overlays()` | Devuelve `Option<OverlayClipboard>` para la selección actual (incluidos objetos bloqueados/ocultos); sin cambios en el historial. |
| `cut_selected_overlays(cx)` | Copia y elimina de forma atómica la selección solo cuando todos los objetos seleccionados están desbloqueados; en caso contrario `None` sin efectos secundarios. |
| `paste_overlays(clipboard, offset, cx)` | Valida el lote, asigna ids nuevos, conserva la geometría relativa/estilo/texto/visibilidad, desbloquea y selecciona las copias, registra una entrada de historial; devuelve los ids nuevos o `OverlayClipboardError`. |
| `duplicate_selected_overlays(cx)` | Copiar+pegar con el desplazamiento temporal fijo equivalente a diez barras, independiente de la retícula. |
| `overlay_hit_at(position)` | Prueba de acierto de un punto lógico local a la escena contra manejadores y cuerpos de Overlay. |
| `overlay_handle_rects()` | Rectángulos de manejadores del Overlay seleccionado visible en px lógicos locales a la escena. |
| `overlay_toolbar_layout()` | Diseño de solo lectura de la barra de herramientas Overlay plana en px lógicos locales a la ventana; `None` cuando está desactivada o aún no se ha dibujado. |
| `overlay_toolbar_button_rect(action)` | Rectángulo de un botón de la barra de herramientas en el diseño más reciente. |
| `expanded_overlay_tool_group()` | Grupo de barra de herramientas expandido actualmente, si el modo agrupado está habilitado y hay un menú abierto. |
| `toggle_overlay_tool_group(group, cx)` | Abre, cierra o cambia el menú de la barra de herramientas agrupada. |
| `close_overlay_tool_group(cx)` | Cierra el menú de la barra de herramientas agrupada abierto. |
| `overlay_grouped_toolbar_layout()` | Diseño de solo lectura de la barra de herramientas agrupada y su menú abierto. |
| `overlay_style_editor_layout()` | Diseño de solo lectura del panel de estilo del Overlay seleccionado cuando está visible. |
| `overlay_style_editor_control_rect(action)` | Rectángulo de un control del panel de estilo. |
| `apply_overlay_style_editor_action(action, cx)` | Aplica una acción del panel de estilo mediante `set_overlay_style`. |
| `apply_overlay_toolbar_action(action, cx)` | Aplica una acción de la barra de herramientas (Select, Tool, Delete, Lock toggle, Theme toggle) mediante las API públicas de Overlay. |

## Historial y transacciones

| Método | Comportamiento |
|---|---|
| `history_depth()` | Devuelve `(undo_depth, redo_depth)`. |
| `can_undo()` / `can_redo()` | Si hay una entrada de deshacer o rehacer disponible. |
| `undo(cx)` / `redo(cx)` | Restaura la instantánea anterior/siguiente de Overlays y selección; devuelve `false` y no hace nada mientras hay un diálogo de parámetros, una edición de texto con modal del anfitrión, una sesión de puntero activa, una transacción de gesto o un arrastre de separador en curso. |
| `clear_edit_history(cx)` | Descarta ambas pilas; devuelve `false` cuando no hay historial. |
| `begin_edit_transaction()` | Abre una transacción de edición multipaso del anfitrión; devuelve `false` si ya hay una activa o el historial está desactivado. |
| `commit_edit_transaction(cx)` | Confirma todas las ediciones desde que empezó la transacción como una sola entrada de deshacer. |
| `cancel_edit_transaction(cx)` | Restaura la instantánea anterior a la transacción sin registrar historial. |

`ChartConfig::history_capacity` tiene por defecto `DEFAULT_HISTORY_CAPACITY` (100); `0` desactiva el registro del historial. Los arrastres con puntero, el dibujo y los gestos de recuadro usan el mismo mecanismo de transacción; los cambios de selección e historial emiten `SelectionChanged`/`OverlaysChanged`/`HistoryChanged` en el orden documentado.

## Instantáneas del espacio de trabajo

La persistencia del espacio de trabajo la proporcionan funciones libres reexportadas en la raíz del crate (`klinegp::workspace_store`), no métodos de la vista:

| Función | Comportamiento |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Captura Overlays (formato anidado v2), indicadores, diseño de paneles y ejes Y, `chart_style`, `display`, `time_zone` y `theme_overrides`. Excluye datos, viewport, selección, herramienta activa, interacción de marcadores, locale, atajos y estructura de ventana. Una zona fija se guarda como `WorkspaceTimeZone::Fixed`; un resolutor con identificador IANA como `WorkspaceTimeZone::Iana`; cualquier otro resolutor personalizado devuelve `WorkspaceError::UnsupportedTimeZone`. |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | Ciclo JSON estricto con `WorkspaceError`; `WORKSPACE_FORMAT_VERSION = 2`. Un documento v2 guarda `time_zone` como `{"kind":"fixed","offset_minutes":480}` o `{"kind":"iana","identifier":"Asia/Shanghai"}` y omite `timezone_minutes` de `display`; los documentos v1 (`display.timezone_minutes`) siguen leyéndose, se asignan a una zona fija conservando `show_timezone_suffix` y se reescriben como v2. Leer una zona IANA v2 requiere la feature `iana-timezone`. |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | Restauración atómica que devuelve `RestoreReport`; aplica la zona horaria y las opciones de visualización capturadas solo cuando todas las comprobaciones pasan. `RestoreStrategy::Strict` rechaza toda inconsistencia, `SkipUnknown` solo omite indicadores personalizados no registrados y los informa en `skipped_indicators`. Fallos como `UnsupportedTimeZone` (resolutor personalizado, feature desactivada, identificador IANA vacío o desconocido) o `InvalidDisplay { field, reason }` (`timezone_minutes` en v1, `time_zone.offset_minutes` en v2) dejan la vista sin cambios. |

Una restauración correcta borra la selección, la herramienta activa, el diálogo de parámetros, la entrada de estilo, el hover/fijado de marcadores, la retícula, los transitorios de interacción y el historial de edición; cancela una edición de texto pendiente con `OverlayTextEditClosed { committed: false }` y conserva los datos de la serie, el viewport, el seguimiento automático, el tema base, el idioma, los atajos y los marcadores del anfitrión.

## Marcadores de eventos

| Método | Comportamiento |
|---|---|
| `markers()` | Marcadores de eventos actuales en el orden del anfitrión. |
| `replace_markers(markers, cx)` | Valida y reemplaza de forma transaccional la lista completa de marcadores; una lista idéntica no hace nada y los fallos dejan la lista antigua y el estado de interacción intactos. |
| `clear_markers(cx)` | Borra los marcadores junto con el estado de hover y de detalle fijado. |
| `marker_layout_stats()` | `MarkerLayoutStats` por fotograma de la última construcción de escena correcta (valores predeterminados antes de cualquier escena). Consulte [Marcadores de eventos](markers.md) para la semántica de campos e invariantes. |
| `hovered_marker()` | Id del marcador que muestra actualmente un resumen al pasar el puntero, si existe. |
| `active_marker()` | Id del marcador cuya tarjeta de detalle está fijada, si existe. |
| `dismiss_marker_detail(cx)` | Cierra solo la tarjeta de detalle fijada, conservando la lista de marcadores. |

Los marcadores son solo de visualización y están separados de los Overlays y las instantáneas del espacio de trabajo. Desde 0.8.0 `ChartMarker.pane` apunta a cualquier panel del diseño efectivo (predeterminado `PaneId(0)`), las formas son `Bubble`/`Dot`/`Flag`, los colores usan `OverlayColor`, y las acciones de teclado `PreviousMarker`/`NextMarker` (predeterminadas `[`/`]`) navegan por los marcadores colocados con detalle de todos los paneles; las tarjetas fijadas y la navegación por teclado son exclusivas de GPUI. La persistencia es del lado del anfitrión mediante `klinegp::marker_store`. Consulte [Marcadores de eventos](markers.md) para la semántica y los límites.

## Vinculación de vistas (GPUI)

| Método | Comportamiento |
|---|---|
| `link_group()` | Devuelve el `Option<&ChartLinkGroup>` actual, o `None` cuando la vista no está en un grupo. |
| `set_link_group(group, cx) -> bool` | Se une, cambia o sale de un grupo: `Some(group)` da de baja el grupo antiguo (si lo hay), registra la entidad débil de la vista en el nuevo y almacena la ventana de tiempo actual como su línea base; `None` abandona el grupo actual. Devuelve `false` cuando la vista ya está en ese mismo grupo compartido o ya está fuera cuando se pasa `None`. Unirse/cambiar/salir no sincroniza de inmediato el viewport ni la retícula, no notifica y no cambia `ChartState`, la caché de escena ni los eventos. |

`ChartLinkGroup::new()` crea un grupo vacío; los clones comparten una tabla de pertenencia (solo el hilo principal puede usarla). `member_count()` informa de los miembros vivos y purga las vistas liberadas. Los miembros se mantienen como referencias a entidades débiles, así que un grupo nunca prolonga la vida de una vista; una vista que se ha liberado se elimina del grupo perezosamente. El grupo lo crea y lo mantiene el anfitrión (sin registro global), no se serializa, no entra en `workspace_store` y nunca forma parte de una carga de `ChartEvent`. Consulte [Interacción y atajos](interaction.md) para el contrato de sincronización.

## Tema, idioma y visualización

| Método | Comportamiento |
|---|---|
| `theme()` | Tema actualmente efectivo (tema base más sobrescrituras). |
| `base_theme()` | Tema base sin sobrescrituras. |
| `theme_overrides()` | Capa de sobrescritura parcial actual. |
| `set_theme(theme, cx)` | Reemplaza el tema base; las sobrescrituras existentes se conservan y se aplican encima. |
| `toggle_theme(cx)` | Alterna oscuro/claro (oscuro pasa a claro, cualquier otro tema base pasa a oscuro). |
| `is_light_theme()` | Si el tema base es el preajuste claro (las sobrescrituras no afectan a esto). |
| `set_theme_overrides(overrides, cx)` | Reemplaza las sobrescrituras parciales de tokens; devuelve `false` para un valor igual. |
| `clear_theme_overrides(cx)` | Borra todas las sobrescrituras y restaura el tema base. |
| `locale()` | Idioma actual de la interfaz. |
| `set_locale(locale, cx)` | Cambia el idioma de la interfaz, retraduce un diálogo de parámetros abierto y limpia las cachés de texto/escena. |
| `display_options()` | Opciones de visualización globales: precisión de precio, precisión de volumen, agrupación de miles, plegado de ceros finales y sufijo del tooltip. Las sobrescrituras por símbolo se exponen mediante `symbol_meta()`. |
| `set_display_options(options, cx)` | Reemplaza las opciones de visualización; devuelve `false` para un valor igual. Desde 0.9.0 las zonas horarias no forman parte de las opciones de visualización; usa `set_time_zone`. |
| `time_zone()` | `ChartTimeZone` a nivel de gráfico (por defecto `Fixed(TimeZoneOffset::UTC)`). |
| `set_time_zone(zone, cx)` | Reemplaza la zona horaria a nivel de gráfico; devuelve `false` si es igual (los desplazamientos fijos se comparan por valor y los resolutores por `Arc::ptr_eq`). Un cambio real invalida la caché de escena, incrementa `ui_revision` y notifica; no reconstruye la entidad ni cambia datos, indicadores, Overlays, selección, viewport o formato numérico. |
| `symbol_meta()` | Metadatos de visualización actuales por símbolo, o `None`. |
| `set_symbol_meta(meta, cx)` | Reemplaza o borra los metadatos por símbolo. Ambos campos de precisión se limitan a `0..=MAX_PRICE_PRECISION`; un valor normalizado igual devuelve `false` sin invalidar la caché de escena, incrementar `ui_revision` ni notificar. Un cambio invalida la caché, incrementa `ui_revision`, notifica y devuelve `true` sin cambiar la serie, los indicadores, el viewport ni los Overlays. |
| `chart_style()` | Estilo actual del gráfico principal. |
| `set_chart_style(style, cx)` | Cambia el estilo del gráfico principal (velas, OHLC, área, ...); devuelve `false` para un valor igual. |
| `tick_formatters()` | Formateadores actuales de ticks de los ejes de precio/tiempo. |
| `set_tick_formatters(formatters, cx)` | Reemplaza los formateadores de ticks de los ejes; los ejes no establecidos conservan las etiquetas integradas. |
| `tooltip_formatter()` | Formateador actual del tooltip OHLC. |
| `set_tooltip_formatter(formatter, cx)` | Reemplaza el formateador del tooltip OHLC; sin establecer conserva las siete filas integradas. |
| `hotkeys()` | Vinculaciones de atajos actuales. |
| `set_hotkeys(hotkeys)` | Reemplaza las vinculaciones de atajos; devuelve `false` para vinculaciones iguales. |

`set_data` y un `switch_symbol` correcto borran `symbol_meta`; `switch_period` lo conserva, y un cambio de símbolo rechazado por no haber cargador instalado lo deja sin cambios. La escena usa `DisplayOptions::with_symbol_meta` para fusionar la precisión del símbolo con las opciones globales. `SymbolMeta::display_name` solo alimenta `accessibility_summary()`; las etiquetas de eje y los tooltips siguen usando formato numérico.

## Suscripciones a eventos

| Método | Comportamiento |
|---|---|
| `event_listener()` | Listener de eventos actual del anfitrión. |
| `set_event_listener(listener)` | Establece, reemplaza o borra el listener; un listener recién instalado parte del estado actual como línea base. |
| `subscribe_chart_events(handler)` | Añade un callback y devuelve un id de suscripción; los callbacks se ejecutan de forma síncrona y no deben mutar la vista. |
| `unsubscribe_chart_events(id)` | Elimina una suscripción; devuelve `false` para un id desconocido. |
| `clear_chart_event_subscriptions()` | Elimina todos los callbacks y devuelve cuántos se eliminaron. |
| `chart_event_subscription_count()` | Número de callbacks registrados actualmente en la vista. |

## Entrada y exportación

| Método | Comportamiento |
|---|---|
| `handle_input_event(event, cx)` | Alimenta un `InputEvent` del core a través de la máquina de estados de interacción multipanel; devuelve si el evento se consumió. |
| `export_svg(options)` | Exporta la escena construida más recientemente como una cadena SVG independiente; devuelve `NotRendered` si aún no se ha pintado ninguna escena. |

## Límites

- Esta página solo cubre `KLineChartView`. Los tipos y métodos del crate `klinegp-core` (datos, indicadores, Overlays, diseño, escena) se documentan en [docs.rs/klinegp-core](https://docs.rs/klinegp-core) y en las guías enlazadas abajo.
- Los ayudantes `*_for_tests` solo para pruebas se compilan bajo una característica de prueba y se omiten aquí de forma intencionada.
- Las firmas no se expanden en línea; cuando un tipo de parámetro no esté claro, comprueba docs.rs para la firma exacta en la versión actual.
- La configuración se hace normalmente mediante `ChartConfig` al construir; los setters en tiempo de ejecución (`set_theme_overrides`, `set_locale`, `set_display_options`, `set_chart_style`, `set_hotkeys`, ...) devuelven `false` cuando el valor no cambia realmente.
- `push_tick`, `push_bar` y `set_hotkeys` no solicitan un repintado por sí mismos; el anfitrión programa el siguiente fotograma para ticks o barras completas en tiempo real y configura la coincidencia de teclas para los atajos.
- `link_group()` / `set_link_group()` solo existen en `KLineChartView` de GPUI; la TUI no tiene vinculación. Las funciones de `marker_store` son funciones libres, no métodos de la vista.
- La persistencia de espacio de trabajo es solo de GPUI. La TUI expone la API de host simétrica `time_zone()` / `set_time_zone(zone) -> bool` (el siguiente fotograma renderizado reconstruye su escena con la nueva zona), pero no tiene almacén de espacios de trabajo ni selector interactivo de zona horaria; ninguno de los dos renderizadores añade un selector de zona horaria.

## Relacionado

- [Integración de datos](data-integration.md) — cargador, tick y comportamiento de cambio detrás de los métodos de datos.
- [Indicadores](indicators.md) — catálogo integrado, leyendas y diálogos de parámetros.
- [Dibujo y Overlays](overlays.md) — herramientas de Overlay, estilos y persistencia de `overlay_store`.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites conocidos.
- [Interacción y atajos](interaction.md) — reglas de sincronización de `ChartLinkGroup` y las vinculaciones predeterminadas de marcador `[`/`]`.
- [Marcadores de eventos](markers.md) — paneles, formas, estadísticas y `marker_store` de marcadores.
