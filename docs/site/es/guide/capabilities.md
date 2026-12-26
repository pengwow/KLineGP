---
title: Capacidades
description: Carga de datos, estilos de gráfico, indicadores, Overlays, ejes, eventos, persistencia y los límites conocidos de KLineGP 0.1.0.
---

# Capacidades

Esta página describe la superficie pública de KLineGP `0.1.0`, además de la capa de marcadores de eventos de solo lectura que está en `main` para la próxima versión 0.2.0 (todavía no publicada en crates.io). Para la instalación y una primera ventana, empieza por [Primeros pasos](getting-started.md); para los detalles de integración, consulta [Integración](embedding.md).

## Datos y carga

- **`Series`** contiene barras cerradas, una barra en formación, una columna lateral opcional de importe negociado y resúmenes con escalado automático.
- **`Period`** ofrece nueve períodos fijos —`1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` y `1M`— con todos los tiempos en milisegundos UTC.
- **`DataLoader`** realiza la carga asíncrona del historial con tickets y generaciones de solicitud para rechazar respuestas obsoletas. Cuando la vista se acerca al límite izquierdo, solicita automáticamente una página más antigua, expone los estados de carga, error y reintento, y permite cambiar de símbolo y de período.
- **`push_tick`** fusiona los ticks enviados por el anfitrión en la barra en formación o los convierte en una nueva barra. La fuente ascendente es la responsable de alinear los ticks con los intervalos de cada período.
- El anfitrión proporciona todos los datos de mercado; la biblioteca no incluye ninguna fuente de datos de mercado. Consulta «Límites conocidos» más abajo.

## Gráficos, indicadores y dibujo

- Seis estilos de gráfico principal: `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc` y `Area`; `KLineChartView::set_chart_style` los cambia en tiempo de ejecución.
- `ChartConfig::default()` usa el diseño de análisis de cuatro paneles (gráfico principal, volumen, MACD, RSI); `ChartConfig::single_pane()` cambia a un solo panel. Los paneles admiten arrastrar divisores, activar o desactivar salidas de indicadores desde la leyenda y abrir diálogos de parámetros de indicadores.
- `ChartConfig::show_last_price_line` (desactivado de forma predeterminada) dibuja una línea horizontal discontinua en el último cierre con una etiqueta de precio correspondiente en el eje derecho. Sigue las actualizaciones de `push_tick` y `set_data`, se oculta cuando el precio sale del rango visible y es una primitiva de visualización, no un Overlay editable.
- 27 indicadores integrados: `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv` y `Avp`. Las primitivas de salida son líneas, histogramas y círculos.
- 18 Overlays integrados: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation` y `SimpleTag`.
- Los Overlays usan anclas en coordenadas de datos y admiten creación, detección de aciertos, selección, arrastre del objeto completo, edición de anclas, ajuste magnético, bloqueo, visibilidad, cambios de estilo en tiempo de ejecución y una barra de herramientas configurable. `ParallelChannel` y `ParallelStraightLine` toman tres anclas en orden; las dos primeras definen la dirección y la tercera coloca la línea paralela. Con `style.fill = true`, el canal se rellena con una banda translúcida recortada al área principal del gráfico. `Brush` conserva de 1 a 1024 anclas de mano alzada como un solo objeto; `SimpleAnnotation` y `SimpleTag` son herramientas de texto de un solo ancla con texto de una sola línea de hasta 160 caracteres.
- Opcionales, desactivados de forma predeterminada: el panel de estilo del Overlay seleccionado (`ChartConfig::overlay_style_editor`) y la barra de herramientas agrupada (`ChartConfig::overlay_toolbar_groups`), que pliega las 18 herramientas de dibujo en cuatro grupos desplegables. La barra de herramientas fija y plana sigue siendo la predeterminada.
- `klinegp::overlay_store` guarda y restaura Overlays como JSON con versiones: `serialize_overlays` / `deserialize_overlays` aplican `OVERLAY_FORMAT_VERSION` (1), validan cada Overlay y rechazan versiones desconocidas e id duplicados.

## Ejes, visualización e integración con el anfitrión

- Un solo panel puede definir varios ejes Y independientes: ubicación izquierda/derecha, inversión, rangos fijos, vinculación de indicadores por eje, escalado automático independiente y conversión de coordenadas por eje.
- Textos de interfaz localizados en chino e inglés (`Locale`), temas oscuro y claro, sustituciones parciales de tokens y restablecimiento mediante `ThemeOverrides`, y opciones de precisión de visualización, agrupación de miles y desplazamiento de zona horaria.
- `AxisTickFormatters` inyectables para las marcas del eje de precios y del eje de tiempo, y un `TooltipFormatter` para el contenido de la información emergente OHLC, además de opciones en tiempo de ejecución para el tamaño de los ejes y el espaciado de paneles en `AxisLayoutOptions`.
- **Marcadores de eventos (sin publicar, objetivo 0.2.0):** una capa opcional de marcadores de solo lectura dibuja datos `ChartMarker` propiedad del anfitrión en el panel principal de precios. `MarkerAnchor::Bar` ancla un globo de texto al máximo/mínimo de una barra en el lado `MarkerSide::Above` o `MarkerSide::Below`; `MarkerAnchor::Point` lo ancla a un punto exacto de tiempo/precio. Los globos del mismo lado se distribuyen de forma determinista según el orden del anfitrión y se omiten en ese fotograma cuando no queda espacio.
- El anfitrión envía la lista completa con `KLineChartView::replace_markers` (validación transaccional mediante `ChartMarker::validate` / `validate_markers`; una lista idéntica no hace nada), la retira con `clear_markers` y la lee de nuevo en el orden del anfitrión con `markers()`. Al pasar el puntero sobre un marcador con `MarkerDetail` se muestra una tarjeta resumen; con el clic izquierdo se fija la tarjeta de detalles completa, y un clic fuera o Escape la cierran. Mientras una tarjeta de marcador está visible, la información emergente OHLC se suprime y el `TooltipFormatter` original vuelve cuando la tarjeta se cierra. Los marcadores son datos puramente de visualización, separados de `Overlay`, la barra de herramientas de dibujo y `overlay_store`, sin semántica de compra/venta, órdenes ni estrategias. Los nuevos tipos y funciones auxiliares se exportan desde `klinegp::core` y se reexportan en la raíz de la fachada `klinegp`.
- `ChartEvent` y `ChartEventListener` cubren siete tipos de cambios de estado: rango visible (`VisibleRangeChanged`), retícula (`CrosshairChanged`), lista de Overlays (`OverlaysChanged`), selección actual (`SelectionChanged`), herramienta de dibujo activa (`OverlayToolChanged`), lista de marcadores (`MarkersChanged`) e interacción con marcadores (`MarkerInteractionChanged`). Los cinco originales conservan su orden relativo; los dos eventos de marcadores se añaden en ese orden después de `OverlayToolChanged`, y la línea base de un nuevo oyente es el estado actual (no se reproduce el historial).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding` y `HotkeyBindings` permiten sobrescribir teclas dentro de un gráfico con foco, desactivar las teclas integradas y ejecutar acciones predefinidas del gráfico. `ChartConfig.hotkeys` proporciona los valores predeterminados; `hotkeys()` y `set_hotkeys()` sustituyen las asignaciones en tiempo de ejecución.
- `KLineChartView::export_svg` exporta una escena resuelta como cadena SVG sin depender de una captura de ventana.
- Accesibilidad básica: recorrido del foco con Tab, operación con teclado y el texto de `accessibility_summary()`.

## Grandes volúmenes de datos y rendimiento

- Cuatro niveles de LOD, resúmenes de bloques de 64 barras de Series, sincronización incremental de indicadores y agregación exacta de columnas permiten la interacción y la visualización completa de 100 000 a 1 000 000 de barras.
- La metodología de medición, las cargas de trabajo y los límites están en [Rendimiento](performance.md); esta página no repite las tablas de referencia.

## Indicadores personalizados en Rust en tiempo de compilación

Implementa y compila un indicador personalizado en el propio crate Rust del anfitrión. `IndicatorDefinition` proporciona un id estable, un nombre visible, metadatos de parámetros y la fábrica `build` parametrizada; `Indicator` / `IndicatorState` proporcionan metadatos de salida, longitud de precalentamiento, `step` incremental y una `snapshot` de tamaño constante. `Indicator::recompute_all` tiene una implementación predeterminada que reproduce la misma máquina de estados desde un estado vacío; sobrescríbela solo cuando se necesite una referencia matemática independiente.

`IndicatorDefinition` / `IndicatorRegistry` registran definiciones por `KLineChartView`. Tras `register_indicator`, crea instancias con `create_registered_indicator` o `create_registered_indicator_on_axis`; reutilizan los conmutadores de salida de la leyenda, los diálogos de parámetros y la vinculación a los ejes Y.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` describen parámetros numéricos: una etiqueta `&'static str` de tiempo de compilación, un valor predeterminado, un rango inclusivo y una restricción de número entero. El registro primero construye con los valores predeterminados y valida los metadatos de salida; después, la creación o actualización valida los parámetros reales. `set_registered_indicator_params` es la entrada de actualización sin diálogo: si tiene éxito, conserva el panel, la vinculación de eje y la visibilidad existente de las salidas, y si falla, deja intacta la instancia anterior. El registro afecta solo al `KLineChartView` actual. El ejemplo completo es [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

Límites de la primera versión: solo parámetros numéricos, la semántica existente de dibujo y color Line/Histogram/Circle de `OutputSpec`, y solo la serie actual del gráfico (sin cruzar símbolos ni períodos). No se admiten scripts/DSL/Python, bibliotecas dinámicas, recarga en caliente, primitivas nuevas arbitrarias ni protocolos de persistencia o serialización de terceros.

## Límites conocidos

- **Zonas horarias:** solo se admiten desplazamientos UTC fijos, no zonas IANA ni horario de verano.
- **Datos:** no hay una fuente real de datos de mercado ni un ciclo de vida de suscripción en tiempo real; los anfitriones deben integrarlos y llamar por su cuenta a las API del cargador y de envío de ticks.
- **Extensibilidad:** los indicadores personalizados solo existen en tiempo de compilación. No hay scripts/DSL/Python, bibliotecas dinámicas, recarga en caliente, primitivas gráficas personalizadas, soporte entre símbolos o entre períodos ni protocolos de serialización de terceros. No está disponible el registro de Overlays o primitivas gráficas personalizadas. Los atajos solo asignan acciones predefinidas: no se pueden registrar devoluciones de llamada arbitrarias ni atajos globales. La barra de herramientas agrupada opcional no añade agrupación personalizada, reordenación ni búsqueda.
- **Exportación:** la biblioteca solo exporta una cadena SVG a nivel de escena mediante `export_svg`. No tiene exportación de mapas de bits PNG/JPEG/BMP, copia al portapapeles ni control del factor de escala del dispositivo. El botón PNG de la vista previa web captura el lienzo del anfitrión; es comportamiento del anfitrión de la vista previa, no una API de la biblioteca.
- **Eventos:** `ChartEventListener` cubre siete tipos de eventos de estado (los cinco originales más `MarkersChanged` y `MarkerInteractionChanged`). No tiene dominios de eventos más finos de interacción, tema o indicadores, ni colas de prioridad, filtradas por condición o asíncronas. Los oyentes difunden de forma síncrona en orden de registro.
- **Marcadores de eventos (sin publicar, objetivo 0.2.0):** la primera versión es de solo lectura y solo dibuja en el panel principal de precios. No admite creación, edición, arrastre ni eliminación de marcadores; iconos ni imágenes; formas personalizadas; RGB arbitrario; texto enriquecido; marcadores en paneles de indicadores; navegación con teclado por marcador, foco con Tab ni semántica de accesibilidad; animaciones; apertura o selección programática; ni persistencia en `overlay_store`. Los globos solo esquivan a otros globos (pueden superponerse a velas, líneas de indicadores, ejes o la leyenda); los marcadores densos pueden omitirse en el borde del área de trazado. El texto de las tarjetas usa anchos estimados con ajuste de línea y truncado, sin desplazamiento. Cuando `Series` cambia, los anfitriones deben volver a enviar los marcadores según la semántica de tiempo; las anclas obsoletas se omiten en ese fotograma y los estados obsoletos de puntero o selección activa se limpian sin alterar la lista del anfitrión.
- **Límites de edición de Overlays:** el panel de estilo ofrece colores del tema, líneas continuas/discontinuas, anchos predefinidos, relleno, etiquetas de porcentaje y restablecimiento; no tiene RGB/opacidad arbitrarios ni ancho de línea arbitrario, selección múltiple, copia de estilo ni pila de deshacer. Las herramientas de texto usan texto sin formato de una sola línea con un tamaño fijo de 12px (hasta 160 caracteres), sin editor dentro del lienzo, composición de IME, controles de fuente o tamaño, texto enriquecido ni rotación. `Brush` conserva como máximo 1024 anclas y no tiene manejadores por punto, presión, borrador ni pila de deshacer.
