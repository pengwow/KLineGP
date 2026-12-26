---
title: Leistung
description: Was die Performance-Gates P7, P8 und P10 messen, wie die 15%-P95-Regressionsregel funktioniert und welche festen Arbeitslasten dahinterstehen.
---

# Leistung

Die Performance-Gates von KLineGP sind Regressionsprüfungen für das Chart selbst. Sie führen feste synthetische Arbeitslasten aus und vergleichen einen aktuellen P95-Wert mit einer auf derselben Maschine erfassten Baseline. Sie sind keine bibliotheksübergreifenden Vergleiche, keine FPS-Versprechen und keine SLA für Mobilgeräte oder mehrere Plattformen.

## Was die Gates messen

- **P7 — Offline-P95 für den Szenenaufbau im reinen Kern.** Die Headless-Metrik `scene_build_us` erfasst nur den Szenenaufbau im reinen Kern: Layout, Indikatorsynchronisierung und -berechnung, Autoskalierung, Skalenstriche, Bereiche, Kerzen, Indikatoren, Achsen, Legende, Overlays und `SceneBuilder::finish()`. Sie läuft ohne GPUI-Fenster und schließt GPUI-Paint und -Encode, Present, Vsync sowie das Fenster-Frame-Intervall aus. Die feste Arbeitslast besteht aus 100,000 synthetischen Ein-Minuten-Balken in einem logischen Viewport von 1280×720, mit vier Bereichen, fünf Indikatorbindungen, sieben Overlays, 30 Warm-up-Frames und 600 erfassten Frames.
- **P8 — Frame-Work-P95 im Echtfenster für die 100k-Arbeitslast.** `frame_work_us` umfasst den Szenenaufbau plus GPUI-Paint-Encode, aber nicht Present, Vsync oder das GPU-Frame-Intervall. Die feste Arbeitslast besteht aus 100,000 synthetischen Ein-Minuten-Balken in einem echten Fenster von 1280×720, mit den standardmäßigen vier Bereichen, fünf Indikatorbindungen, sieben Overlays und einem 420-Frame-Pan-Sweep, angetrieben durch das Echtfenster-Beispiel `basic_candles --frame-bench`.
- **P10 — Frame-Work-P95 im Echtfenster für die 1M-Vollansichts-Arbeitslast.** Dieses Gate verwendet dieselbe Metrik `frame_work_us` mit 1,000,000 synthetischen Ein-Minuten-Balken bei `bar_width = 0.001` (vollständig herausgezoomt, alle Balken sichtbar), mit vier Bereichen, fünf Indikatoren, sieben Overlays und einem 420-Frame-Sweep, angetrieben durch `p10_fullview_bench`. Die feste Vollansichts-Arbeitslast deckt den Pfad Column LOD ab; die vollständigen Notizen beschreiben diese Arbeitslast sowie die nachfolgenden LOD-, Blockzusammenfassungs- und Caching-Untersuchungen.

P9, P11 und spätere Untersuchungen sowie die anderen Probes (darunter die 1M-Headless-, Zoom-, Echtzeit- und Arbeitslasten mit abweichenden Fenstergrößen) werden hier nicht als neue Ergebnisse wiederholt. Lesen Sie sie in den [vollständigen Benchmark-Notizen](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Baselines und die 15%-Regel

Baselines sind maschinenspezifisch und werden auf der festen Baseline-Maschine mit macOS arm64 (Apple M4) erzeugt. Eine Änderung an CPU, Betriebssystem, Toolchain oder einer wichtigen Abhängigkeit erfordert neue Baselines auf dieser Maschine. P8 und P10 benötigen zusätzlich eine echte, angemeldete und entsperrte GUI-Sitzung. Zahlen von gehosteten Runnern sind mit lokalen Baseline-Läufen nicht direkt vergleichbar.

Ein Gate blockiert, wenn der aktuelle P95 über dem mit `(1 + 0.15)` multiplizierten Baseline-P95 liegt: also um mehr als 15% über der Baseline. Die Gates lockern ihre Schwellenwerte nicht automatisch. Die Skripte melden eine Maschinenabweichung oder eine ungültige Baseline separat, statt das Ergebnis stillschweigend umzudeuten.

`frame_work_us` schließt GPU-Present und Vsync aus und belegt daher keine Ende-zu-Ende-Bildrate. Ergebnisse gelten nur für die feste Umgebung und die feste Arbeitslast, unter der sie erfasst wurden, nicht für andere Hardware, andere Arbeitslasten oder Mobil- und Multiplattform-Ziele.

## Gates ausführen

Die Baseline-JSON-Dateien sind lokal und werden von Git unter `docs/benchmarks/` ignoriert. Erzeugen Sie sie zuerst auf der Zielmaschine, aktualisieren Sie sie nach einer Änderung an Maschine oder Betriebssystem und führen Sie dann die Gates aus:

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

Die Gate-Skripte sind [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh), [frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh) und [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh). P7 verwendet [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs), P8 verwendet [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) und P10 verwendet [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs). Vollständige Arbeitslastdefinitionen, Messdetails und die späteren Probes finden Sie in den [Benchmark-Notizen](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).
