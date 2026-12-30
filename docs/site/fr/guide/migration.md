---
title: Versions et compatibilité
description: Politique de versions et guide de mise à niveau de l’hôte couvrant les changements de 0.4.0, 0.3.0 et 0.2.0, les notes de compatibilité et les étapes de migration.
---

# Versions et compatibilité

KLineGP suit le versionnage sémantique. La version actuelle est `0.5.0` ; la première version publique était `0.1.0` (2026-12-22). Comme la version reste inférieure à 1.0, une version mineure peut inclure des changements d’API cassants. Cette page explique la politique de versions et les changements de code source introduits par les versions mineures récentes.

Les pins d’installation de la version actuelle se trouvent dans [Premiers pas](getting-started.md) et restent alignés avec le manifeste Cargo de l’espace de travail. Les sections ci-dessous sont conservées comme notes de version permanentes pour que les hôtes puissent mettre à niveau depuis la version mineure précédente ou des versions plus anciennes.

## Politique de versions

- Les versions suivent `SemVer`. Avant `1.0.0`, les versions mineures peuvent inclure des changements d’API cassants, et les versions correctives sont réservées aux corrections.
- La version actuelle est `0.5.0` ; la première version publique est `0.1.0` (publiée le 2026-12-22).
- La version `0.2.0` (2026-12-25) a ajouté la couche de marqueurs d’événements en lecture seule ; ses changements sont documentés ci-dessous pour les hôtes qui mettent à niveau depuis des versions antérieures.
- L’historique des versions et les notes par version se trouvent dans le [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) du dépôt.
- Les signatures d’API de la version publiée sont publiées sur [docs.rs/klinegp](https://docs.rs/klinegp) et [docs.rs/klinegp-core](https://docs.rs/klinegp-core).
- Les versions de crates suivent SemVer indépendamment de la version du format JSON `overlay_store` ; une version de format inchangée signifie que les Overlays stockés ne nécessitent aucune migration.
- GPUI est épinglé exactement ; lors de la mise à niveau de KLineGP, utilisez le pin GPUI correspondant indiqué dans Premiers pas plutôt que de mélanger des versions de GPUI.

Chaque section de version ci-dessous est un enregistrement permanent regroupé par la version qui a introduit un changement. Les notes de mise à niveau publiées ne sont pas réécrites lorsque de nouvelles versions sortent.

Lorsque vous sautez une ou plusieurs versions mineures lors d’une mise à niveau, lisez chaque section intermédiaire dans l’ordre afin de ne manquer aucune étape de migration de dépendance, d’enum ou de structure.

## Changements incompatibles et ajouts de la version 0.4.0

La version 0.4.0 est sortie le 2026-12-29 ; la mise à niveau de `0.3.0` vers `0.4.0` apporte ces changements de code source et de sérialisation :

1. **Champ de couleur d’`OverlayStyle` :** `color_index: u8` est remplacé par `color: OverlayColor` (`OverlayColor::Palette(i)` pour `0..8` ou `OverlayColor::Custom(color)` pour tout RVBA ; l’ancien `color_index: 0` devient `OverlayColor::Palette(0)`). L’ancien `color_index` JSON se désérialise encore vers `Palette`.
2. **`OverlayLineStyle` :** devient `#[non_exhaustive]` et ajoute `Dotted`, donc tout `match` externe exige une branche `_`. Le JSON écrit en snake_case `"solid"`/`"dashed"` (et `"dotted"`) au lieu de `"Solid"`/`"Dashed"` ; la lecture accepte les deux formes grâce aux alias.
3. **Version d’`overlay_store` :** `OVERLAY_FORMAT_VERSION` et le `"version"` écrit passent à `2` (les styles écrivent `"color"` et `line_style` en snake_case). `deserialize_overlays` lit toujours `1` et `2` (`1..=2`), et la prochaine sauvegarde par `serialize_overlays` convertit v1 en v2.
4. **Variantes d’`OutputDraw` :** cet énum déjà `#[non_exhaustive]` gagne `Step` et `Band { other: OutputId }` ; les branches `_` existantes continuent de fonctionner.
5. **`ChartEvent::CustomHotkey` :** ajouté après `PaneDividerDragged` sur `ChartEvent`, déjà `#[non_exhaustive]` (13 variantes au total). Gardez les branches `_` hors du crate. Comme indiqué dans [Événements](events.md), `CustomHotkey` est diffusé séparément et n’entre pas dans le lot de snapshots des 12 événements d’état.
6. **Structure de disposition du panneau :** `OverlayStyleEditorLayout` ajoute `hex_input_rect` (littéraux/déstructurations complets : ajouter le champ ou `..`) et la hauteur fixe passe de `132` à `166` (zone minimale `332×148`→`332×182`). `controls` passe de 17 à 18 éléments avec indices décalés : styles `8..11`, largeurs `11..14`, fond/étiquettes/réinitialisation/fermeture `14..18`. Préférez `layout.control(...)` aux indices fixes.
7. **Enum des actions du panneau :** `OverlayStyleEditorAction` n'est pas `#[non_exhaustive]` et ajoute `SetCustomColor(Color)` ; les `match` exhaustifs externes doivent ajouter un bras ou `_`. `SetLineWidth` accepte désormais toute valeur finie `0.5..=8.0` (préréglages toujours `1.5`/`3.0`/`6.0`).

```rust
use klinegp_core::{Color, OverlayColor, OverlayLineStyle, OverlayStyle};

let style = OverlayStyle {
    color: OverlayColor::Palette(3), // or OverlayColor::Custom(Color { r: 51, g: 102, b: 204, a: 255 })
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
let name = match style.line_style {
    OverlayLineStyle::Solid => "solid",
    OverlayLineStyle::Dashed => "dashed",
    OverlayLineStyle::Dotted => "dotted",
    _ => "other", // required outside crate: OverlayLineStyle is now #[non_exhaustive]
};
let _ = name;
```

Nouveautés de `0.4.0` (voir [Indicateurs personnalisés](custom-indicators.md), [Dessin et Overlays](overlays.md), [Interaction](interaction.md) et [Axes et formatage](axes-and-formatting.md)) :
- Indicateurs personnalisés : `IndicatorCatalog` partagé en lecture seule, sorties `Step`/`Band`, surcharges `IndicatorOutputStyle` par sortie et capture `IndicatorSnapshot` via `view.indicator_snapshots()` (capture seulement ; restauration groupée et persistance `workspace_store` reportées à la 0.5).
- Overlays et raccourcis : RVBA `OverlayColor::Custom`, lignes `Dotted`, saisie hex (`parse_hex_color`, `set_selected_overlay_hex_color`), requêtes et suppressions par lot (`OverlayFilter`, `overlay_ids`, `remove_overlays`, `remove_overlays_matching`), raccourcis personnalisés (`CustomHotkeyBinding`, `with_custom_binding` émettant `ChartEvent::CustomHotkey`) et `format_big_number` avec `BigNumberStyle`.

## Changements cassants et ajouts de la version 0.3.0

0.3.0 a été publiée le 2026-12-28 ; la mise à niveau depuis 0.2.0 apporte les changements de code source suivants.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` et `Period` sont désormais `#[non_exhaustive]`. Les correspondances exhaustives dans le code aval doivent ajouter une branche générique (`_`).
- `Period` ajoute `Second1`, `Second5`, `Second15`, `Second30`, `Year1` et `Custom(PeriodSpec)`, avec les nouveaux types publics `PeriodSpec { unit: PeriodUnit, span: u32 }` et `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Les valeurs JSON de période existantes telles que `"Min1"` restent lisibles ; les périodes personnalisées utilisent la forme externe étiquetée `{"Custom":{"unit":"Minute","span":2}}`. Comme `Custom(PeriodSpec)` porte des données, `Period` n’est plus une enum sans champs : les conversions entières telles que `period as u8` ne compilent plus. Remplacez-les par un `match` explicite (comme la correspondance `tag` ci-dessous), `label()` ou serde.
- `DisplayOptions` gagne `volume_precision: Option<u8>` entre `price_precision` et `group_thousands`. Tout littéral de structure complet doit ajouter le champ ou utiliser `..Default::default()`. Il en va de même pour les motifs de déstructuration exhaustifs : ajoutez le champ ou utilisez `..`.
- `SymbolMeta` est exporté depuis le crate core et la façade, et la vue ajoute `set_symbol_meta(meta, cx)` et `symbol_meta()`. `set_symbol_meta` limite les deux champs de précision à `0..=12` ; une valeur normalisée identique renvoie `false` sans invalider le cache de scène, incrémenter `ui_revision` ni notifier. Une modification invalide le cache, incrémente `ui_revision` et notifie. `set_data` et un `switch_symbol` réussi effacent les métadonnées, `switch_period` les conserve, et un changement de symbole échoué faute de chargeur les laisse inchangées. `SymbolMeta::display_name` n’affecte que le résumé d’accessibilité. `DisplayOptions::with_symbol_meta` est le seul point de fusion : la précision du symbole prime et les options globales servent de repli.
- `ChartConfig` gagne deux champs `bool` à la fin : `zoom_enabled` et `scroll_enabled`, tous deux par défaut à `true`. Les littéraux de structure complets doivent ajouter ces deux champs ou utiliser `..Default::default()` (ou une autre base telle que `ChartConfig::single_pane()`) ; les motifs de déstructuration exhaustifs doivent les ajouter ou utiliser `..`. Les deux peuvent être basculés à l’exécution via les getters et setters de la vue sans redessin. `PaneInsert` et les nouvelles méthodes de panneau, d’Overlay et de fenêtre d’affichage sont des API additives ; la version JSON d’`overlay_store` est inchangée.
- `ChartEvent` (déjà `#[non_exhaustive]`) ajoute quatre variantes après `RealtimeStatusChanged` : `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` et `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, avec le nouveau type public `ViewportActionKind { Zoom, Scroll }`. Les matchs existants avec une branche générique compilent toujours, et les sept types d’événements existants ainsi que `RealtimeStatusChanged` conservent leur sémantique et leur ordre relatif. `set_pane_height_ratio` émet désormais `PanesChanged` en cas de succès. Les appels programmatiques `zoom_at_*` et `scroll_*` (y compris `scroll_to_real_time`) émettent désormais `ViewportAction` après `VisibleRangeChanged` quand le viewport change réellement ; `set_viewport` n’émet toujours que `VisibleRangeChanged`. Aucun changement de Cargo, de version ni d’`overlay_store`.

Exemple de migration :

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## Changements cassants de 0.2.0

La version `0.2.0` ajoute la couche de marqueurs d’événements en lecture seule, ce qui introduit deux changements cassants au niveau source pour le code en aval qui filtre de manière exhaustive :

- `ChartEvent` gagne deux nouvelles variantes, `MarkersChanged` et `MarkerInteractionChanged`. Un `match` exhaustif en aval sur `ChartEvent` doit ajouter des branches pour les deux variantes ou une branche générique.
- `Layer` gagne une nouvelle variante `Marker`. Un `match` exhaustif en aval sur `Layer` doit ajouter une branche `Layer::Marker`. Les bulles de marqueur sont dessinées sur `Layer::Marker`, tandis que les lignes de rappel restent sur `Layer::Overlay` et les cartes de détail sur `Layer::Tooltip`.
- L’ordre de diffusion des événements est étendu, pas réordonné : les cinq types d’événements d’origine conservent leur ordre relatif, et les deux événements de marqueurs sont ajoutés après `OverlayToolChanged`, d’abord `MarkersChanged` puis `MarkerInteractionChanged`. L’instantané d’événements ne stocke que la révision des marqueurs et les ids d’interaction de marqueur.

## Ajouts de 0.2.0

- Types et assistants de marqueurs en lecture seule exportés à la fois par `klinegp-core` et par la façade `klinegp` : `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` et `Point`), `MarkerSide` (`Above` et `Below`), `MarkerStyle` (index de palette de thème 0..8), `MarkerDetail` et `MarkerError`, plus `validate_markers` et les assistants de disposition et de test de collision pour bulles, cartes et images.
- Nouvelles API de marqueurs de la vue :

| Méthode de la vue | Comportement |
|---|---|
| `markers` | Renvoie les marqueurs courants dans l’ordre de l’hôte ; vide tant que l’hôte n’a pas soumis de liste. |
| `replace_markers` | Valide et remplace de manière transactionnelle la liste complète de marqueurs ; une liste identique ne fait rien. |
| `clear_markers` | Efface les marqueurs ainsi que l’état de survol et de détail épinglé. |
| `hovered_marker` | Id de marqueur affichant actuellement un résumé au survol, s’il existe. |
| `active_marker` | Id de marqueur dont la carte de détail est épinglée, s’il existe. |
| `dismiss_marker_detail` | Ferme uniquement la carte de détail épinglée sans changer la liste de marqueurs. |

- L’atelier à graphique unique de `preview-web` affiche des marqueurs d’exemple synthétiques appartenant à l’hôte, étiquetés « Example markers · not strategy signals » / « 示例标记，非策略信号 ». La vue matricielle et l’aperçu de bureau sont inchangés.
- `0.2.0` ajoute aussi des éléments publics pour l’axe des prix à viewport étroit, dont `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` et des assistants de construction de scène avec le suffixe `_with_style`. La liste complète se trouve dans le CHANGELOG et sur docs.rs.

## Étapes de mise à niveau

1. Mettez à jour les versions des dépendances. Utilisez `klinegp = "0.5.0"` et fixez `gpui = "=0.3.0"` ; un hôte qui n’a besoin que du noyau de calcul peut dépendre uniquement de `klinegp-core = "0.5.0"`.
2. Ajoutez des branches génériques (`_`) aux correspondances exhaustives en aval sur les enums `#[non_exhaustive]` : `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` et `Period`.
3. Remplacez les conversions entières sur `Period` telles que `period as u8` par un `match` explicite, `label()` ou serde. Les périodes personnalisées utilisent `PeriodSpec` (`unit: PeriodUnit, span`) et la forme JSON étiquetée externe `{"Custom": ...}`, tandis que les valeurs existantes comme `"Min1"` restent lisibles.
4. Mettez à jour les littéraux de structure complets et la déstructuration exhaustive : ajoutez `volume_precision` sur `DisplayOptions` et `zoom_enabled` ainsi que `scroll_enabled` sur `ChartConfig`, ou utilisez `..Default::default()` (ou une base comme `ChartConfig::single_pane()`) et `..` dans les motifs. Le nouveau `SymbolMeta` et les nouvelles méthodes de la vue sont facultatifs.
5. Si vous mettez à niveau depuis une version antérieure à `0.2.0` (comme `0.1.0`), appliquez également la section `0.2.0` ci-dessus : gérez `Layer::Marker` dans les correspondances explicites sur `Layer` et couvrez `MarkersChanged` et `MarkerInteractionChanged` sur `ChartEvent` (branches explicites ou branche générique). Voir [Marqueurs d’événements](markers.md) pour `replace_markers` et le modèle de marqueurs en lecture seule.
6. Les hôtes qui n’appellent pas les nouvelles API n’ont besoin d’aucun changement de comportement ; le JSON `overlay_store` v1 reste lisible et est converti en v2 lors de la prochaine sauvegarde. Consultez le CHANGELOG et docs.rs pour la liste complète des ajouts, y compris les nouvelles variantes de `ChartEvent` et les API de panneaux, d’Overlays et de fenêtre d’affichage.

Pour gérer explicitement les événements de marqueurs de 0.2.0 tout en tolérant des variantes supplémentaires de `ChartEvent`, conservez une branche générique comme celle-ci :

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilité et plateforme

- Chaîne d’outils : Rust 1.100.0 avec edition 2024. GPUI est fixé à `gpui = "=0.3.0"`.
- Vérification de l’environnement de publication : les contrôles de publication et la publication s’exécutent sur Linux x86_64 (`ubuntu-latest`) ; la CI exécute les builds de l’espace de travail ainsi que les tests headless de `klinegp-core` et de GPUI sur Linux x86_64 et Windows x86_64 ; la vérification des fenêtres réelles et les références de budgets de performance restent limitées à `macOS arm64`.
- Licence : Apache-2.0.
- Persistance : le JSON `overlay_store` v1 reste lisible et est converti en v2 lors de la prochaine sauvegarde ; la version 0.4 écrit le format `2`.

## Avant 0.1.0

Il n’existait aucune API publique antérieure, il n’y a donc aucun engagement de migration pour les versions antérieures à `0.1.0`.

## Voir aussi

- [Premiers pas](getting-started.md) — installer la version actuelle et s’aligner sur la chaîne d’outils fixée.
- [Fonctionnalités](capabilities.md) — la surface complète des fonctionnalités et les limites connues.
- [Marqueurs d’événements](markers.md) — modèle de données, validation, interaction et limites des marqueurs.
- [Événements](events.md) — charges utiles de `ChartEvent`, ordre de diffusion et abonnements.
