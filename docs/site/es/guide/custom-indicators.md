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

- `OutputDraw::Line` dibuja una polilínea a través de los valores finitos.
- `OutputDraw::Histogram` dibuja barras medidas desde una línea base cero.
- `OutputDraw::Circle` dibuja un punto en la posición de la barra por cada valor finito.

`OutputColor` se resuelve contra el tema activo en la capa de visualización:

| Valor | Semántica de color resuelta |
|---|---|
| `OutputColor::Palette(u8)` | Usa `theme.series_palette[index % 8]`. |
| `OutputColor::Volume` | Usa `theme.volume_up` cuando la barra cierra en o por encima de su apertura; en caso contrario, `theme.volume_down`. |
| `OutputColor::Sign` | Usa `theme.up` cuando el valor es `>= 0`; en caso contrario, `theme.down`. |
| `OutputColor::Midpoint` | Usa `theme.up` cuando el valor está por debajo del `(high + low) / 2` de la barra; en caso contrario, `theme.down`; el punto se omite cuando falta la barra. |
| `OutputColor::Rising` | Usa `theme.up` cuando el valor es mayor que la salida bruta de la barra anterior (ausente o no finito cuenta como infinito negativo); en caso contrario, `theme.down`. |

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

- En caso de éxito, `set_registered_indicator_params` reconstruye el runtime a partir de la serie actual, reinicia el estado incremental, conserva el panel, la vinculación de eje y la visibilidad de salidas, cierra el diálogo de parámetros de esa instancia y solicita un repintado. Unos parámetros inválidos, un id de definición distinto o un indicador desconocido devuelven un error y dejan la instancia anterior intacta.
- Las instancias registradas reutilizan la leyenda integrada, los conmutadores de salida, la entrada del diálogo de parámetros y la vinculación a ejes Y. Al confirmar el diálogo, los valores editados se pasan al registro, que los valida contra los metadatos de `IndicatorParamSpec` (finitud, restricción de entero y rango); si falla, el diálogo permanece abierto y muestra el error mientras la instancia anterior queda sin cambios.
- El registro solo afecta a la vista actual; las demás vistas conservan sus propias definiciones e instancias.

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

## Límites

- Solo parámetros numéricos; no hay tipos de parámetro de cadena, booleano o enumeración.
- Las salidas se limitan a `OutputDraw::Line`, `OutputDraw::Histogram` y `OutputDraw::Circle` con la semántica existente de `OutputColor`. Las primitivas de dibujo personalizadas no son compatibles.
- Los indicadores leen solo la serie actual del gráfico. El cálculo entre símbolos o períodos no está disponible, y el turnover opcional es la única entrada adicional.
- Los indicadores personalizados son solo Rust en tiempo de compilación: sin lenguaje de scripting, DSL ni Python, sin bibliotecas dinámicas, sin recarga en caliente, sin primitivas gráficas personalizadas y sin protocolo de serialización de terceros.
- El registro está aislado por `KLineChartView`. No hay un registro global compartido y las vistas no se sincronizan entre sí.
- Los indicadores personalizados no se persisten. Los diseños de indicadores, los parámetros y la visibilidad permanecen en memoria y es responsabilidad del anfitrión guardarlos.

## Relacionado

- [Indicadores](indicators.md) — los 27 indicadores integrados, leyendas, conmutadores de salida y diálogos de parámetros.
- [Referencia de la API de View](api-view.md) — tablas de métodos agrupadas para la gestión de indicadores y la vinculación a ejes Y.
- [Primeros pasos](getting-started.md) — instalar los crates y ejecutar el ejemplo `custom_indicator`.
