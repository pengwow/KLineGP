---
title: Événements
description: Les 13 variantes de ChartEvent (douze événements du lot d’état plus CustomHotkey), ordre de diffusion fixe, ChartEventListener et sémantique de référence des abonnements dynamiques.
---

# Événements

KLineGP notifie le code hôte via 13 variantes de `ChartEvent`. Douze signalent des changements d’état public et forment le lot d’état à ordre fixe, diffusé de façon synchrone après l’application du changement pour offrir un snapshot cohérent. La 13e, `CustomHotkey { id: SmolStr }`, est un événement d’action diffusé séparément lorsqu’un raccourci personnalisé correspond. Les événements ne portent que des valeurs publiques, jamais d’entité ni de référence mutable. `ChartEvent` est `#[non_exhaustive]` : tout `match` hors de son crate doit inclure une branche `_`.

## Modèle d’événements

- La charge d’un `ChartEvent` ne contient que des valeurs publiques : valeurs d’état modifiées pour les événements d’état, ou `id` de l’action liée (`SmolStr`, réexporté par `klinegp` et `klinegp-gpui`) pour `CustomHotkey`. Jamais de `KLineChartView`, de handle d’entité ni de référence mutable.
- Une opération peut produire plusieurs événements (par exemple, ajouter un Overlay peut modifier à la fois la liste et la sélection). Ils sont diffusés dans un ordre fixe.
- Quand aucun callback d’écouteur n’est enregistré, la vue n’effectue ni instantané ni comparaison, il n’y a donc aucune surcharge sur le chemin d’inactivité.
- Les événements du lot d’état ne partent qu’après un changement réel : affecter une valeur égale ou lancer une requête sans effet (`ToggleFullscreen` dans une fenêtre de bureau, `RedrawCanvas` hors Web) n’émet rien. `CustomHotkey` est une notification d’action pure, émise à chaque pression correspondante sans comparaison de snapshots.

## Événements

| Variante | Charge utile | Moment d’émission |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | Le viewport, l’indicateur de suivi automatique, la plage visible principale ou la longueur de série ont changé. `range` est la plage visible de `PaneId(0)` overscan compris et vaut `None` avant disposition ; `bar_count` inclut une barre en formation. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | L’état aimanté du réticule a changé, y compris quand il est remis à `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | La liste d’Overlays, les ancrages, le style, le verrouillage ou la visibilité ont changé. La charge utile est une copie de chaque Overlay, y compris masqués et verrouillés, dans l’ordre de l’hôte. Les changements portant uniquement sur la sélection ou l’outil actif ne l’émettent pas. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | L’Overlay sélectionné a changé, y compris la désélection. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | L’outil de dessin actif a changé, y compris le retour au mode sélection (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | La liste de marqueurs a réellement changé via `replace_markers` ou `clear_markers`. La charge utile est une copie de tous les marqueurs dans l’ordre de l’hôte. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | L’état d’aperçu au survol ou de détail épinglé a changé, y compris quand il est effacé. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | Le statut d’abonnement temps réel a réellement changé : démarrage ou arrêt, succès ou échec de l’abonnement, fermeture du canal de mises à jour, ou nettoyage automatique par un chargement, un changement ou un remplacement de données. Émis une seule fois par changement réel de statut. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | La disposition configurée des panneaux a réellement changé. Elle compare le nombre et l’ordre des panneaux, `id`, `kind` et `height_ratio` de chaque panneau, ainsi que le panneau maximisé ; les changements portant uniquement sur `y_axes` ou `indicators` ne la déclenchent pas. `panes` est la disposition configurée complète, même lorsqu’un panneau est maximisé, et `maximized` signale séparément le panneau temporairement maximisé. Déclenchée par `create_indicator_pane` / `create_registered_indicator_pane`, `set_pane_height_ratio` en cas de succès, `remove_indicator` (y compris la suppression automatique d’un panneau d’indicateur), `remove_pane`, `set_pane_maximized`, et à la fin d’un glisser de séparateur lorsqu’un ratio a réellement changé. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Une action de zoom ou de défilement a réellement modifié le viewport horizontal. Diffusée après les événements d’état (après `VisibleRangeChanged`), un événement par action. `ViewportActionKind` est `{ Zoom, Scroll }` : le zoom à la molette est `Zoom` sur le panneau visible touché par le pointeur ; le clavier `Plus`/`Minus` est `Zoom` et les flèches gauche/droite / `PageUp` / `PageDown` / `Home` / `End` sont `Scroll` sur le premier panneau visible de la disposition effective ; le glisser gauche pour défiler est `Scroll` sur le panneau où le bouton a été enfoncé, même si le pointeur traverse les panneaux (repli sur le panneau touché) ; le programmatique `zoom_at_*` est `Zoom` et `scroll_*` / `scroll_to_real_time` est `Scroll` sur le panneau indiqué ou le premier panneau visible de la disposition effective. `set_viewport` ne la déclenche jamais ; les no-ops, cibles invalides, interrupteurs désactivés et entrées hors du tracé ne déclenchent rien ; un changement uniquement d’`auto_follow` n’est pas une action de viewport. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | L’utilisateur clique avec le bouton gauche sur une bougie du panneau principal : le panneau de prix principal doit être visible, l’enfoncement et le relâchement doivent toucher le même emplacement de bougie principal et le même panneau, et le pointeur ne doit pas se déplacer de plus de `DRAG_START_THRESHOLD_PX` (3 px logiques). `data_index` est l’index d’emplacement de bougie arrondi dans `[0, len)` sans borne forcée et inclut une barre en formation ; `bar` est lu dans la `Series` courante au moment de l’événement et correspond à `Series::get(data_index)`. Les zones vides, la marge droite, l’axe des prix, les autres panneaux, les touchers de légende, les touchers d’Overlay, un outil ou une session Overlay actif, les bulles de marqueur, la barre d’outils Overlay, la boîte de dialogue de paramètres d’indicateur, le menu groupé, le panneau de style et leurs popups, la bannière de nouvelle tentative, les séparateurs, un marqueur actif et un panneau principal masqué ne déclenchent rien. Le zoom ou le défilement désactivé ne supprime pas la notification de clic. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | L’utilisateur a terminé un glisser de séparateur de panneau (relâchement de la souris, sortie de la souris qui termine le glisser, ou perte de focus). Émise exactement une fois par glisser ; `divider_index` correspond à `resizing_divider()` et `left` / `right` sont les ids des panneaux adjacents au début du glisser. Aucun `PanesChanged` n’est émis pendant le glisser ; à la fin, `PanesChanged` vient d’abord uniquement si un ratio a réellement changé, puis `PaneDividerDragged`. Un relâchement sans mouvement n’émet que `PaneDividerDragged` ; une fin ou une annulation programmatique ne l’émet pas. |
| `CustomHotkey` | `{ id: SmolStr }` | Combinaison `CustomHotkeyBinding` (`with_custom_binding`) correspondante (non consommée par l’UI modale ou `with_binding`). Diffusée à part ; hors du lot de snapshots. |

## Ordre de diffusion et règles

- L’ordre fixe du lot d’état est `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged` (inchangé pour ce lot). Dans la déclaration de l’énum, `CustomHotkey` suit immédiatement `PaneDividerDragged` en tant que 13e variante ; il est diffusé séparément et n’entre jamais dans cet ordre de snapshots.
- L’ordre relatif des cinq événements d’origine est inchangé. Les deux événements de marqueurs sont ajoutés après `OverlayToolChanged`, d’abord `MarkersChanged` puis `MarkerInteractionChanged`.
- `RealtimeStatusChanged` est ajouté après les sept types d’événements existants et n’est émis que lorsque `RealtimeStatus` change réellement (y compris les échecs et la fermeture du canal). Un lot de mises à jour temps réel vidé depuis un abonnement est appliqué dans l’ordre d’arrivée et émet ses événements une seule fois à la fin du lot, pas à chaque mise à jour.
- `PanesChanged` est ajouté après `RealtimeStatusChanged`. Il compare le nombre et l’ordre des panneaux de la disposition complète, l’id, le kind et le `height_ratio` de chaque panneau, ainsi que le panneau maximisé, en ignorant les changements portant uniquement sur `y_axes` et `indicators`. Sa charge utile est la disposition configurée complète, même en mode maximisé, et `maximized` est signalé séparément.
`ViewportAction`, `CandleBarClicked` et `PaneDividerDragged` sont des événements d’action placés après tous les événements d’état dans le lot de snapshots. `CustomHotkey` est lui aussi une notification d’action et non un diff d’état : il part immédiatement à la correspondance d’un raccourci `with_custom_binding` (après les contrôles intégrés/modaux et `with_binding`).
- Un glisser de séparateur n’émet aucun `PanesChanged` pendant le glisser. Au relâchement, à la sortie de la souris qui termine le glisser ou à la perte de focus, il émet d’abord `PanesChanged` si un ratio a réellement changé, puis exactement un `PaneDividerDragged` ; un relâchement sans mouvement n’émet que `PaneDividerDragged`. Une fin ou une annulation programmatique termine le glisser sans `PaneDividerDragged`.
- `CandleBarClicked` n’est émis qu’après un clic gauche qui passe les contrôles de seuil et de même emplacement et touche le panneau de prix principal visible ; `data_index` inclut la barre en formation et `bar` correspond à la série courante au moment de l’événement. Aucune nouvelle API publique n’est ajoutée pour les notifications de clic et de viewport.
La diffusion est synchrone et suit l’ordre d’enregistrement des écouteurs pour les abonnements `subscribe_chart_events` comme pour `ChartEventListener::on_chart_event` (via `set_config_view_callback`), y compris `CustomHotkey`.
- Les callbacks doivent revenir rapidement et ne doivent pas modifier la vue courante de façon synchrone ni déclencher une mise à jour réentrante de la même entité.
- L’instantané d’événements ne stocke que la révision des marqueurs et les ids de marqueur survolé/actif, ainsi un hôte qui n’a jamais appelé `replace_markers` ne reçoit aucun événement de marqueur.

## Écouteurs et abonnements

`ChartEventListener` est une table de callbacks clonable. Les clones partagent la même table, ainsi ajouter ou retirer des gestionnaires sur un clone affecte la copie installée sur une vue. L’exception est `with_handler` : il construit un nouvel écouteur ne contenant que ce gestionnaire et laisse l’écouteur d’origine et ses clones intacts.

| Méthode | Comportement |
|---|---|
| `ChartEventListener::new()` | Crée un écouteur vide qui ne reçoit aucun événement. |
| `with_handler(handler)` | Renvoie un nouvel écouteur contenant uniquement ce gestionnaire ; l’écouteur d’origine et ses clones ne sont pas modifiés. |
| `add_handler(handler)` | Ajoute un callback `Fn(&ChartEvent) + Send + Sync` et renvoie son `ChartEventSubscriptionId`. Enregistrer deux fois le même callback produit des ids différents et l’appelle deux fois. |
| `remove_handler(id)` | Supprime un callback ; renvoie `false` pour un id inconnu ou déjà supprimé. |
| `clear_handlers()` | Supprime chaque callback et renvoie combien ont été supprimés. Les ids d’abonnement restent monotones et ne sont jamais réutilisés. |
| `handler_count()` | Nombre de callbacks actuellement enregistrés. |
| `has_handler()` | Indique si au moins un callback est enregistré. |
| `dispatch(&ChartEvent)` | Diffuse un événement de façon synchrone à l’instantané des callbacks ; sans effet pour un écouteur vide. |

La vue enveloppe ces primitives avec des API d’abonnement qui maintiennent aussi la référence d’événements :

| Méthode de la vue | Comportement |
|---|---|
| `event_listener()` | Renvoie une référence à l’écouteur courant. |
| `set_event_listener(listener)` | Installe, remplace ou efface l’écouteur. Renvoie `false` quand la même table partagée ou un écouteur également vide est déjà installé. Un nouvel écouteur non vide démarre avec l’état courant comme référence. |
| `subscribe_chart_events(handler)` | Ajoute un callback à l’écouteur de la vue et renvoie son `ChartEventSubscriptionId`. Le premier callback installe la référence à ce moment-là. |
| `unsubscribe_chart_events(id)` | Supprime un abonnement ; renvoie `false` pour un id inconnu. Supprimer le dernier callback écarte la référence. |
| `clear_chart_event_subscriptions()` | Supprime tous les callbacks de la vue et renvoie combien ont été supprimés. La référence est écartée. |
| `chart_event_subscription_count()` | Nombre de callbacks actuellement enregistrés sur la vue. |

- Installer un écouteur ou ajouter le premier abonnement utilise l’état courant comme référence. Les changements historiques ne sont pas rejoués.
- Supprimer le dernier callback écarte la référence. L’abonnement suivant part de l’état à ce moment-là et n’émet pas les changements survenus pendant la lacune.
- Pour l’ajout et la suppression dynamiques, préférez les API d’abonnement de la vue plutôt que la mutation de l’écouteur partagé renvoyé par `event_listener()`, car cette dernière contourne la réinitialisation de la référence.
- Les ids d’abonnement sont attribués de façon monotone par l’écouteur, ne sont jamais réutilisés après suppression et n’ont de sens que pour l’écouteur qui les a émis.

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::PaneDividerDragged { pane_id, split_ratio } => {
            println!("pane {pane_id} split -> {split_ratio:.3}");
        }
        ChartEvent::CustomHotkey { id } => {
            // Standalone application hotkey event; id is a SmolStr.
            println!("custom hotkey: {id}");
        }
        _ => {} // ChartEvent is #[non_exhaustive]; keep a wildcard arm outside its crate.
    }
});

view.unsubscribe_chart_events(subscription);
```

## Limites

- `ChartEvent` compte 13 variantes : douze types d’événements du lot d’état plus `CustomHotkey` pour les raccourcis applicatifs. Aucun domaine séparé pour des interactions plus fines, les thèmes ou les mises à jour d’indicateurs.
- Les priorités, filtres conditionnels, temporisations et files asynchrones ne sont pas pris en charge ; les callbacks s’exécutent de façon synchrone dans l’appel émetteur.
- Il n’existe pas d’abonnement générique : un callback reçoit chaque événement et doit filtrer les variantes qui l’intéressent.
- Les charges utiles d’événements ne contiennent que des valeurs d’état public ; elles n’exposent ni la vue, ni la scène, ni des poignées mutables.
- Les callbacks ne doivent pas modifier la vue ni déclencher de mises à jour réentrantes de façon synchrone ; planifiez ce travail pour une image ultérieure.

## Voir aussi

- [Intégration](embedding.md) — monter une vue, connecter un écouteur d’événements et câbler l’état de l’hôte.
- [Marqueurs d’événements](markers.md) — données de marqueurs, interaction et les deux variantes d’événement de marqueur.
- [Dessin et Overlays](overlays.md) — opérations sur les Overlays qui déclenchent `OverlaysChanged`, `SelectionChanged` et `OverlayToolChanged`.
- [Référence de l’API View](api-view.md) — les méthodes d’abonnement aux événements dans la référence groupée de la vue.
