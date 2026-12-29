---
title: Demo web
description: Explora la demo web de KLineGP y los controles del terminal de la página de inicio para la vista previa integrada.
---

# Demo web

La demo completa está en `/KLineGP/preview-web/`: una vista previa estática para navegador construida con el mismo código de gráficos Rust/GPUI que la biblioteca. Abre la <a href="../../preview-web/" target="_blank" rel="noopener">demo web completa</a> en una nueva pestaña, o iníciala desde el terminal de la página de inicio para una sesión guiada e integrada.

## Qué puedes explorar

- **Un gráfico Rust/GPUI de cuatro paneles**: interactúa con el gráfico principal y sus paneles de indicadores, desplázate, haz zoom y usa las herramientas de dibujo del gráfico.
- **Nueve períodos y varios símbolos sintéticos**: cambia entre `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` y `1M`, y entre los símbolos sintéticos `KLINE-DEMO`, `ALPHA` y `BETA`.
- **Indicadores, incluido el indicador CHANNEL en Rust en tiempo de compilación**: elige MA, EMA, BOLL, VOL, MACD, RSI, KDJ, WR y `CHANNEL`; el indicador CHANNEL está definido en Rust y se compila en la vista previa.
- **Reproducción de ticks y línea del último precio**: reproduce ticks sintéticos a 1×, 4× o 16× y observa cómo la línea del último precio sigue al último cierre.
- **Libro de órdenes sintético y operaciones recientes**: sigue el libro de órdenes simulado y las operaciones recientes junto al gráfico.
- **Marcadores de eventos de ejemplo sintéticos**: el espacio de trabajo de un solo gráfico muestra marcadores de ejemplo propiedad del anfitrión con la etiqueta «Marcadores de ejemplo · no son señales de estrategia». Pasa el puntero sobre un globo para ver una tarjeta resumen o haz clic para fijar la tarjeta de detalles; son ilustraciones sintéticas, no señales de estrategia.
- **Demos 0.4 de extensión y estilo** — monta el catálogo compartido de indicadores (`CHANNEL` y el canal escalonado/banda STEPBAND), cambia el estilo de cada salida de STEPBAND, prueba el panel de estilo v2 con colores hex personalizados, guarda y vuelve a cargar los dibujos (incluida la ruta de actualización desde v1), usa atajos personalizados (`b` / `Ctrl+L`) para alternar estilos o borrar dibujos sin bloquear y explora el formato de números grandes del anfitrión y la exportación de instantáneas de indicadores.
- **Controles y vistas**: cambia el tema, exporta el lienzo actual como PNG, entra en pantalla completa, cambia el idioma y abre la vista Matrix independiente para observar el rendimiento desde el navegador.

## Requisitos y datos

La demo está diseñada para navegadores de escritorio y requiere WebGPU o WebGL2. Todos los datos de mercado son datos sintéticos deterministas generados para la vista previa: no son una fuente real de datos de mercado ni un motor de emparejamiento real. La página no necesita backend ni clave de API.

## Controles del terminal de la página de inicio

En la página de inicio, el terminal controla una copia integrada de la demo. La consola de control usa estos rótulos; los nombres de la interfaz en español se muestran después de la barra.

| Control | Qué hace |
| --- | --- |
| POWER / ENCENDIDO | Carga la vista previa integrada, cancela un inicio pendiente o apaga el terminal; volver a encenderlo abre una sesión nueva. |
| PLAY/PAUSE / REPRODUCIR/PAUSA | Establece el destino de reproducción de la aplicación integrada. |
| THEME / TEMA | Cambia solo la vista previa entre oscuro y claro; no modifica el tema de la documentación. |
| TIME / PERÍODO | Recorre 1m, 5m, 15m, 30m, 1h, 4h, 1d, 1w y 1M. Cambiar el período conserva el estado de reproducción actual. |
| SPEED / VELOCIDAD | Recorre 1×, 4× y 16× y conserva el estado de reproducción actual. |
| RESET / REINICIAR | Reinicia los datos conservando el estado de reproducción actual, el período, la velocidad y el tema. |
| FULL DEMO / DEMO COMPLETA | Abre la demo completa y no integrada en una nueva pestaña. |

Las lecturas provienen de la aplicación integrada real, no de suposiciones locales optimistas, y cada comando espera confirmación antes de que los controles en vivo se estabilicen. Si el inicio o un comando agota el tiempo de espera, el terminal muestra el error localizado «Vista previa no disponible» con las acciones **Reintentar** y **Abrir la demo completa** (en inglés: "Preview unavailable", **Retry**, **Open full demo**).

## Pantallas estrechas y alternativas

Con anchos inferiores a 960 px, o con un puntero grueso, la página de inicio usa un diseño táctil. Mantiene el póster hasta que se pulsa «Iniciar la vista previa en vivo» y, después, carga la vista previa integrada bajo demanda; los controles grandes del anfitrión bajo la pantalla gestionan reproducción/pausa, tema, período, velocidad y reinicio. El iframe conserva su tamaño lógico fijo de 1280 × 596 y se escala para ajustarse, de modo que la entrada táctil no opera el gráfico dentro del marco. Abre la demo completa para interactuar directamente con el gráfico.

Los dispositivos de escritorio de 960 px o más con un puntero fino conservan la consola de control de escritorio y la interacción directa con el iframe. Sigue funcionando sin JavaScript: la página muestra el póster y un enlace directo a la demo completa, y nunca crea un iframe. Los anchos de 960 a 1180 px permanecen en una columna; los escritorios más anchos usan dos columnas.

## URL integrada

La página de inicio integra la vista previa en `/preview-web/?embed=1&lang=en|zh` (`en` para el sitio en inglés y `zh` para el sitio en chino), mientras que la demo completa permanece en `/preview-web/`. La URL integrada oculta el encabezado de la vista previa y fuerza la vista de gráfico. Para los pasos de compilación, el comportamiento de integración y los detalles del protocolo, consulta la [guía de la vista previa web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) para mantenedores.
