---
title: Gráficos y paneles
description: Estilos de gráfico, diseño de varios paneles, línea de último precio, tooltips de retícula y umbrales de renderizado LOD.
---

# Gráficos y paneles

Esta página describe qué dibuja el panel de precio principal y cómo se descompone el gráfico en paneles: las seis formas de `ChartStyle`, la configuración de `ChartLayout` y `Pane`, la línea de último precio opcional, la retícula y su tooltip OHLC, y los umbrales de nivel de detalle que mantienen fluidas las series grandes. Los datos, los indicadores y las escalas de ejes tienen sus propias guías; consulte los enlaces relacionados al final.

## Estilos de gráfico

`ChartStyle` selecciona cómo se dibuja la serie principal. Solo afecta a la serie principal de velas: las salidas de indicadores, los ejes, el panel de volumen y los datos subyacentes no cambian. `ChartStyle::CandleSolid` es el valor predeterminado y coincide con el renderizado histórico.

| Estilo | Dibujo |
|---|---|
| `ChartStyle::CandleSolid` | Velas rellenas con mechas de altura completa; el valor predeterminado. |
| `ChartStyle::CandleStroke` | Todas las velas son contornos huecos, con las mechas superior e inferior dibujadas por separado alrededor del cuerpo. |
| `ChartStyle::CandleUpStroke` | Las velas alcistas (`close > open`) son huecas y el resto rellenas. |
| `ChartStyle::CandleDownStroke` | Las velas bajistas (`close < open`) son huecas y el resto rellenas. |
| `ChartStyle::Ohlc` | Barra vertical alto-bajo con una muesca de apertura a la izquierda y una de cierre a la derecha, sin relleno del cuerpo. |
| `ChartStyle::Area` | Polilínea de cierre con relleno translúcido hasta el borde inferior del área de trazado; los puntos aislados dibujan un punto pequeño. |

- Los colores provienen del tema: `close >= open` usa `Theme::up` (las barras planas se tratan como alcistas); en caso contrario, `Theme::down`; `Area` usa `Theme::series_palette[0]` para su línea. No hay ajustes independientes de borde, mecha, barra plana ni degradado.
- `ChartStyle::ALL` enumera los seis estilos en un orden fijo: relleno, completamente hueco, alcista hueco, bajista hueco, OHLC, área.
- `ChartStyle::as_str()` devuelve el nombre snake_case estable (`candle_solid`, `candle_stroke`, `candle_up_stroke`, `candle_down_stroke`, `ohlc`, `area`), idéntico a la forma serializada, para la visualización o persistencia del anfitrión.
- En tiempo de ejecución, `chart_style()` lee el estilo actual y `set_chart_style(style, cx) -> bool` lo cambia. Un cambio real solo invalida la caché de escena y solicita un redibujo; no toca los datos ni el viewport. `ChartConfig.chart_style` establece el estilo inicial.

## Paneles y diseño

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` describe los paneles apilados de arriba abajo, más el eje temporal compartido inferior, el ancho del eje de precios externo y el espacio entre paneles. La resolución del diseño es una función pura; nunca entra en pánico y fija un espacio degenerado en cero.

| Constante | Predeterminado | Significado |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | Altura del eje temporal compartido inferior, px lógicos. |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | Ancho de cada eje de precios externo, px lógicos. |
| `DEFAULT_PANE_GAP` | 0.0 | Espacio entre paneles adyacentes, px lógicos. |
| `MIN_PANE_HEIGHT` | 60.0 | Altura mínima de cada panel, px lógicos. |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | Semialtura de la banda de impacto del separador, px lógicos. |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` contiene el id del panel, su tipo semántico, su peso de altura antes de la normalización, sus ejes de precios y los ids de instancias de indicador que muestra (en orden de leyenda).
- `PaneKind` tiene tres variantes: `Main` (velas e indicadores del gráfico principal), `Volume` (subpanel de volumen) e `Indicator(IndicatorId)` (subpanel de indicador vinculado a esa instancia). `PaneId` es un identificador opaco basado en cero. Los diseños iniciales lo asignan en orden; un panel creado en tiempo de ejecución toma el identificador máximo actual más uno (comprobado para desbordamiento), y eliminar un panel nunca renumera los demás.
- `ChartLayout::analysis_default()` construye el diseño de análisis de cuatro paneles con proporciones `[0.52, 0.16, 0.16, 0.16]`: `PaneId(0)` es `Main` vinculado a MA20/MA60, `PaneId(1)` es `Volume` vinculado a VOL, `PaneId(2)` es el panel MACD y `PaneId(3)` es el panel RSI. Cada panel usa un único eje `YAxis::right_linear()`.
- `ChartLayout::single_main()` construye un único panel `Main` con proporción 1.0 y sin indicadores; `ChartConfig::single_pane()` lo usa junto con una lista de indicadores vacía.
- Arrastrar un separador: una pulsación dentro de `DIVIDER_HIT_TOLERANCE` (4.0 px lógicos) del límite entre dos paneles inicia un arrastre que solo ajusta las proporciones de altura de esos dos paneles adyacentes. Cada panel conserva al menos `MIN_PANE_HEIGHT` (60 px lógicos); un par cuya altura combinada es demasiado pequeña se divide por igual.
- La vista expone `layout()`, `solved_layout()` (el diseño resuelto desde el fotograma más reciente, `None` antes del primer dibujo) y `resizing_divider()` (el índice del separador que se está arrastrando).
- Paneles en tiempo de ejecución: `create_indicator_pane(key, PaneInsert, cx)` y `create_registered_indicator_pane(key, PaneInsert, cx)` añaden atómicamente un panel de indicador y su instancia. `PaneInsert::After(PaneId)` inserta después de un panel existente y falla sin cambios cuando el destino es desconocido; `PaneInsert::End` añade al final del diseño completo. Un nuevo panel usa por defecto una proporción de altura de 0.16 y un único eje lineal a la derecha; las proporciones existentes no se tocan, y cualquier fallo de validación no deja panel vacío ni cambios en el conjunto de indicadores, diseño o caché.
- Los identificadores de panel son estables: los diseños iniciales los asignan en orden; un panel creado en tiempo de ejecución toma el identificador máximo actual más uno (comprobado para desbordamiento), y eliminar un panel nunca renumera los demás. `remove_pane(pane, cx)` elimina un panel no principal junto con sus indicadores (el panel principal se rechaza); `remove_indicator` sigue eliminando un panel no principal cuando desaparece su último indicador. Eliminar el panel maximizado, incluida esa eliminación automática, restaura primero el diseño completo.
- `set_pane_height_ratio(pane, ratio, cx)` solo cambia el peso configurado (finito y `> 0`); no resuelve la geometría ni reinicia la interacción. `set_pane_maximized(pane, cx)` / `maximized_pane()` maximizan un panel o restauran el diseño completo con `None`: solo se resuelve un diseño temporal de un panel, mientras que `layout()` conserva la configuración completa. Los paneles ocultos devuelven `None` en `visible_range`, conversión a píxeles, `y_axis_layouts`, `axis_scales` y `price_scale`, y `x_axis` sigue a la parte inferior del panel maximizado.
- Cuando el panel principal está oculto al maximizar otro panel, los Overlays del panel principal, los marcadores de eventos del panel principal, las tarjetas de detalle de marcadores y la línea/globo de último precio no se dibujan ni se prueban para acierto (`overlay_hit_at` y `overlay_handle_rects` devuelven vacío, y una herramienta Overlay activa no puede empezar sobre un panel de indicador); los marcadores cuyo `pane` es el panel maximizado se disponen y se prueban para acierto en el área de trazado de ese panel, y restaurar el panel principal o cancelar la maximización reconstruye esas capas.
- `PanesChanged` se emite cuando el diseño configurado cambia realmente: número u orden de paneles, `id`, `kind` o `height_ratio` de cualquier panel, o panel maximizado; la carga útil transporta el diseño configurado completo incluso en modo maximizado e informa `maximized` por separado, mientras que los cambios solo en `y_axes` o `indicators` se ignoran. `set_pane_height_ratio` lo emite con éxito, al igual que la creación/eliminación de paneles, `set_pane_maximized`, `remove_indicator` cuando elimina un panel, y el final de un arrastre de separador cuando una proporción cambió.
- Un arrastre de separador no emite ningún `PanesChanged` durante el arrastre; al soltar, salir del ratón que termina el arrastre o perder el foco, emite primero `PanesChanged` solo si una proporción cambió realmente y luego exactamente un `PaneDividerDragged` (`divider_index` coincide con `resizing_divider()` e izquierda/derecha son los ids de los paneles adyacentes al inicio del arrastre). Soltar sin movimiento emite solo `PaneDividerDragged`; un final o cancelación programáticos no emiten ningún `PaneDividerDragged` (un cambio de proporción durante el arrastre aún puede aparecer en un `PanesChanged` posterior o inmediato).

`ChartConfig.responsive_price_axis` (predeterminado `false`) cambia el eje de precios a un estilo compacto cuando el ancho del viewport es inferior a 1280 px lógicos, incluido un ancho de eje de 56 px y textos de tick y globo más pequeños; el `layout.y_axis_width` configurado sigue siendo la base de pantalla ancha. Consulte [Configuración y diseño](api-config.md) para los umbrales y tamaños exactos.

## Línea de último precio

`ChartConfig.show_last_price_line` tiene como valor predeterminado `false`. Cuando se activa, el panel principal dibuja una línea discontinua horizontal en el último cierre y muestra una etiqueta del mismo color en el eje de precios derecho.

- La línea sigue el cierre de la última barra y se actualiza mediante `push_tick` y `set_data`; cuando el precio sale del rango visible, tanto la línea como la etiqueta se ocultan en lugar de fijarse a un borde.
- Es una primitiva de visualización dibujada sobre el área de trazado, no un Overlay editable: no está en la lista de Overlays y no se puede seleccionar, arrastrar, cambiar de estilo ni eliminar.
- El borde derecho del globo de la etiqueta queda alineado con el borde derecho del eje de precios y su ancho nunca es menor que el ancho del eje. Cuando el eje es demasiado estrecho, el globo se extiende hacia la izquierda dentro del área de trazado principal; su ancho se estima a partir del texto reservado antes de plegar los ceros finales, de modo que no oscila entre ticks dentro del mismo rango de valores.
- Las etiquetas de tick del eje de precios que intersecan verticalmente el globo no se dibujan, de modo que el globo nunca muestra valores parciales o duplicados.

## Retícula y tooltips

Mover el puntero actualiza la retícula, que se ajusta a la barra más cercana y emite `CrosshairChanged`. Al pasar sobre una barra se muestra el tooltip OHLC, siete líneas por defecto.

- `TooltipFormatter` solo reemplaza el texto y el número de líneas del tooltip; no cambia la retícula, los globos de eje, el panel de impacto, los datos ni el viewport.
- Un formateador puede devolver como máximo `MAX_TOOLTIP_LINES = 32` líneas; las líneas sobrantes se truncan a las 32 primeras. Devolver una lista vacía oculta el tooltip. Si alguna línea conservada está en blanco o contiene caracteres de control (incluidos saltos de línea o tabulaciones), todo el resultado vuelve a las siete líneas integradas.
- Mientras la tarjeta de detalle fijada de un marcador de evento está visible, el tooltip OHLC se suprime; al cerrar la tarjeta se restaura el comportamiento original de `TooltipFormatter`.

## LOD y datos grandes

`LodLevel` elige una estrategia de dibujo a partir de `bar_width` (px lógicos por barra). `decide_lod(bar_width)` asigna el valor a un nivel; NaN, los valores negativos y 0 se asignan a `Column`.

| Nivel | `bar_width` (px lógicos por barra) | Dibujo |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | Quad de cuerpo más línea de mecha por barra. |
| `LodLevel::Thin` | `[1.5, 3.0)` | Cuerpo de un píxel más línea de mecha. |
| `LodLevel::Line` | `[0.6, 1.5)` | Solo línea vertical alto-bajo. |
| `LodLevel::Column` | `< 0.6` (también NaN, negativo o 0) | Agregación por columna de píxeles; una línea vertical por columna. |

- Respaldo de `ChartStyle`: todos los estilos excepto `Area` vuelven al cuerpo fino en `Thin`; todos los estilos vuelven a líneas verticales alto-bajo o a la agregación por columna en `Line` y `Column`.
- `Area` dibuja la polilínea de cierre y el relleno en `Full` y `Thin`, y usa el mismo respaldo denso en `Line` y `Column`, de modo que la alta densidad nunca paga costes de contorno o relleno por barra.
- `Series` mantiene resúmenes de bloques de `64-bar` para las barras cerradas (extremos globales y mínimo/máximo/apertura/cierre por bloque). Junto con la sincronización incremental de indicadores y la agregación exacta por columna, mantienen rápidas las series grandes; consulte [Rendimiento](performance.md) para las cargas fijas y las puertas.

## Ejemplo: estilo inicial, cambio en tiempo de ejecución y consultas

Establezca la forma inicial en `ChartConfig` y luego cámbiela en tiempo de ejecución una vez creada la vista:

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` devuelve el valor actual, `set_chart_style` devuelve `false` cuando el estilo no cambia, y ninguna de las dos llamadas modifica los datos, los indicadores, los Overlays ni el viewport. La geometría de los paneles se puede consultar mediante `layout()` y `solved_layout()`, y los arrastres de separador mediante `resizing_divider()`.

## Límites

- Los colores de las velas están fijados a `Theme::up` y `Theme::down`, y `Area` a `Theme::series_palette[0]`; no hay ajustes independientes de borde, mecha, barra plana ni degradado.
- La línea de último precio es solo de visualización: no es un Overlay, no se puede editar y desaparece cuando el último precio está fuera del rango visible del eje.
- La altura mínima de un panel es de 60 px lógicos; cuando la altura disponible es demasiado pequeña, los paneles degradan a una división uniforme en lugar de entrar en pánico.
- Mientras una tarjeta de detalle de marcador está fijada, el tooltip OHLC se suprime.

## Relacionado

- [Configuración y diseño](api-config.md) — campos de `ChartConfig` incluidos `chart_style`, `show_last_price_line`, `layout` y `single_pane`.
- [Ejes y formato](axes-and-formatting.md) — `YAxis`, modos de escala de precio y formateadores de etiquetas.
- [Temas y apariencia](theming.md) — los tokens de tema que colorean las velas, el relleno de área y la línea de último precio.
- [Rendimiento](performance.md) — los niveles LOD, los resúmenes de bloques `64-bar` y las puertas de regresión.
- [Dibujo y Overlays](overlays.md) — en qué se diferencia la línea de último precio de los Overlays editables.
- [Referencia de la API de View](api-view.md) — la lista completa de métodos para consultas de diseño, estilo y exportación.
