---
title: Web-Demo
description: Die KLineGP Web-Demo und die Terminal-Steuerung auf der Startseite für die eingebettete Vorschau erkunden.
---

# Web-Demo

Die vollständige Demo liegt unter `/KLineGP/preview-web/`: eine statische, browserbasierte Vorschau, die aus demselben Rust/GPUI-Chart-Code wie die Bibliothek gebaut ist. Öffnen Sie die <a href="../../preview-web/" target="_blank" rel="noopener">vollständige Web-Demo</a> in einem neuen Tab oder starten Sie sie über das Terminal der Startseite für eine geführte, eingebettete Sitzung.

## Was Sie erkunden können

- **Ein Rust/GPUI-Chart mit vier Bereichen** — Interagieren Sie mit dem Hauptchart und seinen Indikatorbereichen, verschieben und zoomen Sie die Ansicht und verwenden Sie die Zeichenwerkzeuge des Charts.
- **Neun Perioden und mehrere synthetische Symbole** — Wechseln Sie zwischen `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` und `1M` sowie zwischen den synthetischen Symbolen `KLINE-DEMO`, `ALPHA` und `BETA`.
- **Indikatoren, einschließlich des zur Kompilierzeit definierten Rust-Indikators CHANNEL** — Wählen Sie MA, EMA, BOLL, VOL, MACD, RSI, KDJ, WR und `CHANNEL`; der CHANNEL-Indikator ist in Rust definiert und in die Vorschau einkompiliert.
- **Tick-Wiedergabe und die Linie des letzten Preises** — Spielen Sie synthetische Ticks mit 1×, 4× oder 16× ab und beobachten Sie, wie die Linie des letzten Preises dem letzten Schlusskurs folgt.
- **Synthetisches Orderbuch und aktuelle Abschlüsse** — Verfolgen Sie das simulierte Orderbuch und die aktuellen Abschlüsse neben dem Chart.
- **Synthetische Beispiel-Ereignismarkierungen** — Die Arbeitsfläche für ein einzelnes Chart zeigt vom Host gehaltene Beispielmarker mit der Beschriftung „Example markers · not strategy signals“. Fahren Sie mit der Maus über eine Textblase, um eine Zusammenfassungskarte zu sehen, oder klicken Sie darauf, um die Detailkarte zu fixieren; es sind synthetische Illustrationen, keine Strategiesignale.
- **0.4-Demos zu Erweiterung und Stil** — hängen Sie den gemeinsamen Indikator-Katalog (`CHANNEL` sowie den STEPBAND-Stufen-/Band-Kanal) ein, gestalten Sie STEPBAND-Ausgaben einzeln um, probieren Sie das Stilpanel v2 mit eigenen Hex-Farben aus, speichern und laden Sie Overlays neu (einschließlich des v1-Upgradepfads), wechseln Sie mit eigenen Tastenkürzeln (`b` / `Ctrl+L`) Stile oder löschen Sie ungesperrte Zeichnungen, und sehen Sie die hostseitige Großzahlformatierung sowie den Export von Indikator-Snapshots an.
- **Bedienelemente und Ansichten** — Wechseln Sie das Design, exportieren Sie die aktuelle Zeichenfläche als PNG, wechseln Sie in den Vollbildmodus, ändern Sie die Sprache und öffnen Sie die separate Matrix-Ansicht zur Beobachtung der Browser-Leistung.

## Voraussetzungen und Daten

Die Demo ist für Desktop-Browser ausgelegt und erfordert WebGPU oder WebGL2. Alle Marktdaten sind deterministische, für die Vorschau erzeugte synthetische Daten: Sie sind kein echter Marktdaten-Feed und keine echte Matching-Engine. Die Seite benötigt kein Backend und keinen API-Schlüssel.

## Terminal-Steuerung auf der Startseite

Auf der Startseite treibt das Terminal eine eingebettete Kopie der Demo an. Das Bedienfeld verwendet die folgenden Beschriftungen; die deutschen UI-Namen stehen nach dem Schrägstrich.

| Steuerung | Funktion |
| --- | --- |
| POWER / EIN/AUS | Lädt die eingebettete Vorschau, bricht einen ausstehenden Start ab oder schaltet das Terminal aus; beim erneuten Einschalten beginnt eine neue Sitzung. |
| PLAY/PAUSE / ABSPIELEN/PAUSIEREN | Legt das Wiedergabeziel für die eingebettete App fest. |
| THEME / DESIGN | Schaltet nur die Vorschau zwischen dunkel und hell um; das Design der Dokumentation wird nicht geändert. |
| TIME / PERIODE | Wechselt zyklisch durch 1m, 5m, 15m, 30m, 1h, 4h, 1d, 1w und 1M. Ein Periodenwechsel behält den aktuellen Wiedergabezustand bei. |
| SPEED / TEMPO | Wechselt zyklisch durch 1×, 4× und 16× und behält den aktuellen Wiedergabezustand bei. |
| RESET / ZURÜCKSETZEN | Startet die Daten neu und behält dabei den aktuellen Wiedergabezustand sowie Periode, Tempo und Design bei. |
| FULL DEMO / VOLLSTÄNDIGE DEMO | Öffnet die vollständige, nicht eingebettete Demo in einem neuen Tab. |

Die Anzeigewerte stammen aus der echten eingebetteten App und nicht aus optimistischen lokalen Annahmen; jeder Befehl wartet auf eine Bestätigung, bevor sich die Live-Steuerung einstellt. Wenn beim Start oder bei einem Befehl eine Zeitüberschreitung auftritt, zeigt das Terminal den lokalisierten Fehler „Vorschau nicht verfügbar“ mit den Aktionen **Erneut versuchen** und **Vollständige Demo öffnen** (englische UI: „Preview unavailable“, **Retry**, **Open full demo**).

## Schmale Bildschirme und Fallbacks

Bei Breiten unter 960 px oder einem groben Zeiger verwendet die Startseite ein Touch-Layout. Sie behält das Poster, bis „Live-Vorschau starten“ gedrückt wird, und lädt die eingebettete Vorschau dann bei Bedarf; große Host-Steuerelemente unterhalb der Anzeige übernehmen Abspielen/Pausieren, Design, Periode, Tempo und Zurücksetzen. Das iframe behält seine feste logische Größe von 1280 × 596 und skaliert passend, sodass Touch-Eingaben nicht das Chart innerhalb des Frames bedienen. Öffnen Sie die vollständige Demo für die direkte Interaktion mit dem Chart.

Desktop-Geräte mit 960 px oder mehr Breite und feinem Zeiger behalten das Desktop-Bedienfeld und die direkte Interaktion mit dem iframe. Die Seite funktioniert auch ohne JavaScript: Sie zeigt das Poster und einen direkten Link zur vollständigen Demo und erstellt niemals ein iframe. Breiten von 960 bis 1180 px bleiben einspaltig; breitere Desktops verwenden zwei Spalten.

## Eingebettete URL

Die Startseite bettet die Vorschau unter `/preview-web/?embed=1&lang=en|zh` ein (`en` für die englische Site, `zh` für Chinesisch), während die vollständige Demo unter `/preview-web/` bleibt. Die eingebettete URL blendet die Kopfzeile der Vorschau aus und erzwingt die Chart-Ansicht. Build-Schritte, Einbettungsverhalten und Protokolldetails für Maintainer finden Sie im [Leitfaden zur Web-Vorschau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md).
