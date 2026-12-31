---
title: Événements
description: Les seize variantes de ChartEvent (dix événements du lot d’état, événements de geste/action, CustomHotkey et les deux événements d’édition de texte par fenêtre modale de l’hôte), ordre de diffusion fixe, ChartEventListener et sémantique de référence des abonnements dynamiques.
---

# Événements

KLineGP notifie le code hôte via 16 variantes de `ChartEvent`. Dix variantes signalent des changements d’état public et forment le lot d’état à ordre fixe, diffusé de façon synchrone après que la vue a appliqué un changement, afin que les callbacks observent un instantané cohérent. `ViewportAction`, `CandleBarClicked` et `PaneDividerDragged` sont des événements de geste/action ajoutés après les événements d’état ; `CustomHotkey` est diffusé séparément lorsqu’une liaison de raccourci personnalisé correspond ; `OverlayTextEditRequested` et `OverlayTextEditClosed` ferment la boucle d’édition de texte par fenêtre modale de l’hôte. Les événements ne portent que des valeurs publiques, jamais d’entité ni de référence mutable. `ChartEvent` est `#[non_exhaustive]`, donc tout `match` hors de son crate doit inclure une branche `_`.

## Modèle d’événements

- La charge d’un `ChartEvent` ne contient que des valeurs publiques : valeurs d’état modifiées pour les événements d’état, ou `id` de l’action liée (`SmolStr`, réexporté par `klinegp` et `klinegp-gpui`) pour `CustomHotkey`. Elle ne contient jamais de `KLineChartView`, de handle d’entité ni de référence mutable.
- Une opération peut produire plusieurs événements (par exemple, ajouter un Overlay peut modifier à la fois la liste et la sélection). Ils sont diffusés dans un ordre fixe.
- Quand aucun callback d’écouteur n’est enregistré, la vue n’effectue ni instantané ni comparaison, il n’y a donc aucune surcharge sur le chemin d’inactivité.
- Les événements du lot d’état ne partent qu’après un changement réel : affecter une valeur égale ou lancer une requête sans effet ne produit aucun événement. Les événements d’action (`CustomHotkey`, `OverlayTextEditRequested`, `OverlayTextEditClosed`) sont des notifications émises lors de l’opération déclenchante sans comparaison d’instantanés d’état.

## Événements

| Variante | Charge utile | Moment d’émission |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | Le viewport, l’indicateur de suivi automatique, la plage visible principale ou la longueur de série ont changé. `range` est la plage visible de `PaneId(0)` overscan compris et vaut `None` avant disposition ; `bar_count` inclut une barre en formation. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | L’état aimanté du réticule a changé, y compris quand il est remis à `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | La liste d’Overlays, les ancrages, le style, le texte, le verrouillage ou la visibilité ont changé. La charge utile est une copie de chaque Overlay, y compris masqués et verrouillés, dans l’ordre de dessin. Les changements portant uniquement sur la sélection ou l’outil actif ne l’émettent pas. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | La sélection principale ou multiple a changé, y compris la désélection. `selected_overlays` est ordonné selon l’ordre de dessin ; `selected_overlay` est l’id principal. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | L’outil de dessin actif a changé, y compris le retour au mode sélection (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | La liste de marqueurs a réellement changé via `replace_markers` ou `clear_markers`. La charge utile est une copie de tous les marqueurs dans l’ordre de l’hôte. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | L’état d’aperçu au survol ou de détail épinglé a changé, y compris quand il est effacé et quand la navigation clavier `PreviousMarker`/`NextMarker` sélectionne un marqueur actif. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | Le statut d’abonnement temps réel a réellement changé : démarrage ou arrêt, succès ou échec de l’abonnement, fermeture du canal de mises à jour, ou nettoyage automatique par un chargement, un changement ou un remplacement de données. Émis une seule fois par changement réel de statut. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | La disposition configurée des panneaux a réellement changé. Elle compare le nombre et l’ordre des panneaux, `id`, `kind` et `height_ratio` de chaque panneau, ainsi que le panneau maximisé ; changer uniquement `y_axes` ou `indicators` ne la déclenche pas. `panes` est la disposition configurée complète, même lorsqu’un panneau est maximisé, et `maximized` signale séparément le panneau temporairement maximisé. |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | La disponibilité ou la profondeur des piles de l’historique d’édition des Overlays a changé après une édition, une annulation, un rétablissement, un effacement ou une restauration d’espace de travail. Les bits de capacité indiquent seulement des piles non vides et n’incluent pas les blocages transitoires tels qu’une boîte de dialogue de paramètres, une édition de texte ou un geste au pointeur. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Une action de zoom ou de défilement a réellement changé la fenêtre d’affichage horizontale. Diffusé après les événements d’état (après `VisibleRangeChanged`), un événement par action. `ViewportActionKind` est `{ Zoom, Scroll }`. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | L’utilisateur clique avec le bouton gauche sur une bougie du panneau principal : l’appui et le relâchement doivent toucher le même emplacement de bougie principal et le même panneau à moins de `DRAG_START_THRESHOLD_PX` (3 px logiques). `data_index` inclut une barre en formation et `bar` correspond à la `Series` courante au moment de l’événement. Les zones vides, les axes, les autres panneaux, les touchers de légende/Overlay/marqueur/barre d’outils/dialogue/popup, un séparateur et un outil ou une session Overlay actif n’émettent rien. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | L’utilisateur a terminé un glisser de séparateur de panneau (relâchement de la souris, sortie de la souris qui termine le glisser, ou perte de focus). Émise exactement une fois par glisser ; `divider_index` correspond à `resizing_divider()` et `left` / `right` sont les ids des panneaux adjacents au début du glisser. Aucun `PanesChanged` n’est émis pendant le glisser ; à la fin, `PanesChanged` vient d’abord uniquement si un ratio a réellement changé, puis `PaneDividerDragged`. |
| `CustomHotkey` | `{ id: SmolStr }` | Combinaison `CustomHotkeyBinding` (`with_custom_binding`) correspondante, hors consommation modale/`with_binding`. Diffusée séparément ; hors du lot de snapshots d’état. |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | Le chemin de récupération d’édition de texte par fenêtre modale de l’hôte est entré en édition pour un Overlay textuel existant, visible et non verrouillé (`begin_overlay_text_edit` ou double-clic). La vue attend que l’hôte appelle `commit_overlay_text_edit` ou `cancel_overlay_text_edit` et ne crée pas d’éditeur en ligne. |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | Une session d’édition de texte s’est terminée. `committed: true` uniquement après un commit réussi ayant changé le texte ; l’annulation, un commit inchangé, Échap, un clic extérieur, la suppression/masquage/verrouillage de l’objet et la restauration d’espace de travail émettent `committed: false`. Toujours émis exactement une fois par session, après les éventuels événements d’état de la même opération. |

## Ordre de diffusion et règles

- L’ordre fixe du lot d’état est `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`.
- `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `OverlayTextEditRequested` et `OverlayTextEditClosed` sont des événements d’action ajoutés après les événements d’état de la même opération (pour un commit : `HistoryChanged` et `OverlaysChanged`, puis `OverlayTextEditClosed { committed: true }`). `CustomHotkey` est émis séparément lorsqu’un raccourci `with_custom_binding` correspond.
- Un glisser de séparateur n’émet aucun `PanesChanged` pendant le glisser. Au relâchement, à la sortie de la souris qui termine le glisser ou à la perte de focus, il émet d’abord `PanesChanged` si un ratio a réellement changé, puis exactement un `PaneDividerDragged` ; un relâchement sans mouvement n’émet que `PaneDividerDragged`. Une fin ou une annulation programmatique termine le glisser sans `PaneDividerDragged`.
- Tant qu’une édition de texte attend l’hôte, Échap/clic extérieur annulent et émettent un `OverlayTextEditClosed { committed: false }` ; la perte de focus conserve l’état d’édition pour que la fenêtre modale de l’hôte puisse valider ou annuler, et les autres gestes sont bloqués. La suppression, le masquage ou le verrouillage d’objet annule l’édition dans le même lot que les `OverlaysChanged`/`SelectionChanged` résultants. Une restauration d’espace de travail réussie vide l’historique d’édition et émet `HistoryChanged`, `OverlaysChanged`/`SelectionChanged` selon le cas, puis `OverlayTextEditClosed { committed: false }` si une édition était en attente. Une restauration échouée ne change rien et n’émet rien.
- La diffusion est synchrone et suit l’ordre d’enregistrement des écouteurs pour les abonnements `subscribe_chart_events` comme pour les gestionnaires `ChartEventListener`, y compris `CustomHotkey`.
- Les callbacks doivent revenir rapidement et ne doivent pas modifier la vue courante de façon synchrone ni déclencher une mise à jour réentrante de la même entité.
- L’instantané d’événements ne stocke que la révision des marqueurs et les ids de marqueur survolé/actif, ainsi un hôte qui n’a jamais appelé `replace_markers` ne reçoit aucun événement de marqueur.

## Marqueurs, navigation clavier et vues liées

- 0.8.0 conserve les mêmes 16 variantes de `ChartEvent`. `MarkersChanged` porte les valeurs `ChartMarker` complètes, de sorte que sa charge utile inclut le nouveau champ `pane` et le `style` `{ color, shape }` ; aucune nouvelle sorte d’événement de marqueur n’existe.
- La navigation clavier des marqueurs (`HotkeyAction::PreviousMarker` / `NextMarker`, par défaut `[`/`]`) sélectionne un marqueur actif, efface le survol et émet exactement un `MarkerInteractionChanged` via le chemin normal du lot d’état. Elle n’émet jamais `MarkersChanged`, `SelectionChanged`, `ViewportAction` ni `HistoryChanged` ; sans cible navigable, la touche n’est pas consommée et rien n’est émis. Les marqueurs sans `MarkerDetail` ne sont jamais des cibles de navigation.
- Un `ChartLinkGroup` n’ajoute pas de variante d’événement. Après un changement local de viewport ou de réticule, la vue source termine sa propre mise à jour d’état et émet d’abord ses propres événements ; les pairs du groupe appliquent ensuite l’état lié via leur chemin interne normal et chacun émet ses propres événements existants `VisibleRangeChanged` / `CrosshairChanged`, exactement comme pour un changement local (les changements de viewport et de réticule d’une même manche liée fusionnent en un seul lot d’état, `VisibleRangeChanged` avant `CrosshairChanged`). L’application liée n’émet jamais `ViewportAction`, ne rediffuse jamais vers la source et ne déclenche jamais de boucle de rétroaction.
- L’état lié n’est pas transporté dans les charges utiles d’événements : `ChartLinkGroup` est un handle côté hôte (non sérialisé, absent de `workspace_store`, hors de `ChartEvent`). Les événements d’un pair sont diffusés de façon synchrone pendant l’opération de la source, la règle existante s’applique donc : un callback ne doit pas modifier la vue de façon synchrone ni déclencher une mise à jour réentrante de la même entité.
- La TUI n’a ni navigation de marqueur par `HotkeyAction` ni `ChartLinkGroup` ; aucun des deux mécanismes ne change l’ensemble d’événements dans le moteur de rendu terminal.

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
        ChartEvent::CrosshairChanged { .. } => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::HistoryChanged { can_undo, .. } => {
            println!("can undo: {can_undo}");
        }
        ChartEvent::OverlayTextEditRequested { overlay, current_text } => {
            // Open the host modal with current_text and later call commit/cancel.
            println!("edit {overlay:?}: {current_text}");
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

- `ChartEvent` compte 16 variantes, inchangées en 0.8.0 : dix types d’événements du lot d’état, trois événements de geste/action (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey` et les deux événements d’édition de texte par fenêtre modale de l’hôte. Aucun domaine séparé pour des interactions plus fines, les thèmes, les mises à jour d’indicateurs, la navigation des marqueurs, l’état des vues liées ou l’appartenance au groupe de chaînage.
- Les priorités, filtres conditionnels, temporisations et files asynchrones ne sont pas pris en charge ; les callbacks s’exécutent de façon synchrone dans l’appel émetteur.
- Il n’existe pas d’abonnement générique : un callback reçoit chaque événement et doit filtrer les variantes qui l’intéressent.
- Les charges utiles d’événements ne contiennent que des valeurs d’état public ; elles n’exposent ni la vue, ni la scène, ni des poignées mutables.
- Les callbacks ne doivent pas modifier la vue ni déclencher de mises à jour réentrantes de façon synchrone ; planifiez ce travail pour une image ultérieure.

## Voir aussi

- [Intégration](embedding.md) — monter une vue, connecter un écouteur d’événements et câbler l’état de l’hôte.
- [Marqueurs d’événements](markers.md) — données de marqueurs, panneaux, formes, navigation clavier et les deux variantes d’événement de marqueur.
- [Dessin et Overlays](overlays.md) — opérations sur les Overlays qui déclenchent `OverlaysChanged`, `SelectionChanged`, `HistoryChanged`, `OverlayTextEditRequested` et `OverlayTextEditClosed`.
- [Référence de l’API View](api-view.md) — les méthodes d’abonnement aux événements dans la référence groupée de la vue.
