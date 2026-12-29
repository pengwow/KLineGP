---
title: Capacidades
description: Mapa de capacidades de KLineGP con datos, gráficos, indicadores, dibujo, ejes, eventos, temas, exportación, rendimiento y los límites globales.
---

# Capacidades

Esta página ordena por áreas lo que ofrece KLineGP y enlaza la guía que desarrolla cada área. También explica qué posee el anfitrión, qué aporta la biblioteca y qué límites globales se aplican a toda integración.

## Mapa de capacidades

| Área | Qué puedes hacer | Guías |
| --- | --- | --- |
| Datos y carga | Alimentar `Series` con barras cerradas y en formación en variantes `Period` fijas, de segundos/años y personalizadas, fusionar actualizaciones en vivo con `push_tick` y `Tick`, aplicar barras completas con `push_bar` o suscribirse automáticamente a actualizaciones `Tick`/`Bar` en vivo mediante `DataLoader::subscribe`, y paginar el historial de forma asíncrona con `DataLoader`, generaciones de solicitud y estados de reintento. | [Integración de datos](data-integration.md), [Tipos de datos base](api-types.md) |
| Gráficos y paneles | Usar el diseño de análisis de cuatro paneles o un solo panel, cambiar entre 6 estilos de gráfico principal mediante `ChartStyle`, crear y eliminar paneles de indicador en tiempo de ejecución, establecer proporciones de altura de panel y maximizar o restaurar un panel, mostrar la línea del último precio, pasar el puntero sobre la información emergente de la retícula, condicionar el zoom y el desplazamiento del usuario con `zoom_enabled` / `scroll_enabled` y mantener la fluidez con `LOD` y resúmenes de bloques de `64-bar`. | [Configuración y diseño](api-config.md), [Referencia de la API de View](api-view.md), [Rendimiento](performance.md) |
| Indicadores | Elegir entre 27 indicadores integrados o escribir indicadores personalizados de Rust en tiempo de compilación, alternar salidas desde la leyenda, editar parámetros en el diálogo y vincular cada indicador a un eje Y. | [Indicadores](indicators.md), [Indicadores personalizados](custom-indicators.md) |
| Dibujo y Overlays | Dibujar con 18 herramientas integradas, editar anclas con ajuste, bloquear u ocultar objetos, eliminar un Overlay desbloqueado por identificador con `remove_overlay`, cambiar el estilo de la selección desde el panel de estilo, agrupar la barra de herramientas y guardar Overlays como JSON `overlay_store` v1. | [Dibujo y Overlays](overlays.md), [Referencia de la API de View](api-view.md) |
| Ejes y visualización | Colocar varios ejes Y en un panel en modo Linear, Log o Percent, ajustar `AxisLayoutOptions` y `DisplayOptions`, y formatear etiquetas con `AxisTickFormatters` y `TooltipFormatter`. | [Ejes y formato](axes-and-formatting.md) |
| Eventos y marcadores | Suscribirse a 12 tipos de `ChartEvent` mediante `ChartEventListener` y mostrar burbujas `ChartMarker` de solo lectura del anfitrión, con resumen al pasar el puntero y tarjeta de detalles fijada. | [Eventos](events.md), [Marcadores de eventos](markers.md) |
| Temas e idioma | Alternar entre los preajustes oscuro y claro de `Theme`, sustituir tokens individuales con `ThemeOverrides`, elegir una `Locale` y combinar `ChartStyle` con una familia de fuentes. | [Temas y apariencia](theming.md) |
| Exportación y accesibilidad | Exportar la escena resuelta con `export_svg`, leer `accessibility_summary` y manejar el gráfico desde el teclado con atajos. | [Referencia de la API de View](api-view.md) |
| Rendimiento y escala | Trabajar de 100k a 1M de barras con cuatro niveles de `LOD`, resúmenes de bloques de `64-bar`, sincronización incremental de indicadores y las puertas de regresión P7/P8/P10 con sus presupuestos `P95`. | [Rendimiento](performance.md) |

## Responsabilidades del anfitrión

- El anfitrión posee la ventana, la entidad GPUI, el diseño y todos los datos de mercado. Crea la `Entity<KLineChartView>`, la guarda en su propio estado y decide dónde se ubica el gráfico.
- KLineGP aporta la vista del gráfico, la construcción de escenas, el manejo de entrada y el dibujo dentro de los límites recibidos; no abre ventanas ni organiza el diseño del anfitrión.
- No incluye ningún flujo de datos de mercado ni cliente de red. El anfitrión inyecta datos mediante `Series`, `DataLoader` y `Tick`; llama a `push_tick` o `push_bar` para las actualizaciones en vivo, y puede implementar opcionalmente `DataLoader::subscribe` para que la vista gestione automáticamente la sesión de suscripción en tiempo real.
- Las vistas previas web y de escritorio de este repositorio usan solo datos sintéticos.

## Límites globales

- **Zonas horarias:** las etiquetas de tiempo solo admiten desplazamientos UTC fijos, no zonas IANA ni horario de verano; consulta [Ejes y formato](axes-and-formatting.md).
- **Datos:** no existe una fuente real de datos de mercado ni un cliente de red; el anfitrión integra el flujo e implementa `DataLoader::subscribe` para las actualizaciones en tiempo real. La vista puede entonces gestionar automáticamente el ciclo de vida de la suscripción; consulta [Integración de datos](data-integration.md).
- **Extensibilidad:** los indicadores personalizados son solo de tiempo de compilación. No hay script/DSL/Python, biblioteca dinámica, recarga en caliente ni gráficos personalizados, y el registro de Overlays/gráficos personalizados no está disponible; consulta [Indicadores personalizados](custom-indicators.md).
- **Exportación:** `export_svg` solo devuelve una cadena SVG de nivel de escena; no hay exportación de mapas de bits PNG/JPEG/BMP; consulta [Referencia de la API de View](api-view.md).
- **Eventos:** `ChartEventListener` cubre doce tipos de eventos de estado, sin dominios de eventos adicionales, prioridad, filtrado ni cola asíncrona; los oyentes difunden de forma síncrona en orden de registro; consulta [Eventos](events.md).
- **Marcadores de eventos:** la capa de marcadores es de solo lectura y solo se dibuja en el panel principal de precios. No ofrece navegación por teclado por marcador ni foco con Tab, los marcadores densos pueden omitirse en el borde del trazado y los marcadores nunca se escriben en `overlay_store`; consulta [Marcadores de eventos](markers.md).
- **Plataforma:** los artefactos de publicación se verifican en macOS arm64; la CI ejecuta compilaciones del workspace y pruebas headless de `klinegp-core` y GPUI en Linux x86_64 y Windows x86_64; las líneas base de presupuesto de rendimiento solo se miden en macOS arm64.

## Próximos pasos

- [Primeros pasos](getting-started.md): instalar el crate y abrir una primera ventana.
- [Integración](embedding.md): montar la entidad del gráfico, inyectar datos y suscribirse a eventos.
- [Referencia de la API de View](api-view.md): métodos de ejecución para cada capacidad de este mapa.
- [Rendimiento](performance.md): cargas de trabajo, método de medición y puertas de regresión.
