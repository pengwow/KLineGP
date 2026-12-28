---
title: Interacción y atajos
description: Interacción con puntero, rueda y teclado, vinculaciones de atajos predeterminadas, navegación por teclado de diálogos y barras de herramientas, y prioridad de interacción.
---

# Interacción y atajos

Esta página describe cómo responde el gráfico una vez que tiene el foco: entrada de ratón, rueda y teclado, las vinculaciones de atajos predeterminadas, cómo los diálogos, menús y marcadores de eventos toman prioridad, y qué debe proporcionar el anfitrión. El anfitrión posee la ventana, el foco y la captura del puntero; KLineGP no registra atajos globales y solo maneja la entrada dentro de los límites del gráfico enfocado.

## Puntero y rueda

- El botón izquierdo se usa para seleccionar, colocar y arrastrar. En el panel principal, el desplazamiento solo comienza después de que el puntero se mueve más de `DRAG_START_THRESHOLD_PX = 3.0` px lógicos, de modo que un clic no se convierte en arrastre por accidente.
- El zoom con rueda usa `WHEEL_ZOOM_SENSITIVITY = 0.002`; el factor de zoom es exponencial respecto al delta de la rueda.
- El movimiento del puntero actualiza la retícula, que se ajusta a una barra y emite `CrosshairChanged`.
- Hacer clic en una entrada de la leyenda alterna la visibilidad de esa salida de indicador; la entrada de parámetros de la leyenda abre el diálogo de parámetros.
- Un separador de panel se puede arrastrar cuando la pulsación cae dentro de la tolerancia de impacto del separador; `resizing_divider()` informa del arrastre activo de un separador.
- La colocación, selección, arrastre del objeto completo, edición de manejadores de anclaje y comportamiento de bloqueo/ocultación de Overlays se cubren en [Dibujo y Overlays](overlays.md); el hover y el fijado por clic de marcadores, en [Marcadores de eventos](markers.md).
- Hacer clic fuera del menú agrupado expandido lo pliega; el panel de estilo, el diálogo de parámetros y el menú agrupado expandido tienen prioridad sobre los clics en el gráfico.
- `CandleBarClicked` se emite para un clic izquierdo que golpea una vela del panel principal: el panel de precio principal debe estar visible, la pulsación y la liberación deben golpear el mismo hueco de vela principal y el mismo panel, y el puntero no debe moverse más de `DRAG_START_THRESHOLD_PX` (3 px lógicos); desactivar el zoom o el desplazamiento no suprime la notificación de clic. Las zonas vacías, los ejes, la leyenda, una herramienta/sesión de Overlay activa, las burbujas de marcador, la barra de herramientas de Overlay, el diálogo de parámetros, los popups del menú agrupado/panel de estilo, el banner de reintento, un separador, un marcador activo y un panel principal oculto no lo emiten.
- El zoom con rueda y el desplazamiento por arrastre izquierdo emiten `ViewportAction` después de los eventos de estado (después de `VisibleRangeChanged`) cuando cambian realmente el viewport. El zoom con rueda es `Zoom` en el panel visible golpeado por el puntero; el arrastre izquierdo es `Scroll` en el panel donde se pulsó el botón (si falta, recurre al panel golpeado). El teclado `Plus`/`Minus` emite `Zoom`; las flechas izquierda/derecha / `PageUp` / `PageDown` / `Home` / `End` emiten `Scroll` en el primer panel visible de la disposición efectiva; `ViewportActionKind` es `{ Zoom, Scroll }`. Los interruptores desactivados y los gestos sin efecto no emiten `ViewportAction`.
- Arrastrar un separador de panel no emite ningún `PanesChanged` durante el arrastre; al soltar, salir del ratón que termina el arrastre o perder el foco, emite primero `PanesChanged` solo si una proporción cambió, y luego exactamente un `PaneDividerDragged` (`divider_index` coincide con `resizing_divider()`). Soltar sin movimiento emite solo `PaneDividerDragged`.

## Interruptores de zoom y desplazamiento en tiempo de ejecución

`ChartConfig.zoom_enabled` y `ChartConfig.scroll_enabled` tienen ambos el valor predeterminado `true` y solo condicionan gestos y acciones de atajo del usuario:

- `zoom_enabled`: la rueda del ratón y las acciones `HotkeyAction::ZoomIn` / `ZoomOut`, incluidas las vinculaciones personalizadas.
- `scroll_enabled`: el desplazamiento por arrastre izquierdo, la navegación de teclado con flechas / `PageUp` / `PageDown` / `Home` / `End` y las acciones `HotkeyAction::Scroll*`, incluida `ScrollToRealTime`.
- Cuando un interruptor está desactivado, la entrada correspondiente no cambia la ventana de visualización ni el seguimiento automático y, sin una sesión Overlay activa, se devuelve sin consumir. Las llamadas programáticas `zoom_at_*`, `scroll_*` y `set_viewport` siempre funcionan. Desactivar el zoom o el desplazamiento solo desactiva los gestos correspondientes y no cancela la notificación `CandleBarClicked`.
- La prioridad del diálogo de parámetros, la barra de herramientas, el dibujo y arrastre de Overlays, los marcadores y el arrastre de separadores no cambia.
- Lea los valores actuales con `zoom_enabled()` / `scroll_enabled()` y cámbielos con `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)`. Los setters solo escriben configuración: no repintan, no invalidan la caché de escena y no borran la retícula, la selección ni la herramienta activa; devuelven `false` para un valor igual.

## Atajos de teclado

Los atajos usan teclas normalizadas y un conjunto fijo de acciones. La enumeración de teclas separa las teclas con nombre de los caracteres imprimibles para que los nombres físicos de teclas nunca entren en la configuración.

### Teclas de atajo

| Variante de `HotkeyKey` | Tecla normalizada |
|---|---|
| `Character(char)` | Un único carácter ASCII imprimible; las letras se pasan a minúsculas. |
| `ArrowLeft` | Flecha izquierda. |
| `ArrowRight` | Flecha derecha. |
| `ArrowUp` | Flecha arriba. |
| `ArrowDown` | Flecha abajo. |
| `Home` | Home. |
| `End` | End. |
| `PageUp` | PageUp. |
| `PageDown` | PageDown. |
| `Plus` | `+` o `=`. |
| `Minus` | `-` o `_`. |
| `Escape` | Escape. |
| `Delete` | Delete. |
| `Backspace` | Backspace. |
| `Enter` | Enter o Return. |
| `Tab` | Tab. |
| `Space` | Barra espaciadora. |

### Acciones de atajo

| Variante de `HotkeyAction` | Comportamiento |
|---|---|
| `ScrollLeft` | Desplaza a la izquierda un paso pequeño (predeterminado Left). |
| `ScrollRight` | Desplaza a la derecha un paso pequeño (predeterminado Right). |
| `ScrollPageUp` | Desplaza a la izquierda una página (predeterminado PageUp). |
| `ScrollPageDown` | Desplaza a la derecha una página (predeterminado PageDown). |
| `ScrollToStart` | Salta a la posición permitida más a la izquierda (predeterminado Home). |
| `ScrollToEnd` | Salta a la posición de seguimiento automático más a la derecha (predeterminado End). |
| `ScrollToRealTime` | Vuelve a la posición más reciente y reactiva el seguimiento automático. |
| `ZoomIn` | Acerca el zoom alrededor del centro del área de trazado (predeterminado `+`/`=`). |
| `ZoomOut` | Aleja el zoom alrededor del centro del área de trazado (predeterminado `-`/`_`). |
| `Cancel` | Cancela la interacción actual o borra la retícula (predeterminado Escape). |
| `DeleteSelectedOverlay` | Elimina el Overlay seleccionado cuando no está bloqueado. |
| `ToggleTheme` | Alterna entre los temas base oscuro y claro conservando las sobrescrituras. |
| `Suppress` | Consume la tecla sin ejecutar ninguna acción. |

### Vinculaciones predeterminadas

Con las teclas integradas habilitadas y sin vinculaciones personalizadas, el gráfico asigna las teclas así:

| Tecla | Acción predeterminada |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus` (`+`/`=`) | `ZoomIn` |
| `Minus` (`-`/`_`) | `ZoomOut` |
| `Escape` | `Cancel`: cancela la interacción, cierra menús y diálogos, y borra la retícula. |
| `Delete` | `DeleteSelectedOverlay`: actúa solo cuando un Overlay seleccionado está desbloqueado. |

- `ScrollToRealTime` y `ToggleTheme` no tienen vinculación predeterminada; vincúlelos a teclas mediante vinculaciones personalizadas.
- El desplazamiento por teclado avanza `KEYBOARD_PAN_FRACTION = 0.1` del ancho del área de trazado por paso, y el zoom por teclado multiplica o divide por `KEYBOARD_ZOOM_FACTOR = 1.2`; ambas son constantes de la máquina de estados del núcleo.

### Vinculaciones personalizadas y reemplazo en tiempo de ejecución

- Una vinculación empareja una `HotkeyKey`, un valor `Modifiers` y una `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` la construye. La coincidencia requiere que los cinco indicadores de modificador (`control`, `alt`, `shift`, `platform`, `function`) coincidan exactamente.
- `HotkeyBindings::new()` comienza con las teclas integradas habilitadas y sin vinculaciones personalizadas. `with_builtin_enabled(bool)` controla si la navegación integrada se ejecuta cuando ninguna vinculación personalizada coincide; `with_binding(...)` agrega una vinculación y devuelve un valor nuevo; cuando la misma tecla y los mismos modificadores se vinculan más de una vez, gana la última vinculación agregada; `bindings()` devuelve la lista y `action_for(key, modifiers)` resuelve una coincidencia.
- `ChartConfig.hotkeys` establece las vinculaciones iniciales; `hotkeys()` lee el valor actual y `set_hotkeys(hotkeys) -> bool` lo reemplaza en tiempo de ejecución, devolviendo `false` para un valor igual.
- La coincidencia ocurre después de la edición del diálogo de parámetros y antes de la máquina de estados de entrada del núcleo. Cuando las teclas integradas están deshabilitadas y ninguna vinculación personalizada coincide, la navegación integrada no se ejecuta.

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

## Diálogos, menús y teclado de la barra de herramientas agrupada

- La edición del diálogo de parámetros tiene prioridad sobre los atajos. Mientras el diálogo está abierto acepta texto introducido, incluido un signo menos inicial en un campo vacío para indicadores personalizados, y admite confirmar, cancelar y mostrar errores.
- Cuando el menú agrupado de la barra de herramientas está expandido y el contenedor del gráfico tiene el foco, las flechas sin modificador, `Home`/`End` o `Tab`/`Shift+Tab` recorren el resaltado pendiente dentro del menú sin mover el foco fuera del contenedor del gráfico; `Enter`/`Space` confirman la herramienta resaltada, `Escape` pliega el menú, y `Enter`/`Space` sin resaltado no confirma nada.
- Hacer clic con el ratón en un botón de grupo o en un elemento de menú devuelve el foco al contenedor del gráfico para que la operación con teclado pueda continuar de inmediato.
- Mientras el menú está expandido, pasar el ratón sobre otro botón de grupo cambia el menú; el primer clic después de un cambio por hover lo fija como una expansión normal y un segundo clic lo pliega. Cuando el menú está cerrado, el hover no lo expande.

## Prioridad de interacción, foco y accesibilidad

- La interacción del marcador de evento cede ante la herramienta de dibujo activa, los objetos o manejadores de Overlay, una sesión de dibujo o arrastre activa, el arrastre de un separador, el diálogo de parámetros, el panel de estilo y el menú agrupado expandido.
- Perder el foco (`FocusLost`) termina el arrastre de un separador y borra el estado de diálogos y menús, además de cualquier sesión de puntero en curso.
- La salida del puntero borra la retícula y el estado de hover y restablece los transitorios de interacción en curso; un detalle de marcador fijado permanece abierto, y un arrastre con el botón izquierdo sostenido no envía `Leave`.
- `Tab` puede enfocar el gráfico; `accessibility_summary() -> SharedString` devuelve un resumen localizado de símbolo, período, número de barras, número de Overlays, selección, herramienta activa y tema; el mapeo de acciones de teclado se aplica solo mientras el gráfico tiene el foco.

## Táctil y pantallas estrechas

- Por debajo de 960 px o con un puntero grueso, la terminal de la página de inicio de la documentación y la vista previa integrada cambian al diseño táctil, y los controles del anfitrión (reproducir/pausar, tema, período, velocidad, restablecer) controlan el iframe integrado; la Demo completa en sí no tiene diseño táctil.
- El iframe mantiene un viewport lógico fijo de 1280×596 y escala proporcionalmente, de modo que los toques no operan directamente el gráfico dentro del marco.
- La interacción directa con el gráfico requiere la Demo completa; consulte [Demo web](web-demo.md).

## Límites

- Los atajos solo se asignan a las variantes predefinidas de `HotkeyAction`; no hay registro de devoluciones de llamada arbitrarias, ni atajos globales, ni secuencias de varias teclas.
- Los modificadores deben coincidir exactamente; no hay coincidencia parcial ni por prefijo.
- La barra de herramientas agrupada no tiene grupos personalizados, reordenación ni búsqueda.
- No hay una trampa de foco de teclado programática que recorra cada control uno por uno.
- La interacción táctil y de pantallas estrechas solo la proporcionan los anfitriones de vista previa, no la propia vista del gráfico.

## Relacionado

- [Configuración y diseño](api-config.md) — `ChartConfig.hotkeys` y otros campos de configuración de la vista.
- [Dibujo y Overlays](overlays.md) — dibujo, selección, arrastre y controles de la barra de herramientas.
- [Marcadores de eventos](markers.md) — hover, fijado y cierre con Escape de los marcadores.
- [Demo web](web-demo.md) — el diseño táctil y los controles del anfitrión de la vista previa integrada.
- [Eventos](events.md) — `CrosshairChanged` y los demás eventos del gráfico.
