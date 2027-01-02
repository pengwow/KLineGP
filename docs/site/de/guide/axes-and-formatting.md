---
title: Achsen & Formatierung
description: Mehrere Y-Achsen pro Bereich, Preisskalenmodi, Achsen-Layoutoptionen, Anzeigegenauigkeit und Zeitzonen sowie Tick- und Tooltip-Formatierer.
---

# Achsen & Formatierung

Jeder Bereich besitzt eine geordnete Liste von Y-Achsen und eine gemeinsame untere Zeitachse. Ein Bereich kann eine Hauptachse plus weitere externe oder innere Achsen auf beiden Seiten anzeigen, jede mit eigenem Preisskalenmodus, eigener Richtung und eigenem festen Bereich. Die Formatierung liegt darüber: `DisplayOptions` steuert Genauigkeit, Gruppierung und nachgestellte Nullen, die chartweite `ChartTimeZone` steuert Zeitachsenbeschriftungen, Blasen und Tooltip-Zeiten pro Zeitstempel, und optionale Callbacks ersetzen Achsen-Tick-Beschriftungen und OHLC-Tooltip-Zeilen.

## Mehrere Y-Achsen

Ein `YAxis`-Wert konfiguriert eine Achse. Bereiche speichern sie in Zeichenreihenfolge in `y_axes`.

| Feld | Typ | Bedeutung |
|---|---|---|
| `id` | `YAxisId` | Stabile bereichslokale Kennung. `YAxisId::PRIMARY` ist `YAxisId(0)` und der Standard. |
| `side` | `YAxisSide` | `Left` oder `Right`. Bei externen Achsen wählt es die Seite; bei inneren Achsen wählt es die Zeichenflächenkante, die das Beschriftungsband trägt. |
| `inside` | `bool` | Zeichnet die Achse in einem Beschriftungsband innerhalb der Zeichenfläche, statt externe Breite zu reservieren. |
| `mode` | `PriceScaleMode` | Preiszuordnungsmodus: `Linear`, `Log` oder `Percent`. |
| `reverse` | `bool` | Kehrt die vertikale Preisrichtung um, wenn `true` (höhere Preise erscheinen weiter unten). |
| `range` | `AxisRange` | `Auto` oder ein fester Rohpreisbereich. |

`YAxis::right_linear()` ist der Standard und die Vorlage für jeden Bereich der Standardlayouts: ID `YAxisId::PRIMARY`, Seite `Right`, extern (`inside = false`), `Linear`, `reverse = false` und `AxisRange::Auto`. `YAxis::new(id, side, mode)` erstellt eine zusätzliche Achse mit denselben Standardwerten außer der angegebenen ID, Seite und dem Modus. Verketten Sie `with_inside`, `with_reverse`, `with_range` und `with_auto_range`, um sie anzupassen.

## Achsensemantik

- Innerhalb eines Bereichs ist der erste Eintrag von `y_axes` die Hauptachse. Ein mit `None` gebundener Indikator oder einer Bindung an eine nicht vorhandene ID fällt auf diese Hauptachse zurück.
- Eine Achse mit `inside = true` belegt nur ein Beschriftungsband innerhalb der Zeichenfläche und verkleinert die Zeichenflächenbreite nicht.
- Jede externe Achse auf derselben Seite beansprucht eine eigene Kopie der konfigurierten Y-Achsenbreite; linke und rechte externe Achsen verbrauchen Breite von ihrer jeweiligen Seite.
- Das Achsenlayout wird neu berechnet, sobald sich Achsen, Bindungen, Modi oder Layoutoptionen ändern; Indikatorbindungen werden getrennt von den Achsendefinitionen gespeichert.

## Achsenbereiche

- `AxisRange` hat zwei Formen: `Auto` (Standard) und `Fixed { min, max }`. Auto skaliert aus den sichtbaren gebundenen Daten; Fixed verwendet die angegebene Rohpreisdomäne und deaktiviert die automatische Bereichsberechnung.
- Ein fester Bereich wirkt nur, wenn beide Grenzen endlich sind und `min < max` gilt. Jeder andere feste Bereich fällt auf `Auto` zurück.
- Die Kombination eines festen Bereichs mit `PriceScaleMode::Log` erfordert zusätzlich `min > 0`.
- `Percent` führt weiterhin die automatische Skalierung aus, um einen positiven Referenzpreis zu erhalten, und wendet dann die festen unteren und oberen Grenzen auf die resultierende Skala an.

## Preisskalenmodi

| Modus | Zuordnung und Beschriftungssemantik |
|---|---|
| `PriceScaleMode::Linear` | Bildet den Rohpreis linear auf die Zeichenflächenhöhe ab. Ticks und Tooltips zeigen Rohpreiswerte. |
| `PriceScaleMode::Log` | Bildet den natürlichen Logarithmus des Preises linear ab. Preise bei oder unter null lassen sich nicht abbilden, und der feste Bereich erfordert `min > 0`. |
| `PriceScaleMode::Percent` | Die Positionszuordnung ist identisch zu `Linear`. `reference_price` ist der Schlusskurs des ersten sichtbaren Balkens und wird für Prozentbeschriftungen und Umrechnungen verwendet. |

`ChartConfig.price_scale_mode` überschreibt den Modus der Hauptachse des Hauptbereichs; jede andere Achse verwendet weiterhin ihren eigenen `YAxis.mode`. Verwenden Sie `update_y_axis`, um eine Nicht-Hauptachse oder eine Achse in einem anderen Bereich zu ändern.

## Achsen-Ansichts-APIs

| Methode | Verhalten |
|---|---|
| `y_axes(pane)` | Konfigurierte Y-Achsen des Bereichs in Zeichenreihenfolge; die erste ist die Hauptachse. `None` für einen unbekannten Bereich. |
| `y_axis(pane, axis_id)` | Sucht eine konfigurierte Achse anhand ihrer stabilen ID. |
| `y_axis_layouts(pane)` | Aufgelöste Rechtecke aller Achsen des Bereichs im jüngsten Layout; `None` vor dem ersten Layout oder für einen unbekannten Bereich. |
| `axis_scales(pane)` | Pro Achse aufgelöste Preisskalen aus der zuletzt gebauten Szene; `None`, wenn nichts gebaut wurde oder der Szenen-Cache veraltet ist. |
| `price_scale(pane)` | Aufgelöste `PriceScale` der Hauptachse des Bereichs. |
| `add_y_axis(pane, axis, cx)` | Hängt zur Laufzeit eine Achse an. Eine doppelte ID oder ein unbekannter Bereich liefert `false`. War `y_axes` leer, wird die neue Achse zur Hauptachse. |
| `update_y_axis(pane, axis, cx)` | Ersetzt die Achse mit derselben ID. Eine unbekannte ID oder ein gleicher Wert liefert `false`. |
| `remove_y_axis(pane, axis_id, cx)` | Entfernt eine Achse. Indikatoren, die explizit an die entfernte Achse gebunden waren, werden auf die Hauptachse (`None`) zurückgesetzt. Wird die Hauptachse entfernt, folgen `None`-Bindungen automatisch der neuen ersten Achse; bleibt keine Achse übrig, verwendet der Bereich wieder die implizite `YAxisId::PRIMARY`. |
| `set_indicator_axis(id, y_axis_id, cx)` | Bindet einen Indikator an eine Achse seines Bereichs; `None` oder eine unbekannte ID bedeutet Hauptachse. Liefert `false`, wenn die Bindung unverändert ist. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Wandelt einen kontinuierlichen Datenindex und Rohpreis mit der angegebenen Achse in szenenlokale logische Pixel um. Es gibt keinen Fallback auf eine unbekannte Achse: Unbekannte Achsen, ungezeichnete Szenen, ungültige Caches und nicht endliche Eingaben liefern `None`. |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Dieselbe Umwandlung ausgehend von einem UTC-Millisekunden-Zeitstempel an der angegebenen Achse. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Umkehrung der Umwandlung an der angegebenen Achse. |

Die `*_on_axis`-Umwandlungen verwenden die aufgelöste Skala dieser Achse, sodass sich `reverse` und ein fester Bereich in der zurückgegebenen y-Koordinate widerspiegeln. Die einfachen Methoden `convert_to_pixel` und `convert_from_pixel` verwenden immer die Hauptachse des Bereichs.

## Achsen-Layoutoptionen

`AxisLayoutOptions` hält die drei gemeinsamen Dimensionen, die zur Layoutauflösung verwendet werden. Seine Standardwerte sind die Layoutkonstanten:

| Feld | Typ | Standardkonstante |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT` (28 logische px) |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH` (76 logische px) |
| `gap` | `f64` | `DEFAULT_PANE_GAP` (0 logische px) |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` erstellt einen Wert ohne Validierung; `is_valid()` erfordert, dass alle drei Werte endlich und nicht negativ sind (null ist zulässig).
- Verketten Sie `with_x_axis_height`, `with_y_axis_width` und `with_gap`, um einzelne Felder anzupassen.
- `axis_layout_options()` liest die aktuellen Optionen, und `set_axis_layout_options(options, cx)` ersetzt sie atomar. Ein ungültiger Wert oder ein unveränderter Wert liefert `false`, ohne Layout, Cache oder Zustand zu ändern; ein erfolgreicher Aufruf löst das Layout mit dem jüngsten verfügbaren Rechteck neu auf und fordert ein Neuzeichnen an.
- `x_axis_height` wird von der unteren Zeitachse gemeinsam genutzt, `y_axis_width` ist die Breite jeder externen Preisachse, und `gap` trennt benachbarte Bereiche.

## Anzeigeoptionen

`DisplayOptions` steuert die numerische Darstellung und die Zeitzonen-Suffixe und bleibt `Copy`. Standardwerte sind `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true` und `show_timezone_suffix = false`. Die Zeitzonenregeln liegen in der chartweiten `ChartTimeZone`, nicht in `DisplayOptions`; das entfernte Feld `timezone` und die Methode `format_tooltip_time` werden in [Versionen & Kompatibilität](migration.md) beschrieben.

| Feld | Typ | Standard | Bedeutung |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` passt 2..=12 Nachkommastellen an den Tick-Schritt oder Tooltip-Wert an; `Some` erzwingt diese Anzahl, begrenzt auf `0..=MAX_PRICE_PRECISION`. |
| `volume_precision` | `Option<u8>` | `None` | `None` behält das bisherige Volumenformat mit zwei Nachkommastellen; `Some` erzwingt diese Anzahl Dezimalstellen, begrenzt auf `0..=MAX_PRICE_PRECISION`. |
| `group_thousands` | `bool` | `true` | Fügt `,`-Tausendertrennzeichen nur in den ganzzahligen Teil ein. |
| `trim_trailing_zeros` | `bool` | `true` | Entfernt nachgestellte Bruch-Nullen und einen nachgestellten Dezimalpunkt. |
| `show_timezone_suffix` | `bool` | `false` | Hängt die aufgelöste Zeitzonenbeschriftung (zum Beispiel ` UTC+8`, bei einem DST-Wechsel auch ` UTC-5` / ` UTC-4`) an Tooltip-Zeiten an. |

Beide Genauigkeitsfelder werden auf `0..=MAX_PRICE_PRECISION` (12) begrenzt: `Some(255)` formatiert beispielsweise mit 12 Nachkommastellen. `SymbolMeta` hat Vorrang vor den globalen `DisplayOptions`; eine nicht gesetzte symbolbezogene Genauigkeit fällt auf den globalen Wert zurück. `DisplayOptions::with_symbol_meta(meta)` ist der einzige Zusammenführungspunkt und wendet `meta.price_precision.or(display.price_precision)` sowie `meta.volume_precision.or(display.volume_precision)` an. Ansichten führen die aktuellen Symbolmetadaten in ihren effektiven Anzeigeoptionen zusammen; Hosts setzen daher normalerweise das eine oder andere, statt beides manuell zu kombinieren.

## Chart-Zeitzonen

Die Zeitzone ist eine chartweite `ChartTimeZone` und kein Feld von `DisplayOptions`. `DisplayOptions` bleibt `Copy`; `ChartTimeZone` ist `Clone`, aber nicht `Copy`, und kennt zwei Formen: einen festen Versatz (`ChartTimeZone::fixed(offset)`) oder einen Host-Resolver (`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`). `ChartTimeZone::default()` ist `ChartTimeZone::fixed(TimeZoneOffset::UTC)`.

| Methode | Verhalten |
|---|---|
| `fixed(offset)` | Kapselt einen `TimeZoneOffset`; jeder Zeitstempel wird auf denselben Versatz aufgelöst. |
| `resolver(Arc<dyn TimeZoneResolver>)` | Löst jeden Zeitstempel über den Host-Resolver auf. |
| `iana(identifier)` | Feature-gebundener Konstruktor mit `Result<ChartTimeZone, IanaTimeZoneError>`; erfordert das Feature `iana-timezone`. |
| `offset_at(utc_ms)` | Aufgelöster `TimeZoneOffset` zu diesem UTC-Zeitstempel. |
| `label_at(utc_ms)` | Anzeige-Beschriftung für diesen Zeitstempel: das Versatz-Label bei festen Zonen oder `label_at` des Resolvers. |
| `format_tooltip_time(ts_ms, show_suffix)` | Formatiert `YYYY-MM-DD HH:mm` in der Zone und hängt bei `show_suffix = true` ein Leerzeichen plus `label_at(ts_ms)` an. |
| `fixed_offset()` | Liefert `Some(TimeZoneOffset)` für feste Zonen und `None` für Resolver. |
| `identifier()` | Liefert die IANA-Kennung des Resolvers, falls vorhanden; `None` für feste Zonen und eigene Resolver ohne Kennung. |

`TimeZoneResolver` ist ein vom Host implementiertes Trait (`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` ist erforderlich, `label_at(&self, utc_ms: i64) -> String` gibt standardmäßig das Versatz-Label zurück und `identifier(&self) -> Option<&str>` standardmäßig `None`. Der Resolver wird beim Formatieren pro angezeigtem Zeitstempel einmal abgefragt und sollte deterministisch und günstig sein; die Bibliothek liest weder Systemzeitzone noch aktuelle Zeit. `TimeZoneOffset` garantiert, dass der Rückgabewert im Bereich `-840..=840` liegt.

Zeitachsen-Ticks, Zeitachsen-Blasen des Fadenkreuzes, OHLC-Tooltip-Zeiten, `show_timezone_suffix`-Labels und `TimeLabelContext.timezone` werden alle am Zeitstempel des jeweils angezeigten Balkens bzw. Ticks aufgelöst. Ein sichtbarer Bereich über einen DST-Wechsel formatiert daher jede Seite mit ihrem eigenen Versatz: Für `America/New_York` springt 2024-03-10 07:00Z von `UTC-5` auf `UTC-4` (lokale Labels zeigen 01:xx und dann 03:xx, 02:xx wird übersprungen), und 2024-11-03 06:00Z springt von `UTC-4` zurück auf `UTC-5` (die lokale Stunde 01:xx wiederholt sich für zwei aufeinanderfolgende UTC-Stunden; die Balken behalten ihre eigenen Zeitstempel und werden weder dedupliziert noch umsortiert). `Period::Day1` und längere Labels verwenden das lokale Datum am Zeitstempel des jeweiligen Balkens.

### IANA-Zeitzonen und DST

Das optionale Feature `iana-timezone` ist auf `klinegp-core`, `klinegp-gpui`, `klinegp-tui` und `klinegp` standardmäßig deaktiviert. Aktiviert ergänzt es `IanaTimeZone`, `IanaTimeZoneError` und `ChartTimeZone::iana(identifier)` auf Basis der mit `jiff 0.2.46` gebündelten Zeitzonendatenbank. System-zoneinfo oder Netzzugriff werden nicht verwendet; Standard-Builds kompilieren `jiff` weder noch hängen sie davon ab.

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# oder nur für den Rechenkern:
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = lokal 01:45 (UTC-5); 07:00Z = lokal 03:00 (UTC-4).
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// Änderung zur Laufzeit; liefert false, wenn die Zone unverändert ist.
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)` und `ChartTimeZone::iana(identifier)` validieren den Namen und liefern `IanaTimeZoneError::UnknownIdentifier` bei leerer oder unbekannter Kennung; `IanaTimeZone::identifier()` und `ChartTimeZone::identifier()` geben den IANA-Namen zurück.
- Standard-Labels sind numerische Versätze wie `UTC-5` oder `UTC+5:30`, keine mehrdeutigen Abkürzungen wie EST/EDT. Für Abkürzungen überschreibt ein eigener Resolver `TimeZoneResolver::label_at`.
- `IanaTimeZone` schneidet historische sekundengenaue Versätze gegen null ab (nur bei der lokalen mittleren Zeit des 19. Jahrhunderts relevant) und fällt bei Zeitstempeln außerhalb des darstellbaren Bereichs auf UTC zurück; es panikt nie.
- Das Feature liefert nur IANA-Regeln. Eigene Kalender, Handelssitzungen, lokale Balkenausrichtung und Online-tzdb-Updates gehören nicht zum Umfang; `Bar.ts` bleibt UTC-Millisekunden.

In GPUI setzen Sie `ChartConfig.time_zone` bei der Konstruktion oder rufen zur Laufzeit `view.set_time_zone(zone, cx)` auf; die TUI bietet `TuiApp::time_zone()` und `set_time_zone(zone)`. Beide Renderer lösen die Zone pro Zeitstempel auf und fügen keine interaktive Zeitzonen-Auswahl hinzu.

## Tick- und Tooltip-Formatierer

`AxisTickFormatters` trägt bis zu zwei optionale Callbacks und ist standardmäßig leer; nicht gesetzte Callbacks behalten die integrierten Beschriftungen. Callbacks ersetzen nur Anzeigetext und ändern nie Tick-Positionen, Bereiche, Rasterlinien, das Fadenkreuz oder Datenwerte.

- `AxisTickFormatters::with_price(F)` installiert einen `Fn(PriceLabelContext, &str) -> String`-Callback, der den schreibgeschützten Kontext und den integrierten Beschriftungstext erhält.
- `AxisTickFormatters::with_time(F)` installiert einen `Fn(TimeLabelContext, &str) -> String`-Callback.
- Ein Callback-Ergebnis, das leer ist, nur aus Leerzeichen besteht oder Steuerzeichen enthält, fällt auf die integrierte Beschriftung zurück.

`PriceLabelContext` beschreibt einen Preis-Tick:

| Feld | Typ | Bedeutung |
|---|---|---|
| `pane` | `PaneId` | Bereich, dem der Tick gehört. |
| `axis_id` | `YAxisId` | Achse, der der Tick gehört; die implizite Hauptachse ist `YAxisId::PRIMARY`. |
| `mode` | `PriceScaleMode` | Endgültiger Skalenmodus dieser Achse. |
| `value` | `f64` | Rohpreiswert; auch `Percent` übergibt den Rohpreis und nicht den Prozentwert. |

`TimeLabelContext` beschreibt einen Zeit-Tick:

| Feld | Typ | Bedeutung |
|---|---|---|
| `period` | `Period` | Aktuelle Serienperiode. |
| `index` | `usize` | Globaler nullbasierter Balkenindex des Ticks. |
| `timestamp_ms` | `i64` | UTC-Millisekunden-Zeitstempel dieses Balkens. |
| `timezone` | `TimeZoneOffset` | Aufgelöster lokaler Versatz am Zeitstempel dieses Ticks unter der Chart-Zeitzone. |

`TooltipFormatter` umschließt den Callback für den Inhalt des OHLC-Tooltips. `TooltipFormatter::new()` startet leer und behält die sieben integrierten Zeilen; `with_lines(F)` installiert einen `Fn(TooltipContext, &[String]) -> Vec<String>`-Callback, der den Kontext und die aktuellen integrierten Zeilen erhält.

| Feld | Typ | Bedeutung |
|---|---|---|
| `pane` | `PaneId` | Getroffener Bereich; Einzelbereich-Builder verwenden `PaneId(0)`. |
| `index` | `usize` | Nullbasierter Index des eingerasteten Balkens. |
| `period` | `Period` | Aktuelle Serienperiode. |
| `bar` | `Bar` | Eingerasteter Balken mit Roh-OHLCV-Werten. |
| `previous_close` | `Option<f64>` | Schlusskurs des vorherigen Balkens, wenn er existiert und endlich ist. |
| `change_percent` | `Option<f64>` | Änderungsprozent relativ zum vorherigen Schlusskurs, wenn berechenbar und endlich. |

- Ein zurückgegebenes leeres `Vec` verbirgt den Tooltip; ein nicht leeres Ergebnis behält höchstens `MAX_TOOLTIP_LINES` (32) Zeilen.
- Wenn eine behaltene Zeile leer ist oder Steuerzeichen enthält, fällt das gesamte Ergebnis auf die sieben integrierten Zeilen zurück.
- Der Formatierer ändert weder das Fadenkreuz noch Achsenblasen, getroffenen Bereich, Daten oder Viewport.

| Ansichtsmethode | Verhalten |
|---|---|
| `tick_formatters()` | Aktuelle Achsen-Tick-Formatierer. |
| `set_tick_formatters(formatters, cx)` | Ersetzt die Tick-Formatierer; liefert `false` für einen gleichen Wert oder dieselben gemeinsam genutzten Callbacks. |
| `tooltip_formatter()` | Aktueller OHLC-Tooltip-Formatierer. |
| `set_tooltip_formatter(formatter, cx)` | Ersetzt den Tooltip-Formatierer; liefert `false` für einen gleichen Wert oder denselben gemeinsam genutzten Callback. |
| `display_options()` | Aktuelle Anzeigeoptionen. |
| `set_display_options(options, cx)` | Ersetzt die Anzeigeoptionen; liefert `false`, wenn sich nichts geändert hat. |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## Formatierung großer Zahlen

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` kürzt große Beträge mit `BigNumberStyle::{International, Chinese}` (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`) mit Suffixen. `format_decimal` bleibt der Festkomma-Formatter mit optionalem Tausenderpunkt bzw. Abschneiden von Nullen.

- `decimals` wird auf `MAX_PRICE_PRECISION` (`12`) begrenzt. `NaN`, `inf` und `-inf` entsprechen `format_decimal` (`"NaN"`, `"inf"`, `"-inf"`). Null, `-0.0` und kleine negative Werte, die auf null gerundet werden, liefern feste Dezimalen ohne Minuszeichen (`"0.00"`). Keine Tausenderkommas.
- Ein Suffix erscheint erst ab Schwellenwert des Absolutbetrags: `International` `K` (1e3) / `M` (1e6) / `B` (1e9) / `T` (1e12); `Chinese` `万` (1e4) / `亿` (1e8) / `万亿` (1e12). Darunter erscheint die reine Festkommazahl, z. B. `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`.
- Die Stufe wird anhand des **gerundeten Anzeigewerts** bestimmt (Verhältnis 1000 bei `International`, 10000 bei `Chinese`, auch über mehrere Stufen), und die höchste Stufe steigt nie weiter: `99_999_996.0` (2, `Chinese`) ergibt `"1.00亿"` und `1.5e16` (`Chinese`) ergibt `"15000.00万亿"`. Negative Zahlen behalten `-` und steigen nach dem Betrag (`-1234.5` -> `"-1.23K"`).

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## Grenzen

- Zeitzonen ändern keine Daten: `Bar.ts` ist immer in UTC-Millisekunden, und Zeitzonen beeinflussen nur Anzeigetext, Fadenkreuz-Blasen, Tooltips und `TimeLabelContext.timezone`. Bucketing, Sortierung und `Period`-Semantik bleiben UTC; lokalspezifische Datumsmuster werden nicht unterstützt.
- IANA/DST-Anzeige erfordert das Feature `iana-timezone` oder einen Host-`TimeZoneResolver`; Standard-Builds unterstützen nur feste Versätze. Historische DST-Regeln stammen aus der gebündelten tzdb; System-zoneinfo, Online-Zeitzonendatenbanken, Handelssitzungen und lokale Balkenausrichtung werden nicht verwendet. Beim DST-Ende wiederholt sich eine lokale Wanduhrstunde, sodass zwei verschiedene UTC-Balken dasselbe lokale Label zeigen können; Fadenkreuz-Positionierung und Datenindizes verwenden weiterhin UTC-Zeitstempel und Serienindizes.
- Formatierer ersetzen nur Anzeigetext; sie können Tick-Positionen, Skalen, Bereiche, Rasterlinien, das Fadenkreuz, die Trefferprüfung, Daten oder den Viewport nicht ändern.
- Während eine Marker-Detailkarte sichtbar ist, wird der OHLC-Tooltip unterdrückt; nach dem Schließen der Karte kehrt der ursprüngliche `TooltipFormatter` zurück.
- `MAX_TOOLTIP_LINES` begrenzt benutzerdefinierte Tooltip-Zeilen, und jede leere oder Steuerzeichen enthaltende Zeile verwirft das gesamte eigene Ergebnis zugunsten der integrierten Zeilen.
- `DisplayOptions.price_precision` ist auf `MAX_PRICE_PRECISION` begrenzt; eine erzwungene Genauigkeit kann 12 Nachkommastellen nicht überschreiten, und `Log`-Achsen können Preise bei oder unter null nicht abbilden.

## Verwandte Themen

- [View-API-Referenz](api-view.md) — gruppierte Methodentabellen für Achsen-, Anzeige- und Formatierer-Setter.
- [Konfiguration & Layout](api-config.md) — `ChartConfig`-Felder und das Standardbereichslayout.
- [Kern-Datentypen](api-types.md) — Feldebene-Referenz für `YAxis`, `DisplayOptions`, `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` und Formatiererkontexte.
- [Design & Darstellung](theming.md) — Theme-Tokens, die Achsen, Rasterlinien, Tooltips und das Fadenkreuz färben.
