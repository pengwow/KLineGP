---
title: Konfiguration & Layout
description: Jedes ChartConfig-Feld mit Standardwert sowie das Standard-Analyselayout, Bereichsarten und Indikatorbindungen.
---

# Konfiguration & Layout

`ChartConfig` ist die Erstellungskonfiguration von `KLineChartView`. Sie trägt den anfänglichen Hauptchart-Stil, die Preis-Modus-Überschreibung für die Hauptachse des Hauptbereichs, Viewport-Parameter, Bereichslayout, Indikatorbindungen, Anzeigeoptionen, die Chart-Zeitzone, die Option für eine reaktive Preisachse, Theme-Überschreibungen, Formatierer und Hotkeys. Diese Seite listet jedes Feld mit seinem Standardwert auf und beschreibt dann das Standard-Analyselayout und wie sich die Konfiguration zwischen Erstellungszeit und Laufzeit-Settern aufteilt.

## ChartConfig-Felder

| Feld | Typ | Standard | Zweck |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | Zeichenform der Hauptserie. |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | Überschreibt den Preisskalenmodus der Hauptachse des Hauptbereichs; andere Achsen behalten ihren eigenen `YAxis.mode`. |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH` (8.0) | Anfänglicher Balkenabstand in logischen px pro Balken. |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO` (0.08) | Rechter Randabstand als Anteil der Zeichenflächenbreite. |
| `font_family` | `Option<SharedString>` | `None` | Schriftfamilie; `None` verwendet den GPUI-Standard `.SystemUIFont`. |
| `diagnostics` | `bool` | `false` | Gibt Rendering-Diagnosen des ersten Frames und alle 60 Frames aus; es ändert die Rendering-Semantik nicht. |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | Anfängliches Bereichslayout einschließlich der von jedem Bereich referenzierten Indikator-IDs. |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | Anfängliche Indikatorbindungen, die bei der Erstellung konsumiert werden. |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT` (500) | Anzahl der Balken, die `load_latest` und Anfragen für ältere Seiten anfordern. |
| `overlay_toolbar` | `bool` | `false` | Zeichnet die umbrechende Overlay-Werkzeugleiste über dem Chart, wenn `true`. |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | Globale Preis- und Volumengenauigkeit, Gruppierung, nachgestellte Nullen und Tooltip-Suffix; symbolbezogene Genauigkeit ist eine Laufzeitüberschreibung und kein Feld von `ChartConfig`. |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()` (`Fixed(TimeZoneOffset::UTC)`) | Chartweite Zeitzone für Zeitachsenbeschriftungen, Fadenkreuz-Blasen, Tooltip-Zeiten und -Suffixe. Setzbar über `ChartTimeZone::fixed(offset)`, `ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)` oder mit dem Feature `iana-timezone` über `ChartTimeZone::iana(identifier)`. |
| `theme_toggle` | `bool` | `false` | Fügt eine Theme-Schaltfläche an, wenn `overlay_toolbar` ebenfalls `true` ist. |
| `overlay_toolbar_groups` | `bool` | `false` | Faltet die 18 Zeichenwerkzeuge in vier gruppierte Menüs, wenn die Werkzeugleiste angezeigt wird. |
| `overlay_style_editor` | `bool` | `false` | Zeigt das `316 × 166` Stilpanel des gewählten Overlays oben rechts im Chart (8 Farbfelder, Solid / Dashed / Dotted, Breitenvorgaben, Hex-Farbeingabe, Füllung, Beschriftung, Zurücksetzen, Schließen). |
| `show_last_price_line` | `bool` | `false` | Zeichnet eine gestrichelte horizontale Linie am letzten Schlusskurs mit passendem Preis-Label an der rechten Achse. |
| `responsive_price_axis` | `bool` | `false` | Aktiviert reaktiven Wechsel der Preisachse nach der Fenster-Viewport-Breite. Liegt die Viewport-Breite unter `COMPACT_PRICE_AXIS_BREAKPOINT` (1280 logische px), verwendet die Preisachse den kompakten Stil: `COMPACT_PRICE_AXIS_WIDTH` (56 logische px), 11px Preis-Tick und Blasentext, 6px Beschriftungseinzug und 18px Blasenhöhe; sonst bleiben `layout.y_axis_width` und der Standardstil (12px/8px/20px) erhalten. Geändert werden nur Preis-Ticks, das Letztpreis-Label und die Fadenkreuz-Preisblase; Zeitachse, OHLC-Tooltip, Rasterlinien und andere Primitive bleiben unverändert. `layout.y_axis_width` bleibt die Breitbild-Basis, und `axis_layout_options()` liefert den konfigurierten Wert und nicht die kompakte Breite. |
| `locale` | `Locale` | `Locale::ZhCn` | UI-Sprache. |
| `tick_formatters` | `AxisTickFormatters` | leer | Optionale Callbacks für Preis- und Zeitachsen-Tick-Beschriftungen. |
| `tooltip_formatter` | `TooltipFormatter` | leer | Optionaler Callback für OHLC-Tooltip-Zeilen. |
| `theme_overrides` | `ThemeOverrides` | leer | Partielle Token-Überschreibungen, die über das Basis-Theme gelegt werden. |
| `hotkeys` | `HotkeyBindings` | default | Integrierte Navigationstasten aktiv, ohne `with_binding`-Überschreibungen und ohne `with_custom_binding`-Anwendungstasten. Die implizite Standardschicht enthält die unveränderten Marker-Navigationstasten `[` (PreviousMarker) und `]` (NextMarker); `with_builtin_enabled(false)` deaktiviert sie zusammen mit den übrigen integrierten Standardwerten, während ein explizites `with_binding` für diese Tasten weiterhin Vorrang hat. |
| `zoom_enabled` | `bool` | `true` | Erlaubt Benutzergesten und Tastenkürzeln das Zoomen (Mausrad, Tastatur-Zoom und `ZoomIn`/`ZoomOut`); programmgesteuertes `zoom_at_*` bleibt verfügbar. |
| `scroll_enabled` | `bool` | `true` | Erlaubt Benutzergesten und Tastenkürzeln das Schwenken (Links-Ziehen, Tastaturnavigation und `Scroll*`); programmgesteuertes `scroll_*` und `set_viewport` bleiben verfügbar. |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY` (100) | Kapazität der Overlay-Bearbeitungshistorie; `0` deaktiviert die Historienaufzeichnung. Siehe [Zeichnen & Overlays](overlays.md). |

`display` bleibt der globale Rückfall, auch für `price_precision` und `volume_precision`. `SymbolMeta` ist nicht Teil von `ChartConfig`; setzen Sie es zur Laufzeit über `set_symbol_meta(meta, cx)`. Die Symbolgenauigkeit überschreibt die entsprechende globale Genauigkeit, während nicht gesetzte Symbolfelder auf `display` zurückfallen.

## Konstruktoren

| Konstruktor | Ergebnis |
|---|---|
| `ChartConfig::default()` | Das Analyse-Layout mit vier Bereichen, fünf Standard-Indikatorbindungen und allen übrigen Feldern auf ihrem Standardwert. |
| `ChartConfig::single_pane()` | Ein einzelner Hauptbereich ohne Indikatoren; jedes andere Feld entspricht `ChartConfig::default()`. |

## Standard-Analyselayout

`ChartLayout` enthält `panes: Vec<Pane>` sowie die gemeinsamen Werte `x_axis_height`, `y_axis_width` und `gap`. Seine Standardwerte sind `DEFAULT_TIME_AXIS_HEIGHT` (28 logische px), `DEFAULT_PRICE_AXIS_WIDTH` (76 logische px) und `DEFAULT_PANE_GAP` (0 logische px); `MIN_PANE_HEIGHT` beträgt 60 logische px. `AxisLayoutOptions` verwendet dieselben drei Standardwerte.

`ChartLayout::analysis_default()` baut vier Bereiche mit Höhenverhältnissen `[0.52, 0.16, 0.16, 0.16]`:

| Bereich | Art | Höhenverhältnis | Indikatoren | Y-Achsen |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`, `IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` baut einen Hauptbereich `PaneId(0)` mit Verhältnis 1.0 und ohne Indikatoren. `PaneKind` hat drei Varianten: `Main` für den Kerzenbereich, `Volume` für den Volumenbereich und `Indicator(IndicatorId)` für einen Indikator-Teilbereich mit seiner führenden Indikator-ID.

Jedes `Pane` hat die folgenden Felder:

| Feld | Typ | Bedeutung |
|---|---|---|
| `id` | `PaneId` | Nullbasierte Bereichskennung. |
| `kind` | `PaneKind` | Semantischer Bereichstyp. |
| `height_ratio` | `f64` | Höhengewicht, das beim Auflösen des Layouts normalisiert wird. |
| `y_axes` | `Vec<YAxis>` | Preisachsen des Bereichs; die erste ist die Hauptachse. |
| `indicators` | `Vec<IndicatorId>` | Indikator-Instanz-IDs des Bereichs in Legendenreihenfolge. |

`default_analysis_indicators()` liefert die fünf `IndicatorBinding`-Einträge des Standardlayouts. Jede Bindung ist `{ id, pane, key, y_axis_id }`; jede Standardbindung hat `y_axis_id = None`.

| Bindungs-ID | Indikatorschlüssel | Bereich | Y-Achse |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## Erstellungszeit versus Laufzeit

Einige Felder wirken nur bei der Erstellung oder müssen über eine eigene Methode geändert werden:

- `font_family` hat keinen Setter zur Laufzeit; es ist für die Lebensdauer der Ansicht fest.
- `bar_width` und der Viewport werden über `set_viewport` und die Zoom-APIs aktualisiert und nicht erneut über `ChartConfig`.
- `price_scale_mode` überschreibt den Modus der Hauptachse des Hauptbereichs; jede andere Achse verwendet ihren eigenen `YAxis.mode`. Ändern Sie andere Achsen einzeln mit `update_y_axis`.
- `responsive_price_axis` ist eine Erstellungsoption ohne Setter zur Laufzeit; wählen Sie sie daher beim Erstellen der Ansicht.
- `load_page_size` wird bei der Erstellung vom Laderegler konsumiert.
- `layout` kann zur Laufzeit mit `add_y_axis`, `update_y_axis`, `remove_y_axis` und den Methoden zum Erstellen/Entfernen von Indikatoren angepasst werden.
- `chart_style`, `display`, `time_zone`, `locale`, `tick_formatters`, `tooltip_formatter`, `theme_overrides` und `hotkeys` haben Setter zur Laufzeit; siehe die gruppierten Methodentabellen in der [View-API-Referenz](api-view.md). `set_time_zone(zone, cx)` invalidiert die Szene und benachrichtigt nur, wenn sich die Zone tatsächlich ändert.
- `zoom_enabled` und `scroll_enabled` lassen sich zur Laufzeit über die View-Getter und -Setter (`zoom_enabled()`, `set_zoom_enabled(enabled)`, `scroll_enabled()`, `set_scroll_enabled(enabled)`) umschalten; eine Änderung zeichnet nicht neu und steuert nur Benutzergesten und Tastenkürzel, während programmgesteuerte APIs, Fadenkreuz, Auswahl und Szenen-Cache unverändert bleiben.

## Marker und Ansichtsverknüpfung

`ChartConfig` enthält keine Markerliste und keine Verknüpfungsgruppe; beides ist Laufzeitzustand, der dem Host gehört und zwischen Ansichten geteilt wird:

- Marker werden mit `view.replace_markers(list, cx)` übergeben und mit `clear_markers(cx)` gelöscht; `ChartMarker::pane` ist standardmäßig `PaneId(0)`, sodass Ein-Bereich-Hosts das 0.7-Verhalten ohne zusätzliche Felder behalten. Markerlisten sind nicht Teil von `workspace_store` oder `ChartConfig`; verwenden Sie `klinegp::marker_store`, wenn der Host Persistenz benötigt.
- `ChartLinkGroup` wird vom Host erstellt (`ChartLinkGroup::new()`) und geteilt, indem der Handle an jede Ansicht über `view.set_link_group(Some(group), cx)` geklont wird; es ist kein Feld von `ChartConfig`, wird nicht serialisiert und gelangt nicht in Workspace-Snapshots. Nur GPUI-Ansichten unterstützen es.
- Die Marker-Tastaturnavigation nutzt die obige `hotkeys`-Konfiguration: Die standardmäßigen `[`/`]`-Bindungen können mit `with_binding` ersetzt, mit `with_builtin_enabled(false)` deaktiviert oder zur Laufzeit mit `set_hotkeys` geändert werden.

## Grenzen

- Feldtypen und Standardwerte folgen dem Quellcode; diese Seite listet keine `KLineChartView`-Methodensignaturen auf.
- `diagnostics` steuert nur die Diagnoseausgabe und ändert die Rendering-Semantik nicht.
- `load_page_size` betrifft den eigenen Laderegler der Ansicht; ein Host, der Ergebnisse manuell anwendet, bestimmt seine eigene Seitengröße.
- `single_pane()` ändert nur `layout` und `indicators`; jedes andere Feld entspricht `ChartConfig::default()`.
- `theme_overrides` werden über das an `KLineChartView::new` übergebene Theme gelegt und bleiben über `set_theme` hinweg wirksam.
- Markerlisten, Marker-Interaktionszustand und Mitgliedschaft in einer Verknüpfungsgruppe sind keine Konfiguration und werden von `workspace_store` nicht wiederhergestellt; siehe [Ereignismarkierungen](markers.md) und [Interaktion & Tastenkürzel](interaction.md).

## Verwandte Themen

- [View-API-Referenz](api-view.md) — Laufzeit-Setter und die vollständigen Methodentabellen.
- [Kern-Datentypen](api-types.md) — Feldebene-Referenz für `ChartLayout`, `Pane`, `YAxis` und Indikatorbindungen.
- [Achsen & Formatierung](axes-and-formatting.md) — Achsenmodi, Layoutoptionen und Anzeigeoptionen.
- [Design & Darstellung](theming.md) — Theme-Tokens, Überschreibungen und Chart-Stile.
