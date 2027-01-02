---
title: Versions et compatibilité
description: Politique de versions et guide de mise à niveau de l’hôte couvrant les changements de 0.9.0, 0.8.0, 0.7.0, 0.4.0, 0.3.0 et 0.2.0, les notes de compatibilité et les étapes de migration.
---

# Versions et compatibilité

KLineGP suit le versionnage sémantique. La version actuelle est `0.9.0` ; la première version publique était `0.1.0` (2026-12-22). Comme la version reste inférieure à 1.0, une version mineure peut inclure des changements d’API cassants. Cette page explique la politique de versions et les changements de code source introduits par les versions mineures récentes.

Les pins d’installation de la version actuelle se trouvent dans [Premiers pas](getting-started.md) et restent alignés avec le manifeste Cargo de l’espace de travail. Les sections ci-dessous sont conservées comme notes de version permanentes pour que les hôtes puissent mettre à niveau depuis la version mineure précédente ou des versions plus anciennes.

## Politique de versions

- Les versions suivent `SemVer`. Avant `1.0.0`, les versions mineures peuvent inclure des changements d’API cassants, et les versions correctives sont réservées aux corrections.
- La version actuelle est `0.9.0` ; la première version publique est `0.1.0` (publiée le 2026-12-22).
- La version `0.2.0` (2026-12-25) a ajouté la couche de marqueurs d’événements en lecture seule ; ses changements sont documentés ci-dessous pour les hôtes qui mettent à niveau depuis des versions antérieures.
- L’historique des versions et les notes par version se trouvent dans le [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) du dépôt.
- Les signatures d’API de la version publiée sont publiées sur [docs.rs/klinegp](https://docs.rs/klinegp) et [docs.rs/klinegp-core](https://docs.rs/klinegp-core).
- Les versions de crates suivent SemVer indépendamment de la version du format JSON `overlay_store` ; une version de format inchangée signifie que les Overlays stockés ne nécessitent aucune migration.
- GPUI est épinglé exactement ; lors de la mise à niveau de KLineGP, utilisez le pin GPUI correspondant indiqué dans Premiers pas plutôt que de mélanger des versions de GPUI.

Chaque section de version ci-dessous est un enregistrement permanent regroupé par la version qui a introduit un changement. Les notes de mise à niveau publiées ne sont pas réécrites lorsque de nouvelles versions sortent.

Lorsque vous sautez une ou plusieurs versions mineures lors d’une mise à niveau, lisez chaque section intermédiaire dans l’ordre afin de ne manquer aucune étape de migration de dépendance, d’enum ou de structure.

## Ajouts de la version 0.10.0

La version 0.10.0 ajoute le crate facultatif `klinegp-agg` pour l’agrégation des ticks de transaction en barres OHLCV multi-périodes. C’est un crate indépendant publié aux côtés des crates existants ; ceux-ci conservent leurs API et leur comportement publics, la mise à niveau depuis `0.9.0` ne nécessite donc aucune modification du code source. Pour agréger des ticks, ajoutez `klinegp-agg = "0.9.0"` et lisez [Agrégation des ticks](aggregation.md) ; les pins d’installation de la version actuelle se trouvent dans [Premiers pas](getting-started.md). La version de l’espace de travail passe de `0.9.0` à `0.10.0` via le flux de publication plutôt que par des modifications manuelles.

## Changements incompatibles et ajouts de la version 0.9.0

La version 0.9.0 est la version « heure de marché » : les fuseaux horaires passent de `DisplayOptions` à une `ChartTimeZone` au niveau du graphique, résolue pour chaque horodatage, avec prise en charge facultative d’IANA/DST. En tant que version mineure antérieure à 1.0, elle contient des changements au niveau du code source et du format filaire ; la mise à niveau depuis `0.8.0` exige les mises à jour suivantes :

1. **`DisplayOptions` ne porte plus de fuseau horaire :** le champ `timezone: TimeZoneOffset` et la méthode `format_tooltip_time(ts_ms)` sont supprimés. `DisplayOptions` reste `Copy` ; `show_timezone_suffix` est conservé. Mettez à jour les littéraux de structure complets et définissez plutôt le fuseau au niveau du graphique (`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` ou `ChartSceneInput.time_zone`). Formatez les heures d’infobulle avec `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`.
2. **Nouveau contrat de fuseau horaire :** `ChartTimeZone` (`Fixed(TimeZoneOffset)` ou `Resolver(Arc<dyn TimeZoneResolver>)` ; `Clone` mais pas `Copy` ; par défaut `Fixed(UTC)` ; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier` ; `iana` conditionné par une feature) et `TimeZoneResolver` (`offset_at`, `label_at` et `identifier` par défaut) sont exportés depuis `klinegp-core` et la façade `klinegp`. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone` et `time_ticks` conservent leur signature et leur sortie pour un décalage fixe. Les graduations d’axe, les bulles du réticule, les heures d’infobulle, les suffixes et `TimeLabelContext.timezone` sont résolus par horodatage ; `TimeLabelContext.timezone` désigne désormais le décalage résolu pour cette graduation.
3. **`time_ticks_with_options` est supprimée :** utilisez `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`. Le paramètre `options` reste pour la compatibilité des appels ; le fuseau horaire provient uniquement de `ChartTimeZone`.
4. **Entrées de scène et constructeurs :** `ChartSceneInput` gagne le champ emprunté obligatoire `time_zone: &ChartTimeZone`. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style` et `build_crosshair_with_options_and_tooltip_formatter` gagnent un paramètre `time_zone: &ChartTimeZone` juste après `options`. Les variantes simplifiées gardent leur signature et formatent en UTC fixe. Mettez à jour les littéraux de structure externes et les appelants.
5. **API hôtes GPUI et TUI :** `ChartConfig` gagne `time_zone: ChartTimeZone` (par défaut `Fixed(UTC)` ; `ChartConfig` reste `Clone`). `KLineChartView::time_zone()` et `set_time_zone(zone, cx) -> bool` ; un changement invalide le cache de scène, incrémente `ui_revision` et notifie, tandis qu’une valeur égale renvoie `false` (les décalages fixes sont comparés par valeur, les résolveurs par `Arc::ptr_eq`). `set_display_options` ne touche plus aux fuseaux horaires. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool` font de même et reconstruisent la scène à l’image suivante. Aucun des deux moteurs n’ajoute de sélecteur de fuseau interactif.
6. **Feature `iana-timezone` facultative :** désactivée par défaut sur `klinegp-core`, `klinegp-gpui`, `klinegp-tui` et `klinegp` ; elle ajoute `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` et relaie la feature aux autres crates, portée par `jiff 0.2.46` avec tzdb intégrée. Les builds par défaut gardent le même ensemble de dépendances. `klinegp` relaie la feature à core et gpui pour permettre la lecture/écriture IANA de l’espace de travail.
7. **Format d’espace de travail v2 :** `WORKSPACE_FORMAT_VERSION` vaut `2` ; `WorkspaceEnvelope` gagne `time_zone: WorkspaceTimeZone` et `display` perd `timezone_minutes` (en conservant `show_timezone_suffix`). `capture_workspace(&view)` renvoie désormais `Result<WorkspaceEnvelope, WorkspaceError>` ; les résolveurs personnalisés renvoient `WorkspaceError::UnsupportedTimeZone`. Le format filaire v2 utilise `"time_zone":{"kind":"fixed","offset_minutes":480}` ou `{"kind":"iana","identifier":"Asia/Shanghai"}`. Les documents v1 restent lisibles (`display.timezone_minutes` est mappé vers un fuseau fixe, `show_timezone_suffix` est conservé) et sont réécrits en v2. Lire ou appliquer un espace de travail IANA nécessite la feature `iana-timezone` ; un identifiant vide ou inconnu, un décalage invalide et un `kind` inconnu échouent explicitement, et `apply_workspace` laisse la vue inchangée en cas d’échec. `WorkspaceError` gagne `UnsupportedTimeZone { reason }` ; les décalages invalides utilisent `InvalidDisplay` avec le champ `timezone_minutes` (v1) ou `time_zone.offset_minutes` (v2).
8. **Inchangé :** `ChartEvent` compte toujours 16 variantes, les formats `overlay_store` et `marker_store` sont inchangés, `TimeZoneOffset` et la sortie du formatage à décalage fixe restent identiques, et aucune interface ni option CLI de fuseau horaire n’est ajoutée. `Bar.ts` reste en millisecondes UTC ; les fuseaux ne changent que le texte affiché et `TimeLabelContext.timezone`.

Exemples de migration :

```rust
use klinegp_core::{ChartTimeZone, DisplayOptions, TimeZoneOffset, time_ticks_with_zone};

// 0.8: the fixed offset lived in DisplayOptions.
let old_display = DisplayOptions {
    timezone: TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC),
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let old_tooltip = old_display.format_tooltip_time(bar.ts);

// 0.9: the zone is chart-level; DisplayOptions stays Copy without a zone.
let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC));
let display = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let ticks = time_ticks_with_zone(&series, &viewport, plot, 80.0, &display, &zone);
let tooltip = zone.format_tooltip_time(bar.ts, display.show_timezone_suffix);

// GPUI: set ChartConfig.time_zone at construction or call view.set_time_zone(zone, cx).
// TUI: app.set_time_zone(zone); workspace: capture_workspace(&view)? now returns a Result.
```

## Changements incompatibles et ajouts de la version 0.8.0

0.8.0 est la version des marqueurs d’événements multipanneaux et du chaînage de graphiques. En tant que version mineure pré-1.0, elle contient des changements au niveau du code source ; la mise à niveau depuis `0.7.1` exige ces mises à jour :

1. **`ChartMarker` gagne un panneau :** `ChartMarker` possède désormais `pub pane: PaneId` après `id`. `ChartMarker::new` définit `PaneId(0)` (le panneau de prix principal) et `with_pane(pane)` le modifie. Ajoutez `pane: PaneId(0)` aux littéraux de structure complets (ou construisez avec `ChartMarker::new(...).with_pane(...)`), et incluez le champ dans la déstructuration exhaustive ou utilisez `..`. `pane` n’est pas validé par `MarkerError` ; la disposition ignore les panneaux qui ne sont pas dans la disposition effective.
2. **`MarkerStyle` change ses champs :** `{ color: OverlayColor, shape: MarkerShape }` remplace `{ color_index: u8 }`. `MarkerStyle::default()` est `OverlayColor::Palette(0)` plus `MarkerShape::Bubble`, donc l’ancien `MarkerStyle { color_index: n }` devient `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` (ou `MarkerStyle::default()` là où la palette 0 et Bubble sont voulues). Les indices de palette hors plage renvoient toujours `MarkerError::InvalidColorIndex { color_index }`, et `OverlayColor::Custom(Color)` est désormais accepté. `MarkerShape::{Bubble, Dot, Flag}` se sérialise en snake_case `bubble`/`dot`/`flag`.
3. **Les structures de disposition changent :** `MarkerBubbleLayout` remplace `color_index` par `color: OverlayColor` et ajoute `pane: PaneId` et `shape: MarkerShape` ; `MarkerCardLayout.color_index` devient `color: OverlayColor` ; `MarkerFrameLayout` ajoute `stats: MarkerLayoutStats` (un nouveau type public exporté par `klinegp-core` et `klinegp`). Mettez à jour les littéraux de structure externes et la déstructuration (y compris les mocks de disposition). Nouvelle entrée multipanneau `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` ; `layout_marker_frame`/`layout_marker_bubbles` restent des enveloppes monopanneau pour `PaneId(0)`, et `layout_marker_card` conserve sa signature.
4. **`HotkeyAction` ajoute des actions de marqueur :** `PreviousMarker` et `NextMarker` sont de nouvelles variantes. L’énumération est `#[non_exhaustive]`, donc les `match` externes ont besoin de nouvelles branches ou de la branche générique. Les liaisons par défaut non modifiées `[`/`]` font partie de `HotkeyBindings::default_bindings()` et de `default_action_for`, conditionnées par `builtin_enabled` comme les autres valeurs par défaut ; les remplacements explicites `with_binding` l’emportent. La navigation n’émet que le `MarkerInteractionChanged` existant et ne consomme pas la touche quand aucune cible n’existe.
5. **Nouvelle façade `marker_store` :** `klinegp::marker_store` (fonctions et types réexportés à la racine du crate) ajoute `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers` et `deserialize_markers`. Le format v1 est nouveau et n’a aucune version antérieure à lire ; `overlay_store` v1/v2 et `workspace_store` v1 sont inchangés et les marqueurs ne sont pas ajoutés aux instantanés d’espace de travail.
6. **Nouvelle API GPUI `ChartLinkGroup` :** `ChartLinkGroup` (défini dans `klinegp-gpui`, réexporté par `klinegp`), `KLineChartView::link_group()` et `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. Elle est facultative par vue, créée et détenue par l’hôte via des handles clonés, ne stocke que des membres faibles, et ne synchronise que la fenêtre temporelle et le réticule du panneau principal. La TUI ne la prend pas en charge.
7. **Stabilité des événements et des formats :** `ChartEvent` reste à 16 variantes — aucune variante n’est ajoutée pour la navigation des marqueurs ou le chaînage. `MarkersChanged` porte les nouveaux champs `ChartMarker` ; `ChartConfig` est inchangé ; aucune nouvelle dépendance d’exécution n’est ajoutée.

Exemples de migration : `let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` remplace `let style = MarkerStyle { color_index: 3 };` ; un littéral de marqueur devient `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }` ou, de préférence, `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)` ; `view.replace_markers(markers, cx)` est inchangé. L’accès à `bubble.color_index` devient `bubble.color`, et `bubble.shape` / `bubble.pane` sont nouvellement disponibles pour l’inspection.

## Changements incompatibles et ajouts de la version 0.7.0

0.7.0 est la version de l’espace créatif. La mise à niveau depuis `0.6.0` introduit ces changements et ajouts au niveau du code source :

1. **Charge utile et variantes de `ChartEvent` :** `SelectionChanged` porte désormais `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` (la sélection complète dans l’ordre de dessin). Trois variantes ont été ajoutées : `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }` et `OverlayTextEditClosed { overlay, committed }` (16 variantes au total). Mettez à jour les déstructurations exhaustives de `SelectionChanged` et conservez des branches `_` pour l’enum `#[non_exhaustive]`.
2. **Champs de `ChartSceneInput` :** ajoute `selected_overlays: &[OverlayId]` et `marquee: Option<Rect>` empruntés ; mettez à jour les littéraux de structure externes.
3. **Champ de `ChartConfig` :** ajoute `history_capacity: usize` (défaut `DEFAULT_HISTORY_CAPACITY = 100` ; `0` désactive l’enregistrement de l’historique). Mettez à jour les littéraux de structure complets ou utilisez `..Default::default()` / `..ChartConfig::single_pane()`.
4. **`HotkeyAction` et valeurs par défaut :** ajoute `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays` et `DeleteSelectedOverlays` ; les `match` exhaustifs externes ont besoin des nouvelles branches. Delete/Backspace déclenchent désormais par défaut `DeleteSelectedOverlays` (tous les Overlays sélectionnés non verrouillés, une seule entrée d’historique) plutôt que l’ancien `DeleteSelectedOverlay` (principal uniquement). La variante héritée reste disponible pour les liaisons de l’hôte mais n’a pas de liaison par défaut. Les valeurs par défaut d’édition platform-primary+C/X/V/D/A sont résolues comme une couche implicite (non renvoyée par `bindings()`), après `with_binding` explicite et les liaisons personnalisées et avant la navigation intégrée ; `default_action_for` les interroge, et `HotkeyBindings::with_builtin_enabled(false)` les désactive (appliquez les liaisons via `set_hotkeys` ou `ChartConfig.hotkeys`).
5. **Persistance d’espace de travail :** nouvel espace `klinegp::workspace_store` (`WORKSPACE_FORMAT_VERSION = 1`, document d’Overlay imbriqué v2) ajoutant `WorkspaceEnvelope`, `WorkspaceOverlays`, `WorkspacePane`, `WorkspaceIndicator`, `RestoreOptions`, `RestoreStrategy::{Strict, SkipUnknown}`, `RestoreReport`, `SkippedIndicator`, `WorkspaceError`, `capture_workspace`, `serialize_workspace`, `deserialize_workspace` et `apply_workspace`. Il capture les Overlays, les indicateurs, les panneaux/axes Y, le style du graphique, les options d’affichage et les surcharges de thème ; il ne persiste ni les données, ni la fenêtre d’affichage, ni la sélection, ni la langue, ni les raccourcis, ni la structure de fenêtre. `overlay_store` reste en version de format 2, donc le JSON d’Overlay existant n’a besoin d’aucune migration.
6. **Presse-papiers et duplication d’Overlays :** ajoute `OverlayClipboard` (`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`), `OverlayClipboardError`, `PasteOffset::{Auto, None, Data}`, les fonctions de façade `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` avec `ClipboardEnvelopeError`, et les méthodes de la vue `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`.
7. **Édition de texte (repli par fenêtre modale de l’hôte) :** le spike IME de 0.7.0 n’a pas achevé la vérification réelle de l’IME CJK, le verrouillage IME a donc échoué et aucun éditeur en ligne dans le canevas ni éditeur limité à l’ASCII n’est livré. Ajoute `validate_overlay_text`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit` et les événements `OverlayTextEditRequested`/`OverlayTextEditClosed`. Les hôtes éditent le texte dans leur propre contrôle de saisie modal (y compris IME) et appellent commit/cancel ; les règles textuelles sont inchangées (non vide, une seule ligne, sans caractères de contrôle, au plus 160 scalaires Unicode).
8. **API additives de sélection et d’historique :** `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction` et `cancel_edit_transaction`. Le clic platform-primary bascule la sélection ; Shift+glisser sur une zone vide du tracé démarre la sélection rectangulaire ; glisser un objet sélectionné non verrouillé déplace tout le groupe.

## Changements incompatibles et ajouts de la version 0.4.0

La version 0.4.0 est sortie le 2026-12-29 ; la mise à niveau de `0.3.0` vers `0.4.0` apporte ces changements de code source et de sérialisation :

1. **Champ de couleur d’`OverlayStyle` :** `color_index: u8` est remplacé par `color: OverlayColor` (`OverlayColor::Palette(i)` pour `0..8` ou `OverlayColor::Custom(color)` pour tout RVBA ; l’ancien `color_index: 0` devient `OverlayColor::Palette(0)`). L’ancien `color_index` JSON se désérialise encore vers `Palette`.
2. **`OverlayLineStyle` :** devient `#[non_exhaustive]` et ajoute `Dotted`, donc tout `match` externe exige une branche `_`. Le JSON écrit en snake_case `"solid"`/`"dashed"` (et `"dotted"`) au lieu de `"Solid"`/`"Dashed"` ; la lecture accepte les deux formes grâce aux alias.
3. **Version d’`overlay_store` :** `OVERLAY_FORMAT_VERSION` et le `"version"` écrit passent à `2` (les styles écrivent `"color"` et `line_style` en snake_case). `deserialize_overlays` lit toujours `1` et `2` (`1..=2`), et la prochaine sauvegarde par `serialize_overlays` convertit v1 en v2.
4. **Variantes d’`OutputDraw` :** cet énum déjà `#[non_exhaustive]` gagne `Step` et `Band { other: OutputId }` ; les branches `_` existantes continuent de fonctionner.
5. **`ChartEvent::CustomHotkey` :** ajouté après `PaneDividerDragged` sur `ChartEvent`, déjà `#[non_exhaustive]` (13 variantes au total). Gardez les branches `_` hors du crate. Comme indiqué dans [Événements](events.md), `CustomHotkey` est diffusé séparément et n’entre pas dans le lot de snapshots des 12 événements d’état.
6. **Structure de disposition du panneau :** `OverlayStyleEditorLayout` ajoute `hex_input_rect` (littéraux/déstructurations complets : ajouter le champ ou `..`) et la hauteur fixe passe de `132` à `166` (zone minimale `332×148`→`332×182`). `controls` passe de 17 à 18 éléments avec indices décalés : styles `8..11`, largeurs `11..14`, fond/étiquettes/réinitialisation/fermeture `14..18`. Préférez `layout.control(...)` aux indices fixes.
7. **Enum des actions du panneau :** `OverlayStyleEditorAction` n’est pas `#[non_exhaustive]` et ajoute `SetCustomColor(Color)` ; les `match` exhaustifs externes doivent ajouter un bras ou `_`. `SetLineWidth` accepte désormais toute valeur finie `0.5..=8.0` (préréglages toujours `1.5`/`3.0`/`6.0`).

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

## Changements incompatibles et ajouts de la version 0.3.0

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

1. Mettez à jour les versions des dépendances. Utilisez `klinegp = "0.9.0"` et fixez `gpui = "=0.3.0"` ; un hôte qui n’a besoin que du noyau de calcul peut dépendre uniquement de `klinegp-core = "0.9.0"`.
2. Pour la mise à niveau 0.9.0, retirez `timezone` des littéraux `DisplayOptions` et remplacez les appels `DisplayOptions::format_tooltip_time` par `ChartTimeZone::format_tooltip_time`, ajoutez `time_zone` à `ChartSceneInput` et aux deux constructeurs complets de réticule, remplacez `time_ticks_with_options` par `time_ticks_with_zone`, gérez le `Result` de `capture_workspace` et déplacez le fuseau horaire dans `ChartConfig.time_zone` / `set_time_zone`. Le JSON v1 d’espace de travail reste lisible et est réécrit en v2 ; activez `iana-timezone` uniquement si des fuseaux IANA sont nécessaires.
3. Pour la mise à niveau 0.8.0, ajoutez `pane` aux littéraux de structure `ChartMarker`, réécrivez les valeurs `MarkerStyle` en `{ color, shape }` (dans le code d’exemple `MarkerStyle { color_index: n }` devient `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`), mettez à jour les littéraux et la déstructuration `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout`, et couvrez `PreviousMarker`/`NextMarker` dans les `match` exhaustifs sur `HotkeyAction` (l’énumération est `#[non_exhaustive]`). `marker_store` et `ChartLinkGroup` sont facultatifs à adopter.
4. Ajoutez des branches génériques (`_`) aux correspondances exhaustives en aval sur les enums `#[non_exhaustive]` : `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` et `Period`.
5. Remplacez les conversions entières sur `Period` telles que `period as u8` par un `match` explicite, `label()` ou serde. Les périodes personnalisées utilisent `PeriodSpec` (`unit: PeriodUnit, span`) et la forme JSON étiquetée externe `{"Custom": ...}`, tandis que les valeurs existantes comme `"Min1"` restent lisibles.
6. Mettez à jour les littéraux de structure complets et la déstructuration exhaustive : ajoutez `volume_precision` sur `DisplayOptions`, `zoom_enabled`, `scroll_enabled`, `history_capacity` sur `ChartConfig` et `selected_overlays`/`marquee` sur `ChartSceneInput`, ou utilisez `..Default::default()` (ou une base comme `ChartConfig::single_pane()`) et `..` dans les motifs le cas échéant. Pour la mise à niveau 0.7.0, mettez aussi à jour la déstructuration de `SelectionChanged` et les `match` exhaustifs sur `HotkeyAction`/`ChartEvent`. Les nouveaux `SymbolMeta` et méthodes de la vue sont facultatifs à adopter.
7. Vérifiez le changement de comportement 0.7.0 pour Delete/Backspace : la suppression groupée par défaut remplace la suppression du seul élément principal. Si un hôte a besoin de l’ancien comportement à cible unique, liez explicitement `HotkeyAction::DeleteSelectedOverlay` ou appelez `delete_selected_overlay` ; l’action héritée n’a pas de liaison par défaut.
8. Si vous mettez à niveau depuis une version antérieure à `0.2.0` (comme `0.1.0`), appliquez également la section `0.2.0` ci-dessus : gérez `Layer::Marker` dans les correspondances explicites sur `Layer` et couvrez `MarkersChanged` et `MarkerInteractionChanged` sur `ChartEvent` (branches explicites ou branche générique). Voir [Marqueurs d’événements](markers.md) pour `replace_markers` et le modèle de marqueurs en lecture seule.
9. Les hôtes qui n’appellent pas les nouvelles API n’ont besoin d’aucun changement de comportement ; le JSON `overlay_store` v1 reste lisible et est converti en v2 lors de la prochaine sauvegarde. Consultez le CHANGELOG et docs.rs pour la liste complète des ajouts, y compris les nouvelles variantes de `ChartEvent` et les API de panneaux, d’Overlays et de fenêtre d’affichage.

Pour gérer explicitement les événements de marqueurs de 0.2.0 tout en tolérant des variantes supplémentaires de `ChartEvent`, conservez une branche générique comme celle-ci :

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilité et plateforme

- Chaîne d’outils : Rust 1.101.0 avec edition 2024. GPUI est fixé à `gpui = "=0.3.0"`.
- Vérification de l’environnement de publication : les contrôles de publication et la publication s’exécutent sur Linux x86_64 (`ubuntu-latest`) ; la CI exécute les builds de l’espace de travail ainsi que les tests headless de `klinegp-core` et de GPUI sur Linux x86_64 et Windows x86_64 ; la vérification des fenêtres réelles et les références de budgets de performance restent limitées à `macOS arm64`.
- Licence : Apache-2.0.
- Persistance : le JSON `overlay_store` v1 reste lisible et est converti en v2 lors de la prochaine sauvegarde ; la version 0.4 écrit le format `2`. `workspace_store` écrit la version de format `2` et lit encore la v1 (`display.timezone_minutes` est mappé vers un fuseau fixe) ; `marker_store` est un nouveau format v1 distinct pour les marqueurs d’événements et ne fait pas partie des instantanés d’espace de travail.

## Avant 0.1.0

Il n’existait aucune API publique antérieure, il n’y a donc aucun engagement de migration pour les versions antérieures à `0.1.0`.

## Voir aussi

- [Premiers pas](getting-started.md) — installer la version actuelle et s’aligner sur la chaîne d’outils fixée.
- [Fonctionnalités](capabilities.md) — la surface complète des fonctionnalités et les limites connues.
- [Marqueurs d’événements](markers.md) — modèle de données, validation, interaction et limites des marqueurs.
- [Événements](events.md) — charges utiles de `ChartEvent`, ordre de diffusion et abonnements.
