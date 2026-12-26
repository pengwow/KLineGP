---
title: Rendimiento
description: Qué miden los controles de rendimiento P7, P8 y P10, cómo funciona la regla de regresión del 15 % en el P95 y las cargas de trabajo fijas que los sustentan.
---

# Rendimiento

Los controles de rendimiento de KLineGP son comprobaciones de regresión del propio gráfico. Ejecutan cargas de trabajo sintéticas fijas y comparan el P95 actual con una línea base capturada en la misma máquina. No son comparaciones entre bibliotecas, promesas de FPS ni un SLA de móviles o multiplataforma.

## Qué miden los controles

- **P7: P95 de construcción de escena offline del núcleo puro.** La métrica `scene_build_us` sin interfaz gráfica cubre solo la construcción de la escena en el núcleo puro: diseño, sincronización y cálculo de indicadores, escalado automático, ticks, paneles, velas, indicadores, ejes, leyenda, Overlays y `SceneBuilder::finish()`. Se ejecuta sin ventana de GPUI y excluye el pintado y la codificación de GPUI, la presentación, el vsync y el intervalo de fotograma de la ventana. La carga de trabajo fija es de 100 000 barras sintéticas de un minuto en una ventana gráfica lógica de 1280×720, con cuatro paneles, cinco vinculaciones de indicadores, siete Overlays, 30 fotogramas de precalentamiento y 600 fotogramas muestreados.
- **P8: P95 de trabajo de fotograma en ventana real para la carga de 100 000 barras.** `frame_work_us` cubre la construcción de la escena más la codificación del pintado de GPUI, pero no la presentación, el vsync ni el intervalo de fotograma de la GPU. La carga fija es de 100 000 barras sintéticas de un minuto en una ventana real de 1280×720, con los cuatro paneles predeterminados, cinco vinculaciones de indicadores, siete Overlays y un barrido de 420 fotogramas en el ejemplo de ventana real `basic_candles --frame-bench`.
- **P10: P95 de trabajo de fotograma en ventana real para la carga de vista completa de 1 000 000 de barras.** Este control usa la misma métrica `frame_work_us` con 1 000 000 de barras sintéticas de un minuto en `bar_width = 0.001` (con el zoom totalmente alejado, todas las barras visibles), con cuatro paneles, cinco indicadores, siete Overlays y un barrido de 420 fotogramas impulsado por `p10_fullview_bench`. La carga fija de vista completa ejerce la ruta Column LOD; las notas completas describen esta carga y las sondas posteriores de LOD, resúmenes de bloques y caché.

P9, P11 y las investigaciones posteriores, así como las otras sondas (incluidas las cargas de 1 000 000 sin interfaz, zoom, tiempo real y ventana alternativa), no se repiten aquí como resultados nuevos. Consúltalas en las [notas de referencia completas](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Líneas base y la regla del 15 %

Las líneas base dependen de la máquina y se generan en la máquina fija de referencia macOS arm64 (Apple M4). Cambiar la CPU, el sistema operativo, la cadena de herramientas o una dependencia clave requiere nuevas líneas base en esa máquina. P8 y P10 además necesitan una sesión de GUI real, con sesión iniciada y sin bloquear. Los números de los ejecutores alojados no son directamente comparables con las ejecuciones locales de la línea base.

Un control se bloquea cuando el P95 actual supera el P95 de la línea base multiplicado por `(1 + 0.15)`: más de un 15 % por encima de la base. Los controles no relajan sus umbrales automáticamente. Los scripts informan por separado de un desajuste de máquina o de una línea base no válida, en lugar de forzar el resultado silenciosamente.

`frame_work_us` excluye la presentación y el vsync de la GPU, por lo que no demuestra una velocidad de fotogramas de extremo a extremo. Los resultados pertenecen al entorno fijo y a la carga de trabajo fija en que se capturaron, no a otro hardware, otras cargas ni objetivos móviles o multiplataforma.

## Ejecución de los controles

Los archivos JSON de las líneas base son locales y están ignorados por git en `docs/benchmarks/`. Genéralos primero en la máquina de destino, actualízalos cuando cambie la máquina o el sistema operativo y, después, ejecuta los controles:

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

Los scripts de control son [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh), [frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh) y [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh). P7 usa [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs), P8 usa [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) y P10 usa [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs). Las definiciones completas de las cargas de trabajo, los detalles de medición y las sondas posteriores están en las [notas de referencia](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).
