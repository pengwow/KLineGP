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
| `IndicatorRegistry::register`, `IndicatorCatalogBuilder::register`, `IndicatorRegistry::build` und benutzerdefinierte Indikatorerstellung/-änderung in View (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`, `KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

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

Die Band-Prüfung läuft sowohl bei der Registrierung (`IndicatorRegistry` / `IndicatorCatalogBuilder`) als auch beim Laufzeit-Build. Ist `other` außerhalb des Bereichs, eine Selbstreferenz (gleiche `OutputId` wie die Band-Ausgabe selbst) oder hat das Ziel kein `draw` von `Line` oder `Step`, schlägt die Registrierung mit `IndicatorDefinitionError::Invalid` und der Build mit `IndicatorBuildError::Invalid` fehl. `IndicatorOutputStyle::validate()` gibt `bool` zurück und prüft, ob `line_width` `None` oder ein endlicher Wert in `0.5..=8.0` ist.

### Overlays und Persistenz

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` lehnt Werte außerhalb `0.5..=8.0` ab. `InvalidColorIndex` kommt aus `OverlayColor::validate()` für `OverlayColor::Palette` mit Index >= 8 (das Fehlerfeld heißt weiterhin `color_index`); `OverlayColor::Custom` schlägt bei der Farbprüfung nie fehl.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}` mit `OVERLAY_FORMAT_VERSION = 2`. Das Lesen akzeptiert `1..=2` (`1` und `2`); `0` oder `> 2` ergibt `UnsupportedVersion { found, expected: 2 }`. Semantisch ungültige Overlays (falsche Anker, Palettenindex >= 8, Linienbreite außerhalb `0.5..=8.0`) liefern `InvalidOverlay { index, source }` mit dem Kern-`OverlayError` als `source`, keinen JSON-Parsefehler.
- `HexColorError` ist ein `thiserror`-Fehlerenum mit nur einer Variante, `HexColorError::InvalidFormat`. `parse_hex_color` liefert es für alles außer getrimmtem ASCII-Hex `#RRGGBB` oder `#RRGGBBAA`; `set_selected_overlay_hex_color` gibt es als `Err` ohne Zustandsänderung weiter.
- `HotkeyBindingError` implementiert über `thiserror` `std::error::Error`: `CustomHotkeyBinding::new` liefert `HotkeyBindingError::EmptyId` bei leerem `id.trim()` und `HotkeyBindingError::IdTooLong` bei `id.len() > 128` Byte (genau 128 Byte ist gültig). `with_custom_binding` nimmt ein bereits konstruiertes `CustomHotkeyBinding`.

### Markierungen

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers` prüft außerdem die Eindeutigkeit der IDs über die gesamte Liste.
- Textlimits für Markierungen: `label` höchstens 32 Zeichen, Detail-`title` höchstens 64, `summary` höchstens 120, höchstens 8 Detailzeilen mit je höchstens 160 Zeichen und ein Palettenindex unter 8 in `MarkerStyle.color` (eigene RGBA-Farben sind uneingeschränkt). Text wird nicht getrimmt; Text, der nur aus Leerzeichen besteht, und Steuerzeichen werden abgelehnt. `ChartMarker.pane` wird nicht von `MarkerError` validiert.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}` mit `MARKER_FORMAT_VERSION = 1`. Nur Version 1 wird akzeptiert; unbekannte Felder werden auf jeder Ebene abgelehnt (Envelope, Marker, Stil, Detail und innerhalb von `MarkerAnchor`-Nutzlasten), ebenso unbekannte Enum-Labels und fehlende Felder. Die Validierung ist ein einzelner Durchlauf nach der Versionsprüfung: Jeder Marker wird an seinem Index validiert und dann gegen eine bereits früher gesehene ID geprüft; Fehler liefern weder eine Teilliste noch JSON.

### Laden, Skalen und SVG

- `LoadError { message, retryable }`; dasselbe Paar erscheint in `LoadStatus::Error { message, retryable }`. `retry_load` wiederholt nur, wenn `retryable` true ist, und ohne Loader wird eine Wiederholung abgelehnt.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Warnungen werden zusammen mit der degradierten Skala zurückgegeben, nicht als Fehler.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered` wird nur vom Ansichts-Einstiegspunkt erzeugt, wenn noch kein gezeichneter Szenen-Cache existiert.

## Degradation und Rückfallregeln

- **Formatierer:** Ein Achsenlabel-Callback, der leeren Text, nur aus Leerzeichen bestehenden Text oder Steuerzeichen liefert, fällt auf das integrierte Label zurück. Ein `TooltipFormatter`, der eine leere Liste liefert, blendet den Tooltip aus; ist eine behaltene Zeile leer oder enthält Steuerzeichen, fällt das gesamte Ergebnis auf die integrierten sieben Zeilen zurück; höchstens die ersten `MAX_TOOLTIP_LINES = 32` Zeilen werden behalten.
- **Markierungen:** Ein Bereich, der im wirksamen Layout fehlt oder keine primäre Preisskala besitzt (`skipped_unknown_pane`), ein Bar-Anker, der nicht exakt getroffen wird (`skipped_missing_bar`), eine nicht endliche Projektion (`skipped_non_finite_anchor`), ein Punktanker außerhalb der Zeichenfläche (`skipped_outside_plot`), eine Label-Form, die breiter als die Zeichenfläche ist (`skipped_too_wide`), oder eine Seite ohne Ausweichplatz (`skipped_no_slot`) führen dazu, dass der jeweilige Marker nur für den aktuellen Frame übersprungen wird; die Host-Liste bleibt unverändert und `MarkerLayoutStats` zählt jede Kategorie. Veraltete Hover- oder angeheftete IDs werden automatisch bereinigt.
- **Laden:** Ein Generation-Konflikt verwirft die gesamte Antwort als `LoadApply::Stale`; eine doppelte oder gefälschte Antwort ohne passende laufende Anfrage ist `LoadApply::Ignored` ohne Nebenwirkungen; `Failed { retryable }` entscheidet, ob `retry_load` wiederholen darf.
- **Achsen:** Ein ungültiges `AxisRange::Fixed` fällt auf `Auto` zurück; eine nicht positive Log-Untergrenze oder eine Percent-Skala ohne positiven Bezug degradiert mit einer `ScaleWarning` zu Linear. `add_y_axis` liefert `false` bei doppelter ID oder unbekanntem Bereich; `create_indicator_on_axis` normalisiert eine unbekannte Achsen-ID auf die Hauptachse; `convert_*_on_axis` liefert `None` bei unbekannter Achse, ohne zurückzufallen.
- **Persistenz:** `overlay_store` akzeptiert Versionen `1..=2` und lehnt Versionen außerhalb `1..=2`, ungültige Overlays, doppelte IDs und fehlerhaftes JSON ab. `marker_store` akzeptiert nur Version `1` und lehnt unbekannte Felder, ungültige Marker, doppelte IDs und fehlerhaftes JSON ab. `replace_overlays` und `replace_markers` validieren zuerst die gesamte Liste, sodass ein Fehler den alten Zustand unangetastet lässt.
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
