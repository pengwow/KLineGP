---
title: Integración
description: Monta KLineChartView en un anfitrión de GPUI, configura sus paneles y su tema, inyecta datos, escucha los eventos y persiste los Overlays, con enlaces a las guías temáticas.
---

# Integración

KLineGP se integra como una entidad GPUI dentro de una aplicación que posee la ventana. El anfitrión crea la `Entity<KLineChartView>`, la guarda en su propio estado y la monta en su diseño desde `Render`; KLineGP dibuja el gráfico dentro de los límites que recibe.

## Anfitrión mínimo

El anfitrión crea la ventana y la `Entity`, y luego monta la entidad del gráfico en su diseño dentro de `Render`. Ejemplo mínimo de montaje:

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

Este ejemplo solo monta la entidad. Una aplicación real también debe crear su ventana de plataforma y su aplicación dentro de `gpui_platform::application()`, y organizar el anfitrión en su diseño. Para ver una ventana ejecutable que lo hace, consulta el [ejemplo `basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs).

## Configuración

`ChartConfig::default()` construye el diseño de análisis de cuatro paneles: gráfico principal, volumen, MACD y RSI. `ChartConfig::single_pane()` conserva los demás valores predeterminados, pero usa un único panel principal sin indicadores vinculados.

La misma configuración controla el estilo del gráfico, los indicadores iniciales, la barra de herramientas de Overlay y el panel de estilo opcionales, el formato de visualización, el idioma, los formateadores, las sustituciones de tema y los atajos de teclado. Todos los campos y valores predeterminados están en [Configuración y diseño](api-config.md); los métodos en tiempo de ejecución, en [Referencia de la API de View](api-view.md).

## Datos

El anfitrión proporciona todos los datos de mercado. Para empezar con datos vacíos, crea un `Series` vacío, pásalo a `KLineChartView::new` e inyecta las barras cargadas con `set_data` cuando estén listas.

Para la carga incremental del historial, `DataLoader` ofrece carga asíncrona con tickets y generaciones de solicitud, solicitudes automáticas de páginas más antiguas cerca del límite izquierdo, y estados de carga, error y reintento. `push_tick` fusiona un tick enviado por el anfitrión en la barra en formación o lo convierte en una nueva barra. KLineGP no incluye ningún flujo de datos de mercado ni cliente de red. El anfitrión integra su propio flujo y llama a las API del cargador, de envío de ticks y de envío de barras; también puede implementar `DataLoader::subscribe`, tras lo cual la vista gestiona automáticamente la sesión de suscripción en tiempo real. Las API del cargador, los ticks, el envío de barras y la paginación se describen en [Integración de datos](data-integration.md).

## Tema e idioma

El argumento `Theme` elige la paleta del gráfico: `Theme::dark()` o `Theme::light()`. `Locale` elige los textos de interfaz propios del gráfico: `Locale::ZhCn` para chino simplificado o `Locale::EnUs` para inglés. Ambos pertenecen al gráfico y los controla el anfitrión, por ejemplo llamando a `set_theme` o `set_locale` en tiempo de ejecución.

`ThemeOverrides`, `DisplayOptions`, `ChartStyle` y los formateadores se describen en [Temas y apariencia](theming.md) y [Ejes y formato](axes-and-formatting.md).

## Indicadores y Overlays

Los indicadores tienen sus propias guías: [Indicadores](indicators.md) cubre los 27 indicadores integrados, los conmutadores de salida en la leyenda, los diálogos de parámetros y la vinculación con ejes Y; [Indicadores personalizados](custom-indicators.md) cubre los indicadores de Rust en tiempo de compilación. Los Overlays, la barra de herramientas de dibujo, el panel de estilo y `overlay_store` se describen en [Dibujo y Overlays](overlays.md).

## Eventos y marcadores

`ChartEvent` tiene 16 variantes: `ChartEventListener` entrega los diez eventos del lote de estado (incluido `HistoryChanged`) y los eventos de gesto/acción, además de `CustomHotkey`, que se emite por separado, y los dos eventos de edición de texto con modal del anfitrión, con difusión síncrona en orden de registro, eliminación por ID de suscripción y una línea base del nuevo oyente fijada en el estado actual. La lista de variantes, las cargas y el orden de difusión están en [Eventos](events.md).

Desde 0.2.0, la vista también acepta una capa de marcadores de eventos de solo lectura, y desde 0.8.0 `ChartMarker.pane` apunta a cualquier panel del diseño efectivo (predeterminado `PaneId(0)`, el panel principal de precios) con formas `Bubble`/`Dot`/`Flag` y colores `OverlayColor`. Llama a `KLineChartView::replace_markers` con una lista completa de valores `ChartMarker`, retírala con `clear_markers` y vuelve a leerla con `markers()`; `marker_layout_stats()` informa de los recuentos de omisiones por fotograma. Los marcadores son solo de visualización y están separados de `Overlay`, la barra de herramientas de dibujo y `overlay_store`; el modelo de datos, el diseño, la persistencia con `marker_store` y las reglas de interacción están en [Marcadores de eventos](markers.md).

## Persistencia de Overlays

`klinegp::overlay_store` convierte una lista de Overlays en JSON con versiones. `serialize_overlays` valida y escribe el `OVERLAY_FORMAT_VERSION` actual (`2`); `deserialize_overlays` acepta las versiones `1` y `2` (`1..=2`) y rechaza otras versiones, Overlays no válidos e id duplicados. El formato JSON se describe en [Dibujo y Overlays](overlays.md).

## Próximos pasos

- [Capacidades](capabilities.md): el mapa de capacidades y los límites globales.
- [Demo web](web-demo.md): la vista previa en el navegador y su compilación local.
- [Guía de la vista previa web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) y [Guía de la vista previa de escritorio](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md): las dos vistas previas del repositorio y sus controles.
