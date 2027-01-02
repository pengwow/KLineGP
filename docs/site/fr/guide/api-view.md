---
title: Référence de l’API View
description: Référence rapide groupée des méthodes de KLineChartView, du chargement des données et du contrôle de la fenêtre d’affichage jusqu’aux indicateurs, Overlays, marqueurs, événements et export.
---

# Référence de l’API View

Cette page est une référence rapide groupée des méthodes publiques de `KLineChartView` dans la version actuelle. Chaque tableau liste un nom de méthode avec une note de comportement sur une ligne ; les types de paramètres complets, les types de retour et les commentaires de documentation se trouvent sur [docs.rs/klinegp](https://docs.rs/klinegp). Les méthodes sont groupées par domaine fonctionnel plutôt que par ordre source, et chaque méthode listée ici est appelable depuis le code de l’hôte. Pour des pas-à-pas, voir [Intégration des données](data-integration.md), [Indicateurs](indicators.md), [Dessin et Overlays](overlays.md) et [Fonctionnalités](capabilities.md).

Une séquence d’hôte typique touche plusieurs groupes à la suite :

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

Les méthodes qui renvoient `bool` indiquent si l’état a réellement changé (une valeur identique, un identifiant inconnu ou une action indisponible renvoient `false`) ; les méthodes qui allouent une instance ou acceptent une liste entière renvoient `Option`, `Result` ou un nouvel identifiant. Les méthodes mutantes qui nécessitent un redessin prennent le contexte GPUI `cx` et notifient la vue elles-mêmes, sauf `push_tick` et `push_bar`, qui marquent seulement la vue comme sale et s’en remettent à l’hôte pour déclencher le redessin.

## Constructeurs et requêtes d’état

| Méthode | Comportement |
|---|---|
| `new(series, config, theme, cx)` | Crée l’entité de vue à partir d’une série initiale, d’une `ChartConfig` et d’un thème de base ; elle ne crée ni fenêtre ni racine. |
| `layout()` | Configuration courante des panneaux (le glissement des séparateurs met immédiatement à jour les ratios de hauteur des panneaux). |
| `solved_layout()` | Disposition résolue à partir de la dernière trame ; `None` avant le premier rendu. |
| `maximized_pane()` | Panneau actuellement maximisé, ou `None` lorsque la disposition complète est affichée. |
| `axis_layout_options()` | Hauteur actuelle de l’axe du temps, largeurs des axes externes et espacement des panneaux en px logiques. |
| `set_axis_layout_options(options, cx)` | Remplace ces options de disposition des axes atomiquement ; renvoie si quelque chose a changé. |
| `state()` | État courant du noyau du graphique : fenêtre d’affichage, suivi automatique, réticule et révision. |
| `viewport()` | Instantané courant de la fenêtre d’affichage en px logiques. |
| `interaction()` | État courant d’interaction du noyau (déplacement en attente, déplacement en cours, réticule, dessin, ...). |
| `resizing_divider()` | Indice du séparateur de panneau en cours de glissement ; 0 se situe entre les panneaux 0 et 1. |
| `frame_stats()` | Statistiques du dernier rendu terminé (durées de trame, consommation de l’indicateur de saleté, mises à jour temps réel). |
| `marker_layout_stats()` | `MarkerLayoutStats` de la scène la plus récemment construite ; valeurs par défaut avant qu’un cache de scène existe. Les changements de marqueurs/de fenêtre d’affichage le mettent à jour après le prochain préaffichage réussi, et vider le cache de scène renvoie les valeurs par défaut jusqu’à ce que la scène soit reconstruite. |
| `text_cache_stats()` | Statistiques cumulées du cache de texte. |
| `accessibility_summary()` | Résumé d’accessibilité localisé : symbole, période, nombre de barres, nombre d’Overlays, sélection, outil actif et thème. |

## Panneaux

| Méthode | Comportement |
|---|---|
| `create_indicator_pane(key, insert, cx)` | Crée atomiquement un nouveau panneau d’indicateur et son instance intégrée ; `insert: PaneInsert` vaut `After(PaneId)` ou `End`. Renvoie `None` pour une clé invalide, une cible `After` inconnue ou des identifiants de panneau/indicateur épuisés, sans modifier la disposition ni l’état. |
| `create_registered_indicator_pane(key, insert, cx)` | Même création atomique depuis une définition personnalisée enregistrée ; renvoie `Result<(PaneId, IndicatorId), IndicatorBuildError>`, avec `Invalid` pour une cible inconnue ou des identifiants épuisés. |
| `remove_pane(pane, cx)` | Supprime un panneau non principal et ses indicateurs ; `false` pour le panneau principal ou un identifiant inconnu. Les identifiants restants ne sont pas renumérotés ; supprimer le panneau maximisé restaure d’abord la disposition complète. |
| `set_pane_height_ratio(pane, ratio, cx)` | N’écrit que le poids de hauteur configuré ; exige un ratio fini `> 0`, renvoie s’il a changé, émet `PanesChanged` en cas de succès, et ne recalcule ni la géométrie ni ne réinitialise l’interaction. |
| `set_pane_maximized(pane, cx)` | Maximise un panneau (`Some`) ou restaure la disposition complète (`None`) ; seule une disposition temporaire à un seul panneau est résolue, donc `layout()` conserve la configuration complète. Renvoie `false` si inchangé ou pour un panneau inconnu. |

`maximized_pane()` indique le panneau maximisé actif, ou `None`.

## Données et chargement

| Méthode | Comportement |
|---|---|
| `set_data(series, cx)` | Remplace la série : réinitialise le chargeur à `Idle`, reconstruit les indicateurs, efface les caches et le réticule, et notifie. Le suivi automatique décide si la fenêtre d’affichage revient au bord droit. |
| `set_turnover(turnover, cx)` | Définit ou efface la colonne de chiffre d’affaires de la série courante et reconstruit les indicateurs ; renvoie `Result<(), SeriesError>`. |
| `push_tick(tick)` | Applique un tick aligné sur l’intervalle à la barre en formation ; les mises à jour valides marquent seulement la vue comme sale et ne notifient jamais. |
| `push_bar(bar, turnover)` | Applique une barre temps réel complète via `Series::apply_bar` ; les mises à jour valides marquent seulement la vue comme sale et ne notifient jamais. Renvoie `Result<BarOutcome, SeriesError>`. |
| `realtime_status()` | `RealtimeStatus` courant : `Idle`, `Unsupported`, `Subscribing`, `Subscribed` ou `Error`. |
| `restart_realtime(cx)` | Détruit la session courante et lance un abonnement pour le symbole et la période courants ; renvoie si le chargeur l’a accepté. Sans chargeur ou avec une série vide, le statut aboutit à `Idle` et la méthode renvoie `false` ; un chargeur non compatible passe à `Unsupported` et renvoie `false`. |
| `stop_realtime(cx)` | Arrête la session d’abonnement courante et renvoie si l’état ou des ressources ont réellement été libérés ; le statut revient à `Idle`. |
| `series()` | Référence vers la `Series` courante. |
| `set_loader(loader)` | Installe le `DataLoader` asynchrone utilisé par les API de chargement. |
| `load_latest(cx)` | Demande la page la plus récente ; renvoie `false` sans chargeur. |
| `load_older(cx)` | Demande une page plus ancienne ; renvoie `true` uniquement quand elle est chargée, qu’un historique plus ancien existe, que la série n’est pas vide (a une première barre) et qu’aucune requête plus ancienne n’est en cours. |
| `retry_load(cx)` | Réessaie le dernier échec réessayable ; renvoie `false` sans chargeur ou quand l’erreur n’est pas réessayable. |
| `switch_symbol(symbol, cx)` | Change de symbole : vide la série, reconstruit les indicateurs, réinitialise la fenêtre d’affichage et lance une requête Latest ; renvoie `false` sans chargeur. |
| `switch_period(period, cx)` | Change de période avec la même séquence de réinitialisation ; renvoie `false` sans chargeur. |
| `apply_load_result(ticket, result, cx)` | Applique un résultat de chargeur par rapport à son `RequestTicket` et renvoie le résultat `LoadApply` (`Stale`, `Ignored`, `Replaced`, `Prepended` ou `Failed`). |
| `load_status()` | `LoadStatus` courant (`Idle`, `Loading`, `Loaded` ou `Error`). |
| `loader_generation()` | Génération de chargement courante ; avance à l’actualisation, au changement et à la nouvelle tentative Latest. |
| `has_more_older()` | Indique si un historique plus ancien est disponible pour la pagination. |
| `is_loading_latest()` | Indique si une requête Latest est en cours. |
| `is_loading_older()` | Indique si une requête de page plus ancienne est en cours. |
| `is_realtime_dirty()` | Indique si des mises à jour de ticks ou de barres temps réel attendent le prochain paint préparatoire. |
| `load_retry_rect()` | Zone cliquable de nouvelle tentative mise en cache pour la bannière de chargement, si la bannière est actuellement valide. |
| `load_banner_layout()` | Disposition mise en cache de la bannière de chargement, ou `None` si elle n’est pas encore dessinée ou est obsolète. |

`push_bar` suit la même règle que `push_tick` : les mises à jour valides marquent seulement la vue comme sale et comptent une mise à jour en attente ; l’hôte planifie la trame suivante. Un chargement Latest réussi démarre automatiquement un abonnement temps réel lorsque le chargeur implémente `subscribe` et que la série chargée n’est pas vide : `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, un `retry_load` Latest et la destruction de la vue détruisent d’abord la session courante ; `load_older` et une nouvelle tentative Older la laissent intacte. Un abonnement échoué ou non pris en charge ne modifie jamais `LoadStatus` ni la série. Les changements d’abonnement sont signalés par l’événement `RealtimeStatusChanged` après les autres types d’événements.

## Fenêtre d’affichage et coordonnées

| Méthode | Comportement |
|---|---|
| `set_viewport(viewport, cx)` | Mise à jour programmatique de la fenêtre d’affichage, bornée aux limites autorisées quand la largeur du tracé est connue ; met à jour le suivi automatique et peut déclencher le chargement automatique d’une page plus ancienne. Émet uniquement `VisibleRangeChanged`, jamais `ViewportAction`. |
| `scroll_by_distance(pane, distance_px, cx)` | Défile horizontalement d’une distance en pixels ; les valeurs positives vont vers les données plus récentes, les négatives vers les plus anciennes. |
| `scroll_to_data_index(pane, data_index, cx)` | Défile un indice de données continu (fractions autorisées) jusqu’au centre horizontal en conservant le niveau de zoom. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | Défile un horodatage en millisecondes UTC (entre barres autorisé) jusqu’au centre horizontal. |
| `scroll_to_real_time(cx)` | Revient aux données les plus récentes et réactive le suivi automatique. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | Zoome le panneau autour d’une coordonnée x en px logiques locale à la scène ; `factor > 1` zoome en avant. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | Zoome autour d’un indice de données continu ; `factor > 1` zoome en avant. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | Zoome autour d’un horodatage en millisecondes UTC ; `factor > 1` zoome en avant. |
| `convert_to_pixel(pane, data_index, price)` | Convertit un indice de données continu et un prix en pixels logiques locaux à la scène à l’aide de la dernière scène construite. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | Même conversion en partant d’un horodatage en millisecondes UTC. |
| `convert_from_pixel(pane, position)` | Conversion inverse de pixels logiques locaux à la scène vers un indice de données continu et un prix. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Convertit à l’aide d’un axe Y précis ; un identifiant d’axe inconnu renvoie `None` (aucun repli vers l’axe principal). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Même conversion par horodatage sur un axe Y précis. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversion inverse sur un axe Y précis. |
| `visible_range(pane)` | Plage d’indices de données visibles du panneau, y compris une barre de dépassement dessinée de chaque côté. |
| `zoom_enabled()` | Indique si les gestes et raccourcis de l’utilisateur peuvent zoomer ; par défaut `true`. |
| `scroll_enabled()` | Indique si les gestes et raccourcis de l’utilisateur peuvent défiler ; par défaut `true`. |
| `set_zoom_enabled(enabled)` | Active ou désactive le zoom molette/clavier de l’utilisateur et les actions `ZoomIn`/`ZoomOut` ; une valeur égale renvoie `false`, et il ne redessine pas et ne vide ni le réticule ni la sélection. Le `zoom_at_*` programmatique reste disponible. |
| `set_scroll_enabled(enabled)` | Active ou désactive le défilement par glissement/clavier de l’utilisateur et les actions `Scroll*` ; une valeur égale renvoie `false`, et il ne redessine pas et ne vide ni le réticule ni la sélection. Le `scroll_*` programmatique et `set_viewport` restent disponibles. |

Chaque méthode `scroll_*` / `zoom_at_*` émet une `ViewportAction` après `VisibleRangeChanged` lorsqu’elle renvoie `true` et que le viewport a réellement changé : `zoom_at_*` a le kind `Zoom`, tandis que `scroll_*` et `scroll_to_real_time` ont le kind `Scroll` ; le panneau est celui passé explicitement, ou le premier panneau visible de la disposition effective pour `scroll_to_real_time`. `set_viewport` émet uniquement `VisibleRangeChanged`, jamais `ViewportAction`. Voir [Événements](events.md) pour tous les événements et l’ordre de diffusion fixe.

Quand la vue appartient à un `ChartLinkGroup` (voir [Chaînage de vues](#chainage-de-vues-gpui)), tout changement local de la fenêtre temporelle visible ou du réticule du panneau principal — y compris les gestes, ces méthodes de fenêtre d’affichage, les mises à jour de données/temps réel, le redimensionnement, la maximisation/restauration, le basculement d’axe de prix compact et les relocalisations de suivi automatique — est diffusé après la mise à jour d’état locale et les événements locaux. Les pairs appliquent silencieusement l’état lié via un chemin interne et émettent leurs propres événements existants `VisibleRangeChanged`/`CrosshairChanged` ; une application liée n’émet jamais `ViewportAction` et ne rediffuse jamais.

## Indicateurs

| Méthode | Comportement |
|---|---|
| `indicators()` | `IndicatorSet` courant (entrées, clés de paramètres, sorties et visibilité par sortie). |
| `create_indicator(pane, key, cx)` | Crée une instance d’indicateur intégré sur l’axe principal du panneau ; `None` pour une clé invalide ou un panneau inconnu. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | Crée une instance intégrée liée à un axe Y précis ; un identifiant d’axe inconnu est ramené à l’axe principal. |
| `remove_indicator(id, cx)` | Supprime l’instance ; un panneau secondaire laissé sans indicateurs est supprimé aussi. |
| `toggle_indicator_output(id, output_index, cx)` | Inverse la visibilité d’une sortie (même effet qu’un clic dans la légende). |
| `set_indicator_key(id, key, cx)` | Remplace la clé de paramètres d’une instance intégrée hors boîte de dialogue ; conserve la visibilité des sorties et laisse l’ancienne instance intacte en cas d’échec. |
| `open_param_dialog(id, cx)` | Ouvre la boîte de dialogue de paramètres pour une instance ; `false` pour un identifiant inconnu ou un indicateur sans paramètres. |
| `confirm_param_dialog(cx)` | Valide et applique les valeurs de la boîte de dialogue ; une entrée invalide laisse la boîte ouverte avec une erreur. |
| `cancel_param_dialog(cx)` | Ferme la boîte de dialogue sans changer les paramètres. |
| `param_dialog()` | État courant de la boîte de dialogue de paramètres, ou `None`. |
| `register_indicator(definition)` | Enregistre une `IndicatorDefinition` Rust dans le registre de cette vue ; rejette les identifiants en double et les métadonnées invalides. |
| `indicator_registry()` | Registre d’indicateurs personnalisés de la vue (les intégrés n’y sont pas listés). |
| `create_registered_indicator(pane, key, cx)` | Crée une instance à partir d’une définition enregistrée sur l’axe principal du panneau. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | Crée une instance enregistrée liée à un axe Y précis (un identifiant d’axe inconnu revient à l’axe principal). |
| `set_registered_indicator_params(id, key, cx)` | Remplace les paramètres d’une instance enregistrée (même définition uniquement) ; un échec conserve l’ancienne instance. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | Attache/détache un catalogue partagé en lecture seule (`true` seulement si l’`Arc` change, sans reconstruction ni `notify`) ou le lit. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | Pose/efface/lit `IndicatorOutputStyle` par sortie ; invalide ou identique renvoie `false` sans notify, une modification vide le cache de scène et notifie. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | Capture en lecture seule dans l’ordre d’ajout des `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` (aucun effet sur `notify`/cache ; capture seulement). |

## Axes Y

| Méthode | Comportement |
|---|---|
| `y_axes(pane)` | Axes Y configurés sur le panneau dans l’ordre de dessin ; le premier est l’axe principal. |
| `y_axis(pane, axis_id)` | Recherche un axe Y configuré par son identifiant stable. |
| `y_axis_layouts(pane)` | Rectangles résolus des axes du panneau dans la dernière disposition. |
| `axis_scales(pane)` | Échelles de prix résolues par axe à partir de la dernière scène construite. |
| `price_scale(pane)` | Échelle résolue de l’axe principal du panneau à partir de la dernière scène construite. |
| `add_y_axis(pane, axis, cx)` | Ajoute une instance d’axe Y à l’exécution ; rejette les identifiants en double et les panneaux inconnus. |
| `update_y_axis(pane, axis, cx)` | Remplace une configuration d’axe Y existante par identifiant. |
| `remove_y_axis(pane, axis_id, cx)` | Supprime un axe Y ; les indicateurs qui y sont explicitement liés sont ramenés à l’axe principal. |
| `set_indicator_axis(id, y_axis_id, cx)` | Lie une instance d’indicateur à un axe Y de son panneau ; `None` ou un identifiant inconnu désigne l’axe principal. |

## Overlays et barres d’outils

| Méthode | Comportement |
|---|---|
| `overlays()` | Tous les Overlays dans l’ordre de dessin. |
| `overlay(id)` | Recherche un Overlay par identifiant. |
| `selected_overlay()` | Identifiant de l’Overlay sélectionné principal, ou `None`. |
| `selected_overlays()` | Tous les ids sélectionnés dans l’ordre de dessin ; les objets masqués sont exclus. |
| `select_overlay(id, cx)` | Sélectionne un Overlay visible. |
| `select_overlays(ids, primary, cx)` | Remplace atomiquement la sélection par des ids visibles dédupliqués et un id principal (repli sur le dernier sélectionné ou `None`). |
| `toggle_overlay_selection(id, cx)` | Bascule un objet visible dans la sélection ; l’ajouter en fait l’id principal. |
| `clear_overlay_selection(cx)` | Efface toute la sélection. |
| `select_all_overlays(cx)` | Sélectionne tous les Overlays visibles dans l’ordre de dessin. |
| `active_overlay_tool()` | Outil de dessin actif à usage unique, ou `None` en mode sélection. |
| `set_overlay_tool(tool, cx)` | Active un outil de dessin ou revient au mode sélection ; réinitialise l’état transitoire d’interaction et efface le réticule. |
| `delete_selected_overlay(cx)` | Supprime l’Overlay sélectionné principal à moins qu’il ne soit verrouillé (API héritée à cible unique). |
| `delete_selected_overlays(cx)` | Supprime tous les Overlays sélectionnés non verrouillés en une seule entrée d’historique ; les sélections verrouillées restent. |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | Édition en masse de verrouillage ou de visibilité sur la sélection ; renvoie `true` lorsqu’un changement a eu lieu. |
| `apply_overlay_style_patch_to_selected(patch, cx)` | Applique un `OverlayStylePatch` à chaque Overlay sélectionné non verrouillé ; seuls les champs fournis changent. |
| `remove_overlay(id, cx)` | Supprime l’Overlay ayant cet identifiant s’il n’est pas verrouillé ; un identifiant inconnu ou un objet verrouillé renvoie `false` sans effet de bord. Supprimer l’Overlay sélectionné efface la sélection ; l’outil de dessin actif est conservé, tout brouillon de dessin est abandonné et les états transitoires du pointeur ainsi que le réticule sont réinitialisés. Contrairement à cette méthode, `clear_overlays` supprime toujours les objets verrouillés et efface l’outil actif. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | Liste les ids correspondants ou supprime les ids dédupliqués, en mettant les verrouillés dans `skipped_locked` (jamais forcés) et les inconnus dans `skipped_unknown`. Seulement si non vide : un `OverlaysChanged` puis au plus un `SelectionChanged`, sinon zéro effet de bord. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | Cherche puis supprime ; passer `locked: Some(false)` pour exclure les verrouillés. Contrairement à `clear_overlays`, ne force jamais leur suppression. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | Applique `#RRGGBB`/`#RRGGBBAA` à l’Overlay sélectionné non verrouillé (`Err` sur format invalide, `Ok(false)` si non sélectionné/verrouillé/inchangé). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | Lectures `Option<Rect>` et `Option<(&str, bool)>` de la zone hex (`None` si panneau masqué). |
| `set_overlay_locked(id, locked, cx)` | Définit l’état de verrouillage. |
| `set_overlay_visible(id, visible, cx)` | Définit la visibilité ; masquer l’objet sélectionné efface aussi la sélection. |
| `clear_overlays(cx)` | Supprime tous les Overlays (y compris verrouillés) et efface la sélection et l’outil actif. |
| `replace_overlays(overlays, cx)` | Remplace atomiquement la liste complète ; un échec de validation laisse l’état courant intact. |
| `create_overlay(kind, anchors, cx)` | Crée un Overlay terminé avec des ancrages de données et renvoie son nouvel identifiant. |
| `set_overlay_style(id, style, cx)` | Remplace le style d’un Overlay ; `false` pour un style invalide, un identifiant inconnu ou un objet verrouillé. |
| `set_overlay_text(id, text, cx)` | Met à jour le texte d’un Overlay textuel non verrouillé (une seule ligne non vide, au plus 160 scalaires Unicode). |
| `editing_overlay_text()` | Id de l’Overlay textuel actuellement en attente d’écriture de retour par fenêtre modale de l’hôte, ou `None`. |
| `begin_overlay_text_edit(id, cx)` | Entre dans l’état d’édition par fenêtre modale de l’hôte pour un Overlay textuel existant, visible et non verrouillé, bloque annuler/rétablir et les gestes, émet `OverlayTextEditRequested`. |
| `commit_overlay_text_edit(id, text, cx)` | Valide et écrit le texte de l’hôte via `ChartState::set_overlay_text` (une entrée d’historique), efface l’état d’édition et émet `OverlaysChanged` puis `OverlayTextEditClosed { committed: true }` ; les cas invalide/inchangé/masqué/verrouillé suivent le guide Overlays. |
| `cancel_overlay_text_edit(cx)` | Efface l’état d’édition sans écrire et émet `OverlayTextEditClosed { committed: false }`. |
| `copy_selected_overlays()` | Renvoie `Option<OverlayClipboard>` pour la sélection courante (y compris objets verrouillés/masqués) ; aucun changement d’historique. |
| `cut_selected_overlays(cx)` | Copie et supprime atomiquement la sélection uniquement quand tous les objets sélectionnés sont déverrouillés ; sinon `None` avec zéro effet de bord. |
| `paste_overlays(clipboard, offset, cx)` | Valide le lot, alloue de nouveaux ids, conserve la géométrie relative/le style/le texte/la visibilité, déverrouille et sélectionne les copies, enregistre une entrée d’historique ; renvoie les nouveaux ids ou `OverlayClipboardError`. |
| `duplicate_selected_overlays(cx)` | Copie+colle avec le décalage temporel fixe équivalent à dix barres, indépendamment du réticule. |
| `overlay_hit_at(position)` | Teste le ciblage d’un point logique local à la scène contre les poignées et les corps des Overlays. |
| `overlay_handle_rects()` | Rectangles des poignées de l’Overlay visible sélectionné en px logiques locaux à la scène. |
| `overlay_toolbar_layout()` | Disposition en lecture seule de la barre d’outils Overlay à plat en px logiques locaux à la fenêtre ; `None` quand elle est désactivée ou pas encore dessinée. |
| `overlay_toolbar_button_rect(action)` | Rectangle d’un bouton de la barre d’outils dans la dernière disposition. |
| `expanded_overlay_tool_group()` | Groupe de barre d’outils actuellement déployé, si le mode groupé est activé et qu’un menu est ouvert. |
| `toggle_overlay_tool_group(group, cx)` | Ouvre, ferme ou bascule le menu de la barre d’outils groupée. |
| `close_overlay_tool_group(cx)` | Ferme le menu ouvert de la barre d’outils groupée. |
| `overlay_grouped_toolbar_layout()` | Disposition en lecture seule de la barre d’outils groupée et de son menu ouvert. |
| `overlay_style_editor_layout()` | Disposition en lecture seule du panneau de style de l’Overlay sélectionné lorsqu’il est visible. |
| `overlay_style_editor_control_rect(action)` | Rectangle d’un contrôle du panneau de style. |
| `apply_overlay_style_editor_action(action, cx)` | Applique une action du panneau de style via `set_overlay_style`. |
| `apply_overlay_toolbar_action(action, cx)` | Applique une action de barre d’outils (Sélectionner, Outil, Supprimer, bascule Verrouiller, bascule Thème) via les API publiques des Overlays. |

## Historique et transactions

| Méthode | Comportement |
|---|---|
| `history_depth()` | Renvoie `(undo_depth, redo_depth)`. |
| `can_undo()` / `can_redo()` | Indique si une entrée d’annulation ou de rétablissement est disponible. |
| `undo(cx)` / `redo(cx)` | Restaure l’instantané précédent/suivant des Overlays et de la sélection ; renvoie `false` et ne fait rien tant qu’une boîte de dialogue de paramètres, une édition de texte par fenêtre modale de l’hôte, une session de pointeur active, une transaction de geste ou un glissement de séparateur est en cours. |
| `clear_edit_history(cx)` | Vide les deux piles ; renvoie `false` quand il n’y a aucun historique. |
| `begin_edit_transaction()` | Ouvre une transaction d’édition multi-étapes de l’hôte ; renvoie `false` si une transaction est déjà active ou si l’historique est désactivé. |
| `commit_edit_transaction(cx)` | Valide tous les changements depuis le début de la transaction en une seule entrée d’annulation. |
| `cancel_edit_transaction(cx)` | Restaure l’instantané d’avant transaction sans enregistrer d’historique. |

`ChartConfig::history_capacity` vaut par défaut `DEFAULT_HISTORY_CAPACITY` (100) ; `0` désactive l’enregistrement de l’historique. Les glissements au pointeur, le dessin et les gestes de sélection rectangulaire utilisent le même mécanisme de transaction ; les changements de sélection et d’historique émettent `SelectionChanged`/`OverlaysChanged`/`HistoryChanged` dans l’ordre documenté.

## Instantanés d’espace de travail

La persistance de l’espace de travail est fournie par des fonctions libres réexportées à la racine du crate (`klinegp::workspace_store`), pas par des méthodes de la vue :

| Fonction | Comportement |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Capture les Overlays (format imbriqué v2), les indicateurs, la disposition des panneaux et les axes Y, `chart_style`, `display`, `time_zone` et `theme_overrides`. Exclut les données, le viewport, la sélection, l’outil actif, l’interaction des marqueurs, la locale, les raccourcis et la structure de fenêtre. Une zone fixe est enregistrée comme `WorkspaceTimeZone::Fixed` ; un résolveur avec identifiant IANA comme `WorkspaceTimeZone::Iana` ; tout autre résolveur personnalisé renvoie `WorkspaceError::UnsupportedTimeZone`. |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | Aller-retour JSON strict avec `WorkspaceError` ; `WORKSPACE_FORMAT_VERSION = 2`. Un document v2 stocke `time_zone` sous la forme `{"kind":"fixed","offset_minutes":480}` ou `{"kind":"iana","identifier":"Asia/Shanghai"}` et omet `timezone_minutes` de `display` ; les documents v1 (`display.timezone_minutes`) restent lisibles, sont mappés sur une zone fixe en conservant `show_timezone_suffix` et sont réécrits en v2. Lire une zone IANA v2 exige la feature `iana-timezone`. |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | Restauration atomique renvoyant `RestoreReport` ; applique le fuseau horaire et les options d’affichage capturés uniquement après toutes les vérifications. `RestoreStrategy::Strict` rejette toute incohérence, `SkipUnknown` ne saute que les indicateurs personnalisés non enregistrés et les signale dans `skipped_indicators`. Les échecs tels que `UnsupportedTimeZone` (résolveur personnalisé, feature désactivée, identifiant IANA vide ou inconnu) ou `InvalidDisplay { field, reason }` (`timezone_minutes` en v1, `time_zone.offset_minutes` en v2) laissent la vue intacte. |

Une restauration réussie efface la sélection, l’outil actif, la boîte de dialogue de paramètres, la saisie du panneau de style, le survol/l’épinglage des marqueurs, le réticule, les transitoires d’interaction et l’historique d’édition ; elle annule une édition de texte en attente avec `OverlayTextEditClosed { committed: false }` et conserve les données de série, la fenêtre d’affichage, le suivi automatique, le thème de base, la langue, les raccourcis et les marqueurs de l’hôte.

## Marqueurs d’événements

| Méthode | Comportement |
|---|---|
| `markers()` | Marqueurs d’événements courants dans l’ordre de l’hôte. |
| `replace_markers(markers, cx)` | Valide et remplace transactionnellement la liste complète des marqueurs ; une liste identique est sans effet, et un échec laisse l’ancienne liste et l’état d’interaction intacts. |
| `clear_markers(cx)` | Efface les marqueurs ainsi que l’état de survol et de détail épinglé. |
| `marker_layout_stats()` | `MarkerLayoutStats` par image de la dernière construction de scène réussie (valeurs par défaut avant toute scène). Voir [Marqueurs d’événements](markers.md) pour la sémantique des champs et les invariants. |
| `hovered_marker()` | Identifiant du marqueur affichant actuellement un résumé au survol, s’il y en a un. |
| `active_marker()` | Identifiant du marqueur dont la carte de détail est épinglée, s’il y en a un. |
| `dismiss_marker_detail(cx)` | Ferme seulement la carte de détail épinglée en conservant la liste des marqueurs. |

Les marqueurs sont de pures données d’affichage, distinctes des Overlays et des instantanés d’espace de travail. Depuis 0.8.0, `ChartMarker.pane` cible tout panneau de la disposition effective (par défaut `PaneId(0)`), les formes sont `Bubble`/`Dot`/`Flag`, les couleurs utilisent `OverlayColor`, et les actions clavier `PreviousMarker`/`NextMarker` (par défaut `[`/`]`) naviguent parmi les marqueurs placés dotés d’un détail sur tous les panneaux ; les cartes épinglées et la navigation clavier sont réservées à GPUI. La persistance est côté hôte via `klinegp::marker_store`. Voir [Marqueurs d’événements](markers.md) pour la sémantique et les limites.

## Chaînage de vues (GPUI)

| Méthode | Comportement |
|---|---|
| `link_group()` | Renvoie l’`Option<&ChartLinkGroup>` courante, ou `None` quand la vue n’appartient à aucun groupe. |
| `set_link_group(group, cx) -> bool` | Rejoint, change ou quitte un groupe : `Some(group)` désenregistre l’ancien groupe (s’il y en a un), enregistre l’entité faible de la vue dans le nouveau et mémorise la fenêtre temporelle courante comme référence ; `None` quitte le groupe courant. Renvoie `false` quand la vue est déjà dans ce même groupe partagé ou déjà à l’extérieur quand `None` est passé. L’attache/le changement/le départ ne synchronise pas immédiatement la fenêtre d’affichage ni le réticule, ne notifie pas et ne change ni `ChartState`, ni le cache de scène, ni les événements. |

`ChartLinkGroup::new()` crée un groupe vide ; les clones partagent une seule table d’appartenance (seul le thread principal peut l’utiliser). `member_count()` rapporte les membres vivants et élague les vues libérées. Les membres sont détenus comme des références d’entité faibles, donc un groupe ne prolonge jamais la durée de vie d’une vue ; une vue libérée est retirée du groupe paresseusement. Le groupe est créé et détenu par l’hôte (aucun registre global), n’est pas sérialisé, n’entre pas dans `workspace_store` et ne fait jamais partie d’une charge utile `ChartEvent`. Voir [Interaction et raccourcis](interaction.md) pour le contrat de synchronisation.

## Thème, langue et affichage

| Méthode | Comportement |
|---|---|
| `theme()` | Thème actuellement effectif (thème de base plus surcharges). |
| `base_theme()` | Thème de base sans surcharges. |
| `theme_overrides()` | Couche courante de surcharges partielles. |
| `set_theme(theme, cx)` | Remplace le thème de base ; les surcharges existantes sont conservées et appliquées par-dessus. |
| `toggle_theme(cx)` | Bascule entre sombre et clair (sombre passe à clair, tout autre thème de base passe à sombre). |
| `is_light_theme()` | Indique si le thème de base est le préréglage clair (les surcharges ne l’affectent pas). |
| `set_theme_overrides(overrides, cx)` | Remplace les surcharges partielles de jetons ; renvoie `false` pour une valeur identique. |
| `clear_theme_overrides(cx)` | Efface toutes les surcharges et restaure le thème de base. |
| `locale()` | Langue actuelle de l’interface. |
| `set_locale(locale, cx)` | Change la langue de l’interface, retraduit une boîte de dialogue de paramètres ouverte et efface les caches de texte/scène. |
| `display_options()` | Options d’affichage globales : précision du prix, précision du volume, regroupement des milliers, repli des zéros finaux et suffixe d’infobulle. Les surcharges par symbole sont exposées par `symbol_meta()`. |
| `set_display_options(options, cx)` | Remplace les options d’affichage ; renvoie `false` pour une valeur identique. Depuis 0.9.0 les fuseaux horaires ne font plus partie des options d’affichage ; utilisez `set_time_zone`. |
| `time_zone()` | `ChartTimeZone` au niveau du graphique (par défaut `Fixed(TimeZoneOffset::UTC)`). |
| `set_time_zone(zone, cx)` | Remplace le fuseau horaire du graphique ; renvoie `false` si égal (les décalages fixes se comparent par valeur, les résolveurs par `Arc::ptr_eq`). Un vrai changement invalide le cache de scène, incrémente `ui_revision` et notifie ; il ne reconstruit pas l’entité et ne modifie ni les données, ni les indicateurs, ni les Overlays, ni la sélection, ni le viewport, ni le formatage numérique. |
| `symbol_meta()` | Métadonnées d’affichage actuelles propres au symbole, ou `None`. |
| `set_symbol_meta(meta, cx)` | Remplace ou efface les métadonnées propres au symbole. Les deux champs de précision sont limités à `0..=MAX_PRICE_PRECISION` ; une valeur normalisée identique renvoie `false` sans invalider le cache de scène, incrémenter `ui_revision` ni notifier. Une modification invalide le cache, incrémente `ui_revision`, notifie et renvoie `true` sans modifier la série, les indicateurs, la fenêtre d’affichage ni les overlays. |
| `chart_style()` | Style actuel du graphique principal. |
| `set_chart_style(style, cx)` | Change le style du graphique principal (bougies, OHLC, aire, ...) ; renvoie `false` pour une valeur identique. |
| `tick_formatters()` | Formateurs courants des graduations des axes de prix et de temps. |
| `set_tick_formatters(formatters, cx)` | Remplace les formateurs de graduations d’axes ; les axes non définis conservent les étiquettes intégrées. |
| `tooltip_formatter()` | Formateur courant de l’infobulle OHLC. |
| `set_tooltip_formatter(formatter, cx)` | Remplace le formateur de l’infobulle OHLC ; non défini conserve les sept lignes intégrées. |
| `hotkeys()` | Liaisons de touches de raccourci courantes. |
| `set_hotkeys(hotkeys)` | Remplace les liaisons de touches de raccourci ; renvoie `false` pour des liaisons identiques. |

`set_data` et un `switch_symbol` réussi effacent `symbol_meta` ; `switch_period` la conserve, et un changement de symbole refusé faute de chargeur la laisse inchangée. La scène utilise `DisplayOptions::with_symbol_meta` pour fusionner la précision du symbole avec les options globales. `SymbolMeta::display_name` alimente uniquement `accessibility_summary()` ; les libellés d’axe et les infobulles continuent d’utiliser le formatage numérique.

## Abonnements aux événements

| Méthode | Comportement |
|---|---|
| `event_listener()` | Écouteur d’événements de l’hôte courant. |
| `set_event_listener(listener)` | Définit, remplace ou efface l’écouteur ; un écouteur nouvellement installé part de l’état courant comme référence. |
| `subscribe_chart_events(handler)` | Ajoute un rappel et renvoie un identifiant d’abonnement ; les rappels s’exécutent de façon synchrone et ne doivent pas modifier la vue. |
| `unsubscribe_chart_events(id)` | Supprime un abonnement ; renvoie `false` pour un identifiant inconnu. |
| `clear_chart_event_subscriptions()` | Supprime tous les rappels et renvoie combien ont été supprimés. |
| `chart_event_subscription_count()` | Nombre de rappels actuellement enregistrés sur la vue. |

## Entrée et export

| Méthode | Comportement |
|---|---|
| `handle_input_event(event, cx)` | Fait passer un `InputEvent` du noyau dans la machine à états d’interaction multi-panneaux ; renvoie si l’événement a été consommé. |
| `export_svg(options)` | Exporte la dernière scène construite en chaîne SVG autonome ; renvoie `NotRendered` si aucune scène n’a encore été dessinée. |

## Limites

- Cette page couvre uniquement `KLineChartView`. Les types et méthodes du crate `klinegp-core` (données, indicateurs, Overlays, disposition, scène) sont documentés sur [docs.rs/klinegp-core](https://docs.rs/klinegp-core) et dans les guides liés ci-dessous.
- Les utilitaires `*_for_tests` réservés aux tests sont compilés derrière une fonctionnalité de test et sont volontairement omis ici.
- Les signatures ne sont pas développées en ligne ; lorsqu’un type de paramètre est flou, consultez docs.rs pour la signature exacte dans la version actuelle.
- La configuration se fait normalement au moment de la construction via `ChartConfig` ; les setters d’exécution (`set_theme_overrides`, `set_locale`, `set_display_options`, `set_chart_style`, `set_hotkeys`, ...) renvoient `false` quand la valeur ne change pas réellement.
- `push_tick`, `push_bar` et `set_hotkeys` ne demandent pas eux-mêmes de redessin ; l’hôte planifie la trame suivante pour les ticks en temps réel ou les barres complètes et configure la correspondance des touches pour les raccourcis.
- `link_group()` / `set_link_group()` n’existent que dans la `KLineChartView` GPUI ; la TUI n’a pas de chaînage. Les fonctions `marker_store` sont des fonctions libres, pas des méthodes de la vue.
- La persistance de l’espace de travail est réservée à GPUI. La TUI expose l’API hôte symétrique `time_zone()` / `set_time_zone(zone) -> bool` (l’image rendue suivante reconstruit sa scène avec la nouvelle zone), mais n’a ni stockage d’espace de travail ni sélecteur de fuseau interactif ; aucun des deux moteurs n’ajoute de sélecteur de fuseau horaire.

## Voir aussi

- [Intégration des données](data-integration.md) — comportement du chargeur, des ticks et du changement derrière les méthodes de données.
- [Indicateurs](indicators.md) — catalogue intégré, légendes et boîtes de dialogue de paramètres.
- [Dessin et Overlays](overlays.md) — outils Overlay, style et persistance d’`overlay_store`.
- [Fonctionnalités](capabilities.md) — la surface fonctionnelle complète et les limites connues.
- [Interaction et raccourcis](interaction.md) — règles de synchronisation de `ChartLinkGroup` et liaisons de marqueur par défaut `[`/`]`.
- [Marqueurs d’événements](markers.md) — panneaux, formes, statistiques et `marker_store` des marqueurs.
