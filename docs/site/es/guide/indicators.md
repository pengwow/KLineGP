---
title: Indicadores
description: Los 27 indicadores integrados con sus parámetros y salidas por defecto, alternancias de la leyenda, diálogos de parámetros y vinculación a los ejes Y.
---

# Indicadores

KLineGP incluye 27 indicadores integrados y una vía de extensión en Rust en tiempo de compilación para indicadores personalizados. Cada indicador es una instancia vinculada a un `PaneId` concreto: lee la serie actual del gráfico, dibuja sus salidas dentro de ese panel y posee su propia entrada de leyenda, sus indicadores de visibilidad por salida y su diálogo de parámetros. Esta página enumera el catálogo integrado con valores por defecto y salidas, y luego cubre la creación, gestión, parametrización y vinculación a ejes Y de las instancias.

## Posicionamiento

- `ChartConfig::default()` usa la disposición de análisis de cuatro paneles y vincula cinco instancias de indicador: MA(20) y MA(60) en el panel de precio principal (`PaneId(0)`), VOL en el panel de volumen, MACD(12, 26, 9) en el panel MACD y RSI(6, 12, 24) en el panel RSI.
- `ChartConfig::single_pane()` empieza con un solo panel y sin indicadores.
- Los indicadores se calculan solo a partir de la serie actual del gráfico. No abarcan otros símbolos ni períodos; al cambiar la serie, cada instancia se reconstruye sobre los nuevos datos.
- Las instancias de indicador son por vista de gráfico. El conjunto integrado es fijo; los indicadores personalizados se registran en Rust por cada `KLineChartView` y se crean mediante las mismas API de la vista.

## Conceptos clave

| Tipo | Rol |
|---|---|
| `IndicatorKind` | Enumeración de los 27 tipos integrados. `IndicatorKind::ALL` los lista todos en el orden de la tabla; `default_params()` devuelve el arreglo de parámetros por defecto; `name()` devuelve el nombre corto de visualización (`MA`, `BOLL`, `MACD`, ...); `param_count()` y `param_labels_for(locale)` describen los parámetros. |
| `IndicatorParams` | Arreglo ordenado de parámetros `f64`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. Se construye con `IndicatorKey::new(kind, params)` (sin validar), `IndicatorKey::default_for(kind)` o los constructores abreviados como `IndicatorKey::ma(20)`, `IndicatorKey::macd(12, 26, 9)`, `IndicatorKey::rsi(&[6, 12, 24])`. `validate()` comprueba cantidad, finitud, restricciones enteras, rangos y relaciones; `display_name()` formatea una etiqueta como `MACD(12,26,9)`. |
| `IndicatorId` | Identificador `u32` (`pub struct IndicatorId(pub u32)`) asignado por la vista/`IndicatorSet`. |
| `IndicatorBinding` | Entrada de vinculación inicial: `{ id, pane, key, y_axis_id }`, consumida al construir la vista. |
| `IndicatorSpec` | Identidad de la instancia: `Builtin(IndicatorKey)` o `Custom(CustomIndicatorKey)`. |
| `IndicatorSet` | El conjunto que mantiene la vista: entradas, visibilidad de salidas y claves de parámetros. Se lee con `view.indicators()` (`len`, `entries`, `entry(id)`, `spec(id)`, `builtin_key(id)`, `is_visible(id, output)`). |
| `Indicator` | Definición del cálculo: `outputs()` (lista de `OutputSpec`), `warmup()`, `create_state()` y un `recompute_all()` por defecto. |
| `IndicatorState` | Máquina de estados incremental: `step(&Bar, &mut [f64])`, `step_with_turnover` opcional y un `snapshot()` de tamaño constante. |
| `OutputSpec` | Una salida: `id: OutputId`, `name`, `draw: OutputDraw`, `color: OutputColor`. |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` construye un indicador integrado independiente a partir de una clave válida (las claves inválidas devuelven `None`). Las API de la vista usan la misma validación internamente, así que una clave inválida nunca crea ni reemplaza una instancia.

## Indicadores integrados

La tabla enumera los 27 tipos en el orden de `IndicatorKind::ALL`. Los parámetros por defecto se muestran en el orden de `IndicatorKind::default_params()` con las etiquetas `param_labels_for` para esa posición; las salidas se listan en el orden de índice de salida.

| Kind | Nombre | Parámetros por defecto | Salidas (primitiva) |
|---|---|---|---|
| `Ma` | MA | `[20]` (Período) | `MA` (Línea) |
| `Ema` | EMA | `[20]` (Período) | `EMA` (Línea) |
| `Vol` | VOL | `[]` | `VOL` (Histograma, color Volume) |
| `Macd` | MACD | `[12, 26, 9]` (Rápido, Lento, Señal) | `DIF` (Línea), `DEA` (Línea), `MACD` (Histograma, color Sign) |
| `Boll` | BOLL | `[20, 2]` (Período, Multiplicador) | `MID`, `UPPER`, `LOWER` (Línea) |
| `Kdj` | KDJ | `[9, 3, 3]` (Período, Suavizado K, Suavizado D) | `K`, `D`, `J` (Línea) |
| `Rsi` | RSI | `[6, 12, 24]` (Período 1, Período 2, Período 3) | `RSI6`, `RSI12`, `RSI24` (Línea, nombres según los parámetros) |
| `Sma` | SMA | `[12, 2]` (Período, Peso) | `SMA` (Línea) |
| `Bbi` | BBI | `[3, 6, 12, 24]` (Período 1, Período 2, Período 3, Período 4) | `BBI` (Línea) |
| `Bias` | BIAS | `[6, 12, 24]` (Período 1, Período 2, Período 3) | `BIAS6`, `BIAS12`, `BIAS24` (Línea, nombres según los parámetros) |
| `Brar` | BRAR | `[26]` (Período) | `BR`, `AR` (Línea) |
| `Cci` | CCI | `[20]` (Período) | `CCI` (Línea) |
| `Dmi` | DMI | `[14, 6]` (Período, Período ADX) | `PDI`, `MDI`, `ADX`, `ADXR` (Línea) |
| `Cr` | CR | `[26, 10, 20, 40, 60]` (Período, Período MA1, Período MA2, Período MA3, Período MA4) | `CR`, `MA1`, `MA2`, `MA3`, `MA4` (Línea) |
| `Psy` | PSY | `[12, 6]` (Período, Período MA) | `PSY`, `MAPSY` (Línea) |
| `Dma` | DMA | `[10, 50, 10]` (Período 1, Período 2, Período MA) | `DMA`, `AMA` (Línea) |
| `Trix` | TRIX | `[12, 9]` (Período, Período MA) | `TRIX`, `MATRIX` (Línea) |
| `Obv` | OBV | `[30]` (Período MA) | `OBV`, `MAOBV` (Línea) |
| `Vr` | VR | `[26, 6]` (Período, Período MA) | `VR`, `MAVR` (Línea) |
| `Wr` | WR | `[6, 10, 14]` (Período 1, Período 2, Período 3) | `WR1`, `WR2`, `WR3` (Línea) |
| `Mtm` | MTM | `[12, 6]` (Período, Período MA) | `MTM`, `MAMTM` (Línea) |
| `Sar` | SAR | `[2, 2, 20]` (Factor de inicio, Paso de aceleración, Factor máximo) | `SAR` (Círculo, color Midpoint) |
| `Ao` | AO | `[5, 34]` (Período corto, Período largo) | `AO` (Histograma, color Rising) |
| `Roc` | ROC | `[12, 6]` (Período, Período MA) | `ROC`, `MAROC` (Línea) |
| `Pvt` | PVT | `[]` | `PVT` (Línea) |
| `Emv` | EMV | `[14, 9]` (Período, Período MA) | `EMV`, `MAEMV` (Línea) |
| `Avp` | AVP | `[]` | `AVP` (Línea) |

Reglas de parámetros impuestas por `IndicatorKey::validate`:

- `Ma`, `Ema`: el período es un entero en `1..=1000`. `Vol`: sin parámetros. `Pvt`, `Avp`: sin parámetros.
- `Macd`: los tres parámetros son enteros en `1..=1000` y `fast < slow`.
- `Boll`: el período es un entero en `2..=1000` y el multiplicador es un decimal finito en `0.1..=10.0`.
- `Kdj`, `Rsi`: tres enteros, cada uno en `1..=1000`.
- `Sma`: el período y el peso son enteros en `1..=1000`, y el peso no debe superar el período.
- `Ao`: los períodos corto y largo son enteros en `1..=1000`, y el corto debe ser menor que el largo.
- `Sar`: tres decimales finitos en `0.01..=100.0`, y el factor de inicio no debe superar el factor máximo.
- Todos los demás parámetros de tipo período (`Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Roc`, `Emv`) son enteros en `1..=1000`.

Las primitivas de dibujo de salida son `OutputDraw::Line` (polilínea), `OutputDraw::Histogram` (barras desde una línea base cero) y `OutputDraw::Circle` (un punto por valor finito en la posición de la barra). Los colores los resuelve la capa de visualización contra el tema activo:

- `OutputColor::Palette(i)` usa `theme.series_palette[i % 8]`.
- `OutputColor::Volume` usa `theme.volume_up` cuando la barra cierra en o por encima de su apertura; si no, `theme.volume_down`.
- `OutputColor::Sign` usa `theme.up` cuando el valor es `>= 0`; si no, `theme.down`.
- `OutputColor::Midpoint` usa `theme.up` cuando el valor está por debajo del `(high + low) / 2` de la barra; si no, `theme.down`; el punto se omite cuando falta la barra.
- `OutputColor::Rising` usa `theme.up` cuando el valor es mayor que la salida bruta de la barra anterior (un valor anterior ausente o no finito cuenta como menos infinito); si no, `theme.down`; por tanto, la primera barra se colorea como ascendente.

## Añadir y gestionar instancias en la vista

| Método | Comportamiento |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | Crea una instancia en el eje principal del panel. Falla (devuelve `None`) para una clave inválida o un panel desconocido, sin modificar el estado. |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | Igual, pero vinculada a un eje Y concreto; un identificador de eje desconocido se normaliza al eje principal. |
| `remove_indicator(id, cx) -> bool` | Elimina la instancia y su vinculación de leyenda/rango automático. Si un panel no principal se queda sin indicadores, también se elimina ese panel (el panel principal siempre se conserva). |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | Valida la clave integrada como `create_indicator` y luego crea atómicamente un nuevo panel de indicador y su instancia. `PaneInsert::After(pane)` inserta después de un panel existente (un destino desconocido falla), `PaneInsert::End` añade al final del diseño. El nuevo panel usa por defecto proporción de altura 0.16 y un eje lineal a la derecha; el indicador se sincroniza de inmediato con la serie actual y pertenece a ese nuevo panel; los fallos no cambian nada. |
| `remove_pane(pane, cx) -> bool` | Elimina un panel no principal junto con sus indicadores; `false` para el panel principal o un identificador desconocido. Los identificadores restantes no se renumeran y se conserva la regla de eliminación automática de `remove_indicator` (un panel no principal sin indicadores también se elimina). |
| `indicators() -> &IndicatorSet` | Lee las entradas actuales, las claves de parámetros, las salidas y la visibilidad por salida. |
| `toggle_indicator_output(id, output_index, cx) -> bool` | Invierte la visibilidad de una salida; idéntico a hacer clic en esa salida en la leyenda. |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

Las instancias nuevas se sincronizan inmediatamente con la serie actual y todas las salidas empiezan visibles. `create_indicator` / `create_indicator_on_axis` no cambian la selección, la herramienta de dibujo activa ni la ventana de visualización.

## Leyenda, salidas y parámetros

- **Leyenda:** cada panel muestra el nombre corto del indicador (`MA(20)`, `MACD(12,26,9)`, `VOL`, ...) junto con sus salidas. Hacer clic en una entrada de salida alterna esa salida, lo que equivale a llamar a `toggle_indicator_output`; las salidas ocultas se omiten al dibujar y al escalar automáticamente el eje del panel. Cuando la cruz se sitúa sobre el gráfico, cada salida visible añade su valor en la barra bajo el cursor (por ejemplo, `MA(20): 1203.45`, `DIF: 0.153`); los valores siguen a la barra y, al salir el puntero, la leyenda vuelve a mostrar solo las etiquetas. Las barras en periodo de calentamiento, ausentes o fuera de rango no muestran valor.
- **Diálogo de parámetros:** `open_param_dialog(id, cx)` abre el diálogo para una instancia integrada o personalizada registrada (devuelve `false` para un identificador desconocido o un indicador sin parámetros como `Vol`). `confirm_param_dialog(cx)` valida y aplica los valores editados (los valores inválidos dejan el diálogo abierto y muestran el error); `cancel_param_dialog(cx)` lo cierra sin cambios; `param_dialog()` devuelve el estado actual del diálogo, o `None`.
- **Actualización de parámetros fuera del diálogo:** `set_indicator_key(id, key, cx)` reemplaza la clave de parámetros fuera del diálogo. Valida la nueva clave, reconstruye el motor de ejecución, se sincroniza con la serie actual, conserva la visibilidad existente de las salidas (las salidas nuevas son visibles por defecto) y cierra el diálogo de esa instancia si está abierto. Una clave inválida o un identificador desconocido devuelven `false` y dejan intacta la instancia anterior.

## Vinculación al eje Y

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` vincula una instancia a un eje Y de su panel. `None` significa el eje principal del panel (el primer eje configurado, lineal a la derecha por defecto); un identificador de eje desconocido se normaliza a `None`. La vinculación solo invalida la caché de escena y solicita un redibujo: no recalcula los datos del indicador. La disposición multi-eje y la configuración de ejes personalizados se describen con las API de ejes en la [Referencia de la API de View](api-view.md).

## Indicadores personalizados

Los indicadores personalizados son código Rust normal compilado en el crate del anfitrión y registrado por vista. No intervienen scripts, bibliotecas dinámicas ni recarga en caliente.

- `IndicatorDefinition` suministra un `id()` estable (ASCII no vacío de hasta 128 bytes; se permiten `.`, `_`, `-`, `:`), un `name()` de visualización, `parameters() -> &'static [IndicatorParamSpec]` y `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`.
- `IndicatorParamSpec::integer(label, default, min, max)` y `IndicatorParamSpec::decimal(label, default, min, max)` describen parámetros numéricos (rango inclusivo, metadatos finitos, valor por defecto dentro del rango).
- `Indicator` proporciona `outputs()` (`OutputSpec` con `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band` y semántica `OutputColor`), `warmup()` y `create_state()` (`IndicatorState` con actualización incremental `next(&IndicatorInput)` y `compute_batch` paralelo opcional).
- `IndicatorRegistry` mantiene las definiciones registradas en una `KLineChartView`. `register_indicator(Arc<dyn IndicatorDefinition>)` valida los metadatos, construye el prototipo con los parámetros por defecto y valida sus salidas antes de almacenar nada; se rechazan duplicados y definiciones inválidas.
- Tras registrar, crea instancias con `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` o `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)`; ambos devuelven `Result<IndicatorId, IndicatorBuildError>` y no dejan ninguna instancia parcial si fallan. Las instancias registradas reutilizan las alternancias de salida de la leyenda, los diálogos de parámetros y la vinculación a ejes Y exactamente igual que las integradas. `set_registered_indicator_params(id, key, cx)` actualiza los parámetros de una instancia personalizada existente (solo la misma definición; otra definición, parámetros inválidos o identificadores desconocidos devuelven un error y conservan la instancia anterior).
- `indicator_registry()` devuelve el registro de la vista actual. El registro solo afecta a esa vista y no modifica los indicadores existentes, la disposición ni la escena.
- Además del `IndicatorRegistry` de cada vista, un `IndicatorCatalog` de solo lectura creado con `IndicatorCatalogBuilder` puede compartirse entre vistas con `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` (manda el registro local). `Step` añade líneas escalonadas y `Band { other }` relleno entre dos límites; `set_indicator_output_style` sobrescribe color/ancho por salida, y `view.indicator_snapshots()` captura especificaciones serializables, vínculos de eje, visibilidad y estilos (solo captura, aún sin API de restauración). Véase [Indicadores personalizados](custom-indicators.md).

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

El ejemplo completo compilable (definición, estado, registro y configuración de ventana) está en [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

## Límites

- Solo parámetros numéricos; no hay parámetros de cadena, booleanos ni enumerados.
- El dibujo de salidas usa las primitivas de `OutputSpec` (Line, Step, Histogram, Circle, Band); `Band` rellena entre dos límites `Line`/`Step` y no hay callbacks de dibujo arbitrarios.
- Los indicadores leen solo la serie actual del gráfico: sin cálculo entre símbolos o períodos y sin fuentes de datos adicionales más allá de la columna opcional de importe.
- Los indicadores personalizados son solo Rust en tiempo de compilación: sin scripts, DSL ni Python, sin bibliotecas dinámicas, sin recarga en caliente, sin primitivas personalizadas y sin protocolo de serialización de terceros.
- El conjunto integrado está fijado en 27 tipos; los tipos personalizados se direccionan mediante `CustomIndicatorKey` y no se añaden a `IndicatorKind`.
- La visibilidad de indicadores y salidas vive en memoria. `view.indicator_snapshots()` la captura para que el anfitrión la guarde (en esta versión solo captura; la persistencia del espacio de trabajo se aplaza a una versión posterior).

## Relacionado

- [Primeros pasos](getting-started.md) — instalar el crate y abrir la primera ventana.
- [Capacidades](capabilities.md) — la superficie pública completa y los límites conocidos.
- [Dibujo y Overlays](overlays.md) — la capa de dibujo que comparte los paneles y el modelo de estilo.
- [Referencia de la API de View](api-view.md) — tablas de métodos agrupadas para la gestión de indicadores y los ejes Y.
