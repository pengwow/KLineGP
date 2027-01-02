---
title: Design & Darstellung
description: Theme-Tokens, Dunkel- und Hell-Presets, ThemeOverrides, Locale-Auswahl und die Trennung von Theme-Farben und Chart-Stilen.
---

# Design & Darstellung

Theming in KLineGP sind Daten und kein globaler Zustand: Der Host injiziert einen `Theme`-Wert beim Erstellen der Ansicht und kann ihn später ersetzen, zwischen den beiden Presets umschalten oder partielle `ThemeOverrides` darüberlegen. Das Theme färbt Achsen, Rasterlinien, Kerzen, Tooltips und Overlays; es hat nichts mit einem Theme einer Dokumentationssite zu tun.

## Einordnung

- `Theme` wird vom Host injiziert und ist kein globales Singleton. Zwei Ansichten können gleichzeitig unterschiedliche Themes verwenden.
- `Theme::dark()` und `Theme::light()` sind die beiden integrierten Presets. Beide verwenden Rot für steigend/flach und Grün für fallend.
- Das Theme enthält nur Farbdaten. Es steuert weder Chartform noch Layout, Daten oder Locale.

## Theme-Tokens

`Theme` enthält genau zwölf Tokens. Jede Farbe ist ein `Color { r, g, b, a }` mit Kanälen in `0..=255` und Straight-Alpha (nicht vormultipliziert).

| Token | Typ | Bedeutung |
|---|---|---|
| `bg` | `Color` | Hintergrundfarbe der Zeichenfläche. |
| `grid` | `Color` | Farbe der Rasterlinien. |
| `axis_line` | `Color` | Farbe der Achsenlinie. |
| `axis_text` | `Color` | Textfarbe der Achsenbeschriftung. |
| `up` | `Color` | Farbe steigender und flacher Kerzen (in den Presets Rot). |
| `down` | `Color` | Farbe fallender Kerzen (in den Presets Grün). |
| `volume_up` | `Color` | Farbe steigender Volumenbalken. |
| `volume_down` | `Color` | Farbe fallender Volumenbalken. |
| `crosshair` | `Color` | Farbe des Fadenkreuzes. |
| `tooltip_bg` | `Color` | Hintergrundfarbe des Tooltips. |
| `tooltip_text` | `Color` | Textfarbe des Tooltips. |
| `series_palette` | `[Color; 8]` | Achtfarbige Palette für Indikatoren, Overlays und Marker. |

`Color` ist der Kern-Farbtyp, den Themes, Overlay-Stile und Marker-Stile gemeinsam nutzen. `Theme::with_overrides(&ThemeOverrides) -> Theme` liefert ein neues Theme mit angewendeter Überschreibungsebene und ändert das Basis-Theme nicht.

## Wechseln und überschreiben

| Ansichtsmethode | Verhalten |
|---|---|
| `theme()` | Liefert das aktuell wirksame Theme: das Basis-Theme mit angewendeter Überschreibungsebene. |
| `base_theme()` | Liefert das Basis-Theme ohne Überschreibungen. |
| `theme_overrides()` | Liefert die aktuelle partielle Überschreibungsebene. |
| `set_theme(theme, cx)` | Ersetzt das Basis-Theme und behält vorhandene Überschreibungen darüber angewendet. Es leert den Text-Cache, macht den Szenen-Cache ungültig und fordert ein Neuzeichnen an, ohne die Entität neu zu bauen. |
| `set_theme_overrides(overrides, cx)` | Ersetzt die partielle Überschreibungsebene. Liefert `false`, wenn der Wert gleich ist; sonst baut es das wirksame Theme neu, leert Caches und zeichnet neu. |
| `clear_theme_overrides(cx)` | Löscht jede Überschreibung und stellt das Basis-Theme wieder her; liefert `false`, wenn keine Überschreibung existiert. |
| `toggle_theme(cx)` | Wechselt zwischen den Presets: Dunkel geht zu Hell, jedes andere Basis-Theme geht zu Dunkel. Liefert, ob sich das Theme geändert hat. |
| `is_light_theme()` | Ob das Basis-Theme gleich `Theme::light()` ist; Überschreibungen beeinflussen diese Prüfung nicht. |

`ThemeOverrides` spiegelt die zwölf Theme-Tokens als `Option`-Felder, einschließlich `series_palette: Option<[Color; 8]>`. `ThemeOverrides::new()` erstellt eine leere Ebene, `is_empty()` meldet, ob jedes Feld `None` ist, und `apply_to(&Theme)` erzeugt ein neues Theme, in dem nicht gesetzte Tokens den Basiswert behalten. Die verketteten `with_*`-Builder setzen einzelne Felder; `series_palette` wird als komplettes Acht-Farben-Array ersetzt und nicht pro Index gepatcht.

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

Der GPUI-Adapter wandelt Kernfarben an einer Stelle in GPUI-Farben um: `rgba(color: Color)` liefert ein GPUI-`Rgba` (Kanäle 0.0..=1.0 ohne Vormultiplikation) und `hsla(color: Color)` liefert ein GPUI-`Hsla`, das für eingebrannte Text-Run-Farben verwendet wird.

## Locale und Schriften

- `Locale::{ZhCn, EnUs}` listet die beiden unterstützten UI-Sprachen. `Locale::ALL` liefert beide in stabiler Reihenfolge, und der Standard ist `ZhCn`.
- `locale()` liefert die aktuelle Sprache, und `set_locale(locale, cx)` wechselt sie. Eine echte Änderung übersetzt einen offenen Parameterdialog neu, leert den Text-Cache, macht die Szene ungültig und fordert ein Neuzeichnen an; ein gleicher Wert liefert `false`. `ChartConfig.locale` setzt die Anfangssprache.
- Locale betrifft nur Anzeigetext; Zahlenformate werden von `DisplayOptions` und Zeitformate von der chartweiten `ChartTimeZone` gesteuert (`DisplayOptions.show_timezone_suffix` steuert das Tooltip-Suffix), nicht von der Locale.
- `font_family: Option<SharedString>` setzt die Schriftfamilie in `ChartConfig`. `None` verwendet den GPUI-Standard `.SystemUIFont`. Für `font_family` gibt es keinen Setter zur Laufzeit.

## Theme-Farben versus Chart-Stil

`ChartStyle` wählt, wie die Hauptserie gezeichnet wird, und ist von Theme-Farben getrennt. `ChartConfig.chart_style` setzt die Ausgangsform, `chart_style()` liest sie und `set_chart_style(style, cx)` schaltet sie zur Laufzeit um; eine echte Änderung macht nur den Szenen-Cache ungültig und fordert ein Neuzeichnen an.

| Stil | Zeichnung |
|---|---|
| `ChartStyle::CandleSolid` | Gefüllte Kerzen mit vollständigen Dochten; der Standard und die historische Darstellung. |
| `ChartStyle::CandleStroke` | Alle Kerzen sind hohle Umrisse mit um den Körper gezeichneten Dochten. |
| `ChartStyle::CandleUpStroke` | Steigende Kerzen (`close > open`) sind hohl, der Rest ist gefüllt. |
| `ChartStyle::CandleDownStroke` | Fallende Kerzen (`close < open`) sind hohl, der Rest ist gefüllt. |
| `ChartStyle::Ohlc` | Vertikale Hoch-Tief-Balken mit Eröffnungs-Strich links und Schluss-Strich rechts, ohne Körperfüllung. |
| `ChartStyle::Area` | Schlusskurslinie mit halbtransparenter Füllung bis zur Unterkante der Zeichenfläche; isolierte Einzelpunkte zeichnen einen kleinen Punkt. |

Farben liefert das Theme: `up` und `down` färben Kerzen (`close >= open` gilt als steigend, einschließlich flacher Balken), und `Area` verwendet `series_palette[0]` für seine Linie. Der Chart-Stil betrifft nur die Hauptserie, nicht Indikatorausgaben, Achsen, den Volumenbereich oder die Daten.

## Grenzen

- Es existieren nur die zwölf `Theme`- / `ThemeOverrides`-Tokens; willkürliche zusätzliche Theme-Tokens gibt es nicht.
- Das Theme ist nicht global; es gehört zu jeder Ansicht und wird vom Host injiziert.
- Sowohl `OverlayStyle.color` als auch `MarkerStyle.color` verwenden `OverlayColor`: `Palette(index)` für die 8-farbige `series_palette` (`0..8`) oder `Custom(Color)` für beliebiges RGBA; `MarkerStyle` trägt außerdem `shape: MarkerShape`.
- `set_theme` und `toggle_theme` behalten die aktuelle Überschreibungsebene. Um vollständig zu einem Preset zurückzukehren, löschen Sie die Überschreibungen separat mit `clear_theme_overrides`.
- `is_light_theme()` vergleicht das Basis-Theme mit `Theme::light()`; eigene Basis-Themes werden von `toggle_theme` als dunkel behandelt.

## Verwandte Themen

- [Konfiguration & Layout](api-config.md) — `ChartConfig`-Felder einschließlich `chart_style`, `locale`, `theme_overrides` und `font_family`.
- [Zeichnen & Overlays](overlays.md) — Overlay-Stile mit Theme-Palette oder eigenen RGBA-Farben.
- [Ereignismarkierungen](markers.md) — Marker-Stile, die die Theme-Palette indizieren.
- [Achsen & Formatierung](axes-and-formatting.md) — Anzeigeformatierung, die von Theme-Farben getrennt ist.
