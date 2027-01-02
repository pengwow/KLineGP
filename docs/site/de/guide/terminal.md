---
title: Terminal-TUI
description: "Nur-Lese-Terminalanalyse mit klinegp-tui und der klinegp CLI: Installation, Bedienung, hostseitige Overlays und Marker, Tick-/Bar-Updates, Kompatibilität und Grenzen."
---

# Terminal-TUI

`klinegp-tui` ist der zweite Renderer und bildet dieselbe `klinegp-core`-Szene auf einen `ratatui_core::Buffer` ab. Mit dem `app`-Feature stehen `TuiApp`, `Input`, `PointerInput`, Wiedergabezustand und deterministische Datenhelfer bereit; das Repository-Crate `klinegp-cli` umschließt diesen Zustand mit einer crossterm-Terminalschleife und wird als `klinegp`-Binary installiert. Keine Chart-Semantik wird im Terminal neu implementiert: Viewport, Achsenskalierung, Legenden, Fadenkreuz, Overlays, Marker und Trefferprüfungen stammen aus `ChartState`, `compose_chart_scene` und den Core-Trefferfunktionen.

## Nur-Lese-Unterstützungsmatrix

| Bereich | Unterstützt | Grenze |
| --- | --- | --- |
| Szenenrendering | Dieselbe Core-Szene: zwei Bereiche (Haupt + Volumen), MA(20)/MA(60)/VOL, Kerzen, Achsen, Legenden, LOD, truecolor/256/16/mono-Paletten und CJK-fähiger Text | Nur-Lese-Renderer; keine terminalspezifische Chart-Semantik |
| Fadenkreuz und Tooltip | Tastatur `H`/`L`/`K`/`J` und `c`, Zeiger-Hover; Legendenwerte und Tooltip kommen aus der gemeinsamen Szene | Nur lesend; kein angehefteter Tooltip |
| Zeitzonen | Chartweite `TuiApp::time_zone()` / `set_time_zone(zone)` (Standard `ChartTimeZone::fixed(TimeZoneOffset::UTC)`); Achsenbeschriftungen, Blasen und Tooltip-Zeiten werden pro Zeitstempel über einen festen Versatz, einen Host-`TimeZoneResolver` oder den feature-gebundenen IANA-Resolver aufgelöst | Keine interaktive Zeitzonen-Auswahl, kein CLI-Flag und keine Arbeitsbereichspersistenz; der nächste gerenderte Frame baut seine Szene mit der neuen Zone neu auf |
| Overlays | Hostseitige Liste über `replace_overlays`; Auswahl per Klick oder `set_selected_overlay` | Kein Erstellen, Ziehen, Bearbeiten von Ankern oder Text oder Persistieren im Terminal |
| Ereignis-Marker | Hostseitige Liste über `replace_markers`; 0.8.0 ordnet Marker in jedem wirksamen Bereich über `layout_marker_frame_panes` an und prüft sie auf Treffer, rendert `Bubble`/`Dot`/`Flag`-Formen und Paletten- oder eigene RGBA-Farben über die gemeinsame Core-Szene und aktualisiert den Hover-Zustand für Marker mit `detail` (keine sichtbare Hover-Zusammenfassung und keine Karte) | Keine feste Detailkarte, kein Anheften, keine Bearbeitung und keine Tastatur-Markernavigation |
| Marker-Tastaturnavigation und Ansichtsverknüpfung | Nicht unterstützt | `PreviousMarker`/`NextMarker` und `ChartLinkGroup` gibt es nur in GPUI; die TUI hat keine `HotkeyAction`-Markernavigation und keine Gruppenverknüpfung |
| Marker-Persistenz | Nur hostseitig: `klinegp::marker_store`-v1-JSON steht dem Host zur Verfügung | Nicht in die CLI/TUI eingebunden; der Host validiert, speichert und übergibt Marker erneut mit `replace_markers` |
| Maus | Bewegen hovert Fadenkreuz oder Marker-Form (ein Dot trifft auch, wenn sein 8px-Rechteck die Zelle überlappt); Linksklick wählt ein Overlay | Kein Ziehen zur Bearbeitung, kein Mausrad-Zoom, keine vollständige Mausinteraktion |
| Steuerung | Abspielen/Pause, Geschwindigkeit 1×/4×/16×, dunkles/helles Thema, Neun-Perioden-Zyklus, Zurücksetzen, Schwenken, Zoomen, Folgen | Nur synthetische Wiedergabe in der CLI; echte Daten gehören dem Host |
| Host-Updates | `apply_tick` und `apply_bar` leiten an `Series` weiter und synchronisieren Indikatoren neu | Host richtet Ticks an Bar-Buckets aus und besitzt den Feed |
| Snapshots | `--once` und `--ansi` behalten bei Standardflags die Byte-Ausgabe von 0.5.0 | `--play`/`--speed` werden mit `--csv` abgelehnt |

## Installation und Start

`klinegp-tui` ist auf crates.io veröffentlicht. `klinegp-cli` hat `publish = false`; starte es aus einem Repository-Checkout (Binary `klinegp`).

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` wählt das Chart-Thema; `--color` wählt unabhängig die Terminalpalette. `--play` und `--speed <1x|4x|16x>` gelten nur für synthetische Daten und werden zusammen mit `--csv` abgelehnt; `--once` und `--ansi` geben weiterhin nur das Startbild aus. Eine interaktive Sitzung startet nur, wenn stdin und stdout beide Terminals sind.

## Tasten und Maus

- `Space` schaltet die synthetische Wiedergabe um; `s` zykelt 1× → 4× → 16×; `t` wechselt dunkel/hell; `p` zykelt die neun Anzeigeperioden; `r` setzt Daten und Viewport zurück.
- `h`/`l`, `a`/`d` oder Pfeiltasten schwenken; `+`/`=` und `-`/`_` zoomen in Ein-Zellen-Schritten; `f` folgt dem letzten Balken; `q`, `Esc` oder `Ctrl-C` beendet.
- `H`/`L`/`K`/`J` bewegen das Fadenkreuz einen sichtbaren Balken nach links/rechts bzw. eine Zelle nach oben/unten; `c` löscht es. Schwenken, Zoomen, Zurücksetzen, Periodenwechsel und Host-Datenupdates löschen veralteten Fokus.
- Mausbewegung bildet die Zellmitte auf den Hauptplot ab: Eine Marker-Form mit `detail` hat Vorrang vor dem Fadenkreuz, sonst rastet das Fadenkreuz auf den nächsten Balken. Dot-Marker sind nur 8px breit; findet der Zellmitten-Treffer keinen Marker, ordnet die TUI daher auch jeden Dot zu, dessen 8px-Trefferrechteck die überfahrene Zelle strikt überlappt — jeder sichtbar gezeichnete Dot hat eine hoverbare Zelle, während Bubble-/Flag-Trefferflächen nur über die Zellmitte treffen. Linksklick wählt das oberste Overlay unter dem Zeiger; Klick auf leeren Plot löscht die Auswahl. Verlassen des Bereichs oder Fokusverlust des Terminals löscht den Zeigerzustand.

## Hostseitige Overlays und Marker

Der Host besitzt beide Listen; die Terminal-App validiert, speichert und rendert sie nur. `replace_overlays` delegiert an `ChartState`, `replace_markers` validiert mit `validate_markers`; abgelehnte Eingaben lassen die vorherige Liste und den Hover-Zustand unverändert. Beim Ersetzen einer Marker-Liste wird ein gehoverter id entfernt, der nicht mehr existiert oder kein `detail` hat. Marker können auf jeden Bereich im wirksamen Layout zielen (Standard `PaneId(0)`); die TUI ordnet sie mit dem Mehrbereichs-Core-Einstieg an und prüft das endgültige Layout auf Treffer, sodass ein durch Maximieren eines anderen Bereichs verborgener Bereich in diesem Frame keinen Marker-Hover hat. Alle drei Formen und eigene RGBA-Farben werden über dieselbe Core-Szene gerendert; farbarme Terminals quantisieren eigene RGB-Werte nach den bestehenden Farbmodus-Regeln. Die TUI verfolgt den Marker-Hover-Zustand (`hovered_marker()`), zeichnet aber keine sichtbare Hover-Zusammenfassung; angeheftete Detailkarten, Tastatur-Markernavigation und Ansichtsverknüpfung sind in der TUI nicht implementiert.

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, PaneId, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        pane: PaneId(0),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color: OverlayColor::Palette(0), shape: MarkerShape::Flag },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## Host-getriebene Updates

Der Host treibt Live-Daten ohne eingebauten Feed. `apply_tick` akzeptiert einen bereits an einen Bar-Bucket ausgerichteten `Tick`, `apply_bar` ersetzt oder rollt den formenden Balken mit einem vollständigen OHLCV-`Bar`; beide geben das Core-`Series`-Ergebnis unverändert zurück. Nur eine echte Änderung pausiert die synthetische Wiedergabe, synchronisiert Indikatoren neu und löscht Fadenkreuz und Marker-Hover, während Host-Overlays, Marker und das ausgewählte Overlay erhalten bleiben. Fehler und `Dropped`-Ergebnisse lassen Serienrevision, Indikatoren, Fokus und Wiedergabezustand unverändert. Die CLI ergänzt keine stdin-, FIFO- oder Netzwerkdatenströme; `playback.ticks`/`rolled_bars` zählen nur synthetische Ticks.

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## Größe, Paletten und Kompatibilität

- Die Mindestterminalgröße ist `30x12`; kleinere Bereiche zeigen `terminal too small (need at least 30x12)` statt zu zeichnen. Breite CJK-Labels werden an der Clip-Kante abgeschnitten; Fortsetzungszellen breiter Glyphen werden in Klartext- und ANSI-Snapshots übersprungen.
- Markerfarben: `OverlayColor::Custom` rendert direkt mit Truecolor; im 256-Farben-, 16-Farben- und Monochrom-Modus wird es nach den bestehenden Terminal-Palettenregeln quantisiert. Markerformen, Bereichsauswahl und bereichsbezogenes Ausweichen stammen aus dem gemeinsamen Core-Layout.
- `TuiApp` erstellt nie ein Terminal, liest keine Ereignisse und berührt keine Dateien und hängt nie von GPUI oder crossterm ab. Nur `klinegp-cli` besitzt Terminal-Lebenszyklus, Maus-Capture und die crossterm-Ereignisschleife.
- Kompatibilität: `Input` ist nun `#[non_exhaustive]` und erhielt `CursorLeft`, `CursorRight`, `CursorUp`, `CursorDown`, `ClearCursor`, `TogglePlayback`, `CycleSpeed`, `ToggleTheme` und `CyclePeriod`; `PointerInput` ist ein neues öffentliches Enum. Downstream-`match` auf `Input` braucht einen Wildcard-Zweig. Seit 0.8.0 benötigen `ChartMarker`-Literale `pane`, und `MarkerStyle` verwendet `{ color: OverlayColor, shape: MarkerShape }`; siehe [Versionen & Kompatibilität](migration.md). Die Standardausgabe von `--once`/`--ansi` bleibt bytegleich zu 0.5.0. Seit 0.9.0 erhält `TuiApp` `time_zone()` und `set_time_zone(zone) -> bool`; `ChartConfig` und GPUI-Ansichten bieten dieselbe chartweite Einstellung. Es gibt keine Zeitzonen-Auswahl-UI und kein CLI-Flag, und die Standardausgabe mit festem UTC bleibt unverändert.

## Nicht unterstützt (Nichtziele)

- Kein Erstellen, Ziehen, Handles, Anker- oder Textbearbeiten oder Persistieren von Overlays im Terminal; Overlays bleiben hostseitig und werden vom Host persistiert.
- Kein Parameterdialog, keine angeheftete Marker-Detailkarte, keine Marker-Tastaturnavigation (`[`/`]` gibt es nur in GPUI), keine `ChartLinkGroup`-Ansichtsverknüpfung, keine vollständige Maus-Zieh- oder Radinteraktion und keine Pixel-Parität zu GPUI. `marker_store` ist nicht in die CLI/TUI eingebunden; Hosts können es direkt vor dem Aufruf von `replace_markers` verwenden. Die TUI hat keine Zeitzonen-Auswahl und kein CLI-Zeitzonen-Flag (Hosts setzen einen festen Versatz oder eigenen Resolver programmatisch; siehe [Achsen & Formatierung](axes-and-formatting.md)).
- Keine eingebauten Marktdaten, kein Echtzeit-Feed oder Handelsprotokoll und kein Symbolwechsel zur Laufzeit in der CLI. Die Browser-TUI-Demo zeigt denselben Nur-Lese-Zustand über ihre eigene Host-Brücke.

Verwandt: [Fähigkeiten](capabilities.md), [Erste Schritte](getting-started.md), [Zeichnen & Overlays](overlays.md), [Ereignis-Marker](markers.md), [Interaktion & Tastenkürzel](interaction.md), [Versionen & Kompatibilität](migration.md), [Web-Demo](web-demo.md).
