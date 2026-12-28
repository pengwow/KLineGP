---
title: Interaktion & Tastenkürzel
description: Interaktion mit Zeiger, Rad und Tastatur, Standard-Hotkey-Bindungen, Tastaturnavigation in Dialogen und Werkzeugleiste sowie Interaktionsrangfolge.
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
- Ein Klick außerhalb des aufgeklappten gruppierten Werkzeugleistenmenüs klappt es ein; das Stilpanel, der Parameterdialog und das aufgeklappte gruppierte Menü erhalten Vorrang vor Klicks auf den Chart.
- `CandleBarClicked` wird bei einem Linksklick auf eine Kerze im Hauptbereich ausgelöst, der die Schwellenwert- und Trefferprüfungen besteht: Das Haupt-Preis-Pane muss sichtbar sein, Druck und Loslassen müssen denselben Haupt-Kerzen-Slot und dasselbe Pane treffen, und der Zeiger darf sich höchstens `DRAG_START_THRESHOLD_PX` (3 logische px) bewegen; deaktiviertes Zoomen oder Scrollen unterdrückt die Klickbenachrichtigung nicht. Leere Bereiche, Achsen, Legende, ein aktives Overlay-Werkzeug/eine Sitzung, Marker-Bubbles, die Overlay-Werkzeugleiste, der Parameterdialog, gruppierte Menü-/Stilpanel-Popups, das Wiederholungs-Banner, Trennbalken, ein aktiver Marker und ein ausgeblendetes Haupt-Pane lösen nichts aus.
- Mausrad-Zoom und Links-Drag-Pan lösen `ViewportAction` nach den Zustandsereignissen (nach `VisibleRangeChanged`) aus, wenn sie den Viewport tatsächlich ändern. Mausrad-Zoom ist `Zoom` auf dem vom Zeiger getroffenen sichtbaren Pane; Links-Drag-Pan ist `Scroll` auf dem Pane, auf dem die Taste gedrückt wurde (Rückfall auf das getroffene Pane). Tastatur `Plus`/`Minus` löst `Zoom` aus, Links-/Rechts-Pfeiltasten / `PageUp` / `PageDown` / `Home` / `End` lösen `Scroll` auf dem ersten sichtbaren Pane des wirksamen Layouts aus; `ViewportActionKind` ist `{ Zoom, Scroll }`. Deaktivierte Schalter und wirkungslose Gesten lösen keine `ViewportAction` aus.
- Das Ziehen eines Bereichstrennbalkens löst während des Ziehens kein `PanesChanged` aus; bei Loslassen, Maus-Austritt, der das Ziehen beendet, oder Fokusverlust wird zuerst `PanesChanged` nur dann ausgelöst, wenn sich ein Verhältnis geändert hat, und dann genau ein `PaneDividerDragged` (`divider_index` entspricht `resizing_divider()`). Ein Loslassen ohne Bewegung löst nur `PaneDividerDragged` aus.

## Schalter für Zoom und Schwenken zur Laufzeit

`ChartConfig.zoom_enabled` und `ChartConfig.scroll_enabled` sind beide standardmäßig `true` und steuern nur Benutzergesten und Tastenkürzel-Aktionen:

- `zoom_enabled`: das Mausrad und die Aktionen `HotkeyAction::ZoomIn` / `ZoomOut`, einschließlich eigener Bindungen.
- `scroll_enabled`: Schwenken mit Links-Ziehen, Tastaturnavigation mit Pfeiltasten / `PageUp` / `PageDown` / `Home` / `End` und die Aktionen `HotkeyAction::Scroll*`, einschließlich `ScrollToRealTime`.
- Ist ein Schalter aus, ändert die entsprechende Eingabe den Viewport oder Auto-Follow nicht und liefert ohne aktive Overlay-Sitzung unverbraucht zurück. Programmgesteuertes `zoom_at_*`, `scroll_*` und `set_viewport` funktioniert immer. Deaktiviertes Zoomen oder Scrollen deaktiviert nur die jeweiligen Gestenaktionen und hebt die `CandleBarClicked`-Benachrichtigung nicht auf.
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
| `DeleteSelectedOverlay` | Das ausgewählte Overlay löschen, wenn es nicht gesperrt ist. |
| `ToggleTheme` | Zwischen dunklem und hellem Basis-Theme umschalten und Überschreibungen behalten. |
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
| `Delete` | `DeleteSelectedOverlay`: wirkt nur, wenn ein ausgewähltes Overlay entsperrt ist. |

- `ScrollToRealTime` und `ToggleTheme` haben keine Standardbindung; binden Sie sie über eigene Bindungen an Tasten.
- Tastaturverschieben bewegt pro Schritt `KEYBOARD_PAN_FRACTION = 0.1` der Zeichenflächenbreite, und Tastaturzoomen multipliziert oder dividiert mit `KEYBOARD_ZOOM_FACTOR = 1.2`; beides sind Konstanten der Kern-Zustandsmaschine.

### Eigene Bindungen und Ersetzen zur Laufzeit

- Eine Bindung kombiniert eine `HotkeyKey`, einen `Modifiers`-Wert und eine `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` erstellt sie. Für eine Übereinstimmung müssen alle fünf Modifikator-Flags (`control`, `alt`, `shift`, `platform`, `function`) exakt passen.
- `HotkeyBindings::new()` startet mit aktivierten integrierten Tasten und ohne eigene Bindungen. `with_builtin_enabled(bool)` steuert, ob die integrierte Navigation läuft, wenn keine eigene Bindung passt; `with_binding(...)` hängt eine Bindung an und liefert einen neuen Wert; wenn dieselbe Taste und dieselben Modifikatoren mehrfach gebunden sind, gewinnt die zuletzt angehängte Bindung; `bindings()` liefert die Liste und `action_for(key, modifiers)` löst eine Übereinstimmung auf.
- `ChartConfig.hotkeys` setzt die Anfangsbindungen; `hotkeys()` liest den aktuellen Wert und `set_hotkeys(hotkeys) -> bool` ersetzt ihn zur Laufzeit und liefert `false` bei gleichem Wert.
- Das Abgleichen geschieht nach der Bearbeitung im Parameterdialog und vor der Eingabe-Zustandsmaschine des Kerns. Wenn integrierte Tasten deaktiviert sind und keine eigene Bindung passt, läuft die integrierte Navigation nicht.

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

## Touch und schmale Bildschirme

- Unter 960 px oder bei grobem Zeiger schalten das Terminal der Dokumentationsstartseite und die eingebettete Vorschau auf das Touch-Layout um, und Host-Steuerelemente (Wiedergabe/Pause, Theme, Periode, Geschwindigkeit, Zurücksetzen) steuern das eingebettete iframe; die vollständige Demo selbst hat kein Touch-Layout.
- Das iframe behält einen festen logischen Viewport von 1280×596 und skaliert proportional, sodass Berührungen den Chart im Frame nicht direkt bedienen.
- Für direkte Chart-Interaktion ist die vollständige Demo erforderlich; siehe [Web-Demo](web-demo.md).

## Grenzen

- Hotkeys werden nur auf die vordefinierten `HotkeyAction`-Varianten abgebildet; es gibt keine beliebige Callback-Registrierung, keinen globalen Hotkey und keine Mehrfachtasten-Sequenz.
- Modifikatoren müssen exakt passen; es gibt kein teilweises oder Präfix-Matching.
- Die gruppierte Werkzeugleiste hat keine eigenen Gruppen, Neuanordnung oder Suche.
- Es gibt keinen programmatischen Tastatur-Fokus-Trap, der jedes Steuerelement einzeln durchläuft.
- Touch- und Schmalbildschirm-Interaktion wird nur von den Vorschau-Hosts bereitgestellt, nicht von der Chart-Ansicht selbst.

## Verwandte Themen

- [Konfiguration & Layout](api-config.md) — `ChartConfig.hotkeys` und weitere Ansichts-Konfigurationsfelder.
- [Zeichnen & Overlays](overlays.md) — Zeichnen, Auswahl, Ziehen und Werkzeugleisten-Steuerelemente.
- [Ereignismarkierungen](markers.md) — Hover, Anheften und Escape-Aufhebung von Markierungen.
- [Web-Demo](web-demo.md) — Touch-Layout und Host-Steuerelemente der eingebetteten Vorschau.
- [Ereignisse](events.md) — `CrosshairChanged` und die anderen Chart-Ereignisse.
