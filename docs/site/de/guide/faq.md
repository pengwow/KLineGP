---
title: FAQ & Fehlerbehebung
description: Fehlerbehebung bei häufigen Fragen zu Einrichtung, Daten, Indikatoren, Overlays, Markern, Web-Demo und Leistung.
---

# FAQ & Fehlerbehebung

Antworten auf häufige Fragen zu Einrichtung, Daten, Indikatoren, Overlays, Markern, Web-Demo und Leistung. Jede Antwort nennt die relevanten Leitfadenseiten, damit Sie die vollständigen Details nachlesen können.

## Installation und Versionen

### Warum schlägt die Kompilierung mit einer GPUI-Versionsabweichung fehl?

Ein Host, der von der Chart-Bibliothek abhängt, muss dieselbe GPUI-Version wie `klinegp-gpui` verwenden. Fixieren Sie sie exakt als `gpui = "=0.3.0"` und verwenden Sie Rust 1.101 mit edition 2024. Das Repository fixiert die Toolchain, und eine andere GPUI-Version erzeugt Typ- und Trait-Abweichungen.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**Verwandte Themen:** [Erste Schritte](getting-started.md), [Versionen & Kompatibilität](migration.md).

### Welche Version sollte ich verwenden?

Verwenden Sie die neueste auf crates.io veröffentlichte Version; die Version im Installationsblock oben ist das aktuelle Release und die Basis dieser Dokumentation. Sie enthält das Ereignismarker-Modell von 0.8 (mehrbereichiges `ChartMarker`, `MarkerShape::{Bubble, Dot, Flag}`, `MarkerStyle { color, shape }`, `MarkerLayoutStats`, `[`/`]`-Tastaturnavigation und `marker_store`-v1-JSON) und die GPUI-`ChartLinkGroup`-Ansichtsverknüpfung, die Workspace-Persistenz- und Kreativ-APIs von 0.7, die 0.4-Funktionen wie den gemeinsamen Indikator-Katalog mit `Step`/`Band`-Ausgaben, Stil-Overrides je Ausgabe, `IndicatorSnapshot`-Erfassung, eigene RGBA- und punktierte Overlay-Stile mit Hex-Eingabe, mengenweises Entfernen von Overlays, eigene Tastenkürzel und `format_big_number` sowie frühere Funktionen wie Echtzeit-Abonnements (`DataLoader::subscribe` und `push_bar`), Sekunden- und benutzerdefinierte Perioden mit `SymbolMeta`, Laufzeit-Indikatorbereiche und das Löschen eines Overlays per ID. Versionsänderungen stehen unter [Versionen & Kompatibilität](migration.md) und im CHANGELOG des Repositorys.

**Verwandte Themen:** [Versionen & Kompatibilität](migration.md), [Erste Schritte](getting-started.md).

## Daten

### Warum ist das Chart leer oder zeigt nur eine einzelne Linie?

Prüfen Sie, ob die `Series` nach `set_data` oder `load_latest` nicht leer ist, jeder `Bar` die Validierung besteht (endliche Werte, `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`) und die Zeitstempel streng aufsteigend sind. Lösen Sie außerdem nach der Serienänderung ein Neuzeichnen im Host mit `cx.notify()` aus. Hat die Serie nur einen Balken, zeichnet das Chart legitim eine einzelne Kerze.

**Verwandte Themen:** [Datenanbindung](data-integration.md), [Kern-Datentypen](api-types.md).

### Warum aktualisiert ein gepushter Tick das Chart nicht?

`Tick.ts` muss vom Upstream-Feed auf den Perioden-Bucket ausgerichtet sein. Ein gültiger `push_tick`-Aufruf markiert die Ansicht nur als schmutzig und ruft nicht `cx.notify()` auf, daher muss der Host das Neuzeichnen selbst planen. Ein veralteter oder doppelter Tick liefert `Dropped` ohne Zustandsänderung, und ein ungültiger Tick liefert einen Fehler.

**Verwandte Themen:** [Datenanbindung](data-integration.md).

### Warum löst das Laden oder Blättern des Verlaufs nichts aus?

Rufen Sie `set_loader` vor `load_latest` auf. `load_older` startet nur, wenn die Ansicht bereits geladen ist, `has_more_older` wahr ist und keine Older-Anfrage unterwegs ist. Ohne Loader liefern `switch_symbol` und `switch_period` `false`. Antworten, die nach einem Wechsel der Generation eintreffen, werden anhand ihres `RequestTicket` verworfen.

**Verwandte Themen:** [Datenanbindung](data-integration.md), [View-API-Referenz](api-view.md).

### Warum ist die Zeitzone falsch?

Seit 0.9.0 ist die Zeitzone chartweit: `DisplayOptions` hat kein Feld `timezone` und keine Methode `format_tooltip_time` mehr; aktivieren Sie `show_timezone_suffix` in `DisplayOptions`, wenn Tooltip-Zeiten die Beschriftung tragen sollen. Setzen Sie `ChartConfig.time_zone` (oder rufen Sie in GPUI `view.set_time_zone(zone, cx)` bzw. in der TUI `app.set_time_zone(zone)` auf) auf `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)`; der Versatz akzeptiert `-840..=840` Minuten. Für IANA-Zonen und Sommerzeit aktivieren Sie das Feature `iana-timezone` und verwenden `ChartTimeZone::iana("America/New_York")`, oder stellen Sie einen `TimeZoneResolver`. Beschriftungen und Tooltips werden am Zeitstempel jedes Balkens aufgelöst, daher zeigt ein Bereich über einen DST-Wechsel auf beiden Seiten unterschiedliche Versätze, und die wiederholte Stunde beim Herbstwechsel kann bei zwei verschiedenen Balken dieselbe lokale Zeit anzeigen. Datenzeitstempel sind immer UTC-Millisekunden.

**Verwandte Themen:** [Achsen & Formatierung](axes-and-formatting.md).

## Indikatoren

### Warum wird mein eigener Indikator nicht angezeigt?

Stellen Sie sicher, dass die Definition mit `register_indicator` registriert wurde, dass `create_registered_indicator` auf einen Bereich im Layout zielt und dass der Indikator mindestens eine Ausgabe mit eindeutigen Namen deklariert. Ausgaben sind während der `warmup`-Balken `NaN`, was normal ist. Eine unbekannte Definition oder ungültige Parameter liefern `IndicatorBuildError`.

**Verwandte Themen:** [Eigene Indikatoren](custom-indicators.md), [Indikatoren](indicators.md).

### Warum schlägt das Ändern von Parametern fehl oder öffnet sich der Dialog nicht?

Aktualisieren Sie bei eigenen Indikatoren die Parameter mit `set_registered_indicator_params`; nur dieselbe Definition wird akzeptiert, und ungültige Parameter liefern einen Fehler und behalten die alte Instanz. Ein integrierter Indikator ohne Parameter wie VOL liefert `false` aus `open_param_dialog`.

**Verwandte Themen:** [Eigene Indikatoren](custom-indicators.md), [Indikatoren](indicators.md).

## Overlays und Zeichnen

### Warum erscheinen die Zeichenwerkzeugleiste oder das Stilpanel nicht?

`overlay_toolbar`, `overlay_toolbar_groups` und `overlay_style_editor` sind standardmäßig `false` und müssen in `ChartConfig` aktiviert werden. Das Stilpanel wird außerdem ausgeblendet, wenn die verfügbare Chart-Fläche kleiner als 332×148 logische px ist oder ein Parameterdialog geöffnet ist, und es erfordert ein ausgewähltes Overlay.

**Verwandte Themen:** [Zeichnen & Overlays](overlays.md), [Konfiguration & Layout](api-config.md).

### Warum schlägt das Wiederherstellen von `overlay_store`-JSON fehl?

Die Deserialisierung akzeptiert die Formatversionen `1` und `2` (`1..=2`, aktuelles Format ist v2) und lehnt Versionen außerhalb dieses Bereichs (`0` oder größer als `2`), ungültige Overlay-Daten, doppelte IDs und fehlerhaftes JSON ab. `color_index` und `"Solid"` / `"Dashed"` aus v1 werden weiterhin gelesen; das Speichern mit `serialize_overlays` schreibt v2. Validieren Sie die Dokumentversion und jedes Overlay vor dem Wiederherstellen und halten Sie IDs in der Liste eindeutig.

**Verwandte Themen:** [Zeichnen & Overlays](overlays.md), [Kern-Datentypen](api-types.md).

## Ereignisse und Marker

### Warum fehlen Marker oder sind Karten nicht interaktiv?

Rufen Sie zuerst `replace_markers` auf. Ein `Bar`-Ankerzeitstempel muss exakt zu einem Balken in der aktuellen Serie passen; ein Marker, dessen `pane` nicht im wirksamen Layout liegt (einschließlich eines durch Maximieren eines anderen Bereichs verborgenen Bereichs), ein `Point` außerhalb der Zeichenfläche, eine Beschriftung, die breiter als die Zeichenfläche ist, oder ein dichter Cluster ohne freien Platz wird nur für den aktuellen Frame übersprungen. `MarkerLayoutStats` aus `marker_layout_stats()` schlüsselt die Überspringungen nach Grund auf. Marker können auf jeden wirksamen Bereich zielen (Standard `PaneId(0)`), die Formen sind `Bubble`/`Dot`/`Flag` mit Paletten- oder eigenen RGBA-Farben, und nur Marker mit einem `MarkerDetail` sind interaktiv. Hover und Klick weichen, solange ein Zeichenwerkzeug, ein Overlay, eine Ziehsitzung, ein Dialog oder ein aufgeklapptes Menü aktiv ist, und Marker werden nicht in `overlay_store` oder `workspace_store` geschrieben.

**Verwandte Themen:** [Ereignismarkierungen](markers.md), [Ereignisse](events.md).

### Warum bewirkt die `[`/`]`-Markernavigation nichts?

Die Navigation hat nur Ziele, wenn die jüngste Szene platzierte Marker enthält, die ein `MarkerDetail` tragen; vom Layout übersprungene Marker, Marker ohne Detail oder verborgene Bereiche sind ausgeschlossen. Sie gibt es nur in GPUI und ist nur über die Standard-Hotkey-Schicht aktiviert: `with_builtin_enabled(false)` schaltet die standardmäßigen `[`/`]`-Bindungen ab (ein explizites `with_binding` funktioniert weiterhin), und Dialoge oder Menüs mit höherer Priorität laufen zuerst. Ohne Ziel wird die Taste nicht verbraucht und kein Ereignis gesendet. Siehe [Interaktion & Tastenkürzel](interaction.md).

**Verwandte Themen:** [Ereignismarkierungen](markers.md), [Interaktion & Tastenkürzel](interaction.md).

### Warum schlägt das Laden oder Speichern von marker_store-JSON fehl?

`klinegp::marker_store` akzeptiert nur Formatversion `1` (andere Versionen liefern `UnsupportedVersion`), lehnt unbekannte Felder auf jeder Ebene ab (einschließlich innerhalb von Anker-Nutzlasten), ebenso unbekannte Enum-Labels und fehlende Felder, validiert jeden Marker nach Index, bevor doppelte IDs geprüft werden, und liefert bei jedem Fehler keine Teilliste. `serialize_markers` validiert zuerst. Der Codec führt keine Datei-I/O durch und ruft nie `replace_markers` auf; `overlay_store` und `workspace_store` sind getrennte Formate und enthalten nie Marker.

**Verwandte Themen:** [Ereignismarkierungen](markers.md), [Kern-Datentypen](api-types.md).

### Warum folgt ein verknüpftes Chart nicht meinem?

Ansichten müssen einen gemeinsamen `ChartLinkGroup`-Handle über `set_link_group` teilen; der Beitritt ist passiv, sodass die erste Synchronisierung bei der nächsten lokalen Änderung am sichtbaren Zeitfenster oder Fadenkreuz des Hauptbereichs erfolgt und nicht beim Beitritt. Nur das Zeitfenster und Fadenkreuz des Hauptbereichs (`PaneId(0)`) werden verknüpft — andere Bereiche, Overlays, Marker, Auswahl, Werkzeuge, Themes und Indikatoren synchronisieren nie. Ein Mitglied wird für eine Runde übersprungen, wenn es keine wirksame Hauptbereich-Zeichenfläche, eine leere `Series` oder eine Ziel-`bar_width` außerhalb von `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` hat; ein Fadenkreuz vor dem ersten Balken des Ziels oder außerhalb seiner sichtbaren Zeichenfläche wird gelöscht, statt veraltet stehen zu bleiben. `ChartLinkGroup` gibt es nur in GPUI und ohne TUI-Unterstützung.

**Verwandte Themen:** [Interaktion & Tastenkürzel](interaction.md), [View-API-Referenz](api-view.md).

### Warum erhält mein Ereignis-Callback nichts?

Stellen Sie sicher, dass ein Listener oder Abonnement installiert ist, und beachten Sie, dass die erste Installation den aktuellen Zustand als Basislinie verwendet, ohne die Historie nachzuspielen. Ein Host, der `replace_markers` nie aufruft, erhält keine Marker-Ereignisse, und Callbacks dürfen die Ansicht nicht synchron verändern. Eine einzelne Operation kann auch mehrere Ereignisse in fester Reihenfolge erzeugen.

**Verwandte Themen:** [Ereignisse](events.md), [View-API-Referenz](api-view.md).

## Web-Demo

### Was benötigt die Web-Demo und wie bette ich sie ein?

Die Web-Demo benötigt einen Desktop-Browser mit WebGPU oder WebGL2. WASM wird beim ersten Zeichnen nicht geladen; es wird nach dem Klick des Benutzers auf Start bei Bedarf heruntergeladen, und alle Daten sind synthetisch. Viewports unter 960px oder mit grobem Zeiger verwenden ein Touch-Layout. Ein iframe behält eine feste logische Größe und steuert das innere Chart nicht direkt, während `embed=1` die obere Leiste der Vorschau verbirgt. Die vollständige Demo liegt unter `/preview-web/`.

**Verwandte Themen:** [Web-Demo](web-demo.md), [Einbettung](embedding.md).

## Leistung

### Was garantieren die Leistungsgates tatsächlich?

P7, P8 und P10 sind Regressionsgates für feste Arbeitslasten mit einer 15% P95-Schwelle. Sie sind kein FPS-Versprechen, kein Bibliotheksvergleich und kein Mobile-SLA. Die Baselines stammen von einer festen macOS arm64-Maschine, daher sind Ergebnisse auf einem gehosteten Runner nicht direkt vergleichbar. Außerdem muss die `p95`-Messung nahe an der aufgezeichneten Baseline bleiben, statt absolute Zeiten exakt zu treffen.

**Verwandte Themen:** [Leistung](performance.md), [Benchmark-Hinweise](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Erweiterungsgrenzen

### Was wird nicht unterstützt?

Eigene Overlay-Registrierung, Skript-, DSL- oder Python-Indikatoren, PNG- oder JPEG-Export und eigene Marktdatenquellen werden nicht unterstützt. `export_svg` liefert nur einen Szenen-SVG-String der zuletzt gebauten Szene und keine gerenderte Bitmap. Eigene Indikatoren sind ausschließlich Rust zur Kompilierzeit.

**Verwandte Themen:** [Funktionen](capabilities.md), [View-API-Referenz](api-view.md).

## Verwandte Themen

- [Erste Schritte](getting-started.md) — die Crates installieren und die ersten Beispiele ausführen.
- [Funktionen](capabilities.md) — die vollständige Funktionsfläche und bekannte Grenzen.
- [Versionen & Kompatibilität](migration.md) — Versionspolitik und Upgrade-Schritte.
- [Web-Demo](web-demo.md) — Browser-Vorschau und Einbettungsverhalten.
