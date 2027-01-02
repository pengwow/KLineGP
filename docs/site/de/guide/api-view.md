---
title: View-API-Referenz
description: Gruppierte Kurzreferenz der KLineChartView-Methoden, vom Laden der Daten und der Viewport-Steuerung bis zu Indikatoren, Overlays, Verlauf, Workspace-Snapshots, Markierungen, Ereignissen und Export.
---

# View-API-Referenz

Diese Seite ist eine gruppierte Kurzreferenz der öffentlichen Methoden von `KLineChartView` im aktuellen Release. Jede Tabelle listet einen Methodennamen mit einer einzeiligen Verhaltensnotiz; vollständige Parametertypen, Rückgabetypen und Dokumentationskommentare stehen auf [docs.rs/klinegp](https://docs.rs/klinegp). Die Methoden sind nach Funktionsbereichen statt nach Quellreihenfolge gruppiert, und jede hier aufgeführte Methode ist aus Host-Code aufrufbar. Für Durchläufe siehe [Datenanbindung](data-integration.md), [Indikatoren](indicators.md), [Zeichnen & Overlays](overlays.md) und [Funktionen](capabilities.md).

Eine typische Host-Sequenz berührt mehrere Gruppen nacheinander:

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

Methoden, die `bool` liefern, melden, ob sich der Zustand tatsächlich geändert hat (ein gleicher Wert, eine unbekannte ID oder eine nicht verfügbare Aktion liefert `false`); Methoden, die eine Instanz anlegen oder eine ganze Liste annehmen, liefern `Option`, `Result` oder eine neue ID. Mutierende Methoden, die ein Neuzeichnen brauchen, nehmen den GPUI-Kontext `cx` entgegen und benachrichtigen die Ansicht selbst — außer `push_tick` und `push_bar`, die die Ansicht nur als schmutzig markieren und sich für das Neuzeichnen auf den Host verlassen.

## Konstruktoren und Zustandsabfragen

| Methode | Verhalten |
|---|---|
| `new(series, config, theme, cx)` | Erstellt die Ansichts-Entity aus initialer Serie, `ChartConfig` und Basisdesign; erstellt kein Fenster und keine Wurzel. |
| `layout()` | Aktuelle Bereichskonfiguration (Trennlinien-Ziehen aktualisiert Bereichshöhenverhältnisse sofort). |
| `solved_layout()` | Aus dem jüngsten Frame aufgelöstes Layout; `None` vor dem ersten Paint. |
| `maximized_pane()` | Aktuell maximierter Bereich oder `None`, wenn das vollständige Layout angezeigt wird. |
| `axis_layout_options()` | Aktuelle Höhe der Zeitachse, Breiten externer Achsen und Bereichsabstände in logischen px. |
| `set_axis_layout_options(options, cx)` | Ersetzt diese Achslayout-Optionen atomar; liefert, ob sich etwas geändert hat. |
| `state()` | Aktueller Kern-Chartzustand: Viewport, Auto-Follow, Fadenkreuz und Revision. |
| `viewport()` | Aktueller Viewport-Schnappschuss in logischen px. |
| `interaction()` | Aktueller Kern-Interaktionszustand (ausstehendes Pan, Pan, Fadenkreuz, Zeichnen, ...). |
| `resizing_divider()` | Index der gerade gezogenen Bereichstrennlinie; 0 liegt zwischen Bereich 0 und 1. |
| `frame_stats()` | Statistik des zuletzt abgeschlossenen Paints (Frame-Zeiten, Verbrauch des Dirty-Flags, Echtzeit-Aktualisierungen). |
| `marker_layout_stats()` | `MarkerLayoutStats` aus der zuletzt gebauten Szene; Standardwerte, bevor ein Szenen-Cache existiert. Marker-/Viewport-Änderungen aktualisieren sie nach dem nächsten erfolgreichen Prepaint, und das Leeren des Szenen-Cache liefert Standardwerte, bis die Szene neu gebaut wird. |
| `text_cache_stats()` | Kumulierte Text-Cache-Statistik. |
| `accessibility_summary()` | Lokalisierte Barrierefreiheits-Zusammenfassung: Symbol, Periode, Balkenanzahl, Overlay-Anzahl, Auswahl, aktives Werkzeug und Design. |

## Bereiche

| Methode | Verhalten |
|---|---|
| `create_indicator_pane(key, insert, cx)` | Erstellt atomar einen neuen Indikatorbereich und seine integrierte Instanz; `insert: PaneInsert` ist `After(PaneId)` oder `End`. Liefert `None` für einen ungültigen Schlüssel, ein unbekanntes `After`-Ziel oder erschöpfte Bereichs-/Indikator-IDs und lässt Layout und Zustand unverändert. |
| `create_registered_indicator_pane(key, insert, cx)` | Dieselbe atomare Erstellung aus einer registrierten benutzerdefinierten Definition; liefert `Result<(PaneId, IndicatorId), IndicatorBuildError>`, mit `Invalid` für unbekanntes Ziel oder erschöpfte IDs. |
| `remove_pane(pane, cx)` | Entfernt einen Nicht-Hauptbereich samt seiner Indikatoren; `false` für den Hauptbereich oder eine unbekannte ID. Verbleibende Bereichs-IDs werden nicht neu nummeriert; das Entfernen des maximierten Bereichs stellt zuerst das vollständige Layout wieder her. |
| `set_pane_height_ratio(pane, ratio, cx)` | Schreibt nur das konfigurierte Höhengewicht; erfordert ein finites Verhältnis `> 0`, liefert, ob es sich geändert hat, löst bei Erfolg `PanesChanged` aus und löst weder Geometrie neu auf noch setzt es Interaktionen zurück. |
| `set_pane_maximized(pane, cx)` | Maximiert einen Bereich (`Some`) oder stellt das vollständige Layout wieder her (`None`); nur ein temporäres Ein-Bereich-Layout wird aufgelöst, sodass `layout()` die vollständige Konfiguration behält. Liefert `false` bei unverändertem Wert oder unbekanntem Bereich. |

`maximized_pane()` meldet den aktiv maximierten Bereich oder `None`.

## Daten und Laden

| Methode | Verhalten |
|---|---|
| `set_data(series, cx)` | Ersetzt die Serie: setzt den Loader auf `Idle` zurück, baut Indikatoren neu auf, leert Caches und Fadenkreuz und benachrichtigt. Auto-Follow entscheidet, ob der Viewport an die rechte Kante zurückspringt. |
| `set_turnover(turnover, cx)` | Setzt oder entfernt die Umsatzspalte der aktuellen Serie und baut Indikatoren neu auf; liefert `Result<(), SeriesError>`. |
| `push_tick(tick)` | Wendet einen intervallausgerichteten Tick auf den sich bildenden Balken an; gültige Aktualisierungen markieren die Ansicht nur als schmutzig und benachrichtigen nie. |
| `push_bar(bar, turnover)` | Wendet einen vollständigen Echtzeitbalken über `Series::apply_bar` an; gültige Aktualisierungen markieren die Ansicht nur als schmutzig und benachrichtigen nie. Liefert `Result<BarOutcome, SeriesError>`. |
| `realtime_status()` | Aktueller `RealtimeStatus`: `Idle`, `Unsupported`, `Subscribing`, `Subscribed` oder `Error`. |
| `restart_realtime(cx)` | Verwirft die aktuelle Sitzung und startet ein Abonnement für das aktuelle Symbol und die aktuelle Periode; liefert, ob der Loader es angenommen hat. Ohne Loader oder bei leerer Serie endet der Status in `Idle` und die Methode liefert `false`; ein nicht unterstützender Loader setzt `Unsupported` und liefert `false`. |
| `stop_realtime(cx)` | Beendet die aktuelle Abonnement-Sitzung und liefert, ob Zustand oder Ressourcen tatsächlich freigegeben wurden; der Status kehrt zu `Idle` zurück. |
| `series()` | Referenz auf die aktuelle `Series`. |
| `set_loader(loader)` | Installiert den asynchronen `DataLoader`, den die Lade-APIs nutzen. |
| `load_latest(cx)` | Fordert die neueste Seite an; liefert `false` ohne Loader. |
| `load_older(cx)` | Fordert eine ältere Seite an; liefert nur `true`, wenn geladen, älterer Verlauf vorhanden, die Serie nicht leer (hat einen ersten Balken) und keine Older-Anfrage läuft. |
| `retry_load(cx)` | Wiederholt den letzten wiederholbaren Fehler; liefert `false` ohne Loader oder wenn der Fehler nicht wiederholbar ist. |
| `switch_symbol(symbol, cx)` | Wechselt das Symbol: leert die Serie, baut Indikatoren neu auf, setzt den Viewport zurück und startet eine Latest-Anfrage; liefert `false` ohne Loader. |
| `switch_period(period, cx)` | Wechselt die Periode mit derselben Rücksetzsequenz; liefert `false` ohne Loader. |
| `apply_load_result(ticket, result, cx)` | Wendet ein Loader-Ergebnis gegen sein `RequestTicket` an und liefert das `LoadApply`-Ergebnis (`Stale`, `Ignored`, `Replaced`, `Prepended` oder `Failed`). |
| `load_status()` | Aktueller `LoadStatus` (`Idle`, `Loading`, `Loaded` oder `Error`). |
| `loader_generation()` | Aktuelle Ladegeneration; erhöht sich bei Aktualisierung, Wechsel und Latest-Wiederholung. |
| `has_more_older()` | Ob älterer Verlauf für Paging verfügbar ist. |
| `is_loading_latest()` | Ob eine Latest-Anfrage läuft. |
| `is_loading_older()` | Ob eine Anfrage für eine ältere Seite läuft. |
| `is_realtime_dirty()` | Ob Echtzeit-Tick- oder Balken-Aktualisierungen auf das nächste Prepaint warten. |
| `load_retry_rect()` | Gecachte Wiederholungs-Trefferfläche des Ladebanners, falls das Banner aktuell gültig ist. |
| `load_banner_layout()` | Gecachtes Layout des Ladebanners oder `None`, wenn noch nicht gezeichnet oder veraltet. |

`push_bar` folgt derselben Regel wie `push_tick`: Gültige Aktualisierungen markieren die Ansicht nur als schmutzig und zählen eine ausstehende Aktualisierung; der Host plant den nächsten Frame. Ein erfolgreicher Latest-Load startet automatisch ein Echtzeit-Abonnement, wenn der Loader `subscribe` implementiert und die geladene Serie nicht leer ist: `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, ein Latest-`retry_load` und das Verwerfen der Ansicht verwerfen zuerst die aktuelle Sitzung; `load_older` und eine Older-Wiederholung lassen sie unberührt. Ein fehlgeschlagenes oder nicht unterstütztes Abonnement ändert niemals `LoadStatus` oder die Serie. Abonnementänderungen werden über das Ereignis `RealtimeStatusChanged` nach den anderen Ereignisarten gemeldet.

## Viewport und Koordinaten

| Methode | Verhalten |
|---|---|
| `set_viewport(viewport, cx)` | Programmgesteuerte Viewport-Aktualisierung, auf zulässige Grenzen beschränkt, wenn die Diagrammbreite bekannt ist; aktualisiert Auto-Follow und kann automatisches Laden älterer Seiten auslösen. Löst nur `VisibleRangeChanged` aus, nie `ViewportAction`. |
| `scroll_by_distance(pane, distance_px, cx)` | Scrollt horizontal um eine Pixeldistanz; positive Werte bewegen zu neueren Daten, negative zu älteren. |
| `scroll_to_data_index(pane, data_index, cx)` | Scrollt einen kontinuierlichen Datenindex (Brüche erlaubt) in die horizontale Mitte und behält das Zoomniveau. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | Scrollt einen UTC-Millisekunden-Zeitstempel (zwischen Balken erlaubt) in die horizontale Mitte. |
| `scroll_to_real_time(cx)` | Kehrt zu den neuesten Daten zurück und aktiviert Auto-Follow wieder. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | Zoomt den Bereich um eine szenenlokale logische x-Koordinate; `factor > 1` zoomt hinein. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | Zoomt um einen kontinuierlichen Datenindex; `factor > 1` zoomt hinein. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | Zoomt um einen UTC-Millisekunden-Zeitstempel; `factor > 1` zoomt hinein. |
| `convert_to_pixel(pane, data_index, price)` | Wandelt einen kontinuierlichen Datenindex und Preis mit der zuletzt gebauten Szene in szenenlokale logische Pixel um. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | Dieselbe Umwandlung ausgehend von einem UTC-Millisekunden-Zeitstempel. |
| `convert_from_pixel(pane, position)` | Umkehrung von szenenlokalen logischen Pixeln zu kontinuierlichem Datenindex und Preis. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Umwandlung über eine bestimmte Y-Achse; unbekannte Achsen-IDs liefern `None` (kein Fallback auf die primäre Achse). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Dieselbe Umwandlung per Zeitstempel auf einer bestimmten Y-Achse. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Umkehrung auf einer bestimmten Y-Achse. |
| `visible_range(pane)` | Sichtbarer Datenindexbereich des Bereichs, einschließlich eines Balkens Overscan auf jeder Seite. |
| `zoom_enabled()` | Ob Benutzergesten und Tastenkürzel zoomen dürfen; Standard `true`. |
| `scroll_enabled()` | Ob Benutzergesten und Tastenkürzel schwenken dürfen; Standard `true`. |
| `set_zoom_enabled(enabled)` | Aktiviert oder deaktiviert Mausrad-/Tastatur-Zoom des Benutzers und die Aktionen `ZoomIn`/`ZoomOut`; bei gleichem Wert `false`, und es wird nicht neu gezeichnet oder Fadenkreuz bzw. Auswahl gelöscht. Programmgesteuertes `zoom_at_*` bleibt verfügbar. |
| `set_scroll_enabled(enabled)` | Aktiviert oder deaktiviert Benutzer-Ziehen/Tastatur-Schwenken und `Scroll*`-Aktionen; bei gleichem Wert `false`, und es wird nicht neu gezeichnet oder Fadenkreuz bzw. Auswahl gelöscht. Programmgesteuertes `scroll_*` und `set_viewport` bleiben verfügbar. |

Jede `scroll_*`- / `zoom_at_*`-Methode löst eine `ViewportAction` nach `VisibleRangeChanged` aus, wenn sie `true` liefert und sich der Viewport tatsächlich geändert hat: `zoom_at_*` hat die Art `Zoom`, `scroll_*` und `scroll_to_real_time` die Art `Scroll`; das Pane ist das explizit übergebene Pane oder bei `scroll_to_real_time` das erste sichtbare Pane des wirksamen Layouts. `set_viewport` löst nur `VisibleRangeChanged` aus, nie `ViewportAction`. Alle Ereignisse und die feste Dispatch-Reihenfolge stehen unter [Ereignisse](events.md).

Gehört die Ansicht zu einer `ChartLinkGroup` (siehe [Ansichtsverknüpfung](#ansichtsverknupfung-gpui)), wird jede lokale Änderung am sichtbaren Zeitfenster oder Fadenkreuz des Hauptbereichs — einschließlich Gesten, dieser Viewport-Methoden, Daten-/Echtzeit-Aktualisierungen, Größenänderung, Maximieren/Wiederherstellen, Umschalten der kompakten Preisachse und automatischer Auto-Follow-Verschiebungen — nach der lokalen Zustandsaktualisierung und den lokalen Ereignissen an die übrigen Mitglieder weitergegeben. Peers übernehmen den verknüpften Zustand still über einen internen Pfad und senden ihre eigenen bestehenden `VisibleRangeChanged`/`CrosshairChanged`-Ereignisse; eine verknüpfte Übernahme sendet nie `ViewportAction` und gibt nicht erneut weiter.

## Indikatoren

| Methode | Verhalten |
|---|---|
| `indicators()` | Aktuelles `IndicatorSet` (Einträge, Parameterschlüssel, Ausgaben und Sichtbarkeit pro Ausgabe). |
| `create_indicator(pane, key, cx)` | Erstellt eine integrierte Indikatorinstanz auf der primären Achse des Bereichs; `None` für ungültigen Schlüssel oder unbekannten Bereich. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | Erstellt eine integrierte Instanz gebunden an eine bestimmte Y-Achse; eine unbekannte Achsen-ID wird auf die primäre Achse normalisiert. |
| `remove_indicator(id, cx)` | Entfernt die Instanz; ein nicht-primärer Bereich ohne verbleibende Indikatoren wird ebenfalls entfernt. |
| `toggle_indicator_output(id, output_index, cx)` | Kehrt die Sichtbarkeit einer Ausgabe um (gleicher Effekt wie ein Klick in der Legende). |
| `set_indicator_key(id, key, cx)` | Ersetzt den Parameterschlüssel einer integrierten Instanz außerhalb des Dialogs; bewahrt die Ausgabesichtbarkeit und lässt die alte Instanz bei Fehlern unberührt. |
| `open_param_dialog(id, cx)` | Öffnet den Parameterdialog für eine Instanz; `false` für unbekannte ID oder parameterlosen Indikator. |
| `confirm_param_dialog(cx)` | Validiert und übernimmt die Dialogwerte; ungültige Eingaben lassen den Dialog mit Fehler offen. |
| `cancel_param_dialog(cx)` | Schließt den Dialog, ohne Parameter zu ändern. |
| `param_dialog()` | Aktueller Parameterdialog-Zustand oder `None`. |
| `register_indicator(definition)` | Registriert eine Rust-`IndicatorDefinition` in der Registry dieser Ansicht; lehnt doppelte IDs und ungültige Metadaten ab. |
| `indicator_registry()` | Die Registry für benutzerdefinierte Indikatoren der Ansicht (integrierte werden nicht gelistet). |
| `create_registered_indicator(pane, key, cx)` | Erstellt eine Instanz aus einer registrierten Definition auf der primären Achse des Bereichs. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | Erstellt eine registrierte Instanz gebunden an eine bestimmte Y-Achse (unbekannte Achsen-ID fällt auf die primäre Achse zurück). |
| `set_registered_indicator_params(id, key, cx)` | Ersetzt die Parameter einer registrierten Instanz (nur gleiche Definition); ein Fehler behält die alte Instanz. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | Geteilten schreibgeschützten Katalog einhängen/entfernen (`true` nur bei anderem `Arc`, kein Rebuild oder `notify`) oder lesen. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | `IndicatorOutputStyle` je Ausgabe setzen/löschen/lesen; ungültig oder gleich liefert `false` ohne Notify, Änderungen leeren den Szenen-Cache und benachrichtigen. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | Schreibgeschützte Erfassung von `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` in Einfügereihenfolge (`notify`/Cache-Effekte: keine; nur Erfassung). |

## Y-Achsen

| Methode | Verhalten |
|---|---|
| `y_axes(pane)` | Im Bereich konfigurierte Y-Achsen in Zeichenreihenfolge; die erste ist die primäre Achse. |
| `y_axis(pane, axis_id)` | Sucht eine konfigurierte Y-Achse per stabiler ID. |
| `y_axis_layouts(pane)` | Aufgelöste Rechtecke der Bereichsachsen im jüngsten Layout. |
| `axis_scales(pane)` | Pro Achse aufgelöste Preisskalen aus der zuletzt gebauten Szene. |
| `price_scale(pane)` | Aufgelöste Skala der primären Achse des Bereichs aus der zuletzt gebauten Szene. |
| `add_y_axis(pane, axis, cx)` | Fügt zur Laufzeit eine Y-Achseninstanz hinzu; lehnt doppelte IDs und unbekannte Bereiche ab. |
| `update_y_axis(pane, axis, cx)` | Ersetzt eine bestehende Y-Achsenkonfiguration per ID. |
| `remove_y_axis(pane, axis_id, cx)` | Entfernt eine Y-Achse; Indikatoren, die ausdrücklich daran gebunden sind, werden auf die primäre Achse zurückgesetzt. |
| `set_indicator_axis(id, y_axis_id, cx)` | Bindet eine Indikatorinstanz an eine Y-Achse ihres Bereichs; `None` oder eine unbekannte ID bedeutet die primäre Achse. |

## Overlays und Werkzeugleisten

| Methode | Verhalten |
|---|---|
| `overlays()` | Alle Overlays in Zeichenreihenfolge. |
| `overlay(id)` | Sucht ein Overlay per ID. |
| `selected_overlay()` | Primäre ID des ausgewählten Overlays oder `None`. |
| `selected_overlays()` | Alle ausgewählten IDs in Zeichenreihenfolge; verborgene Objekte sind ausgeschlossen. |
| `select_overlay(id, cx)` | Wählt ein sichtbares Overlay aus. |
| `select_overlays(ids, primary, cx)` | Ersetzt die Auswahl atomar durch deduplizierte sichtbare IDs und eine Primär-ID (Rückfall auf die zuletzt ausgewählte ID oder `None`). |
| `toggle_overlay_selection(id, cx)` | Schaltet ein sichtbares Objekt in der Auswahl um; beim Hinzufügen wird es zur Primärauswahl. |
| `clear_overlay_selection(cx)` | Hebt jede Auswahl auf. |
| `select_all_overlays(cx)` | Wählt alle sichtbaren Overlays in Zeichenreihenfolge aus. |
| `active_overlay_tool()` | Aktives einmaliges Zeichenwerkzeug oder `None` im Auswahlmodus. |
| `set_overlay_tool(tool, cx)` | Aktiviert ein Zeichenwerkzeug oder kehrt in den Auswahlmodus zurück; setzt transienten Interaktionszustand zurück und leert das Fadenkreuz. |
| `delete_selected_overlay(cx)` | Löscht das primär ausgewählte Overlay, sofern es nicht gesperrt ist (alte API für ein einzelnes Ziel). |
| `delete_selected_overlays(cx)` | Löscht alle ausgewählten entsperrten Overlays in einem Verlaufseintrag; gesperrte Auswahlen bleiben erhalten. |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | Mengen-Sperre oder Sichtbarkeitsbearbeitung für die Auswahl; liefert `true`, wenn sich etwas geändert hat. |
| `apply_overlay_style_patch_to_selected(patch, cx)` | Wendet ein `OverlayStylePatch` auf jedes ausgewählte entsperrte Overlay an; nur angegebene Felder ändern sich. |
| `remove_overlay(id, cx)` | Löscht das Overlay mit dieser ID, sofern es nicht gesperrt ist; eine unbekannte ID oder ein gesperrtes Objekt liefert `false` ohne Nebenwirkungen. Das Löschen des ausgewählten Overlays hebt die Auswahl auf; das aktive Zeichenwerkzeug bleibt erhalten, ein Zeichenentwurf wird verworfen und Zeiger-Transienten sowie das Fadenkreuz werden zurückgesetzt. Anders als diese Methode löscht `clear_overlays` weiterhin gesperrte Objekte und setzt das aktive Werkzeug zurück. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | Passende IDs auflisten oder deduplizierte IDs entfernen; gesperrte landen in `skipped_locked` (nie erzwungen), unbekannte in `skipped_unknown`. Nur bei nicht leerem Entfernen genau ein `OverlaysChanged` und höchstens ein `SelectionChanged`, sonst keine Nebenwirkungen. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | Sucht und entfernt; mit `locked: Some(false)` gesperrte ausschließen. Anders als `clear_overlays` wird nie erzwungen gelöscht. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | Setzt `#RRGGBB`/`#RRGGBBAA` am gewählten ungesperrten Overlay (`Err` bei Formatfehler; `Ok(false)` bei fehlender Auswahl/gesperrt/unverändert). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | Schreibgeschütztes Hex-Eingabefeld `Option<Rect>` und `Option<(&str, bool)>` (`None` bei verborgenem Panel). |
| `set_overlay_locked(id, locked, cx)` | Setzt den Sperrzustand. |
| `set_overlay_visible(id, visible, cx)` | Setzt die Sichtbarkeit; das Ausblenden des ausgewählten Objekts hebt auch die Auswahl auf. |
| `clear_overlays(cx)` | Entfernt jedes Overlay (einschließlich gesperrter) und setzt Auswahl und aktives Werkzeug zurück. |
| `replace_overlays(overlays, cx)` | Ersetzt die gesamte Liste atomar; ein Validierungsfehler lässt den aktuellen Zustand unverändert. |
| `create_overlay(kind, anchors, cx)` | Erstellt ein fertiges Overlay mit Datenankern und liefert seine neue ID. |
| `set_overlay_style(id, style, cx)` | Ersetzt den Stil eines Overlays; `false` für ungültige Stile, unbekannte IDs oder gesperrte Objekte. |
| `set_overlay_text(id, text, cx)` | Aktualisiert den Text eines entsperrten Text-Overlays (nicht-leere Einzelzeile, höchstens 160 Unicode-Skalare). |
| `editing_overlay_text()` | ID des Text-Overlays, das aktuell auf die Host-Modal-Rückmeldung wartet, oder `None`. |
| `begin_overlay_text_edit(id, cx)` | Wechselt für ein vorhandenes sichtbares entsperrtes Text-Overlay in den Host-Modal-Bearbeitungszustand, blockiert Rückgängig/Wiederholen und Gesten und sendet `OverlayTextEditRequested`. |
| `commit_overlay_text_edit(id, text, cx)` | Validiert und schreibt Host-Text über `ChartState::set_overlay_text` (ein Verlaufseintrag), leert den Bearbeitungszustand und sendet `OverlaysChanged`, dann `OverlayTextEditClosed { committed: true }`; ungültige/unveränderte/ausgeblendete/gesperrte Fälle folgen dem Overlay-Leitfaden. |
| `cancel_overlay_text_edit(cx)` | Leert den Bearbeitungszustand ohne zu schreiben und sendet `OverlayTextEditClosed { committed: false }`. |
| `copy_selected_overlays()` | Liefert `Option<OverlayClipboard>` für die aktuelle Auswahl (einschließlich gesperrter/ausgeblendeter Objekte); keine Verlaufsänderung. |
| `cut_selected_overlays(cx)` | Kopiert und löscht die Auswahl atomar nur, wenn alle ausgewählten Objekte entsperrt sind; andernfalls `None` ohne Nebenwirkungen. |
| `paste_overlays(clipboard, offset, cx)` | Validiert den Stapel, vergibt frische IDs, bewahrt relative Geometrie/Stil/Text/Sichtbarkeit, entsperrt und wählt die Kopien aus, zeichnet einen Verlaufseintrag auf; liefert die neuen IDs oder `OverlayClipboardError`. |
| `duplicate_selected_overlays(cx)` | Kopieren+Einfügen mit dem festen Zeitversatz im Gegenwert von zehn Balken, unabhängig vom Fadenkreuz. |
| `overlay_hit_at(position)` | Prüft einen szenenlokalen logischen Punkt gegen Griffe und Overlay-Körper auf Treffer. |
| `overlay_handle_rects()` | Griffrechtecke des ausgewählten sichtbaren Overlays in szenenlokalen logischen px. |
| `overlay_toolbar_layout()` | Schreibgeschütztes Layout der flachen Overlay-Werkzeugleiste in fensterlokalen logischen px; `None`, wenn deaktiviert oder noch nicht gezeichnet. |
| `overlay_toolbar_button_rect(action)` | Rechteck einer Werkzeugleisten-Schaltfläche im jüngsten Layout. |
| `expanded_overlay_tool_group()` | Aktuell aufgeklappte Werkzeugleistengruppe, falls der gruppierte Modus aktiv und ein Menü offen ist. |
| `toggle_overlay_tool_group(group, cx)` | Öffnet, schließt oder wechselt das Menü der gruppierten Werkzeugleiste. |
| `close_overlay_tool_group(cx)` | Schließt das offene Menü der gruppierten Werkzeugleiste. |
| `overlay_grouped_toolbar_layout()` | Schreibgeschütztes Layout der gruppierten Werkzeugleiste und ihres offenen Menüs. |
| `overlay_style_editor_layout()` | Schreibgeschütztes Layout des Stilpanels des ausgewählten Overlays, wenn es sichtbar ist. |
| `overlay_style_editor_control_rect(action)` | Rechteck eines Steuerelements des Stilpanels. |
| `apply_overlay_style_editor_action(action, cx)` | Wendet eine Aktion des Stilpanels über `set_overlay_style` an. |
| `apply_overlay_toolbar_action(action, cx)` | Wendet eine Werkzeugleistenaktion (Auswahl, Werkzeug, Löschen, Sperr-Umschalter, Theme-Umschalter) über die öffentlichen Overlay-APIs an. |

## Verlauf und Transaktionen

| Methode | Verhalten |
|---|---|
| `history_depth()` | Liefert `(undo_depth, redo_depth)`. |
| `can_undo()` / `can_redo()` | Ob ein Rückgängig- oder Wiederholen-Eintrag verfügbar ist. |
| `undo(cx)` / `redo(cx)` | Stellt den vorherigen/nächsten Overlay- und Auswahl-Snapshot wieder her; liefert `false` und tut nichts, solange ein Parameterdialog, eine Host-Modal-Textbearbeitung, eine aktive Zeigersitzung, eine Gestentransaktion oder ein Trennlinien-Zug läuft. |
| `clear_edit_history(cx)` | Verwirft beide Stapel; liefert `false`, wenn kein Verlauf vorhanden ist. |
| `begin_edit_transaction()` | Öffnet eine mehrstufige Host-Bearbeitungstransaktion; liefert `false`, wenn bereits eine aktiv ist oder der Verlauf deaktiviert ist. |
| `commit_edit_transaction(cx)` | Übernimmt alle Änderungen seit Transaktionsbeginn als einen Undo-Eintrag. |
| `cancel_edit_transaction(cx)` | Stellt den Snapshot vor der Transaktion wieder her, ohne Verlauf aufzuzeichnen. |

`ChartConfig::history_capacity` ist standardmäßig `DEFAULT_HISTORY_CAPACITY` (100); `0` deaktiviert die Verlaufsaufzeichnung. Zeiger-Züge, Zeichnen und Auswahlrechteck-Gesten nutzen denselben Transaktionsmechanismus; Auswahl- und Verlaufsänderungen senden `SelectionChanged`/`OverlaysChanged`/`HistoryChanged` in der dokumentierten Reihenfolge.

## Workspace-Snapshots

Die Workspace-Persistenz wird von freien Funktionen bereitgestellt, die in der Crate-Wurzel re-exportiert sind (`klinegp::workspace_store`), nicht von Methoden der Ansicht:

| Funktion | Verhalten |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Erfasst Overlays (verschachteltes Format v2), Indikatoren, Bereichslayout und Y-Achsen, `chart_style`, `display`, `time_zone` und `theme_overrides`. Daten, Viewport, Auswahl, aktives Werkzeug, Markierungsinteraktion, Locale, Hotkeys und Fensterstruktur sind ausgeschlossen. Eine feste Zone wird als `WorkspaceTimeZone::Fixed` gespeichert, ein Resolver mit IANA-Kennung als `WorkspaceTimeZone::Iana`; jeder andere eigene Resolver liefert `WorkspaceError::UnsupportedTimeZone`. |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | Strenger JSON-Roundtrip mit `WorkspaceError`; `WORKSPACE_FORMAT_VERSION = 2`. Ein v2-Dokument speichert `time_zone` als `{"kind":"fixed","offset_minutes":480}` oder `{"kind":"iana","identifier":"Asia/Shanghai"}` und lässt `timezone_minutes` in `display` weg; v1-Dokumente (`display.timezone_minutes`) werden weiterhin gelesen, auf eine feste Zone abgebildet, `show_timezone_suffix` bleibt erhalten, und sie werden als v2 zurückgeschrieben. Das Lesen einer v2-IANA-Zone erfordert das Feature `iana-timezone`. |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | Atomare Wiederherstellung mit Rückgabe von `RestoreReport`; setzt die erfasste Chart-Zeitzone und die Anzeigeoptionen erst, wenn alle Prüfungen bestanden sind. `RestoreStrategy::Strict` lehnt jede Inkonsistenz ab, `SkipUnknown` überspringt nur nicht registrierte eigene Indikatoren und meldet sie in `skipped_indicators`. Fehler wie `UnsupportedTimeZone` (eigener Resolver, deaktiviertes Feature, leere oder unbekannte IANA-Kennung) oder `InvalidDisplay { field, reason }` (`timezone_minutes` in v1, `time_zone.offset_minutes` in v2) lassen die Ansicht unverändert. |

Eine erfolgreiche Wiederherstellung leert Auswahl, aktives Werkzeug, Parameterdialog, Stileingabe, Marker-Hover/Pin, Fadenkreuz, Interaktions-Transienten und Bearbeitungshistorie; sie bricht eine ausstehende Textbearbeitung mit `OverlayTextEditClosed { committed: false }` ab und behält Seriendaten, Viewport, Auto-Follow, Basis-Theme, Locale, Hotkeys und Host-Marker.

## Ereignismarkierungen

| Methode | Verhalten |
|---|---|
| `markers()` | Aktuelle Ereignismarkierungen in Host-Reihenfolge. |
| `replace_markers(markers, cx)` | Validiert und ersetzt die vollständige Markierungsliste transaktional; eine identische Liste ist ein No-op, und Fehler lassen die alte Liste und den Interaktionszustand unberührt. |
| `clear_markers(cx)` | Löscht Markierungen sowie Hover- und angehefteten Detailzustand. |
| `marker_layout_stats()` | `MarkerLayoutStats` pro Frame aus dem letzten erfolgreichen Szenen-Build (Standard vor jeder Szene). Feldbedeutung und Invarianten siehe [Ereignismarkierungen](markers.md). |
| `hovered_marker()` | ID der Markierung, die gerade eine Hover-Zusammenfassung zeigt, falls vorhanden. |
| `active_marker()` | ID der Markierung, deren Detailkarte angeheftet ist, falls vorhanden. |
| `dismiss_marker_detail(cx)` | Schließt nur die angeheftete Detailkarte und behält die Markierungsliste. |

Markierungen sind reine Anzeigedaten und von Overlays und Workspace-Snapshots getrennt. Seit 0.8.0 richtet sich `ChartMarker.pane` auf jeden Bereich im wirksamen Layout (Standard `PaneId(0)`), die Formen sind `Bubble`/`Dot`/`Flag`, Farben verwenden `OverlayColor`, und die Tastaturaktionen `PreviousMarker`/`NextMarker` (Standard `[`/`]`) navigieren über platzierte Marker mit Detail in allen Bereichen; angeheftete Karten und Tastaturnavigation gibt es nur in GPUI. Die Persistenz erfolgt hostseitig über `klinegp::marker_store`. Semantik und Grenzen der Markierungen siehe [Ereignismarkierungen](markers.md).

## Ansichtsverknüpfung (GPUI)

| Methode | Verhalten |
|---|---|
| `link_group()` | Liefert das aktuelle `Option<&ChartLinkGroup>` oder `None`, wenn die Ansicht in keiner Gruppe ist. |
| `set_link_group(group, cx) -> bool` | Tritt einer Gruppe bei, wechselt sie oder verlässt sie: `Some(group)` meldet die Ansicht von der alten Gruppe ab (falls vorhanden), registriert ihre schwache Entität in der neuen und speichert das aktuelle Zeitfenster als Basislinie; `None` verlässt die aktuelle Gruppe. Liefert `false`, wenn die Ansicht bereits in derselben geteilten Gruppe ist oder bei `None` bereits außerhalb. Beitritt/Wechsel/Verlassen synchronisiert Viewport oder Fadenkreuz nicht sofort, benachrichtigt nicht und ändert weder `ChartState` noch Szenen-Cache oder Ereignisse. |

`ChartLinkGroup::new()` erstellt eine leere Gruppe; Klone teilen eine Mitgliedschaftstabelle (nur der Hauptthread darf sie nutzen). `member_count()` meldet lebende Mitglieder und bereinigt freigegebene Ansichten. Mitglieder werden als schwache Entitätsreferenzen gehalten, sodass eine Gruppe nie die Lebensdauer einer Ansicht verlängert; eine freigegebene Ansicht wird lazy aus der Gruppe entfernt. Die Gruppe wird vom Host erstellt und gehalten (kein globales Register), wird nicht serialisiert, gelangt nicht in `workspace_store` und ist nie Teil einer `ChartEvent`-Nutzlast. Den Synchronisierungsvertrag finden Sie unter [Interaktion & Tastenkürzel](interaction.md).

## Design, Locale und Anzeige

| Methode | Verhalten |
|---|---|
| `theme()` | Aktuell wirksames Design (Basisdesign plus Überschreibungen). |
| `base_theme()` | Basisdesign ohne Überschreibungen. |
| `theme_overrides()` | Aktuelle partielle Überschreibungsebene. |
| `set_theme(theme, cx)` | Ersetzt das Basisdesign; bestehende Überschreibungen bleiben erhalten und werden darauf angewendet. |
| `toggle_theme(cx)` | Schaltet dunkel/hell um (dunkel wird hell, jedes andere Basisdesign wird dunkel). |
| `is_light_theme()` | Ob das Basisdesign die helle Voreinstellung ist (Überschreibungen beeinflussen dies nicht). |
| `set_theme_overrides(overrides, cx)` | Ersetzt die partiellen Token-Überschreibungen; liefert `false` für einen gleichen Wert. |
| `clear_theme_overrides(cx)` | Löscht alle Überschreibungen und stellt das Basisdesign wieder her. |
| `locale()` | Aktuelle UI-Sprache. |
| `set_locale(locale, cx)` | Wechselt die UI-Sprache, übersetzt einen offenen Parameterdialog neu und leert Text-/Szenen-Caches. |
| `display_options()` | Globale Anzeigeoptionen: Preisgenauigkeit, Volumengenauigkeit, Tausendergruppierung, Zusammenfalten nachgestellter Nullen und Tooltip-Suffix. Symbolspezifische Abweichungen liefert `symbol_meta()`. |
| `set_display_options(options, cx)` | Ersetzt die Anzeigeoptionen; liefert `false` für einen gleichen Wert. Seit 0.9.0 gehören Zeitzonen nicht zu den Anzeigeoptionen; verwenden Sie `set_time_zone`. |
| `time_zone()` | Aktuelle chartweite `ChartTimeZone` (Standard `Fixed(TimeZoneOffset::UTC)`). |
| `set_time_zone(zone, cx)` | Ersetzt die chartweite Zeitzone; liefert `false` bei Gleichheit (feste Versätze werden nach Wert verglichen, Resolver per `Arc::ptr_eq`). Eine echte Änderung invalidiert den Scene-Cache, erhöht `ui_revision` und benachrichtigt; sie baut die Entity nicht neu auf und ändert weder Daten, Indikatoren, Overlays, Auswahl, Viewport noch Zahlenformatierung. |
| `symbol_meta()` | Aktuelle symbolbezogene Anzeigemetadaten oder `None`. |
| `set_symbol_meta(meta, cx)` | Ersetzt oder löscht symbolbezogene Metadaten. Beide Genauigkeitsfelder werden auf `0..=MAX_PRICE_PRECISION` begrenzt; ein gleicher normalisierter Wert liefert `false`, ohne den Szenen-Cache zu invalidieren, `ui_revision` zu erhöhen oder zu benachrichtigen. Eine Änderung invalidiert den Cache, erhöht `ui_revision`, benachrichtigt und liefert `true`, ohne Serie, Indikatoren, Viewport oder Overlays zu ändern. |
| `chart_style()` | Aktueller Stil des Hauptcharts. |
| `set_chart_style(style, cx)` | Wechselt den Stil des Hauptcharts (Kerzen, OHLC, Area, ...); liefert `false` für einen gleichen Wert. |
| `tick_formatters()` | Aktuelle Formatter für Preis-/Zeitachsen-Ticks. |
| `set_tick_formatters(formatters, cx)` | Ersetzt die Achsen-Tick-Formatter; nicht gesetzte Achsen behalten integrierte Labels. |
| `tooltip_formatter()` | Aktueller OHLC-Tooltip-Formatter. |
| `set_tooltip_formatter(formatter, cx)` | Ersetzt den OHLC-Tooltip-Formatter; nicht gesetzt behält die integrierten sieben Zeilen. |
| `hotkeys()` | Aktuelle Hotkey-Bindungen. |
| `set_hotkeys(hotkeys)` | Ersetzt die Hotkey-Bindungen; liefert `false` für gleiche Bindungen. |

`set_data` und ein erfolgreicher `switch_symbol` löschen `symbol_meta`; `switch_period` behält sie bei, und ein Symbolwechsel, der mangels Loader abgelehnt wird, lässt sie unverändert. Die Szene verwendet `DisplayOptions::with_symbol_meta`, um die Symbolgenauigkeit mit den globalen Optionen zusammenzuführen. `SymbolMeta::display_name` speist ausschließlich `accessibility_summary()`; Achsenlabels und Tooltips verwenden weiterhin die numerische Formatierung.

## Ereignis-Abonnements

| Methode | Verhalten |
|---|---|
| `event_listener()` | Aktueller Host-Ereignislistener. |
| `set_event_listener(listener)` | Setzt, ersetzt oder entfernt den Listener; ein neu installierter Listener startet mit dem aktuellen Zustand als Basis. |
| `subscribe_chart_events(handler)` | Fügt einen Callback hinzu und liefert eine Abonnement-ID; Callbacks laufen synchron und dürfen die Ansicht nicht verändern. |
| `unsubscribe_chart_events(id)` | Entfernt ein Abonnement; liefert `false` für eine unbekannte ID. |
| `clear_chart_event_subscriptions()` | Entfernt alle Callbacks und liefert, wie viele entfernt wurden. |
| `chart_event_subscription_count()` | Anzahl der aktuell auf der Ansicht registrierten Callbacks. |

## Eingabe und Export

| Methode | Verhalten |
|---|---|
| `handle_input_event(event, cx)` | Leitet ein Kern-`InputEvent` durch die Interaktions-Zustandsmaschine der mehreren Bereiche; liefert, ob das Ereignis konsumiert wurde. |
| `export_svg(options)` | Exportiert die zuletzt gebaute Szene als eigenständige SVG-Zeichenkette; liefert `NotRendered`, wenn noch keine Szene gezeichnet wurde. |

## Grenzen

- Diese Seite deckt nur `KLineChartView` ab. Typen und Methoden des Crates `klinegp-core` (Daten, Indikatoren, Overlays, Layout, Szene) sind auf [docs.rs/klinegp-core](https://docs.rs/klinegp-core) und in den unten verlinkten Leitfäden dokumentiert.
- Test-Helfer `*_for_tests` werden hinter einem Test-Feature kompiliert und hier absichtlich weggelassen.
- Signaturen werden nicht inline ausgeschrieben; wenn ein Parametertyp unklar ist, prüfen Sie auf docs.rs die genaue Signatur im aktuellen Release.
- Die Konfiguration erfolgt normalerweise beim Erstellen über `ChartConfig`; Laufzeit-Setter (`set_theme_overrides`, `set_locale`, `set_display_options`, `set_chart_style`, `set_hotkeys`, ...) liefern `false`, wenn sich der Wert nicht tatsächlich ändert.
- `push_tick`, `push_bar` und `set_hotkeys` fordern selbst kein Neuzeichnen an; der Host plant den nächsten Frame für Echtzeit-Ticks oder vollständige Balken und konfiguriert die Tastenabgleichung für Hotkeys.
- `link_group()` / `set_link_group()` gibt es nur in der GPUI-`KLineChartView`; die TUI hat keine Verknüpfung. `marker_store`-Funktionen sind freie Funktionen, keine Ansichtsmethoden.
- Die Arbeitsbereichspersistenz ist GPUI-only. Die TUI bietet die symmetrische Host-API `time_zone()` / `set_time_zone(zone) -> bool` (der nächste gerenderte Frame baut seine Szene mit der neuen Zone neu auf), hat aber keinen Workspace-Store und keine interaktive Zeitzonen-Auswahl; keiner der Renderer fügt eine Zeitzonen-Auswahl hinzu.

## Verwandte Themen

- [Datenanbindung](data-integration.md) — Loader-, Tick- und Wechselverhalten hinter den Datenmethoden.
- [Indikatoren](indicators.md) — integrierter Katalog, Legenden und Parameterdialoge.
- [Zeichnen & Overlays](overlays.md) — Overlay-Werkzeuge, Styling und `overlay_store`-Persistenz.
- [Funktionen](capabilities.md) — die vollständige Funktionsoberfläche und bekannte Grenzen.
- [Interaktion & Tastenkürzel](interaction.md) — Synchronisierungsregeln der `ChartLinkGroup` und die standardmäßigen `[`/`]`-Markerbindungen.
- [Ereignismarkierungen](markers.md) — Markerbereiche, Formen, Statistiken und `marker_store`.
