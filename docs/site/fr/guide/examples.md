---
title: Exemples et recettes
description: Index des exemples exécutables et recettes copiables pour le chargement des données, les Overlays, les indicateurs personnalisés, les événements, les thèmes et l’export SVG.
---

# Exemples et recettes

Cette page indexe les exemples exécutables du dépôt et rassemble des recettes courtes et copiables pour les tâches courantes côté hôte. Les exemples se trouvent sous `crates/klinegp-gpui/examples/` et se lancent généralement avec `cargo run --release -p klinegp-gpui --example <name>` (retirez `--release` pour le débogage en développement). Ils fonctionnent entièrement sur des données synthétiques déterministes ; aucun ne se connecte à un flux de marché ni n’implémente un terminal de trading.

## Index des exemples

| Exemple | Ce qu’il montre | Drapeaux fréquents et notes |
|---|---|---|
| `basic_candles` | Point d’entrée en fenêtre réelle avec 100 000 barres synthétiques d’une minute. | Prend en charge `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` (porte d’image en fenêtre réelle P8) et d’autres modes. |
| `loader_demo` | Chargement asynchrone d’historique via `DataLoader`, pagination automatique et nouvel essai après échec. | `--delay-ms`, `--run-secs`, `--auto-retry`. |
| `realtime_feed` | Poussées de ticks en temps réel à 100 tick/s sur des données synthétiques. | `--duration-secs`, `--ticks-per-sec`. |
| `p6_overlay_demo` | Dessin et édition d’Overlays. | `basic_candles --p6-demo --showcase` est la combinaison de démonstration. |
| `custom_indicator` | Plus petit indicateur personnalisé à la compilation (`HighLowChannelDef` / `CHANNEL`, fenêtre par défaut 20, plage 2–240). | `cargo run -p klinegp-gpui --example custom_indicator`. |
| `p0_spike` | Sonde GPUI précoce autonome pour 100 000 bougies synthétiques ; n’appelle pas l’API publique de la bibliothèque et n’est pas du code de production. | `--autodrive`, `--probes`. |
| `p7_bench` | Benchmark hors ligne de construction de scène en cœur pur (P7). | `--json`, `--write-baseline`, `--baseline`. |
| `p8_scale_bench` | Sonde de stress de scène sans interface sur 1M barres (non câblée dans les portes CI). | `--json`, `--write-baseline`, `--baseline` facultatif. |
| `p10_fullview_bench` | Benchmark de travail d’image sur 1M barres en vue complète (P10). | `--present-probe` nécessite la fonctionnalité `p17-present-probe`. |
| `p17b_workloads` | Charges de travail complémentaires en fenêtre réelle : zoom, temps réel et large. | `--workload` avec `zoom`, `realtime` ou `wide`. |
| `realtime_subscription` | Démo en fenêtre réelle de `DataLoader::subscribe` après `set_loader` + `load_latest`, des poussées `RealtimeUpdate::Bar`, des appels `stop_realtime` et des transitions `RealtimeStatusChanged` imprimées via `subscribe_chart_events`. | `--run-secs`, `--interval-ms` ; s’arrête seul après quelques secondes. |
| `showcase_0_3` | Tour des capacités hôtes 0.3 en fenêtre réelle : `Period` personnalisé (`PeriodSpec`/`PeriodUnit`), abonnement tick avec `restart_realtime`/`stop_realtime`, `SymbolMeta` via `set_symbol_meta`, `create_overlay`/`remove_overlay`, `create_indicator_pane` avec hauteur/maximisation/suppression de panneau, interrupteurs zoom/scroll, `push_bar` et comptage des événements `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked` et `PaneDividerDragged`. | S’arrête seul au bout d’environ cinq secondes et affiche les journaux `[showcase-0.3]`. Aucun accès réseau. |
| `custom_extensions_0_4` | Deux `KLineChartView` partageant un `IndicatorCatalog` : styles par sortie, tracé `Step`/`Band`, instantanés d’indicateurs, événements de raccourcis personnalisés, filtrage par lot des tracés et formatage des grands nombres. | `cargo run -p klinegp-gpui --example custom_extensions_0_4` ; utilise des données synthétiques intégrées ; cliquez sur un graphique pour le focaliser avant `b` / `Ctrl+C`. |

À noter que la porte de régression P8 exécute la charge de travail en fenêtre réelle `basic_candles --frame-bench` ; `p8_scale_bench` est une sonde de stress de scène sans interface sur 1M barres distincte, non câblée dans les portes CI.

## Recettes

Les extraits ci-dessous sont des esquisses côté hôte : `view` est une `KLineChartView` créée avec un `ChartConfig` dans une entité GPUI, `cx` est son contexte, et `loaded_series` / `tick` sont des variables illustratives. Les signatures correspondent au code source du crate ; la sémantique complète des données est dans [Intégration des données](data-integration.md).

### 1. Démarrage sur série vide, injection de données et ticks

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` crée une série vide, `set_data` remplace par la série chargée, et `tick` est une valeur `Tick`. `push_tick` renvoie `Result<TickOutcome, SeriesError>` ; les mises à jour valides ne marquent la vue que comme sale (dirty), donc l’hôte appelle `cx.notify()` après avoir appliqué le tick.

### 2. Enregistrement et restauration des Overlays

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` et `deserialize_overlays` proviennent de la façade `overlay_store` (réexportée par le crate `klinegp`) et enveloppent la liste dans un document versionné avec `OVERLAY_FORMAT_VERSION = 2`. `serialize_overlays` écrit en v2 ; `deserialize_overlays` accepte les versions `1` et `2` (`1..=2`) et convertit les données v1 en v2 à la sauvegarde suivante. `replace_overlays` valide toute la liste avant de la remplacer, de sorte qu’une enveloppe ou un Overlay invalide laisse l’état courant du graphique intact.

### 3. Enregistrement et création d’un indicateur personnalisé

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` stocke la définition dans le registre de cette vue et rejette les identifiants en double ou les métadonnées invalides ; `create_registered_indicator` construit une instance sur le panneau donné et renvoie son `IndicatorId`. L’implémentation de `HighLowChannelDef` est présentée dans [Indicateurs personnalisés](custom-indicators.md) et dans `examples/custom_indicator.rs`.

### 4. Abonnement aux événements du graphique

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` ajoute un rappel et renvoie un `ChartEventSubscriptionId` que `unsubscribe_chart_events` accepte en retour. Les rappels s’exécutent de manière synchrone et ne doivent pas modifier la vue ; voir [Événements](events.md) pour toutes les variantes d’événement et leur ordre.

### 5. Surcharges de thème et formateurs

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` ne porte que les jetons que vous voulez changer ; `..ThemeOverrides::new()` laisse tous les autres jetons au thème de base. `set_theme_overrides` renvoie `false` quand la valeur est égale. `set_tick_formatters` et `set_tooltip_formatter` acceptent `AxisTickFormatters` et `TooltipFormatter` ; voir [Axes et formatage](axes-and-formatting.md) et [Thèmes et apparence](theming.md).

### 6. Export SVG, bascule de style et de thème

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` transforme la scène peinte le plus récemment en une chaîne SVG autonome et renvoie `SvgExportError::NotRendered` avant le premier rendu. `set_chart_style` bascule la forme du graphique principal et `toggle_theme` bascule entre les thèmes de base sombre et clair ; aucun des deux ne reconstruit l’entité ni ne jette les données.

## Limites

- Les exemples n’utilisent que des données synthétiques déterministes ; ce ne sont ni un flux de marché en temps réel ni un terminal de trading.
- Les exemples de benchmark servent aux portes de régression locales au dépôt, pas à des comparaisons entre bibliothèques.
- Seuls les exemples en fenêtre réelle et les portes P8/P10 nécessitent une session de bureau disponible (et des références de machine fixe) ; `p7_bench` et `p8_scale_bench` sont sans interface et n’ont pas besoin de session de bureau.

## Voir aussi

- [Premiers pas](getting-started.md) — installer le crate et ouvrir une première fenêtre.
- [Intégration des données](data-integration.md) — sémantique complète de `Series`, `DataLoader` et `Tick`.
- [Indicateurs personnalisés](custom-indicators.md) — la définition complète de `HighLowChannelDef`.
- [Dessin et Overlays](overlays.md) — création, édition et persistance des Overlays.
- [Thèmes et apparence](theming.md) — jetons de thème et surcharges.
- [Événements](events.md) — abonnement et variantes d’événements.
- [Référence de l’API View](api-view.md) — liste des méthodes et types de retour.
