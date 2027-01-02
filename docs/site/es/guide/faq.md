---
title: Preguntas frecuentes
description: Resolución de problemas comunes de instalación, datos, indicadores, Overlays, marcadores, demo web y rendimiento.
---

# Preguntas frecuentes

Respuestas a preguntas comunes de instalación, datos, indicadores, Overlays, marcadores, demo web y rendimiento. Cada respuesta enumera las páginas de guía relevantes para consultar todos los detalles.

## Instalación y versiones

### ¿Por qué falla la compilación con un desajuste de versión de GPUI?

Un anfitrión que depende de la biblioteca de gráficos debe usar la misma versión de GPUI que `klinegp-gpui`. Fíjela exactamente como `gpui = "=0.3.0"` y use Rust 1.101 con edition 2024. El repositorio fija el conjunto de herramientas, y una versión distinta de GPUI produce desajustes de tipos y traits.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**Relacionado:** [Primeros pasos](getting-started.md), [Versiones y compatibilidad](migration.md).

### ¿Qué versión debo usar?

Usa la última versión publicada en crates.io; la versión del bloque de instalación anterior es la versión actual y la base de esta documentación. Incluye el modelo de marcadores de eventos de 0.8 (`ChartMarker` multipanel, `MarkerShape::{Bubble, Dot, Flag}`, `MarkerStyle { color, shape }`, `MarkerLayoutStats`, navegación por teclado `[`/`]` y JSON v1 de `marker_store`) y la vinculación de vistas `ChartLinkGroup` de GPUI, las API de persistencia y creación del espacio de trabajo de 0.7, capacidades de 0.4 como el catálogo compartido de indicadores con salidas `Step`/`Band`, sobrescrituras de estilo por salida, captura de `IndicatorSnapshot`, estilos de Overlay RGBA personalizados y punteados con entrada hex, eliminación por lotes de Overlays, atajos personalizados y `format_big_number`, además de capacidades anteriores como suscripciones en tiempo real (`DataLoader::subscribe` y `push_bar`), períodos en segundos y personalizados con `SymbolMeta`, paneles de indicadores en tiempo de ejecución y eliminación de un Overlay por id. Los cambios de versión se enumeran en [Versiones y compatibilidad](migration.md) y en el CHANGELOG del repositorio.

**Relacionado:** [Versiones y compatibilidad](migration.md), [Primeros pasos](getting-started.md).

## Datos

### ¿Por qué el gráfico está vacío o muestra solo una línea?

Compruebe que la `Series` no esté vacía después de `set_data` o `load_latest`, que cada `Bar` pase la validación (valores finitos, `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`) y que los timestamps sean estrictamente crecientes. Además, active un repintado desde el anfitrión con `cx.notify()` tras cambiar la serie. Si la serie tiene una sola barra, el gráfico dibuja legítimamente una sola vela.

**Relacionado:** [Integración de datos](data-integration.md), [Tipos de datos base](api-types.md).

### ¿Por qué un tick enviado no actualiza el gráfico?

`Tick.ts` debe estar alineado con el bucket del período por el feed ascendente. Una llamada `push_tick` válida solo marca la vista como sucia y no llama a `cx.notify()`, por lo que el anfitrión debe programar el redibujado por sí mismo. Un tick obsoleto o duplicado devuelve `Dropped` sin cambiar el estado, y un tick inválido devuelve un error.

**Relacionado:** [Integración de datos](data-integration.md).

### ¿Por qué no se dispara la carga o paginación del histórico?

Llame a `set_loader` antes de `load_latest`. `load_older` solo comienza cuando la vista ya está cargada, `has_more_older` es verdadero y no hay ninguna solicitud older en curso. Sin loader, `switch_symbol` y `switch_period` devuelven `false`. Las respuestas que llegan después de cambiar la generación se descartan mediante su `RequestTicket`.

**Relacionado:** [Integración de datos](data-integration.md), [Referencia de la API de View](api-view.md).

### ¿Por qué la zona horaria es incorrecta?

Desde 0.9.0 la zona horaria es de nivel de gráfico: `DisplayOptions` ya no tiene el campo `timezone` ni el método `format_tooltip_time`; activa `show_timezone_suffix` en `DisplayOptions` cuando las horas del tooltip deban incluir la etiqueta. Asigna `ChartConfig.time_zone` (o llama a `view.set_time_zone(zone, cx)` en GPUI / `app.set_time_zone(zone)` en la TUI) a `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)`; el desplazamiento acepta `-840..=840` minutos. Para zonas IANA y horario de verano activa la feature `iana-timezone` y usa `ChartTimeZone::iana("America/New_York")`, o proporciona un `TimeZoneResolver`. Las etiquetas y los tooltips se resuelven en la marca de tiempo de cada barra, así que un rango que cruza un cambio de horario muestra desplazamientos distintos a cada lado, y la hora repetida del regreso al horario de invierno puede mostrar la misma hora local en dos barras distintas. Los timestamps de los datos son siempre milisegundos UTC.

**Relacionado:** [Ejes y formato](axes-and-formatting.md).

## Indicadores

### ¿Por qué no aparece mi indicador personalizado?

Confirme que la definición se registró con `register_indicator`, que `create_registered_indicator` apunta a un panel existente en el diseño y que el indicador declara al menos una salida con nombres únicos. Las salidas son `NaN` durante las barras de `warmup`, lo cual es normal. Una definición desconocida o parámetros inválidos devuelven `IndicatorBuildError`.

**Relacionado:** [Indicadores personalizados](custom-indicators.md), [Indicadores](indicators.md).

### ¿Por qué falla el cambio de parámetros o no se abre el diálogo?

Para los indicadores personalizados, actualice los parámetros con `set_registered_indicator_params`; solo se acepta la misma definición, y los parámetros inválidos devuelven un error conservando la instancia anterior. Un indicador integrado sin parámetros, como VOL, devuelve `false` desde `open_param_dialog`.

**Relacionado:** [Indicadores personalizados](custom-indicators.md), [Indicadores](indicators.md).

## Overlays y dibujo

### ¿Por qué no aparecen la barra de herramientas de dibujo ni el panel de estilo?

`overlay_toolbar`, `overlay_toolbar_groups` y `overlay_style_editor` son todos `false` de forma predeterminada y deben habilitarse en `ChartConfig`. El panel de estilo también se oculta cuando el área disponible del gráfico es menor de 332×148 px lógicos o cuando hay un diálogo de parámetros abierto, y requiere un Overlay seleccionado.

**Relacionado:** [Dibujo y Overlays](overlays.md), [Configuración y diseño](api-config.md).

### ¿Por qué falla la restauración del JSON de `overlay_store`?

La deserialización acepta las versiones de formato `1` y `2` (`1..=2`, el formato actual es v2) y rechaza versiones fuera de ese rango (`0` o mayor que `2`), datos de Overlay inválidos, ids duplicados y JSON mal formado. `color_index` y `"Solid"` / `"Dashed"` de la v1 todavía se leen; al guardar con `serialize_overlays` se escribe v2. Valide la versión del documento y cada Overlay antes de restaurar, y mantenga los ids únicos en la lista.

**Relacionado:** [Dibujo y Overlays](overlays.md), [Tipos de datos base](api-types.md).

## Eventos y marcadores

### ¿Por qué faltan marcadores o las tarjetas no son interactivas?

Llame primero a `replace_markers`. El timestamp de un ancla `Bar` debe coincidir exactamente con una barra de la serie actual; un marcador cuyo `pane` no esté en el diseño efectivo (incluido un panel oculto al maximizar otro panel), un `Point` fuera del área de trazado, una etiqueta más ancha que el área de trazado o un grupo denso sin espacio disponible se omite solo para el fotograma actual. `MarkerLayoutStats` de `marker_layout_stats()` desglosa las omisiones por motivo. Los marcadores pueden apuntar a cualquier panel efectivo (predeterminado `PaneId(0)`), las formas son `Bubble`/`Dot`/`Flag` con colores de paleta o RGBA personalizados, y solo los marcadores con un `MarkerDetail` son interactivos. El paso del puntero y el clic ceden mientras esté activa una herramienta de dibujo, un Overlay, una sesión de arrastre, un diálogo o un menú desplegado, y los marcadores no se escriben en `overlay_store` ni en `workspace_store`.

**Relacionado:** [Marcadores de eventos](markers.md), [Eventos](events.md).

### ¿Por qué no hace nada la navegación de marcadores `[`/`]`?

La navegación solo tiene destinos cuando la escena más reciente tiene marcadores dispuestos que llevan un `MarkerDetail`; se excluyen los marcadores omitidos por el diseño, sin detalle o en paneles ocultos. Es exclusiva de GPUI y solo se habilita a través de la capa de atajos predeterminada: `with_builtin_enabled(false)` desactiva las vinculaciones predeterminadas `[`/`]` (un `with_binding` explícito sigue funcionando), y los diálogos o menús de mayor prioridad se ejecutan primero. Sin destino, la tecla no se consume y no se envía ningún evento. Consulte [Interacción y atajos](interaction.md).

**Relacionado:** [Marcadores de eventos](markers.md), [Interacción y atajos](interaction.md).

### ¿Por qué falla la carga o el guardado del JSON de marker_store?

`klinegp::marker_store` acepta solo la versión de formato `1` (otras versiones devuelven `UnsupportedVersion`), rechaza campos desconocidos en todos los niveles (incluidos los de las cargas de anclaje), etiquetas de enum desconocidas y campos faltantes, valida cada marcador por índice antes de comprobar ids duplicados y no devuelve ninguna lista parcial ante ningún fallo. `serialize_markers` valida primero. El códec no hace E/S de archivos y nunca llama a `replace_markers`; `overlay_store` y `workspace_store` son formatos separados y nunca contienen marcadores.

**Relacionado:** [Marcadores de eventos](markers.md), [Tipos de datos base](api-types.md).

### ¿Por qué un gráfico vinculado no sigue al mío?

Las vistas deben compartir un único handle `ChartLinkGroup` mediante `set_link_group`; unirse es pasivo, así que la primera sincronización ocurre en el siguiente cambio local de la ventana de tiempo visible o de la retícula del panel principal, no en el momento de la unión. Solo se vinculan la ventana de tiempo y la retícula del panel principal (`PaneId(0)`) —los demás paneles, Overlays, marcadores, selección, herramientas, temas e indicadores nunca se sincronizan. Un miembro se omite durante una ronda cuando no tiene un área de trazado efectiva del panel principal, una `Series` vacía o un `bar_width` de destino fuera de `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`; una retícula anterior a la primera barra del destino o fuera de su área de trazado visible se borra en lugar de quedar obsoleta. `ChartLinkGroup` es exclusivo de GPUI y no tiene soporte para la TUI.

**Relacionado:** [Interacción y atajos](interaction.md), [Referencia de la API de View](api-view.md).

### ¿Por qué mi callback de eventos no recibe nada?

Confirme que hay un listener o una suscripción instalados, y recuerde que la primera instalación usa el estado actual como línea base sin reproducir el histórico. Un anfitrión que nunca llama a `replace_markers` no recibe eventos de marcadores, y los callbacks no deben modificar la vista de forma síncrona. Una sola operación también puede producir varios eventos en un orden fijo.

**Relacionado:** [Eventos](events.md), [Referencia de la API de View](api-view.md).

## Demo web

### ¿Qué requiere la demo web y cómo se integra?

La demo web necesita un navegador de escritorio compatible con WebGPU o WebGL2. WASM no se carga en la primera pintura; se descarga bajo demanda después de que el usuario hace clic en iniciar, y todos los datos son sintéticos. Los viewports inferiores a 960px o con puntero grueso usan un diseño táctil. Un iframe mantiene un tamaño lógico fijo y no controla directamente el gráfico interior, mientras que `embed=1` oculta la barra superior de la vista previa. La demo completa se encuentra en `/preview-web/`.

**Relacionado:** [Demo web](web-demo.md), [Integración](embedding.md).

## Rendimiento

### ¿Qué garantizan realmente las compuertas de rendimiento?

P7, P8 y P10 son compuertas de regresión para cargas de trabajo fijas con un umbral de 15% P95. No son una promesa de FPS, una comparación entre bibliotecas ni un SLA móvil. Las bases provienen de una máquina macOS arm64 fija, por lo que los resultados en un runner alojado no son directamente comparables. También exigen que la medición `p95` se mantenga cerca de la base registrada en lugar de igualar tiempos absolutos.

**Relacionado:** [Rendimiento](performance.md), [Notas de benchmark](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Límites de extensión

### ¿Qué no está soportado?

El registro personalizado de Overlays, los indicadores en script, DSL o Python, la exportación PNG o JPEG y las fuentes de datos de mercado personalizadas no están soportadas. `export_svg` solo devuelve una cadena SVG a nivel de escena de la escena construida más recientemente, no un mapa de bits renderizado. Los indicadores personalizados son solo Rust en tiempo de compilación.

**Relacionado:** [Capacidades](capabilities.md), [Referencia de la API de View](api-view.md).

## Relacionado

- [Primeros pasos](getting-started.md) — instalar los crates y ejecutar los primeros ejemplos.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites conocidos.
- [Versiones y compatibilidad](migration.md) — política de versiones y pasos de actualización.
- [Demo web](web-demo.md) — vista previa en el navegador y comportamiento de integración.
