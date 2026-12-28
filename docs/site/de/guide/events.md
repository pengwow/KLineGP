---
title: Ereignisse
description: Die zwölf ChartEvent-Varianten, feste Dispatch-Reihenfolge, ChartEventListener und Basislinien-Semantik dynamischer Abonnements.
---

# Ereignisse

KLineGP benachrichtigt Host-Code über Änderungen des öffentlichen Zustands durch zwölf `ChartEvent`-Varianten. Ereignisse tragen nur die geänderten Zustandswerte, niemals eine Entität oder eine veränderliche Referenz. Der Dispatch ist synchron und erfolgt, nachdem die Ansicht die Änderung angewendet hat, sodass Callbacks einen konsistenten Snapshot des öffentlichen Zustands beobachten.

## Ereignismodell

- Eine `ChartEvent`-Nutzlast enthält nur öffentliche Zustandswerte. Sie trägt keine GPUI-Entität, keine veränderliche Referenz und kein Closure-Handle.
- Eine Operation kann mehrere Ereignisse erzeugen (zum Beispiel kann das Hinzufügen eines Overlays sowohl die Liste als auch die Auswahl ändern). Sie werden in fester Reihenfolge zugestellt.
- Ist kein Listener-Callback registriert, führt die Ansicht weder Snapshot noch Vergleich durch, sodass auf dem Leerlaufpfad kein Overhead entsteht.
- Ereignisse werden nur nach einer echten Änderung ausgelöst; das Setzen eines gleichen Werts ist wirkungslos und löst nichts aus.

## Ereignisse

| Variante | Nutzlast | Auslösung |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | Viewport, Auto-Follow-Flag, sichtbarer Hauptbereich oder Serienlänge haben sich geändert. `range` ist der sichtbare Bereich von `PaneId(0)` einschließlich Overscan und ist vor dem Layout `None`; `bar_count` enthält einen entstehenden Balken. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | Der eingerastete Fadenkreuzzustand hat sich geändert, einschließlich des Zurücksetzens auf `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay-Liste, Anker, Stil, Sperre oder Sichtbarkeit haben sich geändert. Die Nutzlast ist eine Kopie jedes Overlays einschließlich verborgener und gesperrter Overlays in Host-Reihenfolge. Reine Auswahl- oder Aktivwerkzeugänderungen lösen es nicht aus. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | Das ausgewählte Overlay hat sich geändert, einschließlich der Abwahl. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | Das aktive Zeichenwerkzeug hat sich geändert, einschließlich der Rückkehr in den Auswahlmodus (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | Die Markerliste hat sich durch `replace_markers` oder `clear_markers` tatsächlich geändert. Die Nutzlast ist eine Kopie aller Marker in Host-Reihenfolge. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | Der Hover-Vorschau- oder angeheftete Detailzustand hat sich geändert, einschließlich des Zurücksetzens. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | Der Echtzeit-Abonnementstatus hat sich tatsächlich geändert: Start oder Stopp, Erfolg oder Fehler des Abonnements, Schließen des Aktualisierungskanals oder automatisches Aufräumen durch Laden, Wechsel oder Datenaustausch. Wird pro tatsächlicher Statusänderung genau einmal ausgelöst. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | Das konfigurierte Pane-Layout hat sich tatsächlich geändert. Verglichen werden Pane-Anzahl und -Reihenfolge, `id`, `kind` und `height_ratio` jedes Panes sowie das maximierte Pane; reine Änderungen an `y_axes` oder `indicators` lösen es nicht aus. `panes` ist das vollständige konfigurierte Layout, auch während ein Pane maximiert ist, und `maximized` meldet das temporär maximierte Pane separat. Ausgelöst durch `create_indicator_pane` / `create_registered_indicator_pane`, erfolgreiches `set_pane_height_ratio`, `remove_indicator` (einschließlich des automatischen Entfernens eines Indikator-Panes), `remove_pane`, `set_pane_maximized` sowie am Ende eines Teiler-Drags, wenn sich ein Verhältnis tatsächlich geändert hat. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Eine Zoom- oder Scroll-Aktion hat den horizontalen Viewport tatsächlich geändert. Wird nach Zustandsereignissen (nach `VisibleRangeChanged`) mit einem Ereignis pro Aktion zugestellt. `ViewportActionKind` ist `{ Zoom, Scroll }`: Mausrad-Zoom ist `Zoom` auf dem vom Zeiger getroffenen sichtbaren Pane; Tastatur `Plus`/`Minus` ist `Zoom` und Links-/Rechts-Pfeiltasten / `PageUp` / `PageDown` / `Home` / `End` sind `Scroll` auf dem ersten sichtbaren Pane des wirksamen Layouts; Links-Drag-Pan ist `Scroll` auf dem Pane, auf dem die Taste gedrückt wurde, auch wenn der Zeiger Panes überquert (Rückfall auf das getroffene Pane); programmatisches `zoom_at_*` ist `Zoom` und `scroll_*` / `scroll_to_real_time` ist `Scroll` auf dem angegebenen Pane oder dem ersten sichtbaren Pane des wirksamen Layouts. `set_viewport` löst es nie aus; No-Ops, ungültige Ziele, deaktivierte Schalter und Eingaben außerhalb des Plots lösen nichts aus; eine reine `auto_follow`-Änderung ist keine Viewport-Aktion. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | Der Benutzer klickt mit der linken Taste auf eine Kerze im Haupt-Pane: Das Haupt-Preis-Pane muss sichtbar sein, Druck und Loslassen müssen denselben Haupt-Kerzen-Slot und dasselbe Pane treffen, und der Zeiger darf sich höchstens `DRAG_START_THRESHOLD_PX` (3 logische px) bewegen. `data_index` ist der gerundete Balken-Slot-Index in `[0, len)` ohne Begrenzung und enthält einen entstehenden Balken; `bar` wird zum Ereigniszeitpunkt aus der aktuellen `Series` gelesen und entspricht `Series::get(data_index)`. Leere Bereiche, rechter Rand, Preisachse, andere Panes, Legenden-Treffer, Overlay-Treffer, ein aktives Overlay-Werkzeug oder eine Sitzung, Marker-Bubbles, die Overlay-Werkzeugleiste, der Indikator-Parameterdialog, das gruppierte Menü, das Stil-Panel und deren Popups, das Wiederholungs-Banner, Teiler, ein aktiver Marker und ein ausgeblendetes Haupt-Pane lösen nichts aus. Deaktiviertes Zoomen oder Scrollen unterdrückt die Klickbenachrichtigung nicht. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | Der Benutzer hat einen Pane-Teiler-Drag beendet (Maus-Loslassen, Maus-Austritt, der den Drag beendet, oder Fokusverlust). Wird pro Drag genau einmal ausgelöst; `divider_index` entspricht `resizing_divider()` und `left` / `right` sind die benachbarten Pane-IDs zu Drag-Beginn. Während des Drags wird kein `PanesChanged` ausgelöst; am Ende kommt zuerst `PanesChanged` nur dann, wenn sich ein Verhältnis tatsächlich geändert hat, danach `PaneDividerDragged`. Ein Loslassen ohne Bewegung löst nur `PaneDividerDragged` aus; ein programmatisches Beenden oder Abbrechen löst es nicht aus. |

## Dispatch-Reihenfolge und Regeln

- Die feste Reihenfolge lautet `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`.
- Die relative Reihenfolge der ursprünglichen fünf Ereignisse bleibt unverändert. Die beiden Marker-Ereignisse werden nach `OverlayToolChanged` angehängt, zuerst `MarkersChanged`, dann `MarkerInteractionChanged`.
- `RealtimeStatusChanged` wird nach den bestehenden sieben Ereignisarten angehängt und löst nur aus, wenn sich `RealtimeStatus` tatsächlich ändert (einschließlich Fehlern und Kanalschließung). Ein aus einem Abonnement entnommener Stapel von Echtzeit-Aktualisierungen wird in Ankunftsreihenfolge angewendet und gibt seine Ereignisse einmal am Ende des Stapels aus, nicht pro Aktualisierung.
- `PanesChanged` wird nach `RealtimeStatusChanged` angehängt. Verglichen werden Pane-Anzahl und -Reihenfolge des vollständigen Layouts, id, kind und `height_ratio` jedes Panes sowie das maximierte Pane; reine Änderungen an `y_axes` und `indicators` werden ignoriert. Die Nutzlast ist das vollständige konfigurierte Layout, auch im maximierten Zustand, und `maximized` wird separat gemeldet.
- `ViewportAction`, `CandleBarClicked` und `PaneDividerDragged` sind Aktionsereignisse, die nach allen Zustandsereignissen in dieser Reihenfolge angehängt werden. `ViewportAction` wird nur ausgelöst, wenn sich der Viewport tatsächlich geändert hat, einmal pro Aktion; Auslöser und Pane/Kind-Regeln stehen in der Tabelle oben.
- Ein Teiler-Drag löst während des Ziehens kein `PanesChanged` aus. Bei Loslassen, Maus-Austritt, der den Drag beendet, oder Fokusverlust wird zuerst `PanesChanged` ausgelöst, wenn sich ein Verhältnis tatsächlich geändert hat, und dann genau ein `PaneDividerDragged`; ein Loslassen ohne Bewegung löst nur `PaneDividerDragged` aus. Programmatisches Beenden oder Abbrechen beendet den Drag ohne `PaneDividerDragged`.
- `CandleBarClicked` wird nur nach einem Linksklick ausgelöst, der die Schwellenwert- und Gleicher-Slot-Prüfungen besteht und das sichtbare Haupt-Preis-Pane trifft; `data_index` enthält den entstehenden Balken und `bar` entspricht der aktuellen Serie zum Ereigniszeitpunkt. Für Klick- und Viewport-Benachrichtigungen wird keine neue öffentliche API hinzugefügt.
- Der Dispatch ist ein synchroner Broadcast in Registrierungsreihenfolge. Handler werden beim Start des Dispatches in einem Snapshot gesammelt, sodass während eines Callbacks hinzugefügte oder entfernte Callbacks die aktuelle Runde nicht beeinflussen.
- Callbacks sollten schnell zurückkehren und dürfen die aktuelle Ansicht nicht synchron verändern oder eine wiedereintretende Aktualisierung derselben Entität auslösen.
- Der Ereignis-Snapshot speichert nur die Marker-Revision und die Hover-/Aktiv-Marker-IDs, sodass ein Host, der `replace_markers` nie aufgerufen hat, keine Marker-Ereignisse erhält.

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
use klinegp::ChartEvent;

let subscription = chart.update(cx, |view, _cx| {
    view.subscribe_chart_events(|event| {
        if let ChartEvent::VisibleRangeChanged {
            bar_count,
            auto_follow,
            ..
        } = event
        {
            println!("visible bars: {bar_count}, auto-follow: {auto_follow}");
        }
    })
});

// Later, remove only that callback again; removing the last one drops the baseline.
chart.update(cx, |view, _cx| {
    view.unsubscribe_chart_events(subscription)
});
```

## Grenzen

- Es gibt nur zwölf Zustandsereignisarten. Es gibt keine separate Domäne für feinere Interaktionen, Theme-Änderungen oder Indikatoraktualisierungen.
- Prioritäten, bedingte Filter, Entprellung oder asynchrone Warteschlangen werden nicht unterstützt; Callbacks laufen synchron im auslösenden Aufruf.
- Es gibt kein Wildcard-Abonnement: Ein Callback erhält jedes Ereignis und muss die Varianten selbst abgleichen, die es betrifft.
- Ereignis-Nutzlasten enthalten nur öffentliche Zustandswerte; sie legen die Ansicht, die Szene oder veränderliche Handles nicht offen.
- Callbacks dürfen die Ansicht nicht verändern oder wiedereintretende Aktualisierungen synchron auslösen; planen Sie solche Arbeit für einen späteren Frame ein.

## Verwandte Themen

- [Einbettung](embedding.md) — eine Ansicht einhängen, einen Ereignis-Listener verbinden und Host-Zustand verdrahten.
- [Ereignismarkierungen](markers.md) — Markerdaten, Interaktion und die beiden Marker-Ereignisvarianten.
- [Zeichnen & Overlays](overlays.md) — Overlay-Operationen, die `OverlaysChanged`, `SelectionChanged` und `OverlayToolChanged` auslösen.
- [View-API-Referenz](api-view.md) — die Ereignis-Abonnementmethoden in der gruppierten Ansichtsreferenz.
