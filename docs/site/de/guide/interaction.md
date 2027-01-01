---
title: Interaktion & Tastenkürzel
description: Interaktion mit Zeiger, Rad und Tastatur, Standard-Hotkey-Bindungen, Tastaturnavigation in Dialogen und Werkzeugleiste, Textbearbeitungsmodus und Interaktionsrangfolge.
---

# Interaktion & Tastenkürzel

Diese Seite beschreibt, wie der Chart reagiert, sobald er Fokus hat: Maus-, Rad- und Tastatureingabe, die Standard-Hotkey-Bindungen, wie Dialoge, Menüs und Ereignismarkierungen Vorrang erhalten und was der Host bereitstellen muss. Der Host besitzt Fenster, Fokus und Zeigeraufnahme; KLineGP registriert keine globalen Kürzel und verarbeitet Eingaben nur innerhalb der Grenzen des fokussierten Charts.

## Zeiger und Rad

- Die linke Taste wird zum Auswählen, Platzieren und Ziehen verwendet. Im Hauptbereich beginnt das Verschieben erst, nachdem sich der Zeiger um mehr als `DRAG_START_THRESHOLD_PX = 3.0` logische px bewegt hat, sodass ein Klick nicht versehentlich zum Ziehen wird.
- Das Radzoomen nutzt `WHEEL_ZOOM_SENSITIVITY = 0.002`; der Zoomfaktor ist exponentiell im Rad-Delta.
- Zeigerbewegung aktualisiert das Fadenkreuz, das an einem Balken einrastet und `CrosshairChanged` auslöst.
- Ein Klick auf einen Legendeneintrag schaltet die Sichtbarkeit dieser Indikatorausgabe um; der Parametereintrag in der Legende öffnet den Parameterdialog.
- Ein Bereichstrennbalken kann gezogen werden, wenn der Druck innerhalb der Treffertoleranz des Trennbalkens liegt; `resizing_divider()` meldet das aktive Ziehen eines Trennbalkens.
- Platzierung, Auswahl, Ziehen des ganzen Objekts, Bearbeiten der Ankergriffe und Sperr-/Ausblendverhalten von Overlays werden in [Zeichnen & Overlays](overlays.md) behandelt; Hover und Klick-zum-Anheften von Markierungen in [Ereignismarkierungen](markers.md).
- Der primäre Plattform-Modifikator (Command auf macOS, Control anderswo) schaltet zusammen mit einem Klick ein Overlay in der Auswahl um, ohne zu ziehen; Shift+Ziehen auf leerer Zeichenfläche zieht ein Auswahlrechteck auf und wählt beim Loslassen die sichtbaren Objekte aus; das Ziehen eines beliebigen ausgewählten entsperrten Objekts bewegt die Gruppe gemeinsam.
- Solange eine Textbearbeitung auf die Rückmeldung des Host-Modals wartet, bricht Escape sie ab, ein Klick außerhalb bricht sie ab und wird verbraucht, ein Fokusverlust behält den Bearbeitungszustand, damit das Host-Modal per Commit oder Abbruch abschließen kann, und andere Zeiger-, Rad- und Tastengesten sind blockiert; siehe [Zeichnen & Overlays](overlays.md).
- Ein Klick außerhalb des aufgeklappten gruppierten Werkzeugleistenmenüs klappt es ein; das Stilpanel, der Parameterdialog und das aufgeklappte gruppierte Menü erhalten Vorrang vor Klicks auf den Chart.
- `CandleBarClicked` wird bei einem Linksklick auf eine Kerze im Hauptbereich ausgelöst: Das Haupt-Preis-Pane muss sichtbar sein, Druck und Loslassen müssen denselben Haupt-Kerzen-Slot und dasselbe Pane treffen, und der Zeiger darf sich höchstens `DRAG_START_THRESHOLD_PX` (3 logische px) bewegen; deaktiviertes Zoomen oder Scrollen unterdrückt die Klickbenachrichtigung nicht. Leere Bereiche, Achsen, die Legende, ein aktives Overlay-Werkzeug oder eine aktive Sitzung, Marker-Bubbles, die Overlay-Werkzeugleiste, der Parameterdialog, Popups des gruppierten Menüs/Stilpanels, das Wiederholungs-Banner, ein Trennbalken, ein aktiver Marker und ein ausgeblendetes Haupt-Pane lösen es nicht aus.
- Mausrad-Zoom und Links-Drag-Pan lösen `ViewportAction` nach den Zustandsereignissen (nach `VisibleRangeChanged`) aus, wenn sie den Viewport tatsächlich ändern. Mausrad-Zoom ist `Zoom` auf dem vom Zeiger getroffenen sichtbaren Pane; Links-Drag-Pan ist `Scroll` auf dem Pane, auf dem die Taste gedrückt wurde (Rückfall auf das getroffene Pane). Tastatur `Plus`/`Minus` löst `Zoom` aus, Links-/Rechts-Pfeiltasten / `PageUp` / `PageDown` / `Home` / `End` lösen `Scroll` auf dem ersten sichtbaren Pane des wirksamen Layouts aus; `ViewportActionKind` ist `{ Zoom, Scroll }`. Deaktivierte Schalter und wirkungslose Gesten lösen keine `ViewportAction` aus.
- Das Ziehen eines Bereichstrennbalkens löst während des Ziehens kein `PanesChanged` aus; bei Loslassen durch den Benutzer, Maus-Austritt, der das Ziehen beendet, oder Fokusverlust wird zuerst `PanesChanged` nur dann ausgelöst, wenn sich ein Verhältnis geändert hat, und danach genau ein `PaneDividerDragged` (`divider_index` entspricht `resizing_divider()`). Ein Loslassen ohne Bewegung löst nur `PaneDividerDragged` aus.

## Schalter für Zoom und Schwenken zur Laufzeit

`ChartConfig.zoom_enabled` und `ChartConfig.scroll_enabled` sind beide standardmäßig `true` und steuern nur Benutzergesten und Tastenkürzel-Aktionen:

- `zoom_enabled`: das Mausrad und die Aktionen `HotkeyAction::ZoomIn` / `ZoomOut`, einschließlich eigener Bindungen.
- `scroll_enabled`: Schwenken mit Links-Ziehen, Tastaturnavigation mit Pfeiltasten / `PageUp` / `PageDown` / `Home` / `End` und die Aktionen `HotkeyAction::Scroll*`, einschließlich `ScrollToRealTime`.
- Ist ein Schalter aus, ändert die entsprechende Eingabe den Viewport oder Auto-Follow nicht und liefert ohne aktive Overlay-Sitzung unverbraucht zurück. Programmgesteuertes `zoom_at_*`, `scroll_*` und `set_viewport` funktioniert immer. Deaktiviertes Zoomen oder Scrollen deaktiviert nur die jeweiligen Gestenaktionen und hebt `CandleBarClicked`-Benachrichtigungen nicht auf.
- Die Rangfolge von Parameterdialog, Werkzeugleiste, Overlay-Zeichnen und -Ziehen, Markierungen und Trennlinien-Ziehen bleibt unverändert.
- Lesen Sie die aktuellen Werte mit `zoom_enabled()` / `scroll_enabled()` und ändern Sie sie mit `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)`. Die Setter schreiben nur Konfiguration: Sie zeichnen nicht neu, invalidieren den Szenen-Cache nicht und leeren weder Fadenkreuz noch Auswahl oder aktives Werkzeug; für einen gleichen Wert liefern sie `false`.

## Tastaturkürzel

Kürzel verwenden normalisierte Tasten und eine feste Aktionsmenge. Die Tasten-Enumeration trennt benannte Tasten von druckbaren Zeichen, damit physische Tastennamen nie in die Konfiguration gelangen.

### Hotkey-Tasten

| `HotkeyKey`-Variante | Normalisierte Taste |
|---|---|
| `Character(char)` | Ein einzelnes druckbares ASCII-Zeichen; Buchstaben werden kleingeschrieben. |
| `ArrowLeft` | Linker Pfeil. |
| `ArrowRight` | Rechter Pfeil. |
| `ArrowUp` | Pfeil nach oben. |
| `ArrowDown` | Pfeil nach unten. |
| `Home` | Home. |
| `End` | End. |
| `PageUp` | PageUp. |
| `PageDown` | PageDown. |
| `Plus` | `+` oder `=`. |
| `Minus` | `-` oder `_`. |
| `Escape` | Escape. |
| `Delete` | Delete. |
| `Backspace` | Backspace. |
| `Enter` | Enter oder Return. |
| `Tab` | Tab. |
| `Space` | Leertaste. |

### Hotkey-Aktionen

| `HotkeyAction`-Variante | Verhalten |
|---|---|
| `ScrollLeft` | Ein kleines Stück nach links verschieben (Standard Links). |
| `ScrollRight` | Ein kleines Stück nach rechts verschieben (Standard Rechts). |
| `ScrollPageUp` | Eine Seite nach links verschieben (Standard PageUp). |
| `ScrollPageDown` | Eine Seite nach rechts verschieben (Standard PageDown). |
| `ScrollToStart` | Zur äußersten zulässigen Position links springen (Standard Home). |
| `ScrollToEnd` | Zur äußersten Auto-Follow-Position rechts springen (Standard End). |
| `ScrollToRealTime` | Zur neuesten Position zurückkehren und Auto-Follow wieder aktivieren. |
| `ZoomIn` | Um die Mitte der Zeichenfläche hineinzoomen (Standard `+`/`=`). |
| `ZoomOut` | Um die Mitte der Zeichenfläche herauszoomen (Standard `-`/`_`). |
| `Cancel` | Die aktuelle Interaktion abbrechen oder das Fadenkreuz löschen (Standard Escape). |
| `DeleteSelectedOverlay` | Vermächtnis-Aktion: das primär ausgewählte Overlay löschen, wenn es nicht gesperrt ist. Für bestehenden Host-Code erhalten; in 0.7.0 ohne Standardbindung. |
| `CopySelectedOverlays` | Alle ausgewählten Overlays in die ansichtsinterne Zwischenablage kopieren (Standard Plattform-Primär+C). |
| `CutSelectedOverlays` | Alle ausgewählten entsperrten Overlays atomar kopieren und löschen; eine gemischt gesperrte Auswahl wird abgelehnt (Standard Plattform-Primär+X). |
| `PasteOverlays` | Die ansichtsinterne Zwischenablage mit der Regel `PasteOffset::Auto` einfügen (Standard Plattform-Primär+V). |
| `DuplicateSelectedOverlays` | Die Auswahl mit einem festen Zeitversatz vervielfältigen (Standard Plattform-Primär+D). |
| `SelectAllOverlays` | Alle sichtbaren Overlays auswählen (Standard Plattform-Primär+A). |
| `DeleteSelectedOverlays` | Alle ausgewählten entsperrten Overlays als einen Historieneintrag löschen (Standard Delete und Backspace). |
| `ToggleTheme` | Zwischen dunklem und hellem Basis-Theme umschalten und Überschreibungen behalten. |
| `PreviousMarker` | Wählt den vorherigen navigierbaren Ereignismarker aus (Ankerzeit-Reihenfolge, mit Umlauf); Standard `[`. Verbraucht die Taste nur, wenn ein Ziel existiert. |
| `NextMarker` | Wählt den nächsten navigierbaren Ereignismarker aus (Ankerzeit-Reihenfolge, mit Umlauf); Standard `]`. Verbraucht die Taste nur, wenn ein Ziel existiert. |
| `Suppress` | Die Taste schlucken, ohne eine Aktion auszuführen. |

### Standardbindungen

Mit aktivierten integrierten Tasten und ohne eigene Bindungen ordnet der Chart Tasten wie folgt zu:

| Taste | Standardaktion |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus` (`+`/`=`) | `ZoomIn` |
| `Minus` (`-`/`_`) | `ZoomOut` |
| `Escape` | `Cancel`: bricht die Interaktion ab, schließt Menüs und Dialoge und löscht das Fadenkreuz. |
| Plattform-Primär+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`. Der primäre Plattform-Modifikator ist Command auf macOS und Control anderswo. |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`: entfernt jedes ausgewählte entsperrte Overlay in einem Historieneintrag; gesperrte Auswahlen bleiben erhalten. |
| `[` | `PreviousMarker`: wählt den vorherigen platzierten Marker mit Detailkarte aus. |
| `]` | `NextMarker`: wählt den nächsten platzierten Marker mit Detailkarte aus. |

`ScrollToRealTime` und `ToggleTheme` haben keine Standardbindung; binden Sie sie über `with_binding` an Tasten. Es gibt keine standardmäßigen Tastenkürzel für Rückgängig/Wiederholen; Hosts rufen die `undo`/`redo`-APIs der Ansicht auf. Die Plattform-Bearbeitungsstandards und die `[`/`]`-Markerstandards werden als separate implizite Standardschicht aufgelöst, die `HotkeyBindings::default_bindings()` bereitstellt: `default_action_for(key, modifiers)` fragt sie ab (und liefert `None`, wenn `builtin_enabled` falsch ist), und die explizite `bindings()`-Liste bleibt leer. Die Auflösungsreihenfolge ist explizites `with_binding` → Anwendungs-`with_custom_binding` → die Standardschicht (Plattform-Bearbeitungstasten und `[`/`]`-Markernavigation), solange `builtin_enabled` wahr ist → integrierte Kernnavigation, wenn `builtin_enabled` wahr ist; `HotkeyBindings::with_builtin_enabled(false)` deaktiviert auch die impliziten Standards (wenden Sie die zurückgegebenen Bindungen über `set_hotkeys` an oder übergeben Sie sie über `ChartConfig.hotkeys`), aber ein explizites `with_binding` für `[` oder `]` funktioniert weiterhin, weil es zuerst geprüft wird.
- Tastaturverschieben bewegt pro Schritt `KEYBOARD_PAN_FRACTION = 0.1` der Zeichenflächenbreite, und Tastaturzoomen multipliziert oder dividiert mit `KEYBOARD_ZOOM_FACTOR = 1.2`; beides sind Konstanten der Kern-Zustandsmaschine.

### Eigene Bindungen und Ersetzen zur Laufzeit

- Eine Bindung kombiniert eine `HotkeyKey`, einen `Modifiers`-Wert und eine `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` erstellt sie. Für eine Übereinstimmung müssen alle fünf Modifikator-Flags (`control`, `alt`, `shift`, `platform`, `function`) exakt passen.
`HotkeyBindings::new()` erzeugt die Standardkonfiguration. `with_binding` (Überschreibung für eingebaute Aktionen) ordnet `key + modifiers` einer eingebauten `HotkeyAction` zu; `custom_bindings()` liefert die per `with_custom_binding` hinzugefügten eigenen Aktionsbindungen, und `custom_action_for(key, modifiers)` liefert die zuletzt passende eigene `id` (last-wins: späteres Anhängen derselben `key + modifiers` überschreibt frühere).
- `ChartConfig.hotkeys` setzt die Anfangsbindungen; `hotkeys()` liest den aktuellen Wert und `set_hotkeys(hotkeys) -> bool` ersetzt ihn zur Laufzeit und liefert `false` bei gleichem Wert.
Die Tastenauflösung auf dem Chart läuft in dieser Reihenfolge: Fokusprüfung des Charts → Tastaturbearbeitung im modalen Parameterdialog / Hex-Eingabe im Stilpanel / Tastaturnavigation im Gruppen-Toolbar-Menü / Escape in den Marker-Details (wenn ein Marker aktiv ist) → explizite `with_binding`-Bindungen (`action_for` → `execute_hotkey_action`) → `with_custom_binding`-Eigenbindungen (last-wins) → über `default_action_for` abgefragte Standardbindungen (Plattform-Bearbeitungstasten, `[`/`]`-Markernavigation, nur solange `builtin_enabled` wahr ist) → `builtin_enabled` für eingebaute Pfeil-, Zoom- und Escape-Navigation. `HotkeyBindings::with_builtin_enabled(false)` schaltet die Standardschicht und die eingebaute Kernnavigation ab (`builtin_enabled` liest den Schalter), ohne explizite Überschreibungen oder Eigenbindungen zu deaktivieren, weil sie vor diesem Schalter geprüft werden; wenden Sie die Bindungen über `set_hotkeys` oder `ChartConfig.hotkeys` an.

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

### Eigene Anwendungshotkeys

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }` (leitet `Clone, Debug, PartialEq, Eq` ab); `CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` verlangt eine nichtleere, nicht nur aus Leerraum bestehende UTF-8-ID von höchstens 128 Bytes (`id` speichert die Aktions-ID als String, bis 128 UTF-8-Bytes). Validierung gibt `HotkeyBindingError` zurück (`thiserror`-Fehler-Enum: `EmptyId` bei leerer oder reiner Leerraum-ID, `IdTooLong` über 128 Bytes).
- `HotkeyBindings::with_custom_binding(binding) -> Self` hängt eine Bindung im Builder-Stil an, `custom_bindings() -> &[CustomHotkeyBinding]` listet sie in Einfügereihenfolge, und `custom_action_for(key, modifiers) -> Option<&SmolStr>` sucht die passende ID. Zum Ersetzen statt Anhängen bauen Sie `HotkeyBindings` neu aus `custom_bindings()`. Verwechseln Sie nicht `with_binding(key, modifiers, action)` (überschreibt eine eingebaute `HotkeyAction`) mit `with_custom_binding(binding)` (bindet eine als Ereignis gesendete eigene Aktions-ID).
- Eigene Bindungen wirken auch bei `with_builtin_enabled(false)`, weil sie vor dem Schalter für eingebaute Navigation geprüft werden. Ein Treffer verbraucht die Taste immer (`stop_propagation`), auch ohne registrierten Listener des Hosts: kein Panic und kein Verschieben des Viewports. Bei einem Treffer wird `ChartEvent::CustomHotkey { id: SmolStr }` separat an `subscribe_chart_events`-Callbacks und `ChartEventListener`-Implementierungen gesendet; der Zustandssnapshot des Charts ändert sich nicht und der Treffer geht nicht in die Zustandsvergleichs-Batches ein. `klinegp` und `klinegp-gpui` reexportieren `SmolStr`, `CustomHotkeyBinding` und `HotkeyBindingError`.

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

### Marker-Tastaturnavigation

- `HotkeyAction::PreviousMarker` (Standard `[`) und `HotkeyAction::NextMarker` (Standard `]`) laufen durch die Marker, die im jüngsten Szenenlayout platziert sind **und** ein `MarkerDetail` tragen. Alle platzierten Formen (`Bubble`, `Dot`, `Flag`) und alle Bereiche nehmen teil; nicht platzierte, übersprungene, außerhalb des Sichtbereichs liegende oder detail-lose Marker sind keine Kandidaten.
- Kandidaten sind nach Ankerzeit (`time_ms`) aufsteigend geordnet; bei Gleichstand bleibt die Host-Listenreihenfolge erhalten. Bereichsreihenfolge, Form und Layoutreihenfolge beeinflussen die Navigationsreihenfolge nicht. Die Navigation läuft an beiden Enden um; bei einem einzigen Kandidaten wählen beide Richtungen ihn aus.
- Ist `active_marker` in der Kandidatenmenge, wählt Next den folgenden Eintrag und Previous den vorherigen. Ohne aktiven Marker oder wenn die aktive ID veraltet bzw. nicht in der Menge ist, wählt Next den ersten Eintrag und Previous den letzten.
- Die Auswahl setzt `active_marker = Some(id)`, löscht `hovered_marker`, erhöht die UI-Revision (der Szenen-Cache-Schlüssel ändert sich, sodass das nächste Prepaint neu baut) und fordert ein Neuzeichnen an, dann sendet sie genau ein `MarkerInteractionChanged` über den bestehenden Marker-Ereignispfad. Sie schreibt keine Overlay-Historie und ändert weder Viewport noch Overlays, aktives Werkzeug, Theme oder Markerliste.
- Ohne Szene, ohne platzierten Kandidaten oder ohne detail-tragenden Marker liefert die Aktion `false` und die Taste wird nicht verbraucht, sodass die normale Verarbeitung weiterläuft. Der Parameterdialog und die Hex-Eingabe des Stilpanels verbrauchen Tastatureingaben vor Hotkeys, sodass `[`/`]` nicht navigieren, solange sie aktiv sind; bei aufgeklapptem gruppiertem Werkzeugleistenmenü navigieren `[`/`]` weiterhin (und wählen einen Marker aus), die angeheftete Karte bleibt jedoch verborgen (`marker_cards_allowed` ist falsch, solange Parameterdialog, gruppiertes Menü oder Stilpanel offen sind). Angeheftete Karten folgen den bestehenden Regeln `marker_cards_allowed` und Eingabe-Rückzug, und der aktive Marker bleibt ausgewählt, wenn Karten verborgen sind.
- Die standardmäßigen `[`/`]`-Bindungen liegen in der impliziten Standardschicht: `default_action_for` liefert sie, wenn `builtin_enabled` wahr ist, `HotkeyBindings::with_builtin_enabled(false)` schaltet sie ab (angewendet über `set_hotkeys` oder `ChartConfig.hotkeys`), und ein explizites `with_binding` für dieselbe Taste (etwa das Umbelegen von `]` auf `PreviousMarker`) überschreibt den Standard und funktioniert weiterhin, wenn die integrierten Standards deaktiviert sind. Es gibt keine programmatische API zum Öffnen/Auswählen von Markern; konfigurieren Sie Tasten über `HotkeyBindings::with_binding` oder senden Sie ein GPUI-Tastenereignis. TUI-Hosts implementieren diese Navigation nicht (siehe [Terminal-TUI](terminal.md)).

## Dialoge, Menüs und Tastatur der gruppierten Werkzeugleiste

- Die Bearbeitung im Parameterdialog hat Vorrang vor Hotkeys. Solange der Dialog offen ist, nimmt er getippte Eingaben an, einschließlich eines führenden Minuszeichens in einem leeren Feld für eigene Indikatoren, und unterstützt Bestätigen, Abbrechen und Fehleranzeige.
- Wenn das gruppierte Werkzeugleistenmenü aufgeklappt ist und der Chart-Wrapper Fokus hat, durchlaufen Pfeiltasten ohne Modifikatoren, `Home`/`End` oder `Tab`/`Shift+Tab` die ausstehende Hervorhebung im Menü, ohne den Fokus aus dem Chart-Wrapper zu bewegen; `Enter`/`Space` bestätigen das hervorgehobene Werkzeug, `Escape` klappt das Menü ein, und `Enter`/`Space` ohne Hervorhebung bestätigt nichts.
- Ein Klick mit der Maus auf eine Gruppentaste oder einen Menüeintrag setzt den Fokus auf den Chart-Wrapper zurück, sodass die Tastaturbedienung sofort weitergehen kann.
- Solange das Menü aufgeklappt ist, wechselt das Überfahren einer anderen Gruppentaste das Menü; der erste Klick nach einem Hover-Wechsel pinnt es als normales Aufklappen fest, und ein zweiter Klick klappt es ein. Wenn das Menü geschlossen ist, klappt Hover es nicht auf.

## Interaktionsrangfolge, Fokus und Barrierefreiheit

- Die Interaktion mit Ereignismarkierungen weicht dem aktiven Zeichenwerkzeug, Overlay-Objekten oder -Griffen, einer laufenden Zeichen- oder Zieh-Sitzung, dem Ziehen eines Trennbalkens, dem Parameterdialog, dem Stilpanel und dem aufgeklappten gruppierten Menü.
- Verliert der Chart den Fokus (`FocusLost`), endet ein Trennbalken-Zug und Dialog- sowie Menüzustand plus jede laufende Zeiger-Sitzung werden geleert.
- Das Verlassen des Zeigers löscht Fadenkreuz und Hover-Zustand und setzt laufende Interaktions-Transienten zurück; ein angeheftetes Markierungsdetail bleibt offen, und ein gehaltenes Ziehen mit der linken Taste sendet kein `Leave`.
- `Tab` kann den Chart fokussieren; `accessibility_summary() -> SharedString` liefert eine lokalisierte Zusammenfassung von Symbol, Periode, Balkenzahl, Overlay-Anzahl, Auswahl, aktivem Werkzeug und Theme; das Tastaturaktions-Mapping gilt nur, solange der Chart Fokus hat.

## Ansichtsverknüpfung (`ChartLinkGroup`)

`ChartLinkGroup` ist ein nur in GPUI verfügbarer, vom Host erstellter gemeinsamer Handle, der das sichtbare Zeitfenster und Fadenkreuz des **Hauptbereichs** (`PaneId(0)`) über die Mitglieds-`KLineChartView`-Entitäten spiegelt. Er fügt keine Abhängigkeiten und keinen globalen Zustand hinzu.

- **API:** `ChartLinkGroup::new()` erstellt eine leere Gruppe, `member_count()` meldet ihre lebenden Mitglieder (bereinigt freigegebene Ansichten lazy), und `Default` liefert eine leere Gruppe. Der Handle ist `Clone`, und jeder Klon teilt eine Mitgliedschaftstabelle; er ist `!Send`/`!Sync` (`Rc<RefCell<...>>`) und darf nur im GPUI-Hauptthread verwendet werden. Ansichten stellen `link_group() -> Option<&ChartLinkGroup>` und `set_link_group(Option<ChartLinkGroup>, cx) -> bool` bereit. `klinegp-gpui` definiert den Typ und `klinegp` re-exportiert ihn.
- **Mitgliedschaft:** Die Gruppe speichert nur `WeakEntity<KLineChartView>`-Mitglieder, sodass sie nie die Lebensdauer einer Ansicht verlängert; freigegebene Mitglieder werden lazy bei der nächsten Mitgliedschaftsoperation oder Synchronisierung entfernt. Es gibt kein globales Register: Der Host erstellt die Gruppe und gibt Klone weiter. Wird dieselbe geteilte Gruppe übergeben, liefert die Methode `false`; eine andere Gruppe meldet die Ansicht von der alten ab und in der neuen an; `None` verlässt die aktuelle Gruppe. Beitritt/Wechsel/Verlassen sind passiv — sie kopieren nicht sofort Viewport- oder Fadenkreuzzustand (das aktuelle Fenster wird zur Basislinie), benachrichtigen nicht und ändern weder `ChartState` noch Szenen-Cache. Die Gruppe ist nicht Teil einer `ChartEvent`-Nutzlast, wird nicht serialisiert und nicht in Workspace-Snapshots gespeichert.
- **Umfang:** Nur das sichtbare Zeitfenster und Fadenkreuz des Hauptbereichs werden verknüpft. Andere Bereiche, Overlay-Objekte, Markerliste/Hover/Aktiv/Detailkarten, Auswahl, aktives Werkzeug, Historie, Theme, Indikatoren und Locale werden nicht verknüpft. KLineGP implementiert `ChartLinkGroup` nicht für die TUI.
- **Auslöser:** Jede **lokale** Änderung am sichtbaren Zeitfenster oder Fadenkreuz des Hauptbereichs sendet nach der lokalen Zustandsaktualisierung der Ansicht und deren eigenen Ereignissen an die übrigen Mitglieder. Dazu gehören Zeiger-/Rad-Gesten, `set_viewport`, Scroll-/Zoom-APIs, Daten- und Echtzeit-Updates, Fenster- oder Layoutgrößenänderungen, die die Zeichenflächenbreite des Hauptbereichs ändern, Maximieren/Wiederherstellen von Bereichen, Umschalten der kompakten Preisachse und automatische Auto-Follow-Verschiebungen. Nur eine echte Snapshot-Änderung wird gesendet; ein unverändertes Fenster/Fadenkreuz nicht. Ansichten außerhalb einer Gruppe sind nicht betroffen.
- **Zeitfenster-Abbildung:** Die linken/rechten Ränder der Hauptbereich-Zeichenfläche der Quelle werden über `x_to_index` auf kontinuierliche Indizes und über `Series::float_index_to_time` der Quelle auf `[t_left, t_right]` abgebildet (endlich mit `t_right > t_left`, sonst wird die Runde übersprungen). Das Ziel bildet diese Zeiten über sein eigenes `Series::time_to_float_index` auf `j_left`/`j_right` ab (endlich, `j_right > j_left`); dann gilt `bar_width = target_plot.width / (j_right - j_left)` und `right = j_right`, wobei das eigene `right_padding_ratio` des Ziels erhalten bleibt. Ist die umgerechnete `bar_width` nicht endlich oder außerhalb von `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`, wird dieses Mitglied vollständig übersprungen — Werte werden nicht in eine verzerrte Ansicht geklemmt. Andernfalls wendet das Ziel dieselbe `clamp_viewport`/`is_auto_follow`-Berechnung wie bei einer normalen Viewport-Änderung über den internen Verknüpfungs-Übernahmepfad an (nicht den öffentlichen `set_viewport`-Broadcast-Pfad); es kopiert nicht das Auto-Follow-Flag der Quelle und akzeptiert bei kürzeren Zieldaten als dem Quellfenster sein eigenes geklemmtes Ergebnis.
- **Fadenkreuz-Abbildung:** Der Balkenzeitstempel `ts` des Quell-Fadenkreuzes wird im Ziel über den **enthaltenden Balken** lokalisiert: der größte Index `i` mit `ts_i <= t` (also liegt `t` in `[ts_i, ts_{i+1})` oder auf/nach dem letzten Balken). Liegt `t` vor dem ersten Balken des Ziels oder ist das Ziel leer, wird das Zielfadenkreuz gelöscht. Die Mitte des Zielbalkens muss unter dem angewendeten Viewport innerhalb der Ziel-Hauptzeichenfläche liegen; andernfalls wird das Zielfadenkreuz gelöscht, damit kein veraltetes Fadenkreuz zurückbleibt. Die y-Koordinate ist `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height`; ein nicht endliches Ergebnis löscht das Zielfadenkreuz. Ein Quell-Fadenkreuz von `None` (Zeiger-Verlassen, Fokusverlust, Escape, manuelles Löschen) löscht das Fadenkreuz jedes Mitglieds. Nur geänderter Zielzustand wird angewendet.
- **Anwenden und Ereignisse:** Peers wenden nur geänderten Zustand über ihren internen verknüpften Einstieg an und folgen dem normalen `cx.notify()`- + `ChartState`-Pfad; sie senden ihre eigenen bestehenden `VisibleRangeChanged`/`CrosshairChanged`-Ereignisse einmal pro geänderter Art (eine Runde, die beide ändert, verschmilzt zu einem Zustands-Batch, `VisibleRangeChanged` vor `CrosshairChanged`). Eine verknüpfte Übernahme sendet nie `ViewportAction` und sendet nie an die Quelle zurück; die eigenen Ereignisse der Quelle werden einmal gesendet, bevor Peers aktualisiert werden. Die `ChartEvent`-Varianten sind unverändert (weiterhin 16). Listener-Callbacks bleiben synchrone Broadcasts, daher können Peer-Ereignisse während der Operation der Quelle gesendet werden; Callbacks dürfen dieselbe Ansicht nicht synchron verändern (bestehende Regel).
- **Keine Rückkopplungsschleife:** Die Gruppe trägt einen `syncing`-Guard, der für die Runde gehalten wird (RAII, auch bei Unwind zurückgesetzt). Solange er aktiv ist, werden Broadcast-Anfragen von Mitgliedern, die gerade synchronisiert werden, ignoriert; vor der Aktualisierung von Peers erstellt die Gruppe einen Snapshot ihrer schwachen Mitglieder und gibt die interne Ausleihe frei, sodass ein Peer-Pfad, der die Mitgliedschaft abfragt, nicht erneut in den `RefCell` eintreten kann. Jedes Mitglied wird pro Runde höchstens einmal angewendet.
- **Fehler und Beitritt:** Ein ungültiges Ziel, eine während der Runde freigegebene Ansicht, eine fehlende wirksame Hauptbereich-Zeichenfläche, eine leere Ziel-`Series` oder eine fehlgeschlagene Zeit-/Index-Umrechnung überspringt das Mitglied ohne Fehler und ohne die anderen Mitglieder zu unterbrechen. Schlägt die Viewport-Umrechnung fehl, wird das Mitglied für die gesamte Runde übersprungen — einschließlich des Nicht-Löschens eines veralteten Fadenkreuzes in dieser Runde. Eine Quelle ohne gültige Hauptbereich-Zeichenfläche sendet nichts. Der Beitritt zu einer Gruppe ist passiv, sodass ein Beitritt nie einen vorhandenen Viewport oder ein Fadenkreuz kopiert.

## Touch und schmale Bildschirme

- Unter 960 px oder bei grobem Zeiger schalten das Terminal der Dokumentationsstartseite und die eingebettete Vorschau auf das Touch-Layout um, und Host-Steuerelemente (Wiedergabe/Pause, Theme, Periode, Geschwindigkeit, Zurücksetzen) steuern das eingebettete iframe; die vollständige Demo selbst hat kein Touch-Layout.
- Das iframe behält einen festen logischen Viewport von 1280×596 und skaliert proportional, sodass Berührungen den Chart im Frame nicht direkt bedienen.
- Für direkte Chart-Interaktion ist die vollständige Demo erforderlich; siehe [Web-Demo](web-demo.md).

## Grenzen

- `with_binding` bildet Tasten nur auf vordefinierte `HotkeyAction`-Varianten ab. `with_custom_binding` führt keine beliebigen Callbacks im Chart aus und ändert den Zustand nicht direkt, sondern sendet `ChartEvent::CustomHotkey` an Host-Listener, die die Aktion ausführen. Beliebige Tastensequenzen oder globale OS-Hotkeys gibt es weiterhin nicht.
- Die Marker-Tastaturnavigation wählt nur einen aktiven Marker unter platzierten, detail-tragenden Markern aus; sie hat keine programmatische Öffnungs-API, keinen Tab-Fokus und keine Barrierefreiheitssemantik pro Marker.
- `ChartLinkGroup` verknüpft nur das Zeitfenster und Fadenkreuz des Hauptbereichs von GPUI-Ansichten in einem Prozess: Es synchronisiert keine anderen Bereiche, Overlays, Marker, Auswahl, Werkzeuge, Themes, Indikatoren oder Historie, hat keine fenster-/prozessübergreifende Unterstützung und kein globales Register, und die TUI implementiert es nicht. Der Beitritt ist passiv, und fehlgeschlagene Umrechnungen überspringen das Mitglied, statt in einen verzerrten Zustand zu klemmen.
- Modifikatoren müssen exakt passen; es gibt kein teilweises oder Präfix-Matching.
- Die gruppierte Werkzeugleiste hat keine eigenen Gruppen, Neuanordnung oder Suche.
- Es gibt keinen programmatischen Tastatur-Fokus-Trap, der jedes Steuerelement einzeln durchläuft.
- Touch- und Schmalbildschirm-Interaktion wird nur von den Vorschau-Hosts bereitgestellt, nicht von der Chart-Ansicht selbst.
- Standard-Bearbeitungsbindungen werden nicht von `bindings()` zurückgegeben; sie überschreiben weder explizite noch eigene Bindungen, und die ältere Aktion `DeleteSelectedOverlay` hat in 0.7.0 keine Standardtaste.
- Es gibt keinen eingebauten Inline-Texteditor und keinen IME-Eingabepfad; die Textbearbeitung wird über die Host-Modal-Anfrage- und Rückmeldungs-APIs bereitgestellt (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`).

## Verwandte Themen

- [Konfiguration & Layout](api-config.md) — `ChartConfig.hotkeys` und weitere Ansichts-Konfigurationsfelder.
- [Zeichnen & Overlays](overlays.md) — Zeichnen, Auswahl, Ziehen und Werkzeugleisten-Steuerelemente.
- [Ereignismarkierungen](markers.md) — Hover, Anheften und Escape-Aufhebung von Markierungen.
- [Web-Demo](web-demo.md) — Touch-Layout und Host-Steuerelemente der eingebetteten Vorschau.
- [Ereignisse](events.md) — `CrosshairChanged` und die anderen Chart-Ereignisse.
