---
title: Fehler & Validierung
description: Öffentliche Fehler-Enums, Validierungseinstiegspunkte, Wiederholungsflags und Rückfallregeln bei ungültigen Callbacks oder Host-Daten.
---

# Fehler & Validierung

Diese Seite ist eine Kurzreferenz für die öffentlichen Fehlertypen und Validierungseinstiegspunkte. KLineGP drückt Fehler über `Result`-, `bool`- und `Option`-Rückgabewerte aus; es gibt keinen globalen Fehler-Callback und kein Logging-System auf Bibliotheksebene. Der Host zeichnet den Fehler auf oder zeigt ihn an und wiederholt, wenn der Fehler als wiederholbar markiert ist. Die vollständigen Typdefinitionen und ihre Dokumentation finden Sie unter [docs.rs/klinegp](https://docs.rs/klinegp) und [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Validierungseinstiegspunkte

| Einstiegspunkt | Fehlertyp |
|---|---|
| `Bar::validate()` und `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` und `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` und `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`; `IndicatorRegistry::build` sowie Erstellen oder Aktualisieren eigener Indikatoren in der Ansicht (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |

## Fehlertypen nach Domäne

### Balken, Ticks und Serien

| Fehlertyp | Varianten |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }` nennt das betroffene Feld (`open`, `high`, `low`, `close` oder `volume`). `InvalidOhlc` meldet die vier Preise, wenn `high < max(open, close)` oder `low > min(open, close)`. `SeriesError` kapselt `Bar` und `InvalidTick` transparent und meldet Zeitstempel- und Umsatzabweichungen mit den betroffenen Werten.

### Indikatoren

| Fehlertyp | Varianten |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

Beziehungsbeschränkungen in `InvalidRelation` umfassen MACD `fast < slow`, SMA `weight <= period`, AO `short < long` sowie dass der SAR-Startfaktor nicht über dem Maximalfaktor liegt. Rufen Sie `IndicatorParamError::localized_message(locale)` auf, um eine lokalisierte Meldung für die Anzeige im Parameterdialog zu erhalten.

### Overlays und Persistenz

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` lehnt Werte außerhalb von `0.5..=8.0` ab, und `InvalidColorIndex` lehnt Indizes ab 8 ab.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}` und `OVERLAY_FORMAT_VERSION = 1`. `InvalidOverlay` trägt den nullbasierten `index` und den Kern-`OverlayError` als `source`; unbekannte Versionen werden gemeldet, statt stillschweigend aktualisiert zu werden.

### Markierungen

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers` prüft außerdem die Eindeutigkeit der IDs über die gesamte Liste.
- Textlimits für Markierungen: `label` höchstens 32 Zeichen, Detail-`title` höchstens 64, `summary` höchstens 120, höchstens 8 Detailzeilen mit je höchstens 160 Zeichen und `color_index` unter 8. Text wird nicht getrimmt; Text, der nur aus Leerzeichen besteht, und Steuerzeichen werden abgelehnt.

### Laden, Skalen und SVG

- `LoadError { message, retryable }`; dasselbe Paar erscheint in `LoadStatus::Error { message, retryable }`. `retry_load` wiederholt nur, wenn `retryable` true ist, und ohne Loader wird eine Wiederholung abgelehnt.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Warnungen werden zusammen mit der degradierten Skala zurückgegeben, nicht als Fehler.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered` wird nur vom Ansichts-Einstiegspunkt erzeugt, wenn noch kein gezeichneter Szenen-Cache existiert.

## Degradation und Rückfallregeln

- **Formatierer:** Ein Achsenlabel-Callback, der leeren Text, nur aus Leerzeichen bestehenden Text oder Steuerzeichen liefert, fällt auf das integrierte Label zurück. Ein `TooltipFormatter`, der eine leere Liste liefert, blendet den Tooltip aus; ist eine behaltene Zeile leer oder enthält Steuerzeichen, fällt das gesamte Ergebnis auf die integrierten sieben Zeilen zurück; höchstens die ersten `MAX_TOOLTIP_LINES = 32` Zeilen werden behalten.
- **Markierungen:** Ein Bar-Anker, der nicht exakt getroffen wird, ein Punktanker außerhalb der Zeichenfläche, eine Blase, die breiter als die Zeichenfläche ist, oder eine Seite ohne Ausweichplatz führt dazu, dass die Markierung nur für den aktuellen Frame übersprungen wird; die Host-Liste bleibt unverändert. Veraltete Hover- oder angeheftete IDs werden automatisch bereinigt.
- **Laden:** Ein Generation-Konflikt verwirft die gesamte Antwort als `LoadApply::Stale`; eine doppelte oder gefälschte Antwort ohne passende laufende Anfrage ist `LoadApply::Ignored` ohne Nebenwirkungen; `Failed { retryable }` entscheidet, ob `retry_load` wiederholen darf.
- **Achsen:** Ein ungültiges `AxisRange::Fixed` fällt auf `Auto` zurück; eine nicht positive Log-Untergrenze oder eine Percent-Skala ohne positiven Bezug degradiert mit einer `ScaleWarning` zu Linear. `add_y_axis` liefert `false` bei doppelter ID oder unbekanntem Bereich; `create_indicator_on_axis` normalisiert eine unbekannte Achsen-ID auf die Hauptachse; `convert_*_on_axis` liefert `None` bei unbekannter Achse, ohne zurückzufallen.
- **Persistenz:** `overlay_store` lehnt unbekannte Versionen, ungültige Overlays, doppelte IDs und fehlerhaftes JSON ab. `replace_overlays` und `replace_markers` validieren zuerst die gesamte Liste, sodass ein Fehler den alten Zustand unverändert lässt.
- **Einstiegspunkte ohne `Result`:** `set_overlay_style`, `set_overlay_text` und ähnliche Setter liefern `bool` und lassen den Zustand bei einem Fehler unverändert; `create_indicator` liefert `None` bei ungültigem Schlüssel oder unbekanntem Bereich.

## Hinweise zur Host-Behandlung

- Prüfen Sie `retryable`, bevor Sie eine Wiederholung anbieten; ein nicht wiederholbarer `LoadError` sollte als dauerhafter Fehler gezeigt werden.
- Verwenden Sie `IndicatorParamError::localized_message(locale)`, um Parameterfehler im Indikator-Parameterdialog anzuzeigen.
- Bei `UnsupportedVersion` überschreiben Sie die alte Datei des Benutzers nicht stillschweigend; melden Sie die gefundene und die erwartete Version.
- Halten Sie den Fehlerkontext (`index`, `id`, `field`, `kind`) fest, damit das betroffene Element identifiziert werden kann.
- Behandeln Sie Host-Datenfehler als Eingabevalidierungsfehler: Lehnen Sie den Stapel ab, bevor Sie ihn übernehmen. Verlassen Sie sich nicht auf Bibliotheks-Logging oder Panik-Hooks.

## Grenzen

- Diese Seite listet nur die öffentlichen Fehlertypen und Validierungs- oder Rückfallkonventionen auf; sie ersetzt nicht die API-Dokumentation auf docs.rs.
- Einige Laufzeit-APIs liefern `bool` oder `Option` statt eines typisierten Fehlers.
- `LoadError` trägt nur `message` und `retryable`.
- Die Bibliothek bietet kein Fehlercode-Enum und kein zentralisiertes Logging-System.

## Verwandte Themen

- [Kern-Datentypen](api-types.md) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker` und die Envelope-Typen.
- [View-API-Referenz](api-view.md) — Rückgabetypen der Laufzeitmethoden.
- [Datenanbindung](data-integration.md) — Laden, Generation-Tickets und `LoadApply`-Ergebnisse.
- [Ereignismarkierungen](markers.md) — Textlimits und Validierung von Markierungen.
- [Zeichnen & Overlays](overlays.md) — Overlay-Validierung und `overlay_store`-Persistenz.
