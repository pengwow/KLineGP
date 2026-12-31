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
- El modificador primario de la plataforma (Command en macOS, Control en el resto) más clic alterna un Overlay en la selección sin arrastrarlo; Mayús+arrastrar sobre el trazado vacío dibuja un recuadro y selecciona los objetos visibles al soltar; arrastrar cualquier objeto seleccionado y desbloqueado mueve el grupo junto.
- Mientras una edición de texto espera la escritura de retorno del modal del anfitrión, Escape la cancela, un clic fuera la cancela y se consume, la pérdida de foco mantiene el estado de edición para que el modal del anfitrión pueda confirmar o cancelar, y los demás gestos de puntero/rueda/teclado quedan bloqueados; consulte [Dibujo y Overlays](overlays.md).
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
| `DeleteSelectedOverlay` | Acción heredada: elimina el Overlay seleccionado principal cuando no está bloqueado. Se conserva para el código existente del anfitrión; sin vinculación predeterminada en 0.7.0. |
| `CopySelectedOverlays` | Copia todos los Overlays seleccionados al portapapeles interno de la vista (predeterminado primario de plataforma+C). |
| `CutSelectedOverlays` | Copia y elimina atómicamente todos los Overlays seleccionados y desbloqueados; una selección mixta con bloqueados se rechaza (predeterminado primario de plataforma+X). |
| `PasteOverlays` | Pega el portapapeles interno de la vista con la regla `PasteOffset::Auto` (predeterminado primario de plataforma+V). |
| `DuplicateSelectedOverlays` | Duplica la selección con un desplazamiento temporal fijo (predeterminado primario de plataforma+D). |
| `SelectAllOverlays` | Selecciona todos los Overlays visibles (predeterminado primario de plataforma+A). |
| `DeleteSelectedOverlays` | Elimina todos los Overlays seleccionados y desbloqueados como una sola entrada de historial (predeterminado Delete y Backspace). |
| `ToggleTheme` | Alterna entre los temas base oscuro y claro conservando las sobrescrituras. |
| `PreviousMarker` | Selecciona el marcador de evento navegable anterior (orden de tiempo del ancla, con ajuste circular); predeterminado `[`. Consume la tecla solo cuando existe un destino. |
| `NextMarker` | Selecciona el siguiente marcador de evento navegable (orden de tiempo del ancla, con ajuste circular); predeterminado `]`. Consume la tecla solo cuando existe un destino. |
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
| Primario de plataforma+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`. El modificador primario de la plataforma es Command en macOS y Control en el resto. |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`: elimina todos los Overlays seleccionados y desbloqueados en una sola entrada de historial; las selecciones bloqueadas se conservan. |
| `[` | `PreviousMarker`: selecciona el marcador colocado anterior que tiene tarjeta de detalle. |
| `]` | `NextMarker`: selecciona el siguiente marcador colocado que tiene tarjeta de detalle. |

`ScrollToRealTime` y `ToggleTheme` no tienen atajo por defecto; vincúlelos a teclas mediante `with_binding`. No hay vinculaciones de teclado predeterminadas para Deshacer/Rehacer; los anfitriones llaman a las API `undo`/`redo` de la vista. Los valores predeterminados de edición de la plataforma y los de marcador `[`/`]` se resuelven como una capa implícita separada expuesta por `HotkeyBindings::default_bindings()`: `default_action_for(key, modifiers)` la consulta (devolviendo `None` cuando `builtin_enabled` es false) y la lista explícita `bindings()` permanece vacía. El orden de resolución es `with_binding` explícito → `with_custom_binding` de la aplicación → la capa predeterminada (teclas de edición de la plataforma y navegación de marcadores `[`/`]`) mientras `builtin_enabled` es true → navegación integrada del núcleo cuando `builtin_enabled` es true; `HotkeyBindings::with_builtin_enabled(false)` desactiva también los valores predeterminados implícitos (aplique las vinculaciones devueltas mediante `set_hotkeys` o pásalas a través de `ChartConfig.hotkeys`), pero un `with_binding` explícito para `[` o `]` sigue funcionando porque se comprueba primero.
- El desplazamiento por teclado avanza `KEYBOARD_PAN_FRACTION = 0.1` del ancho del área de trazado por paso, y el zoom por teclado multiplica o divide por `KEYBOARD_ZOOM_FACTOR = 1.2`; ambas son constantes de la máquina de estados del núcleo.

### Vinculaciones personalizadas y reemplazo en tiempo de ejecución

- Una vinculación empareja una `HotkeyKey`, un valor `Modifiers` y una `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` la construye. La coincidencia requiere que los cinco indicadores de modificador (`control`, `alt`, `shift`, `platform`, `function`) coincidan exactamente.
`HotkeyBindings::new()` crea la configuración por defecto. `with_binding` (vinculación de sobrescritura de acción integrada) asigna `key + modifiers` a un `HotkeyAction` integrado; `custom_bindings()` devuelve las vinculaciones de acciones personalizadas de la aplicación añadidas con `with_custom_binding`, y `custom_action_for(key, modifiers)` devuelve el último `id` personalizado que coincida (last-wins: añadir de nuevo el mismo `key + modifiers` reemplaza la entrada anterior).
- `ChartConfig.hotkeys` establece las vinculaciones iniciales; `hotkeys()` lee el valor actual y `set_hotkeys(hotkeys) -> bool` lo reemplaza en tiempo de ejecución, devolviendo `false` para un valor igual.
Cuando el gráfico procesa una tecla, el orden de resolución es: comprobación de foco del gráfico → edición por teclado del diálogo modal de parámetros / entrada hex del panel de estilo / navegación por teclado del menú de barra de herramientas agrupada / Escape del detalle de marcador (cuando hay un marcador activo) → sobrescrituras explícitas `with_binding` (`action_for` → `execute_hotkey_action`) → vinculaciones `with_custom_binding` de acción personalizada (last-wins) → vinculaciones predeterminadas consultadas mediante `default_action_for` (teclas de edición de la plataforma, navegación de marcadores `[`/`]`, solo mientras `builtin_enabled` es true) → navegación integrada de flechas, zoom y Escape controlada por `builtin_enabled`. `HotkeyBindings::with_builtin_enabled(false)` apaga la capa predeterminada y la navegación integrada del núcleo (`builtin_enabled` lee ese interruptor) sin desactivar las sobrescrituras explícitas ni las vinculaciones personalizadas, que se comprueban antes de ese interruptor; aplique las vinculaciones mediante `set_hotkeys` o `ChartConfig.hotkeys`.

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

### Atajos personalizados de la aplicación

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }` (deriva `Clone, Debug, PartialEq, Eq`); `CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` exige un id UTF-8 no vacío ni solo espacios de hasta 128 bytes (`id` guarda el id de acción en cadena, hasta 128 bytes UTF-8). La validación devuelve `HotkeyBindingError` (enum de error con `thiserror`: `EmptyId` por id vacío o en blanco, `IdTooLong` por más de 128 bytes).
- `HotkeyBindings::with_custom_binding(binding) -> Self` añade una vinculación en estilo builder, `custom_bindings() -> &[CustomHotkeyBinding]` las enumera en orden de inserción y `custom_action_for(key, modifiers) -> Option<&SmolStr>` devuelve el id coincidente. Para reemplazar en vez de añadir, construya un `HotkeyBindings` nuevo o reconstruya a partir de `custom_bindings()`. No confunda `with_binding(key, modifiers, action)` (sobrescribe un `HotkeyAction` integrado) con `with_custom_binding(binding)` (vincula un id de acción de aplicación emitido como evento).
- Las vinculaciones personalizadas siguen funcionando cuando `with_builtin_enabled(false)` desactiva la navegación integrada, porque se ejecutan antes que el interruptor de las integradas. Una vinculación personalizada coincidente siempre consume la tecla (`stop_propagation`), incluso cuando el anfitrión no ha registrado ningún oyente de eventos: nunca entra en pánico ni mueve el viewport. Al coincidir despacha la variante independiente `ChartEvent::CustomHotkey { id: SmolStr }` a las callbacks de `subscribe_chart_events` y a las implementaciones de `ChartEventListener`; no modifica la instantánea de estado del gráfico ni entra en el lote de comparación de estado. `klinegp` y `klinegp-gpui` reexportan `SmolStr`, `CustomHotkeyBinding` y `HotkeyBindingError`.

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### Navegación de marcadores por teclado

- `HotkeyAction::PreviousMarker` (predeterminada `[`) y `HotkeyAction::NextMarker` (predeterminada `]`) recorren los marcadores que están colocados en el diseño de escena más reciente **y** llevan un `MarkerDetail`. Participan todas las formas colocadas (`Bubble`, `Dot`, `Flag`) y todos los paneles; los marcadores no colocados, omitidos, fuera de pantalla o sin detalle no son candidatos.
- Los candidatos se ordenan por tiempo de ancla (`time_ms`) ascendente; los empates conservan el orden de la lista del anfitrión. El orden de paneles, la forma y el orden de diseño no afectan al orden de navegación. La navegación da la vuelta en ambos extremos; con un único candidato, ambas direcciones lo seleccionan.
- Cuando `active_marker` está en el conjunto de candidatos, Next selecciona la entrada siguiente y Previous la anterior. Sin marcador activo, o cuando el id activo está obsoleto o no está en el conjunto, Next selecciona la primera entrada y Previous la última.
- Seleccionar establece `active_marker = Some(id)`, borra `hovered_marker`, incrementa la revisión de UI (la clave de la caché de escena cambia, así que el siguiente prepintado reconstruye) y solicita un repintado, y después emite exactamente un `MarkerInteractionChanged` a través de la ruta existente de eventos de marcador. No escribe el historial de Overlays ni cambia el viewport, los Overlays, la herramienta activa, el tema ni la lista de marcadores.
- Sin escena, sin candidato colocado o sin marcador con detalle, la acción devuelve `false` y la tecla no se consume, así que continúa el manejo normal. El diálogo de parámetros y la entrada hex del panel de estilo consumen la entrada de teclado antes que los atajos, así que `[`/`]` no navegan mientras están activos; con el menú de barra de herramientas agrupada expandido, `[`/`]` siguen navegando (seleccionan un marcador) pero la tarjeta fijada permanece oculta (`marker_cards_allowed` es false mientras el diálogo de parámetros, el menú agrupado o el panel de estilo están abiertos). Las tarjetas fijadas siguen las reglas existentes de `marker_cards_allowed` y de cesión de entrada, y el marcador activo sigue seleccionado cuando las tarjetas están ocultas.
- Las vinculaciones predeterminadas `[`/`]` viven en la capa implícita de vinculaciones predeterminadas: `default_action_for` las devuelve cuando `builtin_enabled` es true, `HotkeyBindings::with_builtin_enabled(false)` las desactiva (aplicado mediante `set_hotkeys` o `ChartConfig.hotkeys`), y un `with_binding` explícito para la misma tecla (por ejemplo, reasignar `]` a `PreviousMarker`) sobrescribe el valor predeterminado y sigue funcionando cuando los valores predeterminados integrados están desactivados. No hay API programática para abrir/seleccionar marcadores; configure las teclas mediante `HotkeyBindings::with_binding` o envíe un evento de teclado de GPUI. Los anfitriones de la TUI no implementan esta navegación (consulte [TUI de terminal](terminal.md)).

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

## Vinculación de vistas (`ChartLinkGroup`)

`ChartLinkGroup` es un handle compartido exclusivo de GPUI, creado por el anfitrión, que refleja la ventana de tiempo visible y la retícula del **panel principal** (`PaneId(0)`) entre las entidades `KLineChartView` miembros. No añade dependencias ni estado global.

- **API:** `ChartLinkGroup::new()` crea un grupo vacío, `member_count()` informa de sus miembros vivos (purgando perezosamente las vistas liberadas) y `Default` produce un grupo vacío. El handle es `Clone` y cada clon comparte una tabla de pertenencia; es `!Send`/`!Sync` (`Rc<RefCell<...>>`) y solo debe usarse en el hilo principal de GPUI. Las vistas exponen `link_group() -> Option<&ChartLinkGroup>` y `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. `klinegp-gpui` define el tipo y `klinegp` lo reexporta.
- **Pertenencia:** el grupo almacena solo miembros `WeakEntity<KLineChartView>`, por lo que nunca prolonga la vida de una vista; los miembros liberados se eliminan perezosamente en la siguiente operación de pertenencia o sincronización. No hay registro global: el anfitrión crea el grupo y reparte clones. Pasar el mismo grupo compartido devuelve `false`; pasar un grupo diferente da de baja la vista del grupo antiguo y la registra en el nuevo; `None` abandona el grupo actual. Unirse/cambiar/salir es pasivo — no copia inmediatamente el estado del viewport ni de la retícula (la ventana actual se convierte en la línea base), no notifica y no cambia `ChartState` ni la caché de escena. El grupo no forma parte de ninguna carga de `ChartEvent`, no se serializa y no se almacena en las instantáneas del espacio de trabajo.
- **Alcance:** solo se vinculan la ventana de tiempo visible y la retícula del panel principal. Los demás paneles, objetos Overlay, lista de marcadores/hover/activo/tarjetas de detalle, selección, herramienta activa, historial, tema, indicadores e idioma no se vinculan. KLineGP no implementa `ChartLinkGroup` para la TUI.
- **Disparadores:** cualquier cambio **local** de la ventana de tiempo visible o la retícula del panel principal se difunde a los demás miembros después de que la vista local actualice su estado y despache sus propios eventos. Esto incluye gestos de puntero/rueda, `set_viewport`, las API de desplazamiento/zoom, actualizaciones de datos y en tiempo real, cambios de tamaño de ventana o diseño que alteran el ancho del área de trazado del panel principal, maximizar/restaurar paneles, el cambio del eje de precio compacto y las reubicaciones automáticas de seguimiento automático. Solo un cambio real de instantánea difunde; una ventana/retícula sin cambios no lo hace. Las vistas fuera de un grupo no se ven afectadas.
- **Asignación de la ventana de tiempo:** los bordes izquierdo/derecho del área de trazado del panel principal de origen se asignan mediante `x_to_index` a índices continuos y mediante `Series::float_index_to_time` del origen a `[t_left, t_right]` (finitos con `t_right > t_left`; en caso contrario se omite la ronda). El destino asigna esos tiempos mediante su propio `Series::time_to_float_index` a `j_left`/`j_right` (finitos, `j_right > j_left`); entonces `bar_width = target_plot.width / (j_right - j_left)` y `right = j_right`, conservando el `right_padding_ratio` propio del destino. Si el `bar_width` convertido no es finito o queda fuera de `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`, ese miembro se omite por completo — los valores no se fijan al rango en una vista distorsionada. En caso contrario, el destino aplica el mismo cálculo `clamp_viewport`/`is_auto_follow` que un cambio de viewport normal a través de la ruta interna de aplicación vinculada (no la ruta pública de difusión `set_viewport`); no copia la marca de seguimiento automático del origen, y cuando los datos del destino son más cortos que la ventana del origen acepta su propio resultado fijado al rango.
- **Asignación de la retícula:** la marca de tiempo de barra `ts` de la retícula de origen se localiza en el destino por la **barra contenedora**: el mayor índice `i` con `ts_i <= t` (de modo que `t` queda en `[ts_i, ts_{i+1})`, o en/después de la última barra). Si `t` es anterior a la primera barra del destino o el destino está vacío, se borra la retícula del destino. El centro de la barra de destino debe quedar dentro del área de trazado principal del destino bajo el viewport aplicado; en caso contrario se borra la retícula del destino para que no quede ninguna retícula obsoleta. La coordenada y es `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height`; un resultado no finito borra la retícula del destino. Una retícula de origen `None` (salida del puntero, pérdida de foco, Escape, borrado manual) borra la retícula de todos los miembros. Solo se aplica el estado cambiado del destino.
- **Aplicación y eventos:** los pares aplican solo el estado cambiado a través de su entrada interna vinculada y siguen la ruta normal `cx.notify()` + `ChartState`, emitiendo sus propios eventos `VisibleRangeChanged`/`CrosshairChanged` existentes una vez por tipo cambiado (una ronda que cambia ambos se fusiona en un solo lote de estado, con `VisibleRangeChanged` antes que `CrosshairChanged`). La aplicación vinculada nunca emite `ViewportAction` ni reenvía al origen; los eventos propios del origen se despachan una vez, antes de actualizar a los pares. Las variantes de `ChartEvent` no cambian (siguen siendo 16). Las callbacks de los oyentes siguen siendo difusiones síncronas, así que los eventos de los pares pueden despacharse durante la operación del origen; los callbacks no deben modificar la misma vista de forma síncrona (regla existente).
- **Sin bucle de retroalimentación:** el grupo lleva un guardia `syncing` mantenido durante la ronda (RAII, restablecido incluso al desenrollar). Mientras está activo, se ignoran las peticiones de difusión de los miembros que se están sincronizando; antes de actualizar a los pares, el grupo toma una instantánea de sus miembros débiles y libera el préstamo interno, de modo que una ruta de par que consulte la pertenencia no puede reentrar en el `RefCell`. Cada miembro se aplica como máximo una vez por ronda.
- **Fallos y unión:** un destino inválido, una vista liberada durante la ronda, un área de trazado efectiva del panel principal ausente, una `Series` de destino vacía o una traducción de tiempo/índice fallida omiten ese miembro sin error y sin interrumpir a los demás. Cuando falla la traducción del viewport, el miembro se omite durante toda la ronda — incluido no borrar una retícula obsoleta en esa ronda. Un origen sin un área de trazado efectiva válida del panel principal no difunde. Unirse a un grupo es pasivo, así que unirse nunca copia un viewport o una retícula existentes.

## Táctil y pantallas estrechas

- Por debajo de 960 px o con un puntero grueso, la terminal de la página de inicio de la documentación y la vista previa integrada cambian al diseño táctil, y los controles del anfitrión (reproducir/pausar, tema, período, velocidad, restablecer) controlan el iframe integrado; la Demo completa en sí no tiene diseño táctil.
- El iframe mantiene un viewport lógico fijo de 1280×596 y escala proporcionalmente, de modo que los toques no operan directamente el gráfico dentro del marco.
- La interacción directa con el gráfico requiere la Demo completa; consulte [Demo web](web-demo.md).

## Límites

- `with_binding` solo asigna teclas a las variantes predefinidas de `HotkeyAction`. `with_custom_binding` no ejecuta callbacks dentro del gráfico ni muta el estado del gráfico; emite `ChartEvent::CustomHotkey` a los oyentes del anfitrión, y el anfitrión realiza la acción. Sigue sin haber secuencias de teclas arbitrarias ni registro de atajos globales del sistema operativo.
- La navegación de marcadores por teclado solo selecciona un marcador activo entre los marcadores colocados con detalle; no tiene API programática de apertura, ni foco con Tab, ni semántica de accesibilidad por marcador.
- `ChartLinkGroup` solo vincula la ventana de tiempo y la retícula del panel principal de vistas GPUI en un mismo proceso: no sincroniza otros paneles, Overlays, marcadores, selección, herramientas, temas, indicadores ni historial, no tiene soporte entre ventanas/entre procesos, no hay registro global y la TUI no lo implementa. La unión es pasiva y las traducciones fallidas omiten el miembro en lugar de fijarlo al rango en un estado distorsionado.
- Los modificadores deben coincidir exactamente; no hay coincidencia parcial ni por prefijo.
- La barra de herramientas agrupada no tiene grupos personalizados, reordenación ni búsqueda.
- No hay una trampa de foco de teclado programática que recorra cada control uno por uno.
- La interacción táctil y de pantallas estrechas solo la proporcionan los anfitriones de vista previa, no la propia vista del gráfico.
- Las vinculaciones de edición predeterminadas no se devuelven en `bindings()`; no sobrescriben las vinculaciones explícitas o personalizadas, y la acción antigua `DeleteSelectedOverlay` no tiene tecla predeterminada en 0.7.0.
- No hay editor de texto en línea ni ruta de entrada IME integrados; la edición de texto se entrega mediante las API de petición/escritura de retorno del modal del anfitrión (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`).

## Relacionado

- [Configuración y diseño](api-config.md) — `ChartConfig.hotkeys` y otros campos de configuración de la vista.
- [Dibujo y Overlays](overlays.md) — dibujo, selección, arrastre y controles de la barra de herramientas.
- [Marcadores de eventos](markers.md) — hover, fijado y cierre con Escape de los marcadores.
- [Demo web](web-demo.md) — el diseño táctil y los controles del anfitrión de la vista previa integrada.
- [Eventos](events.md) — `CrosshairChanged` y los demás eventos del gráfico.
