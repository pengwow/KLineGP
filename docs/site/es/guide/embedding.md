---
title: Integración
description: Monta KLineChartView en un anfitrión de GPUI, configura paneles y temas, inyecta datos, escucha los eventos del gráfico y persiste los Overlays.
---

# Integración

KLineGP se integra como una entidad de GPUI dentro de una aplicación que posee la ventana. El anfitrión crea la `Entity<KLineChartView>`, la conserva en su propio estado y la monta en su diseño desde `Render`. KLineGP pinta el gráfico dentro de los límites que se le asignan.

## Anfitrión mínimo

El anfitrión crea la ventana y la `Entity`, y después monta la entidad del gráfico en su diseño dentro de `Render`. Un ejemplo mínimo de montaje:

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

La misma configuración controla el estilo del gráfico, los indicadores iniciales, la barra de herramientas de Overlay opcional y el panel de estilo del Overlay seleccionado, el formato de visualización, el idioma, los formateadores de ticks y de información emergente, las sustituciones de tema y los atajos de teclado. Muchos campos también pueden modificarse mediante métodos en tiempo de ejecución de la vista.

## Datos

El anfitrión proporciona todos los datos de mercado. Para empezar con datos vacíos, crea un `Series` vacío, pásalo a `KLineChartView::new` e inyecta las barras cargadas con `set_data` cuando estén listas.

`Series` admite barras cerradas, una barra en formación, una columna opcional de importe negociado y resúmenes con escalado automático. `Period` ofrece los períodos fijos, con todos los tiempos en milisegundos UTC.

Para la carga incremental del historial, `DataLoader` ofrece carga asíncrona con tickets y generaciones de solicitud para rechazar respuestas obsoletas, solicitudes automáticas de páginas más antiguas cerca del límite izquierdo, estados de carga, error y reintento, y cambio de símbolo y período. `push_tick` fusiona un tick enviado por el anfitrión en la barra en formación o lo convierte en una nueva barra; la fuente ascendente es la responsable de alinear los ticks con los intervalos de cada período. KLineGP no incluye ningún flujo de datos de mercado ni ciclo de vida de suscripción: el anfitrión integra el suyo y llama a las API del cargador y de envío de ticks.

## Tema e idioma

El argumento `Theme` elige la paleta del gráfico: `Theme::dark()` o `Theme::light()`. `Locale` elige los textos de interfaz propios del gráfico: `Locale::ZhCn` para chino simplificado o `Locale::EnUs` para inglés. Ambos pertenecen al gráfico y los controla el anfitrión, por ejemplo llamando a `set_theme` o `set_locale` en tiempo de ejecución. `ThemeOverrides` aplica sustituciones parciales de tokens y puede restablecerlas; `DisplayOptions` cubre la precisión de visualización, la agrupación de miles y los desplazamientos de zona horaria.

## Eventos del gráfico

`ChartEvent` y `ChartEventListener` cubren siete tipos de cambios de estado: el rango visible (`VisibleRangeChanged`), la retícula (`CrosshairChanged`), la lista de Overlays (`OverlaysChanged`), la selección actual (`SelectionChanged`), la herramienta de dibujo activa (`OverlayToolChanged`), la lista de marcadores (`MarkersChanged`) y la interacción con marcadores (`MarkerInteractionChanged`). Los cinco originales conservan su orden relativo; los dos eventos de marcadores se añaden después de `OverlayToolChanged`, y la línea base de un nuevo oyente es el estado actual (no se reproduce el historial). Un oyente admite difusión síncrona compartida de varias devoluciones de llamada en orden de registro, eliminación por ID de suscripción y borrado; la vista expone API de suscripción dinámica con semántica de línea base.

En `main` para la próxima versión 0.2.0 (sin publicar), la vista también acepta una capa de marcadores de eventos de solo lectura en el panel principal de precios. Llama a `KLineChartView::replace_markers` con una lista completa de valores `ChartMarker` (validación transaccional mediante `ChartMarker::validate` / `validate_markers`; una lista idéntica no hace nada), usa `clear_markers` para retirarla y `markers()` para leerla de nuevo en el orden del anfitrión. Los marcadores usan `MarkerAnchor::Bar` o `MarkerAnchor::Point` con `MarkerSide::Above` / `MarkerSide::Below`; un `MarkerDetail` opcional añade un resumen al pasar el puntero y una tarjeta de detalles fijada al hacer clic, y una tarjeta de marcador abierta suprime la información emergente de OHLC hasta que se cierra. Los marcadores son solo de visualización y están separados de `Overlay`, la barra de herramientas de dibujo y `overlay_store`; consulta [Capacidades](capabilities.md) para conocer el comportamiento completo y los límites.

## Persistencia de Overlays

`klinegp::overlay_store` convierte una lista de Overlays en JSON con versiones. `serialize_overlays` valida y escribe el `OVERLAY_FORMAT_VERSION` actual (1); `deserialize_overlays` rechaza versiones desconocidas, Overlays no válidos e id duplicados. Los Overlays conservan sus anclas en coordenadas de datos y sus estilos en el documento.

## Próximos pasos

- [Capacidades](capabilities.md): la lista completa de funciones y los límites conocidos.
- [Demo web](web-demo.md): la vista previa en el navegador y su compilación local.
- [Guía de la vista previa web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) y [Guía de la vista previa de escritorio](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md): las dos vistas previas del repositorio y sus controles.
