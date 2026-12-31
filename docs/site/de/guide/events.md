---
title: Ereignisse
description: Die sechzehn ChartEvent-Varianten (zehn Ereignisse im Zustands-Batch, Gesten-/Aktionsereignisse, CustomHotkey und die beiden Host-Modal-Textbearbeitungsereignisse), feste Dispatch-Reihenfolge, ChartEventListener und Basislinien-Semantik dynamischer Abonnements.
---

# Ereignisse

KLineGP benachrichtigt Host-Code über 16 `ChartEvent`-Varianten. Zehn Varianten melden Änderungen des öffentlichen Zustands und bilden den Zustands-Batch fester Reihenfolge, der synchron nach dem Anwenden einer Änderung verteilt wird, sodass Callbacks einen konsistenten Snapshot sehen. `ViewportAction`, `CandleBarClicked` und `PaneDividerDragged` sind Gesten-/Aktionsereignisse, die nach den Zustandsereignissen angehängt werden; `CustomHotkey` wird separat gesendet, wenn eine eigene Hotkey-Bindung greift; `OverlayTextEditRequested` und `OverlayTextEditClosed` schließen den Kreis der Host-Modal-Textbearbeitung. Ereignisse tragen nur öffentliche Werte, nie eine Entität oder eine veränderbare Referenz. `ChartEvent` ist `#[non_exhaustive]`; ein `match` außerhalb des definierenden Crates muss daher einen `_`-Zweig enthalten.

## Ereignismodell

- Eine `ChartEvent`-Nutzlast enthält nur öffentliche Werte: geänderte Zustandswerte bei Zustandsereignissen oder die Aktions-`id` der Bindung (`SmolStr`, reexportiert von `klinegp` und `klinegp-gpui`) bei `CustomHotkey`. Sie enthält niemals ein `KLineChartView`, einen Entity-Handle oder eine veränderbare Referenz.
- Eine Operation kann mehrere Ereignisse erzeugen (zum Beispiel kann das Hinzufügen eines Overlays sowohl die Liste als auch die Auswahl ändern). Sie werden in fester Reihenfolge zugestellt.
- Ist kein Listener-Callback registriert, führt die Ansicht weder Snapshot noch Vergleich durch, sodass auf dem Leerlaufpfad kein Overhead entsteht.
- Ereignisse des Zustands-Batches werden nur nach einer echten Änderung ausgelöst: Setzen eines gleichen Werts oder eine zustandsneutrale Anfrage erzeugt keine Ereignisse. Aktionsereignisse (`CustomHotkey`, `OverlayTextEditRequested`, `OverlayTextEditClosed`) sind Benachrichtigungen und werden bei der auslösenden Operation ohne Vergleich von Zustands-Snapshots gesendet.

## Ereignisse

| Variante | Nutzlast | Auslösung |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | Viewport, Auto-Follow-Flag, sichtbarer Hauptbereich oder Serienlänge haben sich geändert. `range` ist der sichtbare Bereich von `PaneId(0)` einschließlich Overscan und ist vor dem Layout `None`; `bar_count` enthält einen entstehenden Balken. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | Der eingerastete Fadenkreuzzustand hat sich geändert, einschließlich des Zurücksetzens auf `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay-Liste, Anker, Stil, Text, Sperre oder Sichtbarkeit haben sich geändert. Die Nutzlast ist eine Kopie jedes Overlays einschließlich verborgener und gesperrter Overlays, in Zeichenreihenfolge. Reine Auswahl- oder Aktivwerkzeugänderungen lösen es nicht aus. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | Die Primär- oder Mehrfachauswahl hat sich geändert, einschließlich der Abwahl. `selected_overlays` ist nach Zeichenreihenfolge sortiert; `selected_overlay` ist die Primär-ID. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | Das aktive Zeichenwerkzeug hat sich geändert, einschließlich der Rückkehr in den Auswahlmodus (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | Die Markerliste hat sich durch `replace_markers` oder `clear_markers` tatsächlich geändert. Die Nutzlast ist eine Kopie aller Marker in Host-Reihenfolge. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | Der Hover-Vorschau- oder angeheftete Detailzustand hat sich geändert, einschließlich des Zurücksetzens und wenn die Tastaturnavigation mit `PreviousMarker`/`NextMarker` einen aktiven Marker auswählt. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | Der Echtzeit-Abonnementstatus hat sich tatsächlich geändert: Start oder Stopp, Erfolg oder Fehler des Abonnements, Schließen des Kanals oder automatisches Aufräumen durch Laden, Wechsel oder Datenaustausch. Wird pro tatsächlicher Statusänderung einmal ausgelöst. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | Das konfigurierte Pane-Layout hat sich tatsächlich geändert. Verglichen werden Pane-Anzahl und -Reihenfolge, `id`, `kind` und `height_ratio` jedes Panes sowie das maximierte Pane; reine Änderungen an `y_axes` oder `indicators` lösen es nicht aus. `panes` ist das vollständige konfigurierte Layout, auch während ein Pane maximiert ist, und `maximized` meldet das temporär maximierte Pane separat. |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | Die Verfügbarkeit oder Stapeltiefe der Overlay-Bearbeitungshistorie hat sich nach einer Bearbeitung, einem Rückgängigmachen, Wiederholen, Löschen der Historie oder einer Workspace-Wiederherstellung geändert. Die Fähigkeitsbits melden nur nichtleere Stapel und schließen keine vorübergehenden Sperren wie Parameterdialog, Textbearbeitung oder Zeigergeste ein. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Eine Zoom- oder Scroll-Aktion hat den horizontalen Viewport tatsächlich geändert. Wird nach Zustandsereignissen (nach `VisibleRangeChanged`) mit einem Ereignis pro Aktion zugestellt. `ViewportActionKind` ist `{ Zoom, Scroll }`. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | Der Benutzer klickt mit der linken Taste auf eine Kerze im Haupt-Pane: Druck und Loslassen müssen denselben Haupt-Kerzen-Slot und dasselbe Pane innerhalb von `DRAG_START_THRESHOLD_PX` (3 logische px) treffen. `data_index` enthält einen entstehenden Balken und `bar` entspricht der aktuellen `Series` zum Ereigniszeitpunkt. Leere Bereiche, Achsen, andere Panes, Treffer auf Legende/Overlay/Marker/Toolbar/Dialog/Popups, ein Teiler sowie ein aktives Overlay-Werkzeug oder eine aktive Sitzung lösen nichts aus. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | Der Benutzer hat einen Pane-Teiler-Drag beendet (Maus-Loslassen, Maus-Austritt, der den Drag beendet, oder Fokusverlust). Wird pro Drag genau einmal ausgelöst; `divider_index` entspricht `resizing_divider()` und `left` / `right` sind die benachbarten Pane-IDs zu Drag-Beginn. Während des Drags wird kein `PanesChanged` ausgelöst; am Ende kommt zuerst `PanesChanged` nur dann, wenn sich ein Verhältnis tatsächlich geändert hat, danach `PaneDividerDragged`. |
| `CustomHotkey` | `{ id: SmolStr }` | Die Kombination aus `CustomHotkeyBinding` (`with_custom_binding`) hat gegriffen, außerhalb der modalen Auswertung/des `with_binding`-Verbrauchs. Wird separat gesendet; nicht Teil des Zustands-Snapshot-Batches. |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | Der Host-Modal-Rückmeldepfad für die Textbearbeitung hat die Bearbeitung für ein vorhandenes, sichtbares, entsperrtes textuelles Overlay begonnen (`begin_overlay_text_edit` oder Doppelklick). Die Ansicht wartet darauf, dass der Host `commit_overlay_text_edit` oder `cancel_overlay_text_edit` aufruft, und erstellt keinen Inline-Editor. |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | Eine Textbearbeitungssitzung wurde beendet. `committed: true` nur nach einem erfolgreichen Commit, der den Text geändert hat; Abbruch, unveränderter Commit, Escape, Klick außerhalb, Löschen/Ausblenden/Sperren des Objekts und Workspace-Wiederherstellung senden `committed: false`. Wird pro Sitzung immer genau einmal ausgelöst, nach etwaigen Zustandsereignissen derselben Operation. |

## Dispatch-Reihenfolge und Regeln

- Die feste Reihenfolge im Zustands-Batch ist `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`.
- `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `OverlayTextEditRequested` und `OverlayTextEditClosed` sind Aktionsereignisse, die nach den Zustandsereignissen derselben Operation angehängt werden (bei einem Commit: `HistoryChanged` und `OverlaysChanged`, danach `OverlayTextEditClosed { committed: true }`). `CustomHotkey` wird separat gesendet, wenn ein Hotkey aus `with_custom_binding` greift.
- Ein Teiler-Drag löst während des Ziehens kein `PanesChanged` aus. Bei Loslassen durch den Benutzer, Maus-Austritt, der den Drag beendet, oder Fokusverlust wird zuerst `PanesChanged` ausgelöst, wenn sich ein Verhältnis tatsächlich geändert hat, und danach genau ein `PaneDividerDragged`; ein Loslassen ohne Bewegung löst nur `PaneDividerDragged` aus. Ein programmatisches Beenden oder Abbrechen beendet den Drag ohne `PaneDividerDragged`.
- Solange eine Textbearbeitung auf den Host wartet, brechen Escape oder Klick außerhalb ab und senden ein `OverlayTextEditClosed { committed: false }`; ein Fokusverlust behält den Bearbeitungszustand, damit das Host-Modal per Commit oder Abbruch abschließen kann, und andere Gesten sind blockiert. Löschen, Ausblenden oder Sperren des Objekts bricht die Bearbeitung im selben Batch wie das resultierende `OverlaysChanged`/`SelectionChanged` ab. Eine erfolgreiche Workspace-Wiederherstellung löscht die Bearbeitungshistorie und sendet `HistoryChanged`, `OverlaysChanged`/`SelectionChanged` je nach Fall und danach `OverlayTextEditClosed { committed: false }`, falls eine Bearbeitung ausstand. Eine fehlgeschlagene Wiederherstellung ändert nichts und sendet nichts.
- Die Verteilung ist synchron und sendet in Registrierungsreihenfolge an `subscribe_chart_events`-Abonnements ebenso wie an `ChartEventListener`-Handler, einschließlich `CustomHotkey`.
- Callbacks sollten schnell zurückkehren und dürfen die aktuelle Ansicht nicht synchron verändern oder eine wiedereintretende Aktualisierung derselben Entität auslösen.
- Der Ereignis-Snapshot speichert nur die Marker-Revision und die Hover-/Aktiv-Marker-IDs, sodass ein Host, der `replace_markers` nie aufgerufen hat, keine Marker-Ereignisse erhält.

## Marker, Tastaturnavigation und verknüpfte Ansichten

- 0.8.0 behält dieselben 16 `ChartEvent`-Varianten. `MarkersChanged` trägt die vollständigen `ChartMarker`-Werte, sodass seine Nutzlast das neue Feld `pane` und `style` `{ color, shape }` enthält; eine neue Marker-Ereignisart gibt es nicht.
- Die Tastaturnavigation für Marker (`HotkeyAction::PreviousMarker` / `NextMarker`, Standard `[`/`]`) wählt einen aktiven Marker aus, löscht den Hover und sendet genau ein `MarkerInteractionChanged` über den normalen Zustands-Batch-Pfad. Sie sendet nie `MarkersChanged`, `SelectionChanged`, `ViewportAction` oder `HistoryChanged`; ohne navigierbares Ziel wird die Taste nicht verbraucht und nichts gesendet. Marker ohne `MarkerDetail` sind nie Navigationsziele.
- Eine `ChartLinkGroup` fügt keine Ereignisvariante hinzu. Nach einer lokalen Viewport- oder Fadenkreuzänderung schließt die Quellansicht zuerst ihre eigene Zustandsaktualisierung ab und sendet ihre eigenen Ereignisse; Peers in der Gruppe übernehmen dann den verknüpften Zustand über ihren normalen internen Pfad und senden jeweils ihre eigenen bestehenden `VisibleRangeChanged`/`CrosshairChanged`-Ereignisse genau wie bei einer lokalen Änderung (Viewport- und Fadenkreuzänderungen einer Verknüpfungsrunde verschmelzen zu einem Zustands-Batch, mit `VisibleRangeChanged` vor `CrosshairChanged`). Eine verknüpfte Übernahme sendet nie `ViewportAction`, sendet nie an die Quelle zurück und löst keine Rückkopplungsschleife aus.
- Der verknüpfte Zustand wird nicht in Ereignis-Nutzlasten übertragen: `ChartLinkGroup` ist ein hostseitiger Handle (nicht serialisiert, nicht in `workspace_store`, nicht Teil von `ChartEvent`). Ereignisse für einen Peer werden synchron während der Operation der Quelle gesendet, daher gilt die bestehende Regel: Ein Callback darf die Ansicht nicht synchron verändern oder eine wiedereintretende Aktualisierung derselben Entität auslösen.
- Die TUI hat keine `HotkeyAction`-Markernavigation und keine `ChartLinkGroup`; keine der beiden Mechanismen ändert die Ereignismenge im Terminal-Renderer.

## Listener und Abonnements

`ChartEventListener` ist eine klonbare Callback-Tabelle. Klone teilen dieselbe Tabelle, sodass das Hinzufügen oder Entfernen von Handlern an einem Klon auch die an einer Ansicht installierte Kopie beeinflusst. Die Ausnahme ist `with_handler`: Es baut einen neuen Listener mit nur diesem Handler und lässt den ursprünglichen Listener und seine Klone unverändert.

| Methode | Verhalten |
|---|---|
| `ChartEventListener::new()` | Erstellt einen leeren Listener, der keine Ereignisse erhält. |
| `with_handler(handler)` | Liefert einen neuen Listener, der nur diesen Handler enthält; der ursprüngliche Listener und seine Klone werden nicht verändert. |
| `add_handler(handler)` | Hängt einen `Fn(&ChartEvent) + Send + Sync`-Callback an und liefert seine `ChartEventSubscriptionId`. Die zweimalige Registrierung desselben Callbacks ergibt unterschiedliche IDs und ruft ihn zweimal auf. |
| `remove_handler(id)` | Entfernt einen Callback; liefert `false` für eine unbekannte oder bereits entfernte ID. |
| `clear_handlers()` | Entfernt jeden Callback und liefert die Anzahl der entfernten. Abonnement-IDs bleiben monoton und werden nie wiederverwendet. |
| `handler_count()` | Anzahl der aktuell registrierten Callbacks. |
| `has_handler()` | Ob mindestens ein Callback registriert ist. |
| `dispatch(&ChartEvent)` | Verteilt ein Ereignis synchron an den Snapshot der Callbacks; wirkungslos für einen leeren Listener. |

Die Ansicht umschließt diese Grundoperationen mit Abonnement-APIs, die auch die Ereignis-Basislinie pflegen:

| Ansichtsmethode | Verhalten |
|---|---|
| `event_listener()` | Liefert eine Referenz auf den aktuellen Listener. |
| `set_event_listener(listener)` | Installiert, ersetzt oder löscht den Listener. Liefert `false`, wenn dieselbe gemeinsame Tabelle oder ein gleichermaßen leerer Listener bereits installiert ist. Ein neu installierter nicht leerer Listener beginnt mit dem aktuellen Zustand als Basislinie. |
| `subscribe_chart_events(handler)` | Hängt einen Callback an den Listener der Ansicht an und liefert seine `ChartEventSubscriptionId`. Der erste Callback installiert die Basislinie in diesem Moment. |
| `unsubscribe_chart_events(id)` | Entfernt ein Abonnement; liefert `false` für eine unbekannte ID. Das Entfernen des letzten Callbacks verwirft die Basislinie. |
| `clear_chart_event_subscriptions()` | Entfernt alle Callbacks aus der Ansicht und liefert die Anzahl der entfernten. Die Basislinie wird verworfen. |
| `chart_event_subscription_count()` | Anzahl der aktuell an der Ansicht registrierten Callbacks. |

- Das Installieren eines Listeners oder das Hinzufügen des ersten Abonnements verwendet den aktuellen Zustand als Basislinie. Historische Änderungen werden nicht nachgespielt.
- Das Entfernen des letzten Callbacks verwirft die Basislinie. Das nächste Abonnement beginnt beim Zustand in diesem Moment und gibt Änderungen aus der Lücke nicht aus.
- Für dynamisches Hinzufügen/Entfernen bevorzugen Sie die Abonnement-APIs der Ansicht gegenüber dem Verändern des gemeinsamen Listeners aus `event_listener()`, da Letzteres das Zurücksetzen der Basislinie umgeht.
- Abonnement-IDs werden vom Listener monoton vergeben, nach dem Entfernen nie wiederverwendet und sind nur für den Listener von Bedeutung, der sie vergeben hat.

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged { .. } => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::HistoryChanged { can_undo, .. } => {
            println!("can undo: {can_undo}");
        }
        ChartEvent::OverlayTextEditRequested { overlay, current_text } => {
            // Open the host modal with current_text and later call commit/cancel.
            println!("edit {overlay:?}: {current_text}");
        }
        ChartEvent::CustomHotkey { id } => {
            // Standalone application hotkey event; id is a SmolStr.
            println!("custom hotkey: {id}");
        }
        _ => {} // ChartEvent is #[non_exhaustive]; keep a wildcard arm outside its crate.
    }
});

view.unsubscribe_chart_events(subscription);
```

## Grenzen

- `ChartEvent` hat 16 Varianten, unverändert in 0.8.0: zehn Zustands-Batch-Ereignisarten, drei Gesten-/Aktionsereignisse (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey` und die beiden Host-Modal-Textbearbeitungsereignisse. Es gibt keine separate Domäne für feinere Interaktionen, Theme-Änderungen, Indikatoraktualisierungen, Markernavigation, Zustand verknüpfter Ansichten oder Mitgliedschaft in Verknüpfungsgruppen.
- Prioritäten, bedingte Filter, Entprellung oder asynchrone Warteschlangen werden nicht unterstützt; Callbacks laufen synchron im auslösenden Aufruf.
- Es gibt kein Wildcard-Abonnement: Ein Callback erhält jedes Ereignis und muss die Varianten selbst abgleichen, die es betrifft.
- Ereignis-Nutzlasten enthalten nur öffentliche Zustandswerte; sie legen die Ansicht, die Szene oder veränderliche Handles nicht offen.
- Callbacks dürfen die Ansicht nicht verändern oder wiedereintretende Aktualisierungen synchron auslösen; planen Sie solche Arbeit für einen späteren Frame ein.

## Verwandte Themen

- [Einbettung](embedding.md) — eine Ansicht einhängen, einen Ereignis-Listener verbinden und Host-Zustand verdrahten.
- [Ereignismarkierungen](markers.md) — Markerdaten, Bereiche, Formen, Tastaturnavigation und die beiden Marker-Ereignisvarianten.
- [Zeichnen & Overlays](overlays.md) — Overlay-Operationen, die `OverlaysChanged`, `SelectionChanged`, `HistoryChanged`, `OverlayTextEditRequested` und `OverlayTextEditClosed` auslösen.
- [View-API-Referenz](api-view.md) — die Ereignis-Abonnementmethoden in der gruppierten Ansichtsreferenz.
