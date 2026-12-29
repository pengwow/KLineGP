---
title: Indicadores personalizados
description: Implementar, registrar, crear y reconfigurar indicadores personalizados de Rust en tiempo de compilación en un KLineChartView.
---

# Indicadores personalizados

Los indicadores personalizados amplían el conjunto fijo de indicadores integrados con código Rust normal compilado dentro del crate del anfitrión. Una definición implementa `IndicatorDefinition`, proporciona metadatos de parámetros numéricos y construye un `Indicator` incremental. El anfitrión registra la definición en un `KLineChartView` concreto, crea instancias a partir de ella y después puede reemplazar los parámetros de una instancia sin reconstruir la vista.

Esta página describe el contrato de extensión, recorre el ejemplo `HighLowChannelDef` y enumera las API de la vista y sus límites. El comportamiento de los indicadores integrados se trata en [Indicadores](indicators.md).

## Posicionamiento

- Los indicadores personalizados se compilan en el propio crate Rust del anfitrión en tiempo de compilación. No hay scripts, bibliotecas dinámicas, recarga en caliente ni protocolo de registro en tiempo de ejecución.
- El registro pertenece a una sola instancia `KLineChartView`, no a una tabla global. Registrar una definición en un gráfico no la hace visible para otra vista.
- La primera versión admite solo parámetros numéricos y reutiliza las primitivas de salida existentes (línea, histograma y círculo) junto con la semántica de color del tema existente.
- Las instancias registradas se comportan como las integradas: se unen a la leyenda del panel, participan en el cálculo automático de rangos de los ejes, abren el diálogo de parámetros compartido y se vinculan a los ejes Y mediante los mismos métodos de la vista.

## Interfaces

### IndicatorDefinition

`IndicatorDefinition` es la descripción en tiempo de compilación de un indicador personalizado. Su `id` es la identidad estable guardada en `IndicatorSpec`; su `name` es el nombre de visualización base que se muestra en la leyenda y el diálogo de parámetros, sin el sufijo automático de parámetros.

| Método | Contrato |
|---|---|
| `id(&self) -> &str` | Id estable de la definición. Debe ser un identificador ASCII no vacío de como máximo 128 bytes; se permiten `.`, `_`, `-` y `:`, por ejemplo `example.high-low-channel`. |
| `name(&self) -> &str` | Nombre de visualización base no vacío. El registro añade los valores de los parámetros (`NAME(p1,p2)`), por lo que el nombre no debe incluirlos. |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | Metadatos de parámetros numéricos en el orden de las instancias. La implementación predeterminada devuelve un slice vacío. |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | Construye una instancia de cálculo a partir de parámetros ya validados. Devuelve `IndicatorBuildError::Invalid` cuando la fábrica rechaza los valores. |

### Indicator

`Indicator` describe las salidas y crea la máquina de estados incremental que las calcula. El trait es `Send + Sync` y lo comparten los indicadores integrados y los personalizados.

| Método | Contrato |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | Al menos una salida. Los valores `OutputId` deben empezar en 0 y ser consecutivos; los nombres de salida deben ser no vacíos y únicos. |
| `warmup(&self) -> usize` | Las primeras `warmup` barras (`0..warmup`) informan valores ausentes para cada salida. |
| `create_state(&self) -> Box<dyn IndicatorState>` | Crea un estado incremental que comienza vacío y avanza una barra cada vez. |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | Resultado de referencia completo en orden de salidas. La implementación predeterminada reproduce el mismo `step_with_turnover` incremental y el `snapshot` de la barra en formación desde un estado nuevo; sobrescríbala solo si desea una referencia matemática independiente con la que contrastar. |

### IndicatorState

`IndicatorState` es la unidad de cálculo incremental. La vista lo avanza una vez por barra y usa una instantánea para recalcular la barra en formación sin modificar el estado confirmado.

| Método | Contrato |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | Avanza una barra. `out.len()` equivale al número de salidas; escriba `f64::NAN` para un valor ausente. |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | Avanza una barra con el valor opcional conocido de turnover de esa barra. La implementación predeterminada delega en `step`, por lo que los indicadores independientes del turnover no necesitan sobrescribirla. |
| `snapshot(&self) -> Box<dyn IndicatorState>` | Copia de tamaño constante del estado usada para recalcular una barra en formación. No debe copiar los arreglos de salida históricos. |

### Salidas y colores

`OutputSpec` es una declaración de salida: `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. `OutputId` es el índice basado en cero en `outputs()`.

- `OutputDraw::Line` traza una polilínea de valores finitos; `OutputDraw::Step` traza una polilínea escalonada (primero horizontal y luego vertical) con cortes en NaN y la misma resolución de color que `Line`, admitiendo sobrescrituras de ancho y color de `IndicatorOutputStyle`.
- `OutputDraw::Histogram` dibuja barras medidas desde la línea base cero.
- `OutputDraw::Circle` dibuja un punto en la posición de la barra para cada valor finito.
- `OutputDraw::Band { other: OutputId }` solo necesita 2 canales de salida. Si es visible siempre dibuja su propio límite como `Line` (con su propia sobrescritura de estilo) y, si `other` es válido y también visible y el zoom no es denso (`bar_width >= INDICATOR_BAND_DENSE_BAR_WIDTH`, es decir `1.0`), dibuja además el polígono cerrado de relleno entre ambos límites: el color de relleno es su color resuelto con `INDICATOR_BAND_FILL_ALPHA` y trazo transparente (`a = 0`, `<polygon>` en SVG con `fill-opacity` y `stroke-opacity="0"`), evitando líneas verticales de cierre o tapar la línea de `other`. Si `other` también es `Step`, el borde inverso sigue exactamente las esquinas de los escalones; si `other` está oculto, solo dibuja su propia línea `Line`.
- `Band` se valida al registrar y al construir en tiempo de ejecución: `other` debe estar en rango, no ser autorreferencia (distinto del propio `OutputId` del Band) y apuntar a un `draw` `Line` o `Step` (no Histogram, Circle ni Band anidado); si no, el registro falla con `IndicatorDefinitionError` y la construcción con `IndicatorBuildError`. Los builders de escena exportan `build_indicator_step` / `_with_blocks` y `build_indicator_band` / `_with_blocks` (`style: IndicatorOutputStyle` antes de `theme`; el `_with_blocks` de band solo recibe `self_blocks: &OutputBlocks`, sin `other_blocks`), además de las variantes `_with_style` / `_with_blocks_and_style` de Line/Histogram/Circle.

`OutputColor` se resuelve contra el tema activo en la capa de visualización:

| Valor | Semántica de color resuelta |
|---|---|
| `OutputColor::Palette(u8)` | Usa `theme.series_palette[index % 8]`. |
| `OutputColor::Volume` | Usa `theme.volume_up` cuando la barra cierra en o por encima de su apertura; en caso contrario, `theme.volume_down`. |
| `OutputColor::Sign` | Usa `theme.up` cuando el valor es `>= 0`; en caso contrario, `theme.down`. |
| `OutputColor::Midpoint` | Usa `theme.up` cuando el valor está por debajo del `(high + low) / 2` de la barra; en caso contrario, `theme.down`; el punto se omite cuando falta la barra. |
| `OutputColor::Rising` | Usa `theme.up` cuando el valor es mayor que la salida bruta de la barra anterior (ausente o no finito cuenta como infinito negativo); en caso contrario, `theme.down`. |

#### Sobrescritura de estilo por salida

- `IndicatorOutputStyle { pub color: Option<Color>, pub line_width: Option<f64> }` tiene `Default` todo `None` (`is_default()`); `validate()` admite `line_width` solo como `None` o valor finito en `0.5..=8.0` (`MIN_INDICATOR_LINE_WIDTH` = `0.5`, `MAX_INDICATOR_LINE_WIDTH` = `8.0`).
- `color` se aplica a `Line`, `Step`, `Histogram`, `Circle` y `Band` (color base de relleno y línea de límite propia); con `None` se mantiene la semántica original de `OutputColor` (colores por barra de `Sign`/`Volume`, reglas de salto de `Histogram`/`Circle`). `line_width` solo aplica a `Line`/`Step` (incluida la línea de límite propia de Band) y lo ignoran `Histogram`, `Circle` y el polígono de relleno.
- API de View: `set_indicator_output_style(id, output, style, cx) -> bool` devuelve `false` sin notify por ancho inválido, id/salida desconocidos o valor igual, y al tener éxito devuelve `true`, limpia la caché de escena y notifica (sin `ChartEvent` extra). `clear_indicator_output_style(id, output, cx) -> bool` equivale a pasar `default()` y devuelve `false` si no había sobrescritura. `indicator_output_style(id, output) -> Option<IndicatorOutputStyle>` devuelve `None` si el indicador o la salida no existen y `Some(default)` sin sobrescritura. La leyenda de salidas visibles usa el color sobrescrito (las ocultas siguen con `theme.axis_text`). Al reemplazar el runtime con `set_key`/`replace_runtime`, las sobrescrituras se conservan si el número de salidas no cambia y se restablecen si cambia.

### Parámetros

`IndicatorParamSpec` describe un parámetro numérico. Su tabla de campos es compartida por el diálogo de parámetros y la validación:

| Campo | Tipo | Significado |
|---|---|---|
| `label` | `&'static str` | Etiqueta del campo en el diálogo de parámetros. No debe estar en blanco. |
| `default` | `f64` | Valor usado para las instancias nuevas y al registrar el prototipo de definición. |
| `min` | `f64` | Límite inferior inclusivo. |
| `max` | `f64` | Límite superior inclusivo. |
| `integer` | `bool` | Si los valores y los metadatos deben ser enteros. |

Cree una especificación con `IndicatorParamSpec::new(label, default, min, max, integer)`, `IndicatorParamSpec::integer(label, default, min, max)` o `IndicatorParamSpec::decimal(label, default, min, max)`.

- El registro valida los metadatos: la etiqueta no está en blanco, todos los límites y el valor predeterminado son finitos, `min <= max`, el valor predeterminado está dentro del rango inclusivo y los parámetros enteros llevan metadatos enteros.
- Al crear o actualizar una instancia se valida cada valor: debe ser finito, entero cuando sea necesario y estar dentro del rango inclusivo.

### Identidad, registro y errores

| Tipo | Rol |
|---|---|
| `CustomIndicatorKey` | Clave de instancia `{ definition: IndicatorDefId, params: IndicatorParams }`, construida con `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorSpec` | Identidad de instancia: `Builtin(IndicatorKey)` o `Custom(CustomIndicatorKey)`. |
| `IndicatorDefId` | Id de definición validado; `is_valid()` comprueba las reglas de identificador ASCII. |
| `IndicatorRegistry` | Tabla de definiciones por vista con `new`, `len`, `is_empty`, `definition`, `register` y `build`. Los integrados no se enumeran. |
| `IndicatorDefinitionError` | Fallo de registro: metadatos `Invalid` o id de definición `Duplicate`. No se guarda nada cuando el registro falla. |
| `IndicatorBuildError` | Fallo de creación o reconfiguración de instancia: `UnknownDefinition` o parámetros `Invalid`. |

## Implementar una definición

El ejemplo compilable de [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) construye un canal móvil de máximos y mínimos. Su forma es la plantilla recomendada para cualquier indicador personalizado:

- La estructura de definición `HighLowChannelDef` devuelve el id `example.high-low-channel` y el nombre de visualización `CHANNEL`.
- Declara un parámetro entero, `Window`, con valor predeterminado `20` y rango inclusivo `2..=240`.
- El ejemplo del repositorio usa la etiqueta localizada `"窗口"`; el bloque de código siguiente usa `"Window"` para que el código sea idéntico entre idiomas. La etiqueta es un `&'static str` en tiempo de compilación y se muestra tal cual.
- El cálculo `HighLowChannel` declara tres salidas: `UPPER` (`Line`, `Palette(0)`), `LOWER` (`Line`, `Palette(1)`) y `MID` (`Circle`, `Palette(2)`).
- `warmup()` devuelve `period - 1`, por lo que las primeras `period - 1` barras informan valores ausentes mientras se llena la ventana.
- El estado mantiene un `VecDeque` de pares `(high, low)` limitado a la longitud de la ventana y escribe `UPPER`, `LOWER` y su punto medio cuando la ventana está llena.
- `snapshot()` clona el estado de tamaño constante (la ventana junto con su longitud), y `recompute_all` se deja en la implementación predeterminada.

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## Registrar, crear y actualizar

| Método de la vista | Comportamiento |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | Registra la definición en el registro de esta vista. Un id duplicado, metadatos inválidos, parámetros predeterminados rechazados o una construcción predeterminada fallida devuelven `IndicatorDefinitionError` y no escriben nada. El registro solo hace que la definición esté disponible para una creación posterior; no toca los indicadores existentes, el diseño ni la escena. |
| `create_registered_indicator(pane, key, cx)` | Crea una instancia en el eje principal del panel y devuelve `Result<IndicatorId, IndicatorBuildError>`. Una definición desconocida, parámetros inválidos, un panel desconocido o ids agotados devuelven un error sin dejar una instancia parcial. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | Igual que arriba, pero vinculada a un eje Y concreto (`Some` vincula a ese eje; `None` o un id de eje desconocido se normaliza al eje principal, como en la creación de indicadores integrados). |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | Crea atómicamente un nuevo panel de indicador y su instancia registrada y devuelve `Result<(PaneId, IndicatorId), IndicatorBuildError>`. Una definición desconocida o parámetros inválidos conservan su `IndicatorBuildError` original (`UnknownDefinition` o `Invalid`); un destino `PaneInsert::After` desconocido o ids de panel/indicador agotados devuelven `Invalid`. Los fallos no dejan panel ni instancia parcial, y en caso de éxito el indicador se sincroniza de inmediato con la serie actual. |
| `set_registered_indicator_params(id, key, cx)` | Reemplaza los parámetros de una instancia personalizada existente y devuelve `Result<bool, IndicatorBuildError>`. Solo se acepta la misma definición; unos parámetros idénticos devuelven `Ok(false)`. |
| `indicator_registry()` | Devuelve una referencia al `IndicatorRegistry` de la vista, de modo que el anfitrión puede inspeccionar `len`, `is_empty` y las definiciones registradas. |
| `set_indicator_catalog(catalog: Option<Arc<IndicatorCatalog>>)` | Monta un `IndicatorCatalog` de solo lectura compartido entre vistas; devuelve `bool`. |

- En caso de éxito, `set_registered_indicator_params` reconstruye el runtime a partir de la serie actual, reinicia el estado incremental, conserva el panel, la vinculación de eje y la visibilidad de salidas, cierra el diálogo de parámetros de esa instancia y solicita un repintado. Unos parámetros inválidos, un id de definición distinto o un indicador desconocido devuelven un error y dejan la instancia anterior intacta.
- Las instancias registradas reutilizan la leyenda integrada, los conmutadores de salida, la entrada del diálogo de parámetros y la vinculación a ejes Y. Al confirmar el diálogo, los valores editados se pasan al registro, que los valida contra los metadatos de `IndicatorParamSpec` (finitud, restricción de entero y rango); si falla, el diálogo permanece abierto y muestra el error mientras la instancia anterior queda sin cambios.
- El registro solo afecta a la vista actual; las demás vistas conservan sus propias definiciones e instancias.

### Catálogo compartido de solo lectura

- `IndicatorCatalog` es un directorio de definiciones de solo lectura compartido entre vistas. Se crea con `IndicatorCatalog::builder()` o `IndicatorCatalogBuilder::new()`; `builder.register(definition: Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` toma `&mut self` y devuelve `Result` (no encadenable como `Self`). Luego `builder.build() -> IndicatorCatalog`. Consulte con `catalog.get(&id)`, `catalog.len()`, `catalog.is_empty()`, `catalog.ids()` o construya una instancia con `catalog.build(&CustomIndicatorKey)`.
- `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>)) -> bool` lo monta, `view.set_indicator_catalog(None)` lo desmonta y `view.indicator_catalog() -> Option<&Arc<IndicatorCatalog>>` lo toma prestado. `set_indicator_catalog` devuelve `true` solo si el puntero `Arc` cambia respecto al anterior; no reconstruye ni modifica instancias existentes, no limpia la caché de escena ni llama a `notify()`.
- Prioridad: `IndicatorRegistry` local de `view.register_indicator(...)` > `IndicatorCatalog`. Si el registro local tiene el id pero rechaza sus parámetros, devuelve directamente el error local sin recurrir al catálogo. El catálogo afecta a las siguientes creaciones (`create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)`, `create_registered_indicator_pane(key, insert, cx)`), cambios de parámetros (`set_registered_indicator_params`) y metadatos del diálogo (primero local, luego catálogo). Las instancias del catálogo también admiten edición en el diálogo.

```rust
use std::sync::Arc;
use klinegp_core::{
    Color, CustomIndicatorKey, IndicatorCatalog, IndicatorOutputStyle, PaneId,
};

let mut builder = IndicatorCatalog::builder(); // or IndicatorCatalogBuilder::new()
builder.register(Arc::new(HighLowChannelDef))?; // &mut self, not chainable
let catalog = Arc::new(builder.build());
view.set_indicator_catalog(Some(catalog)); // true only if the Arc pointer changed

let id = view.create_registered_indicator(
    PaneId(0), CustomIndicatorKey::new("example.high-low-channel", [20.0]), cx,
)?;
view.set_indicator_output_style(
    id, 0,
    IndicatorOutputStyle {
        color: Some(Color { r: 51, g: 102, b: 204, a: 255 }),
        line_width: Some(2.0),
    },
    cx,
);
let snapshots = view.indicator_snapshots(); // capture only; no notify or cache clear
```

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

### Instantáneas de indicadores (solo captura)

`view.indicator_snapshots() -> Vec<IndicatorSnapshot>` (también `IndicatorSet::snapshots()`) devuelve una captura de solo lectura en orden de incorporación de indicadores, sin efectos en `notify`, revisión ni caché. `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` incluye:

- `IndicatorSnapshotSpec` (`#[serde(tag = "type", rename_all = "snake_case")]`): `Builtin { kind: IndicatorKind, params: Vec<f64> }` (`kind` es uno de los 27 nombres snake_case en minúsculas como `"ma"` o `"macd"`) o `Custom { definition: IndicatorDefId, params: Vec<f64> }` (`IndicatorDefId` es una cadena transparente como `"acme.xxx"`).
- `IndicatorOutputSnapshot { visible: bool, style: Option<IndicatorOutputStyle> }`: `visible` vale `true` por defecto al deserializar, y `style` se omite en JSON cuando es el valor por defecto.
- Auxiliares: `IndicatorSnapshotSpec::to_indicator_spec()` (`From<&IndicatorSpec>` para el sentido inverso) y `builtin_key()`. `to_indicator_spec()` no valida rangos de parámetros; eso se comprueba al reconstruir el indicador.

Límite: esta versión solo ofrece **captura de instantáneas**, sin API de restauración por lotes ni de aplicación a la View; la persistencia del espacio de trabajo con `workspace_store` queda aplazada a una versión posterior (0.5). `params` deben ser finitos (`NaN`/`inf` se vuelven `null` en JSON y fallan al deserializar). Para que el anfitrión reconstruya después un indicador personalizado desde la instantánea, primero debe registrar el mismo `definition` o montar un catálogo que lo incluya. Ejemplo de fragmento:

```json
{
  "spec": { "type": "builtin", "kind": "ma", "params": [10.0] },
  "pane": 0,
  "y_axis_id": null,
  "outputs": [{ "visible": true }]
}
```

## Límites

- Solo parámetros numéricos; no hay tipos de parámetro de cadena, booleano o enumeración.
- Las salidas usan `OutputDraw::Line`, `Step`, `Histogram`, `Circle` o `Band` (dos líneas de borde y relleno entre ellas); Band sigue compuesto de líneas/polígonos, no primitivas de dibujo arbitrarias ni callbacks de lienzo.
- Los indicadores leen solo la serie actual del gráfico. El cálculo entre símbolos o períodos no está disponible, y el turnover opcional es la única entrada adicional.
- Los indicadores personalizados son solo Rust en tiempo de compilación: sin lenguaje de scripting, DSL ni Python, sin bibliotecas dinámicas, sin recarga en caliente, sin primitivas gráficas personalizadas y sin protocolo de serialización de terceros.
- El `IndicatorRegistry` local está aislado por `KLineChartView` y `register_indicator` no afecta a otras vistas. Un `IndicatorCatalog` de solo lectura puede compartirse explícitamente con `Arc`, pero no hay registro global mutable implícito.
- La persistencia sigue a cargo del anfitrión: `indicator_snapshots()` captura en memoria especificaciones, ids de eje, visibilidad y estilos de salida, pero restaurarlos en las vistas corresponde al anfitrión en esta versión.

## Relacionado

- [Indicadores](indicators.md) — los 27 indicadores integrados, leyendas, conmutadores de salida y diálogos de parámetros.
- [Referencia de la API de View](api-view.md) — tablas de métodos agrupadas para la gestión de indicadores y la vinculación a ejes Y.
- [Primeros pasos](getting-started.md) — instalar los crates y ejecutar el ejemplo `custom_indicator`.
