---
title: Versionen & Kompatibilität
description: Versionspolitik und Host-Upgrade-Leitfaden zu den Änderungen in 0.9.0, 0.8.0, 0.7.0, 0.4.0, 0.3.0 und 0.2.0, Kompatibilitätshinweisen und Migrationsschritten.
---

# Versionen & Kompatibilität

KLineGP folgt der semantischen Versionierung. Das aktuelle Release ist `0.9.0`; das erste öffentliche Release war `0.1.0` (2026-12-22). Da die Version noch unter 1.0 liegt, kann ein Minor-Release brechende API-Änderungen enthalten. Diese Seite erklärt die Versionspolitik und die Quellcode-Änderungen, die in den letzten Minor-Releases eingeführt wurden.

Installations-Pins für das aktuelle Release stehen unter [Erste Schritte](getting-started.md) und stimmen mit dem Cargo-Manifest des Workspaces überein. Die folgenden Abschnitte bleiben als dauerhafte Release-Notes erhalten, damit Hosts vom vorherigen Minor-Release oder älteren Versionen aktualisieren können.

## Versionspolitik

- Releases folgen `SemVer`. Vor `1.0.0` können Minor-Releases brechende API-Änderungen enthalten, und Patch-Releases sind für Fehlerbehebungen reserviert.
- Die aktuelle Version ist `0.9.0`; die erste öffentliche Version ist `0.1.0` (veröffentlicht am 2026-12-22).
- Release `0.2.0` (2026-12-25) fügte die schreibgeschützte Ebene der Ereignismarkierungen hinzu; seine Änderungen sind unten für Hosts dokumentiert, die von älteren Versionen aktualisieren.
- Versionshistorie und Hinweise pro Release stehen im Repository unter [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).
- API-Signaturen der veröffentlichten Version sind auf [docs.rs/klinegp](https://docs.rs/klinegp) und [docs.rs/klinegp-core](https://docs.rs/klinegp-core) veröffentlicht.
- Crate-Versionen folgen SemVer unabhängig von der JSON-Formatversion von `overlay_store`; eine unveränderte Formatversion bedeutet, dass gespeicherte Overlays keine Migration benötigen.
- GPUI ist exakt fixiert; verwenden Sie beim Upgrade von KLineGP den passenden GPUI-Pin aus Erste Schritte statt verschiedene GPUI-Releases zu mischen.

Jeder Release-Abschnitt unten ist ein dauerhafter Eintrag, gruppiert nach der Version, die eine Änderung eingeführt hat. Veröffentlichte Upgrade-Hinweise werden bei neuen Versionen nicht umgeschrieben.

Wenn Sie beim Upgrade ein oder mehrere Minor-Releases überspringen, lesen Sie alle dazwischenliegenden Abschnitte in Reihenfolge, damit kein Abhängigkeits-, Enum- oder Struct-Migrationsschritt fehlt.

## Neuerungen in 0.10.0

0.10.0 ergänzt das optionale Crate `klinegp-agg` für die Aggregation von Handels-Ticks zu mehrperiodigen OHLCV-Balken. Es ist ein eigenständiges Crate, das neben den bestehenden veröffentlicht wird; die bestehenden Crates behalten ihre öffentlichen APIs und ihr Verhalten ohne brechende Änderungen, sodass ein Upgrade von `0.9.0` keine Quellcode-Änderungen erfordert. Um Ticks zu aggregieren, fügen Sie `klinegp-agg = "0.9.0"` hinzu und lesen [Tick-Aggregation](aggregation.md); Installations-Pins für das aktuelle Release stehen unter [Erste Schritte](getting-started.md). Die Workspace-Version wechselt von `0.9.0` auf `0.10.0` durch den Release-Ablauf und nicht durch Handänderungen.

## Brechende Änderungen und Neuerungen in 0.9.0

0.9.0 ist das Marktzeit-Release: Zeitzonen wandern von `DisplayOptions` zu einer chartweiten `ChartTimeZone`, die pro Zeitstempel aufgelöst wird, mit optionaler IANA/DST-Unterstützung. Als Minor-Release vor 1.0 enthält es Änderungen auf Quellcode- und Wire-Ebene; für das Upgrade von `0.8.0` sind diese Anpassungen nötig:

1. **`DisplayOptions` enthält keine Zeitzone mehr:** Das Feld `timezone: TimeZoneOffset` und die Methode `format_tooltip_time(ts_ms)` wurden entfernt. `DisplayOptions` bleibt `Copy`; `show_timezone_suffix` bleibt. Aktualisieren Sie vollständige Struct-Literale und setzen Sie die Zeitzone stattdessen chartweit (`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` oder `ChartSceneInput.time_zone`). Tooltip-Zeiten formatieren Sie mit `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`.
2. **Neuer Zeitzonenvertrag:** `ChartTimeZone` (`Fixed(TimeZoneOffset)` oder `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone`, aber nicht `Copy`; Standard `Fixed(UTC)`; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier`; feature-gesteuertes `iana`) und `TimeZoneResolver` (`offset_at`, Standard-`label_at`, Standard-`identifier`) werden aus `klinegp-core` und der `klinegp`-Fassade exportiert. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone` und `time_ticks` behalten Signatur und Ausgabe für feste Offsets. Achsen-Ticks, Fadenkreuz-Blasen, Tooltip-Zeiten, Suffixe und `TimeLabelContext.timezone` werden pro Zeitstempel aufgelöst; `TimeLabelContext.timezone` bedeutet jetzt den an diesem Tick aufgelösten Offset.
3. **`time_ticks_with_options` wurde entfernt:** Verwenden Sie `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`. Der Parameter `options` bleibt aus Kompatibilitätsgründen für Aufrufstellen; die Zeitzone kommt nur aus `ChartTimeZone`.
4. **Szeneneingaben und Builder:** `ChartSceneInput` erhält das erforderliche geliehene Feld `time_zone: &ChartTimeZone`. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style` und `build_crosshair_with_options_and_tooltip_formatter` erhalten direkt nach `options` den Parameter `time_zone: &ChartTimeZone`. Die einfacheren Varianten behalten ihre Signatur und formatieren mit festem UTC. Aktualisieren Sie externe Struct-Literale und Aufrufer.
5. **GPUI- und TUI-Host-APIs:** `ChartConfig` erhält `time_zone: ChartTimeZone` (Standard `Fixed(UTC)`; `ChartConfig` bleibt `Clone`). `KLineChartView::time_zone()` und `set_time_zone(zone, cx) -> bool`; eine Änderung invalidiert den Szenencache, erhöht `ui_revision` und benachrichtigt, gleiche Werte liefern `false` (feste Offsets werden nach Wert verglichen, Resolver nach `Arc::ptr_eq`). `set_display_options` berührt keine Zeitzonen mehr. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool` spiegeln dies und bauen die Szene im nächsten Frame neu auf. Keiner der Renderer fügt einen interaktiven Zeitzonen-Selektor hinzu.
6. **Optionales `iana-timezone`-Feature:** standardmäßig deaktiviert auf `klinegp-core`, `klinegp-gpui`, `klinegp-tui` und `klinegp`; es ergänzt `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` und reicht das Feature an die anderen Crates weiter, gestützt auf `jiff 0.2.46` mit gebündelter tzdb. Standard-Builds behalten ihre Abhängigkeitsmenge. `klinegp` reicht das Feature an core und gpui weiter, damit IANA im Workspace gelesen und geschrieben werden kann.
7. **Workspace-Format v2:** `WORKSPACE_FORMAT_VERSION` ist `2`; `WorkspaceEnvelope` erhält `time_zone: WorkspaceTimeZone`, und `display` verliert `timezone_minutes` (`show_timezone_suffix` bleibt). `capture_workspace(&view)` gibt nun `Result<WorkspaceEnvelope, WorkspaceError>` zurück; benutzerdefinierte Resolver liefern `WorkspaceError::UnsupportedTimeZone`. Das v2-Wire-Format nutzt `"time_zone":{"kind":"fixed","offset_minutes":480}` oder `{"kind":"iana","identifier":"Asia/Shanghai"}`. v1-Dokumente werden weiterhin gelesen (`display.timezone_minutes` wird auf eine feste Zone abgebildet, `show_timezone_suffix` bleibt) und als v2 zurückgeschrieben. Lesen oder Anwenden eines IANA-Workspace erfordert das Feature `iana-timezone`; leere oder unbekannte Kennungen, ungültige Offsets und unbekannte `kind`-Werte schlagen explizit fehl, und `apply_workspace` lässt die Ansicht bei Fehlern unverändert. `WorkspaceError` erhält `UnsupportedTimeZone { reason }`; ungültige Offsets verwenden `InvalidDisplay` mit Feld `timezone_minutes` (v1) oder `time_zone.offset_minutes` (v2).
8. **Unverändert:** `ChartEvent` hat weiterhin 16 Varianten, die Formate von `overlay_store` und `marker_store` sind unverändert, `TimeZoneOffset` und die Ausgabe der Festoffset-Formatierung bleiben gleich, und es wird keine Zeitzonen-UI und kein CLI-Flag ergänzt. `Bar.ts` bleibt in UTC-Millisekunden; Zeitzonen ändern nur Anzeigetext und `TimeLabelContext.timezone`.

Migrationsbeispiele:

```rust
use klinegp_core::{ChartTimeZone, DisplayOptions, TimeZoneOffset, time_ticks_with_zone};

// 0.8: the fixed offset lived in DisplayOptions.
let old_display = DisplayOptions {
    timezone: TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC),
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let old_tooltip = old_display.format_tooltip_time(bar.ts);

// 0.9: the zone is chart-level; DisplayOptions stays Copy without a zone.
let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC));
let display = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let ticks = time_ticks_with_zone(&series, &viewport, plot, 80.0, &display, &zone);
let tooltip = zone.format_tooltip_time(bar.ts, display.show_timezone_suffix);

// GPUI: set ChartConfig.time_zone at construction or call view.set_time_zone(zone, cx).
// TUI: app.set_time_zone(zone); workspace: capture_workspace(&view)? now returns a Result.
```

## Brechende Änderungen und Neuerungen in 0.8.0

0.8.0 ist das Release für mehrbereichige Ereignismarkierungen und Chart-Verknüpfung. Als Minor-Release vor 1.0 enthält es Änderungen auf Quellcodeebene; das Upgrade von `0.7.1` erfordert diese Aktualisierungen:

1. **`ChartMarker` erhält ein Pane:** `ChartMarker` hat jetzt `pub pane: PaneId` nach `id`. `ChartMarker::new` setzt `PaneId(0)` (den Hauptpreisbereich), und `with_pane(pane)` ändert es. Ergänzen Sie `pane: PaneId(0)` in vollständigen Struktur-Literalen (oder bauen Sie mit `ChartMarker::new(...).with_pane(...)`) und berücksichtigen Sie das Feld in erschöpfender Destrukturierung oder verwenden Sie `..`. `pane` wird nicht von `MarkerError` validiert; das Layout überspringt Bereiche, die nicht im wirksamen Layout liegen.
2. **`MarkerStyle` ändert seine Felder:** `{ color: OverlayColor, shape: MarkerShape }` ersetzt `{ color_index: u8 }`. `MarkerStyle::default()` ist `OverlayColor::Palette(0)` plus `MarkerShape::Bubble`, daher wird das alte `MarkerStyle { color_index: n }` zu `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` (oder `MarkerStyle::default()`, wo Palette 0 und Bubble gemeint sind). Palettenindizes außerhalb des Bereichs liefern weiterhin `MarkerError::InvalidColorIndex { color_index }`, und `OverlayColor::Custom(Color)` wird jetzt akzeptiert. `MarkerShape::{Bubble, Dot, Flag}` serialisiert als snake_case `bubble`/`dot`/`flag`.
3. **Layout-Strukturen ändern sich:** `MarkerBubbleLayout` ersetzt `color_index` durch `color: OverlayColor` und ergänzt `pane: PaneId` sowie `shape: MarkerShape`; `MarkerCardLayout.color_index` wird zu `color: OverlayColor`; `MarkerFrameLayout` ergänzt `stats: MarkerLayoutStats` (ein neuer öffentlicher Typ, exportiert aus `klinegp-core` und `klinegp`). Aktualisieren Sie externe Struktur-Literale und Destrukturierung (einschließlich Layout-Mocks). Neuer Mehrbereichs-Einstieg `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`; `layout_marker_frame`/`layout_marker_bubbles` bleiben Ein-Bereich-Wrapper für `PaneId(0)`, und `layout_marker_card` behält seine Signatur.
4. **`HotkeyAction` hängt Marker-Aktionen an:** `PreviousMarker` und `NextMarker` sind neue Varianten. Das Enum ist `#[non_exhaustive]`, daher brauchen externe Matches neue Zweige oder den Wildcard-Zweig. Standardmäßige unveränderte `[`/`]`-Bindungen sind Teil von `HotkeyBindings::default_bindings()` und `default_action_for`, gesteuert durch `builtin_enabled` wie die übrigen Standards; explizite `with_binding`-Überschreibungen haben Vorrang. Die Navigation sendet nur das bestehende `MarkerInteractionChanged` und verbraucht die Taste nicht, wenn kein Ziel existiert.
5. **Neue `marker_store`-Fassade:** `klinegp::marker_store` (Funktionen und Typen an der Crate-Wurzel re-exportiert) ergänzt `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers` und `deserialize_markers`. Format v1 ist neu und hat keine frühere Version zum Lesen; `overlay_store` v1/v2 und `workspace_store` v1 sind unverändert, und Marker werden nicht zu Workspace-Snapshots hinzugefügt.
6. **Neue GPUI-API `ChartLinkGroup`:** `ChartLinkGroup` (definiert in `klinegp-gpui`, re-exportiert von `klinegp`), `KLineChartView::link_group()` und `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. Es ist pro Ansicht opt-in, wird vom Host erstellt und über geklonte Handles gehalten, speichert nur schwache Mitglieder und synchronisiert nur das Zeitfenster und Fadenkreuz des Hauptbereichs. Die TUI unterstützt es nicht.
7. **Ereignis- und Formatstabilität:** `ChartEvent` bleibt bei 16 Varianten — für Markernavigation oder Verknüpfung wird keine Variante hinzugefügt. `MarkersChanged` trägt die neuen `ChartMarker`-Felder; `ChartConfig` ist unverändert; es werden keine neuen Laufzeitabhängigkeiten hinzugefügt.

Migrationsbeispiele: `let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` ersetzt `let style = MarkerStyle { color_index: 3 };`; ein Marker-Literal wird zu `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }` oder vorzugsweise zu `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)`; `view.replace_markers(markers, cx)` ist unverändert. Der Zugriff auf `bubble.color_index` wird zu `bubble.color`, und `bubble.shape` / `bubble.pane` stehen neu zur Inspektion zur Verfügung.

## Brechende Änderungen und Neuerungen in 0.7.0

0.7.0 ist das Release für den kreativen Workspace. Das Upgrade von `0.6.0` bringt diese Quellcode-Änderungen und Ergänzungen:

1. **Nutzlast und Varianten von `ChartEvent`:** `SelectionChanged` trägt jetzt `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` (die vollständige Auswahl in Zeichenreihenfolge). Drei Varianten wurden angehängt: `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }` und `OverlayTextEditClosed { overlay, committed }` (insgesamt 16 Varianten). Aktualisieren Sie erschöpfende Destrukturierungen von `SelectionChanged` und behalten Sie `_`-Fallback-Zweige für das `#[non_exhaustive]`-Enum.
2. **Felder von `ChartSceneInput`:** ergänzt die geliehenen Felder `selected_overlays: &[OverlayId]` und `marquee: Option<Rect>`; aktualisieren Sie externe Struktur-Literale.
3. **Feld von `ChartConfig`:** ergänzt `history_capacity: usize` (Standard `DEFAULT_HISTORY_CAPACITY = 100`; `0` deaktiviert die Verlaufsaufzeichnung). Aktualisieren Sie vollständige Struktur-Literale oder verwenden Sie `..Default::default()` / `..ChartConfig::single_pane()`.
4. **`HotkeyAction` und Standards:** ergänzt `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays` und `DeleteSelectedOverlays`; externe erschöpfende Matches brauchen neue Zweige. Standardmäßig lösen Delete/Backspace jetzt `DeleteSelectedOverlays` aus (alle ausgewählten entsperrten Overlays, ein Verlaufseintrag) statt des älteren `DeleteSelectedOverlay` (nur primär). Die ältere Variante bleibt für Host-Bindungen verfügbar, hat aber keine Standardbindung. Die Bearbeitungsstandards Plattform-Primär+C/X/V/D/A werden als implizite Schicht aufgelöst (nicht von `bindings()` zurückgegeben), nach explizitem `with_binding` und eigenen Bindungen und vor der integrierten Navigation; `default_action_for` fragt sie ab, und `HotkeyBindings::with_builtin_enabled(false)` deaktiviert sie (wenden Sie die Bindungen über `set_hotkeys` oder `ChartConfig.hotkeys` an).
5. **Workspace-Persistenz:** neues `klinegp::workspace_store` (`WORKSPACE_FORMAT_VERSION = 1`, verschachteltes Overlay-Dokument v2) ergänzt `WorkspaceEnvelope`, `WorkspaceOverlays`, `WorkspacePane`, `WorkspaceIndicator`, `RestoreOptions`, `RestoreStrategy::{Strict, SkipUnknown}`, `RestoreReport`, `SkippedIndicator`, `WorkspaceError`, `capture_workspace`, `serialize_workspace`, `deserialize_workspace` und `apply_workspace`. Es erfasst Overlays, Indikatoren, Bereiche/Y-Achsen, Chartstil, Anzeigeoptionen und Theme-Overrides; Daten, Viewport, Auswahl, Locale, Hotkeys und Fensterstruktur werden nicht persistiert. `overlay_store` bleibt Formatversion 2, daher benötigt bestehendes Overlay-JSON keine Migration.
6. **Overlay-Zwischenablage und Vervielfältigung:** ergänzt `OverlayClipboard` (`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`), `OverlayClipboardError`, `PasteOffset::{Auto, None, Data}`, die Fassadenfunktionen `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` mit `ClipboardEnvelopeError` sowie die View-Methoden `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`.
7. **Textbearbeitung (Host-Modal-Fallback):** Der IME-Spike in 0.7.0 schloss keine echte CJK-IME-Verifikation ab, daher scheiterte das IME-Gate, und es wird kein Inline-Editor in der Zeichenfläche und kein reiner ASCII-Editor ausgeliefert. Ergänzt `validate_overlay_text`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit` sowie die Ereignisse `OverlayTextEditRequested`/`OverlayTextEditClosed`. Hosts bearbeiten Text in einem eigenen modalen Eingabesteuerelement (einschließlich IME) und rufen Commit/Abbrechen auf; die Textregeln sind unverändert (nicht leer, einzeilig, keine Steuerzeichen, höchstens 160 Unicode-Skalare).
8. **Ergänzende Auswahl- und Historien-APIs:** `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction` und `cancel_edit_transaction`. Klick mit dem primären Plattform-Modifikator schaltet die Auswahl um; Shift+Ziehen auf leerer Zeichenfläche startet die Auswahlrechteck-Auswahl; das Ziehen eines ausgewählten entsperrten Objekts bewegt die ganze Gruppe.

## Brechende Änderungen und Neuerungen in 0.4.0

0.4.0 wurde am 2026-12-29 veröffentlicht; das Upgrade von `0.3.0` auf `0.4.0` bringt folgende Quellcode- und Serialisierungsänderungen:

1. **`OverlayStyle`-Farbefeld:** `color_index: u8` wird durch `color: OverlayColor` ersetzt (`OverlayColor::Palette(i)` für Palettenindizes `0..8` oder `OverlayColor::Custom(color)` für beliebiges RGBA; altes `color_index: 0` wird zu `OverlayColor::Palette(0)`). Altes JSON-`color_index` wird weiterhin gelesen und auf `Palette` abgebildet.
2. **`OverlayLineStyle`:** jetzt `#[non_exhaustive]` und mit `Dotted`; externe `match`-Ausdrücke brauchen einen `_`-Zweig. JSON schreibt snake_case `"solid"`/`"dashed"` (und `"dotted"`) statt `"Solid"`/`"Dashed"`; das Lesen akzeptiert beide Schreibweisen über Aliase.
3. **`overlay_store`-Version:** `OVERLAY_FORMAT_VERSION` und das geschriebene `"version"` sind jetzt `2` (Stile schreiben `"color"` und snake_case `line_style`). `deserialize_overlays` liest weiterhin `1` und `2` (`1..=2`); v1-Daten werden beim nächsten `serialize_overlays`-Speichern auf v2 umgestellt.
4. **`OutputDraw`-Varianten:** das ohnehin `#[non_exhaustive]`-Enum erhält `Step` und `Band { other: OutputId }`; vorhandene `_`-Fallbacks bleiben unverändert gültig.
5. **`ChartEvent::CustomHotkey`:** am Ende des ohnehin `#[non_exhaustive]`-`ChartEvent` nach `PaneDividerDragged` angehängt (jetzt 13 Varianten). Behalten Sie `_`-Zweige in externen Matches. Wie unter [Ereignisse](events.md) beschrieben, wird `CustomHotkey` separat gesendet und geht nicht in den Snapshot-Batch der 12 Zustandsereignisse ein.
6. **Stilpanel-Layoutstruktur:** `OverlayStyleEditorLayout` erhält `hex_input_rect` (volle Literale/Muster aktualisieren) und feste Höhe `132`→`166` (Mindestbereich `332×148`→`332×182`). `controls` wächst von 17 auf 18 mit verschobenen Indizes: Linienstile `8..11`, Breiten `11..14`, Füllen/Labels/Reset/Schließen `14..18`. `layout.control(...)` statt fester Indizes verwenden.
7. **Stilpanel-Aktionsenum:** `OverlayStyleEditorAction` ist nicht `#[non_exhaustive]` und erhält `SetCustomColor(Color)`; externe erschöpfende `match` benötigen einen Arm oder `_`. `SetLineWidth` akzeptiert jetzt jeden endlichen Wert `0.5..=8.0` (Presets bleiben `1.5`/`3.0`/`6.0`).

```rust
use klinegp_core::{Color, OverlayColor, OverlayLineStyle, OverlayStyle};

let style = OverlayStyle {
    color: OverlayColor::Palette(3), // or OverlayColor::Custom(Color { r: 51, g: 102, b: 204, a: 255 })
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
let name = match style.line_style {
    OverlayLineStyle::Solid => "solid",
    OverlayLineStyle::Dashed => "dashed",
    OverlayLineStyle::Dotted => "dotted",
    _ => "other", // required outside crate: OverlayLineStyle is now #[non_exhaustive]
};
let _ = name;
```

Neue Funktionen in `0.4.0` (siehe [Eigene Indikatoren](custom-indicators.md), [Zeichnen & Overlays](overlays.md), [Interaktion](interaction.md) und [Achsen & Formatierung](axes-and-formatting.md)):
- Eigene Indikatoren: geteilter Nur-Lese-`IndicatorCatalog`, `Step`/`Band`-Ausgaben, `IndicatorOutputStyle`-Overrides je Ausgabe und `IndicatorSnapshot`-Erfassung über `view.indicator_snapshots()` (nur Erfassung; Stapelwiederherstellung und `workspace_store`-Persistenz folgen in 0.5).
- Overlays und Hotkeys: `OverlayColor::Custom`-RGBA, `Dotted`-Linien, Hex-Eingabe (`parse_hex_color`, `set_selected_overlay_hex_color`), Mengenabfrage/-löschung (`OverlayFilter`, `overlay_ids`, `remove_overlays`, `remove_overlays_matching`), eigene Hotkeys (`CustomHotkeyBinding`, `with_custom_binding` mit `ChartEvent::CustomHotkey`) sowie `format_big_number` mit `BigNumberStyle`.

## Brechende Änderungen und Ergänzungen in 0.3.0

0.3.0 wurde am 2026-12-28 veröffentlicht; das Upgrade von 0.2.0 bringt die folgenden Änderungen auf Quellcodeebene mit sich.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` und `Period` sind jetzt `#[non_exhaustive]`. Vollständige Matches in nachgelagertem Code müssen einen Wildcard-Zweig (`_`) erhalten.
- `Period` ergänzt `Second1`, `Second5`, `Second15`, `Second30`, `Year1` und `Custom(PeriodSpec)` sowie die neuen öffentlichen Typen `PeriodSpec { unit: PeriodUnit, span: u32 }` und `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Bestehende Perioden-JSON-Werte wie `"Min1"` bleiben lesbar; benutzerdefinierte Perioden verwenden die extern getaggte Form `{"Custom":{"unit":"Minute","span":2}}`. Da `Custom(PeriodSpec)` Daten trägt, ist `Period` kein feldloses Enum mehr: Ganzzahl-Casts wie `period as u8` kompilieren nicht mehr. Ersetzen Sie sie durch ein explizites `match` (wie die `tag`-Zuordnung unten), `label()` oder serde.
- `DisplayOptions` erhält `volume_precision: Option<u8>` zwischen `price_precision` und `group_thousands`. Jedes vollständige Struktur-Literal muss das Feld ergänzen oder `..Default::default()` verwenden. Dasselbe gilt für vollständige Destrukturierungsmuster: Feld ergänzen oder `..` verwenden.
- `SymbolMeta` wird aus dem Core-Crate und der Fassade exportiert; die Ansicht ergänzt `set_symbol_meta(meta, cx)` und `symbol_meta()`. `set_symbol_meta` begrenzt beide Genauigkeitsfelder auf `0..=12`; ein gleicher normalisierter Wert liefert `false`, ohne den Szenen-Cache zu invalidieren, `ui_revision` zu erhöhen oder zu benachrichtigen. Eine Änderung invalidiert den Cache, erhöht `ui_revision` und benachrichtigt. `set_data` und ein erfolgreicher `switch_symbol` löschen die Metadaten, `switch_period` behält sie bei, und ein wegen fehlendem Loader fehlgeschlagener Symbolwechsel lässt sie unverändert. `SymbolMeta::display_name` beeinflusst nur die Barrierefreiheits-Zusammenfassung. `DisplayOptions::with_symbol_meta` ist der einzige Zusammenführungspunkt; Symbolgenauigkeit hat Vorrang, globale Optionen dienen als Rückfall.
- `ChartConfig` erhält am Ende zwei `bool`-Felder: `zoom_enabled` und `scroll_enabled`, beide standardmäßig `true`. Vollständige Struktur-Literale müssen beide Felder ergänzen oder `..Default::default()` (oder eine andere Basis wie `ChartConfig::single_pane()`) verwenden; vollständige Destrukturierungsmuster müssen sie ergänzen oder `..` verwenden. Beide lassen sich zur Laufzeit über die Getter und Setter der Ansicht ohne Neuzeichnen umschalten. `PaneInsert` und die neuen Methoden für Bereiche, Overlays und Viewport sind ergänzende APIs; die JSON-Version von `overlay_store` bleibt unverändert.
- `ChartEvent` (bereits `#[non_exhaustive]`) hängt nach `RealtimeStatusChanged` vier Varianten an: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` und `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, samt dem neuen öffentlichen Typ `ViewportActionKind { Zoom, Scroll }`. Bestehende Matches mit Wildcard-Zweig kompilieren weiter, und die bestehenden sieben Ereignisarten sowie `RealtimeStatusChanged` behalten Semantik und relative Reihenfolge. `set_pane_height_ratio` löst jetzt bei Erfolg `PanesChanged` aus. Programmgesteuertes `zoom_at_*` und `scroll_*` (einschließlich `scroll_to_real_time`) löst jetzt `ViewportAction` nach `VisibleRangeChanged` aus, wenn sich der Viewport tatsächlich ändert; `set_viewport` löst weiterhin nur `VisibleRangeChanged` aus. Keine Änderung an Cargo, Version oder `overlay_store`.

Migrationsbeispiel:

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## Brechende Änderungen in 0.2.0

Das Release `0.2.0` ergänzt die schreibgeschützte Ebene der Ereignismarkierungen, was zwei brechende Änderungen auf Quellcodeebene für Downstream-Code mit erschöpfendem Matching mit sich bringt:

- `ChartEvent` erhält zwei neue Varianten, `MarkersChanged` und `MarkerInteractionChanged`. Ein erschöpfendes `match` im Downstream auf `ChartEvent` muss Zweige für beide Varianten oder einen Wildcard-Zweig ergänzen.
- `Layer` erhält eine neue Variante `Marker`. Ein erschöpfendes `match` im Downstream auf `Layer` muss einen `Layer::Marker`-Zweig ergänzen. Markerblasen werden auf `Layer::Marker` gezeichnet, während Hinweislinien auf `Layer::Overlay` und Detailkarten auf `Layer::Tooltip` bleiben.
- Die Ereignis-Dispatch-Reihenfolge wird erweitert und nicht umsortiert: Die ursprünglichen fünf Ereignisarten behalten ihre relative Reihenfolge, und die beiden Marker-Ereignisse werden nach `OverlayToolChanged` angehängt, zuerst `MarkersChanged`, dann `MarkerInteractionChanged`. Der Ereignis-Snapshot speichert nur die Marker-Revision und die Marker-Interaktions-IDs.

## In 0.2.0 hinzugefügt

- Schreibgeschützte Marker-Typen und Hilfsfunktionen, exportiert aus `klinegp-core` und der `klinegp`-Fassade: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` und `Point`), `MarkerSide` (`Above` und `Below`), `MarkerStyle` (Theme-Palettenindex 0..8), `MarkerDetail` und `MarkerError`, dazu `validate_markers` sowie die Layout- und Trefferprüfungshelfer für Blasen, Karten und Frames.
- Neue Marker-APIs der Ansicht:

| Ansichtsmethode | Verhalten |
|---|---|
| `markers` | Liefert die aktuellen Marker in Host-Reihenfolge; leer, bis der Host eine Liste übergibt. |
| `replace_markers` | Validiert und ersetzt die vollständige Markerliste transaktional; eine identische Liste ist wirkungslos. |
| `clear_markers` | Löscht Marker sowie Hover- und angehefteten Detailzustand. |
| `hovered_marker` | Marker-ID, die aktuell eine Hover-Zusammenfassung zeigt, falls vorhanden. |
| `active_marker` | Marker-ID, deren Detailkarte angeheftet ist, falls vorhanden. |
| `dismiss_marker_detail` | Schließt nur die angeheftete Detailkarte, ohne die Markerliste zu ändern. |

- Die Einzelchart-Werkbank in `preview-web` zeigt synthetische, vom Host verwaltete Beispielmarker mit der Beschriftung "Example markers · not strategy signals" / "示例标记，非策略信号". Die Matrixansicht und die Desktop-Vorschau bleiben unverändert.
- `0.2.0` ergänzt außerdem öffentliche Elemente für die Preisachse bei schmalen Viewports, darunter `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` und Szenen-Builder-Helfer mit dem Suffix `_with_style`. Die vollständige Liste steht im CHANGELOG und auf docs.rs.

## Upgrade-Schritte

1. Aktualisieren Sie die Abhängigkeitsversionen. Verwenden Sie `klinegp = "0.9.0"` und fixieren Sie `gpui = "=0.3.0"`; ein Host, der nur den Berechnungskern benötigt, kann allein von `klinegp-core = "0.9.0"` abhängen.
2. Für das Upgrade auf 0.9.0 entfernen Sie `timezone` aus `DisplayOptions`-Literalen, ersetzen Aufrufe von `DisplayOptions::format_tooltip_time` durch `ChartTimeZone::format_tooltip_time`, ergänzen `time_zone` in `ChartSceneInput` und den beiden vollständigen Fadenkreuz-Buildern, ersetzen `time_ticks_with_options` durch `time_ticks_with_zone`, behandeln das `Result` von `capture_workspace` und verschieben die Zeitzone in `ChartConfig.time_zone` / `set_time_zone`. Workspace-v1-JSON wird weiterhin gelesen und als v2 zurückgeschrieben; aktivieren Sie `iana-timezone` nur, wenn IANA-Zonen benötigt werden.
3. Für das Upgrade auf 0.8.0 ergänzen Sie `pane` in `ChartMarker`-Struktur-Literalen, schreiben `MarkerStyle`-Werte in `{ color, shape }` um (im Beispielcode wird `MarkerStyle { color_index: n }` zu `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`), aktualisieren Literale und Destrukturierung von `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout` und decken `PreviousMarker`/`NextMarker` in erschöpfenden `HotkeyAction`-Matches ab (das Enum ist `#[non_exhaustive]`). `marker_store` und `ChartLinkGroup` sind optional zu übernehmen.
4. Ergänzen Sie Wildcard-Zweige (`_`) in erschöpfenden Matches auf den `#[non_exhaustive]`-Enums: `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` und `Period`.
5. Ersetzen Sie Ganzzahl-Casts auf `Period` wie `period as u8` durch ein explizites `match`, `label()` oder serde. Benutzerdefinierte Perioden verwenden `PeriodSpec` (`unit: PeriodUnit, span`) und die extern getaggte JSON-Form `{"Custom": ...}`, während bestehende Werte wie `"Min1"` weiter lesbar bleiben.
6. Passen Sie vollständige Struktur-Literale und erschöpfende Destrukturierung an: ergänzen Sie `volume_precision` auf `DisplayOptions`, `zoom_enabled`, `scroll_enabled`, `history_capacity` auf `ChartConfig` und `selected_overlays`/`marquee` auf `ChartSceneInput`, oder verwenden Sie `..Default::default()` (oder eine Basis wie `ChartConfig::single_pane()`) und `..` in Mustern, wo passend. Für das Upgrade auf 0.7.0 aktualisieren Sie außerdem die Destrukturierung von `SelectionChanged` und erschöpfende `HotkeyAction`/`ChartEvent`-Matches. Das neue `SymbolMeta` und die neuen Ansichtsmethoden sind optional.
7. Prüfen Sie die Verhaltensänderung in 0.7.0 für Delete/Backspace: Standardmäßiges Mengenlöschen ersetzt das Löschen nur des primären Objekts. Wenn ein Host das alte Einzelzielverhalten benötigt, binden Sie `HotkeyAction::DeleteSelectedOverlay` ausdrücklich oder rufen `delete_selected_overlay` auf; die ältere Aktion hat keine Standardbindung.
8. Wenn Sie von einer Version vor `0.2.0` (wie `0.1.0`) aktualisieren, wenden Sie zusätzlich den Abschnitt `0.2.0` oben an: Behandeln Sie `Layer::Marker` in expliziten `Layer`-Matches und decken Sie `MarkersChanged` und `MarkerInteractionChanged` auf `ChartEvent` ab (explizite Zweige oder Wildcard-Zweig). Siehe [Ereignismarkierungen](markers.md) für `replace_markers` und das schreibgeschützte Markermodell.
9. Hosts, die die neuen APIs nicht aufrufen, benötigen keine Verhaltensänderungen; `overlay_store`-v1-JSON wird weiterhin gelesen und beim nächsten Speichern auf v2 umgestellt. Die vollständige Liste der Ergänzungen einschließlich der neuen `ChartEvent`-Varianten und Bereichs-, Overlay- und Viewport-APIs steht im CHANGELOG und auf docs.rs.

Um die 0.2.0-Markerereignisse explizit zu behandeln und gleichzeitig zusätzliche `ChartEvent`-Varianten zu tolerieren, behalten Sie einen Wildcard-Zweig bei:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Kompatibilität und Plattform

- Toolchain: Rust 1.101.0 mit edition 2024. GPUI ist auf `gpui = "=0.3.0"` fixiert.
- Verifikation der Release-Umgebung: Release-Prüfungen und Veröffentlichung laufen auf Linux x86_64 (`ubuntu-latest`); die CI führt Workspace-Builds sowie `klinegp-core`- und GPUI-Headless-Tests auf Linux x86_64 und Windows x86_64 aus; Echtfenster-Verifizierung und Leistungsbudget-Baselines bleiben auf macOS arm64 beschränkt.
- Lizenz: Apache-2.0.
- Persistenz: `overlay_store`-v1-JSON wird weiterhin gelesen und beim nächsten Speichern auf v2 umgestellt; 0.4 schreibt Formatversion `2`. `workspace_store` schreibt Formatversion `2` und liest weiterhin v1 (`display.timezone_minutes` wird auf eine feste Zone abgebildet); `marker_store` ist ein neues getrenntes v1-Format für Ereignismarkierungen und nicht Teil von Workspace-Snapshots.

## Vor 0.1.0

Es gab keine frühere öffentliche API, daher besteht keine Migrationszusage für Versionen vor `0.1.0`.

## Verwandte Themen

- [Erste Schritte](getting-started.md) — das aktuelle Release installieren und die fixierte Toolchain abgleichen.
- [Funktionen](capabilities.md) — die vollständige Funktionsfläche und bekannte Grenzen.
- [Ereignismarkierungen](markers.md) — Markerdatenmodell, Validierung, Interaktion und Grenzen.
- [Ereignisse](events.md) — `ChartEvent`-Nutzlasten, Dispatch-Reihenfolge und Abonnements.
