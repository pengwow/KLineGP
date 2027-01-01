---
title: Interaction et raccourcis
description: Interaction avec le pointeur, la molette et le clavier, liaisons de raccourcis par défaut, navigation clavier des dialogues et barres d’outils, et priorité des interactions.
---

# Interaction et raccourcis

Cette page décrit comment le graphique réagit une fois qu’il a le focus : entrées souris, molette et clavier, les liaisons de raccourcis par défaut, la façon dont les dialogues, menus et marqueurs d’événements prennent la priorité, et ce que l’hôte doit fournir. L’hôte possède la fenêtre, le focus et la capture du pointeur ; KLineGP n’enregistre aucun raccourci global et ne traite les entrées qu’à l’intérieur des limites du graphique focalisé.

## Pointeur et molette

- Le bouton gauche sert à sélectionner, placer et glisser. Sur le panneau principal, le déplacement ne commence qu’après que le pointeur s’est déplacé de plus de `DRAG_START_THRESHOLD_PX = 3.0` px logiques, de sorte qu’un clic ne se transforme pas accidentellement en glissement.
- Le zoom à la molette utilise `WHEEL_ZOOM_SENSITIVITY = 0.002` ; le facteur de zoom est exponentiel par rapport au delta de molette.
- Le mouvement du pointeur met à jour le réticule, qui s’aimante à une barre et émet `CrosshairChanged`.
- Cliquer sur une entrée de légende bascule la visibilité de cette sortie d’indicateur ; l’entrée de paramètres de la légende ouvre le dialogue de paramètres.
- Un séparateur de panneau peut être glissé quand l’appui tombe dans la tolérance de ciblage du séparateur ; `resizing_divider()` signale le glissement actif d’un séparateur.
- Le placement, la sélection, le glissement global, l’édition des poignées d’ancrage et le comportement de verrouillage/masquage des Overlays sont couverts dans [Dessin et Overlays](overlays.md) ; le survol et l’épinglage au clic des marqueurs dans [Marqueurs d’événements](markers.md).
- Le modificateur principal de la plateforme (Command sur macOS, Control ailleurs) plus un clic bascule un Overlay dans la sélection sans le glisser ; Shift+glisser sur une zone vide du tracé trace un rectangle de sélection et sélectionne les objets visibles au relâchement ; glisser n’importe quel objet sélectionné non verrouillé déplace le groupe ensemble.
- Tant qu’une édition de texte attend l’écriture de retour par fenêtre modale de l’hôte, Échap l’annule, un clic à l’extérieur l’annule et est consommé, la perte de focus conserve l’état d’édition pour que la fenêtre modale de l’hôte puisse valider ou annuler, et les autres gestes pointeur/molette/clavier sont bloqués ; voir [Dessin et Overlays](overlays.md).
- Un clic à l’extérieur du menu groupé déroulé le replie ; le panneau de style, le dialogue de paramètres et le menu groupé déroulé prennent le pas sur les clics dans le graphique.
- `CandleBarClicked` est émis pour un clic gauche qui touche une bougie du panneau principal : le panneau de prix principal doit être visible, l’appui et le relâchement doivent toucher le même emplacement de bougie principal et le même panneau, et le pointeur ne doit pas bouger de plus de `DRAG_START_THRESHOLD_PX` (3 px logiques) ; désactiver le zoom ou le défilement ne supprime pas la notification de clic. Les zones vides, les axes, la légende, un outil/une session Overlay active, les bulles de marqueur, la barre d’outils Overlay, le dialogue de paramètres, les popups du menu groupé/panneau de style, la bannière de nouvelle tentative, un séparateur, un marqueur actif et un panneau principal masqué ne l’émettent pas.
- Le zoom à la molette et le défilement par glissement gauche émettent `ViewportAction` après les événements d’état (après `VisibleRangeChanged`) lorsqu’ils changent réellement le viewport. Le zoom à la molette est `Zoom` sur le panneau visible touché par le pointeur ; le glissement gauche est `Scroll` sur le panneau où le bouton a été enfoncé (repli sur le panneau touché). Le clavier `Plus`/`Minus` émet `Zoom`, les flèches gauche/droite / `PageUp` / `PageDown` / `Home` / `End` émettent `Scroll` sur le premier panneau visible de la disposition effective ; `ViewportActionKind` est `{ Zoom, Scroll }`. Les interrupteurs désactivés et les gestes sans effet n’émettent aucune `ViewportAction`.
- Le glissement d’un séparateur de panneau n’émet aucun `PanesChanged` pendant le glissement ; au relâchement, à la sortie de la souris qui termine le glissement ou à la perte de focus, il émet d’abord `PanesChanged` uniquement si un ratio a changé, puis exactement un `PaneDividerDragged` (`divider_index` correspond à `resizing_divider()`). Un relâchement sans mouvement n’émet que `PaneDividerDragged`.

## Interrupteurs de zoom et de défilement à l’exécution

`ChartConfig.zoom_enabled` et `ChartConfig.scroll_enabled` valent tous deux `true` par défaut et ne conditionnent que les gestes et actions de raccourci de l’utilisateur :

- `zoom_enabled` : la molette de la souris et les actions `HotkeyAction::ZoomIn` / `ZoomOut`, y compris les liaisons personnalisées.
- `scroll_enabled` : le défilement par glissement gauche, la navigation clavier avec flèches / `PageUp` / `PageDown` / `Home` / `End` et les actions `HotkeyAction::Scroll*`, y compris `ScrollToRealTime`.
- Quand un interrupteur est désactivé, l’entrée correspondante ne change ni la fenêtre d’affichage ni le suivi automatique, et sans session Overlay active elle est renvoyée non consommée. Les appels programmatiques `zoom_at_*`, `scroll_*` et `set_viewport` fonctionnent toujours. Désactiver le zoom ou le défilement ne désactive que les gestes correspondants et n’annule pas la notification `CandleBarClicked`.
- La priorité de la boîte de paramètres, de la barre d’outils, du dessin et du glissement des Overlays, des marqueurs et du glissement des séparateurs reste inchangée.
- Lisez les valeurs courantes avec `zoom_enabled()` / `scroll_enabled()` et modifiez-les avec `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)`. Les setters n’écrivent que la configuration : ils ne redessinent pas, n’invalident pas le cache de scène et n’effacent ni le réticule, ni la sélection, ni l’outil actif ; pour une valeur égale, ils renvoient `false`.

## Raccourcis clavier

Les raccourcis utilisent des touches normalisées et un ensemble fixe d’actions. L’énumération des touches sépare les touches nommées des caractères imprimables afin que les noms physiques de touches n’entrent jamais dans la configuration.

### Touches de raccourci

| Variante `HotkeyKey` | Touche normalisée |
|---|---|
| `Character(char)` | Un seul caractère ASCII imprimable ; les lettres sont mises en minuscules. |
| `ArrowLeft` | Flèche gauche. |
| `ArrowRight` | Flèche droite. |
| `ArrowUp` | Flèche haut. |
| `ArrowDown` | Flèche bas. |
| `Home` | Home. |
| `End` | End. |
| `PageUp` | PageUp. |
| `PageDown` | PageDown. |
| `Plus` | `+` ou `=`. |
| `Minus` | `-` ou `_`. |
| `Escape` | Échap. |
| `Delete` | Suppr. |
| `Backspace` | Retour arrière. |
| `Enter` | Entrée ou Return. |
| `Tab` | Tab. |
| `Space` | Barre d’espace. |

### Actions de raccourci

| Variante `HotkeyAction` | Comportement |
|---|---|
| `ScrollLeft` | Défile d’un petit pas vers la gauche (défaut Gauche). |
| `ScrollRight` | Défile d’un petit pas vers la droite (défaut Droite). |
| `ScrollPageUp` | Défile d’une page vers la gauche (défaut PageUp). |
| `ScrollPageDown` | Défile d’une page vers la droite (défaut PageDown). |
| `ScrollToStart` | Va à la position autorisée la plus à gauche (défaut Home). |
| `ScrollToEnd` | Va à la position la plus à droite en suivi automatique (défaut End). |
| `ScrollToRealTime` | Revient à la position la plus récente et réactive le suivi automatique. |
| `ZoomIn` | Zoome autour du centre de la zone de tracé (défaut `+`/`=`). |
| `ZoomOut` | Dézoome autour du centre de la zone de tracé (défaut `-`/`_`). |
| `Cancel` | Annule l’interaction courante ou efface le réticule (défaut Échap). |
| `DeleteSelectedOverlay` | Action héritée : supprime l’Overlay sélectionné principal lorsqu’il n’est pas verrouillé. Conservée pour le code hôte existant ; aucune liaison par défaut en 0.7.0. |
| `CopySelectedOverlays` | Copie tous les Overlays sélectionnés dans le presse-papiers de la vue (défaut platform primary+C). |
| `CutSelectedOverlays` | Copie et supprime atomiquement tous les Overlays sélectionnés non verrouillés ; une sélection mixte avec verrouillage est rejetée (défaut platform primary+X). |
| `PasteOverlays` | Colle le presse-papiers de la vue avec la règle `PasteOffset::Auto` (défaut platform primary+V). |
| `DuplicateSelectedOverlays` | Duplique la sélection avec un décalage temporel fixe (défaut platform primary+D). |
| `SelectAllOverlays` | Sélectionne tous les Overlays visibles (défaut platform primary+A). |
| `DeleteSelectedOverlays` | Supprime tous les Overlays sélectionnés non verrouillés en une seule entrée d’historique (défaut Delete et Backspace). |
| `ToggleTheme` | Bascule entre les thèmes de base sombre et clair en conservant les surcharges. |
| `PreviousMarker` | Sélectionne le marqueur d’événement navigable précédent (ordre par heure d’ancrage, avec bouclage) ; défaut `[`. Ne consomme la touche que lorsqu’une cible existe. |
| `NextMarker` | Sélectionne le marqueur d’événement navigable suivant (ordre par heure d’ancrage, avec bouclage) ; défaut `]`. Ne consomme la touche que lorsqu’une cible existe. |
| `Suppress` | Avale la touche sans exécuter d’action. |

### Liaisons par défaut

Avec les touches intégrées activées et sans liaison personnalisée, le graphique mappe les touches ainsi :

| Touche | Action par défaut |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus` (`+`/`=`) | `ZoomIn` |
| `Minus` (`-`/`_`) | `ZoomOut` |
| `Escape` | `Cancel` : annule l’interaction, ferme les menus et dialogues et efface le réticule. |
| Platform primary+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`. Le modificateur principal de la plateforme est Command sur macOS et Control ailleurs. |
| `Delete` / `Backspace` | `DeleteSelectedOverlays` : supprime tous les Overlays sélectionnés non verrouillés en une seule entrée d’historique ; les sélections verrouillées sont conservées. |
| `[` | `PreviousMarker` : sélectionne le marqueur placé précédent doté d’une carte de détail. |
| `]` | `NextMarker` : sélectionne le marqueur placé suivant doté d’une carte de détail. |

`ScrollToRealTime` et `ToggleTheme` n’ont pas de liaison par défaut ; liez-les à des touches via `with_binding`. Il n’existe pas de liaison clavier Annuler/Rétablir par défaut ; les hôtes appellent les API `undo`/`redo` de la vue. Les valeurs par défaut d’édition de la plateforme et les valeurs par défaut `[`/`]` des marqueurs sont résolues comme une couche implicite distincte exposée par `HotkeyBindings::default_bindings()` : `default_action_for(key, modifiers)` l’interroge (en renvoyant `None` quand `builtin_enabled` est faux) et la liste explicite `bindings()` reste vide. L’ordre de résolution est `with_binding` explicite → `with_custom_binding` applicatif → la couche par défaut (touches d’édition de la plateforme et navigation des marqueurs `[`/`]`) tant que `builtin_enabled` est vrai → navigation intégrée du cœur quand `builtin_enabled` est vrai ; `HotkeyBindings::with_builtin_enabled(false)` désactive aussi les valeurs par défaut implicites (appliquez les liaisons renvoyées via `set_hotkeys` ou passez-les via `ChartConfig.hotkeys`), mais un `with_binding` explicite pour `[` ou `]` fonctionne encore car il est vérifié en premier.
- Le défilement au clavier avance de `KEYBOARD_PAN_FRACTION = 0.1` de la largeur de la zone de tracé par pas, et le zoom au clavier multiplie ou divise par `KEYBOARD_ZOOM_FACTOR = 1.2` ; ce sont deux constantes de la machine à états du cœur.

### Liaisons personnalisées et remplacement à l’exécution

- Une liaison associe une `HotkeyKey`, une valeur `Modifiers` et une `HotkeyAction` ; `HotkeyBinding::new(key, modifiers, action)` la construit. La correspondance exige que les cinq indicateurs de modificateur (`control`, `alt`, `shift`, `platform`, `function`) correspondent exactement.
`HotkeyBindings::new()` produit la configuration par défaut. `with_binding` (remplacement de raccourci intégré) associe `key + modifiers` à un `HotkeyAction` intégré ; `custom_bindings()` renvoie les raccourcis d’actions applicatives ajoutés par `with_custom_binding`, et `custom_action_for(key, modifiers)` renvoie le dernier `id` personnalisé correspondant (last-wins : ajouter de nouveau le même `key + modifiers` remplace le précédent).
- `ChartConfig.hotkeys` définit les liaisons initiales ; `hotkeys()` lit la valeur courante et `set_hotkeys(hotkeys) -> bool` la remplace à l’exécution, en renvoyant `false` pour une valeur égale.
Lorsqu’une touche est traitée sur le graphique, l’ordre de résolution est : vérification du focus du graphique → édition clavier du dialogue modal de paramètres / saisie hex du panneau de style / navigation clavier du menu de barre d’outils groupée / Échap des détails de marqueur (quand un marqueur est actif) → liaisons explicites `with_binding` (`action_for` → `execute_hotkey_action`) → liaisons `with_custom_binding` (last-wins) → liaisons par défaut interrogées via `default_action_for` (touches d’édition de la plateforme, navigation des marqueurs `[`/`]`, uniquement tant que `builtin_enabled` est vrai) → navigation intégrée flèches, zoom et Échap régie par `builtin_enabled`. `HotkeyBindings::with_builtin_enabled(false)` coupe la couche par défaut et la navigation intégrée du cœur (`builtin_enabled` lit cet interrupteur) sans couper les remplacements explicites ni les liaisons personnalisées, testés avant cet interrupteur ; appliquez les liaisons via `set_hotkeys` ou `ChartConfig.hotkeys`.

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

### Raccourcis personnalisés de l’application

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }` (dérive `Clone, Debug, PartialEq, Eq`) ; `CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` exige un id UTF-8 non vide et non composé uniquement d’espaces, d’au plus 128 octets (`id` stocke l’identifiant d’action en chaîne, max 128 octets UTF-8). Échec de validation via `HotkeyBindingError` (énum d’erreur `thiserror` : `EmptyId` si id vide ou blanc, `IdTooLong` au-delà de 128 octets).
- `HotkeyBindings::with_custom_binding(binding) -> Self` ajoute une liaison de façon chaînée, `custom_bindings() -> &[CustomHotkeyBinding]` les liste dans l’ordre d’ajout, et `custom_action_for(key, modifiers) -> Option<&SmolStr>` retrouve l’id correspondant. Pour remplacer au lieu d’ajouter, reconstruisez un `HotkeyBindings` à partir de `custom_bindings()`. Ne confondez pas `with_binding(key, modifiers, action)` (remplace un `HotkeyAction` intégré) et `with_custom_binding(binding)` (lie un identifiant d’action applicative émis sous forme d’événement).
- Les liaisons personnalisées fonctionnent même avec `with_builtin_enabled(false)`, car elles passent avant l’interrupteur des raccourcis intégrés. Une correspondance consomme toujours la touche (`stop_propagation`), même sans aucun écouteur enregistré par l’hôte : aucun panic et aucun déplacement du viewport. En cas de correspondance, `ChartEvent::CustomHotkey { id: SmolStr }` est diffusé séparément aux callbacks de `subscribe_chart_events` et aux implémentations de `ChartEventListener`, sans modifier le snapshot d’état du graphique ni entrer dans le lot de comparaison d’état. `klinegp` et `klinegp-gpui` réexportent tous deux `SmolStr`, `CustomHotkeyBinding` et `HotkeyBindingError`.

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### Navigation clavier des marqueurs

- `HotkeyAction::PreviousMarker` (défaut `[`) et `HotkeyAction::NextMarker` (défaut `]`) parcourent les marqueurs qui sont placés dans la disposition de scène la plus récente **et** portent un `MarkerDetail`. Toutes les formes placées (`Bubble`, `Dot`, `Flag`) et tous les panneaux participent ; les marqueurs non placés, ignorés, hors écran ou sans détail ne sont pas candidats.
- Les candidats sont ordonnés par heure d’ancrage (`time_ms`) croissante ; les ex æquo conservent l’ordre de la liste de l’hôte. L’ordre des panneaux, la forme et l’ordre de disposition n’affectent pas l’ordre de navigation. La navigation boucle aux deux extrémités ; avec un seul candidat, les deux directions le sélectionnent.
- Quand `active_marker` est dans l’ensemble des candidats, Suivant sélectionne l’entrée suivante et Précédent la précédente. Sans marqueur actif, ou quand l’id actif est périmé ou absent de l’ensemble, Suivant sélectionne la première entrée et Précédent la dernière.
- La sélection définit `active_marker = Some(id)`, efface `hovered_marker`, incrémente la révision de l’interface (la clé du cache de scène change, donc le prochain préaffichage reconstruit) et demande un nouveau rendu, puis émet exactement un `MarkerInteractionChanged` via le chemin existant des événements de marqueur. Elle n’écrit pas dans l’historique des Overlays et ne modifie ni la fenêtre d’affichage, ni les Overlays, ni l’outil actif, ni le thème, ni la liste des marqueurs.
- Sans scène, sans candidat placé ou sans marqueur doté d’un détail, l’action renvoie `false` et la touche n’est pas consommée, de sorte que le traitement normal continue. La boîte de dialogue de paramètres et la saisie hex du panneau de style consomment l’entrée clavier avant les raccourcis, de sorte que `[`/`]` ne naviguent pas tant qu’ils sont actifs ; avec le menu groupé de la barre d’outils déployé, `[`/`]` naviguent encore (en sélectionnant un marqueur) mais la carte épinglée reste masquée (`marker_cards_allowed` est faux tant que la boîte de dialogue de paramètres, le menu groupé ou le panneau de style est ouvert). Les cartes épinglées suivent les règles existantes `marker_cards_allowed` et de cession des entrées, et le marqueur actif reste sélectionné quand les cartes sont masquées.
- Les liaisons par défaut `[`/`]` résident dans la couche implicite des liaisons par défaut : `default_action_for` les renvoie quand `builtin_enabled` est vrai, `HotkeyBindings::with_builtin_enabled(false)` les désactive (appliqué via `set_hotkeys` ou `ChartConfig.hotkeys`), et un `with_binding` explicite pour la même touche (par exemple remapper `]` sur `PreviousMarker`) remplace le défaut et fonctionne encore quand les valeurs par défaut intégrées sont désactivées. Il n’existe pas d’API d’ouverture/sélection programmatique de marqueur ; configurez les touches via `HotkeyBindings::with_binding` ou envoyez un événement clavier GPUI. Les hôtes TUI n’implémentent pas cette navigation (voir [Terminal TUI](terminal.md)).

## Dialogues, menus et clavier de la barre d’outils groupée

- L’édition dans le dialogue de paramètres prend le pas sur les raccourcis. Tant que le dialogue est ouvert, il accepte la saisie, y compris un signe moins en tête dans un champ vide pour les indicateurs personnalisés, et prend en charge la confirmation, l’annulation et l’affichage des erreurs.
- Quand le menu groupé de la barre d’outils est déroulé et que le conteneur du graphique a le focus, les flèches sans modificateur, `Home`/`End` ou `Tab`/`Shift+Tab` parcourent la surbrillance en attente dans le menu sans déplacer le focus hors du conteneur du graphique ; `Enter`/`Space` valident l’outil surligné, `Escape` replie le menu, et `Enter`/`Space` sans surbrillance ne valide rien.
- Cliquer à la souris sur un bouton de groupe ou un élément de menu renvoie le focus au conteneur du graphique afin que l’utilisation du clavier puisse reprendre immédiatement.
- Tant que le menu est déroulé, survoler un autre bouton de groupe bascule le menu ; le premier clic après un basculement par survol le fige comme un déploiement normal, et un second clic le replie. Quand le menu est fermé, le survol ne le déploie pas.

## Priorité des interactions, focus et accessibilité

- L’interaction avec les marqueurs d’événements cède la place à l’outil de dessin actif, aux objets ou poignées d’Overlay, à une session de dessin ou de glissement en cours, au glissement d’un séparateur, au dialogue de paramètres, au panneau de style et au menu groupé déroulé.
- Perdre le focus (`FocusLost`) termine un glissement de séparateur et efface l’état des dialogues et menus ainsi que toute session de pointeur en cours.
- Le départ du pointeur efface le réticule et l’état de survol et réinitialise les transitoires d’interaction en cours ; un détail de marqueur épinglé reste ouvert, et un glissement avec le bouton gauche maintenu n’envoie pas `Leave`.
- `Tab` peut focaliser le graphique ; `accessibility_summary() -> SharedString` renvoie un résumé localisé du symbole, de la période, du nombre de barres, du nombre d’Overlays, de la sélection, de l’outil actif et du thème ; le mappage des actions clavier ne s’applique que tant que le graphique a le focus.

## Chaînage de vues (`ChartLinkGroup`)

`ChartLinkGroup` est un handle partagé réservé à GPUI, créé par l’hôte, qui reflète la fenêtre temporelle visible et le réticule du **panneau principal** (`PaneId(0)`) entre les entités `KLineChartView` membres. Il n’ajoute ni dépendance ni état global.

- **API :** `ChartLinkGroup::new()` crée un groupe vide, `member_count()` rapporte ses membres vivants (élagant paresseusement les vues libérées), et `Default` donne un groupe vide. Le handle est `Clone` et chaque clone partage une seule table d’appartenance ; il est `!Send`/`!Sync` (`Rc<RefCell<...>>`) et ne doit être utilisé que sur le thread principal GPUI. Les vues exposent `link_group() -> Option<&ChartLinkGroup>` et `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. `klinegp-gpui` définit le type et `klinegp` le réexporte.
- **Appartenance :** le groupe ne stocke que des membres `WeakEntity<KLineChartView>`, il ne prolonge donc jamais la durée de vie d’une vue ; les membres libérés sont retirés paresseusement lors de la prochaine opération d’appartenance ou synchronisation. Il n’y a aucun registre global : l’hôte crée le groupe et distribue des clones. Passer le même groupe partagé renvoie `false` ; passer un autre groupe désenregistre la vue de l’ancien groupe et l’enregistre dans le nouveau ; `None` quitte le groupe courant. Rejoindre/changer/quitter est passif — cela ne copie pas immédiatement l’état de la fenêtre d’affichage ou du réticule (la fenêtre courante devient la référence), ne notifie pas et ne change ni `ChartState` ni le cache de scène. Le groupe ne fait partie d’aucune charge utile `ChartEvent`, n’est pas sérialisé et n’est pas stocké dans les instantanés d’espace de travail.
- **Portée :** seuls la fenêtre temporelle visible et le réticule du panneau principal sont liés. Les autres panneaux, objets Overlay, liste de marqueurs/survol/actif/cartes de détail, sélection, outil actif, historique, thème, indicateurs et langue ne sont pas liés. KLineGP n’implémente pas `ChartLinkGroup` pour la TUI.
- **Déclencheurs :** tout changement **local** de la fenêtre temporelle visible ou du réticule du panneau principal diffuse aux autres membres après que la vue locale a mis à jour son état et envoyé ses propres événements. Cela inclut les gestes pointeur/molette, `set_viewport`, les API de défilement/zoom, les mises à jour de données et temps réel, les changements de taille de fenêtre ou de disposition qui modifient la largeur de la zone de tracé du panneau principal, la maximisation/restauration d’un panneau, le basculement d’axe de prix compact et les relocalisations automatiques de suivi automatique. Seul un vrai changement d’instantané diffuse ; une fenêtre/réticule inchangé ne diffuse pas. Les vues hors d’un groupe ne sont pas affectées.
- **Mappage de la fenêtre temporelle :** les bords gauche/droit de la zone de tracé du panneau principal source sont mappés via `x_to_index` en index continus puis via `Series::float_index_to_time` de la source en `[t_left, t_right]` (fini avec `t_right > t_left`, sinon la manche est ignorée). La cible mappe ces temps via sa propre `Series::time_to_float_index` en `j_left`/`j_right` (finis, `j_right > j_left`) ; puis `bar_width = target_plot.width / (j_right - j_left)` et `right = j_right`, en conservant le `right_padding_ratio` propre à la cible. Si le `bar_width` converti est non fini ou hors de `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`, ce membre est entièrement ignoré — les valeurs ne sont pas serrées dans une vue déformée. Sinon, la cible applique le même calcul `clamp_viewport`/`is_auto_follow` qu’un changement normal de fenêtre d’affichage via le chemin interne d’application liée (pas le chemin de diffusion public `set_viewport`) ; elle ne copie pas l’indicateur de suivi automatique de la source, et lorsque les données cibles sont plus courtes que la fenêtre source, elle accepte son propre résultat borné.
- **Mappage du réticule :** l’horodatage de barre `ts` du réticule source est localisé dans la cible par la **barre contenante** : le plus grand index `i` tel que `ts_i <= t` (ainsi `t` se trouve dans `[ts_i, ts_{i+1})`, ou à/après la dernière barre). Si `t` est avant la première barre de la cible ou si la cible est vide, le réticule cible est effacé. Le centre de la barre cible doit se trouver dans la zone de tracé principale cible sous la fenêtre d’affichage appliquée ; sinon le réticule cible est effacé afin qu’aucun réticule périmé ne subsiste. La coordonnée y est `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height` ; un résultat non fini efface le réticule cible. Un réticule source `None` (sortie du pointeur, perte de focus, Échap, effacement manuel) efface le réticule de chaque membre. Seul l’état cible modifié est appliqué.
- **Application et événements :** les pairs n’appliquent que l’état modifié via leur entrée liée interne et suivent le chemin normal `cx.notify()` + `ChartState`, en émettant leurs propres événements existants `VisibleRangeChanged`/`CrosshairChanged` une fois par sorte modifiée (une manche qui modifie les deux fusionne en un seul lot d’état, `VisibleRangeChanged` avant `CrosshairChanged`). L’application liée n’émet jamais `ViewportAction` et ne rediffuse jamais vers la source ; les propres événements de la source sont envoyés une fois, avant la mise à jour des pairs. Les variantes `ChartEvent` sont inchangées (toujours 16). Les callbacks d’écouteur restent des diffusions synchrones, de sorte que des événements de pairs peuvent être envoyés pendant l’opération de la source ; les callbacks ne doivent pas modifier synchroniquement la même vue (règle existante).
- **Aucune boucle de rétroaction :** le groupe porte une garde `syncing` détenue pour la manche (RAII, réinitialisée même en dépliage). Tant qu’elle est active, les demandes de diffusion des membres en cours de synchronisation sont ignorées ; avant de mettre à jour les pairs, le groupe prend un instantané de ses membres faibles et libère l’emprunt interne, de sorte qu’un chemin pair qui interroge l’appartenance ne peut pas réentrer dans le `RefCell`. Chaque membre est appliqué au plus une fois par manche.
- **Échecs et attache :** une cible invalide, une vue libérée pendant la manche, une zone de tracé principale effective absente, une `Series` cible vide ou une traduction temps/index échouée ignore ce membre sans erreur et sans interrompre les autres membres. Quand la traduction de fenêtre d’affichage échoue, le membre est ignoré pour toute la manche — y compris en n’effaçant pas un réticule périmé cette manche. Une source sans zone de tracé principale valide ne diffuse pas. S’attacher à un groupe est passif, donc rejoindre ne copie jamais une fenêtre d’affichage ou un réticule existants.

## Tactile et petits écrans

- Sous 960 px ou avec un pointeur grossier, le terminal de la page d’accueil de la documentation et l’aperçu intégré passent à la disposition tactile, et les contrôles de l’hôte (lecture/pause, thème, période, vitesse, réinitialisation) pilotent l’iframe intégrée ; la démo complète elle-même n’a pas de disposition tactile.
- L’iframe conserve un viewport logique fixe de 1280×596 et se met à l’échelle proportionnellement, de sorte que les touchers n’opèrent pas directement le graphique dans le cadre.
- L’interaction directe avec le graphique nécessite la démo complète ; voir [Démo Web](web-demo.md).

## Limites

- `with_binding` associe les touches uniquement aux variantes prédéfinies de `HotkeyAction`. `with_custom_binding` n’exécute pas de callback arbitraire dans le graphique et ne change pas directement l’état : il émet `ChartEvent::CustomHotkey` vers les écouteurs de l’hôte, qui réalisent l’action. Il n’y a toujours ni séquences de touches arbitraires ni raccourcis globaux au système d’exploitation.
- La navigation clavier des marqueurs ne sélectionne qu’un marqueur actif parmi les marqueurs placés dotés d’un détail ; il n’existe ni API d’ouverture programmatique, ni focus Tab, ni sémantique d’accessibilité par marqueur.
- `ChartLinkGroup` ne lie que la fenêtre temporelle et le réticule du panneau principal des vues GPUI dans un même processus : il ne synchronise ni les autres panneaux, ni les Overlays, les marqueurs, la sélection, les outils, les thèmes, les indicateurs ni l’historique, n’a pas de prise en charge inter-fenêtres/inter-processus, pas de registre global, et la TUI ne l’implémente pas. L’attache est passive et les traductions échouées ignorent le membre plutôt que de serrer dans un état déformé.
- Les modificateurs doivent correspondre exactement ; il n’y a pas de correspondance partielle ou par préfixe.
- La barre d’outils groupée n’a pas de groupes personnalisés, de réordonnancement ni de recherche.
- Il n’y a pas de piège de focus clavier programmatique qui parcourt chaque contrôle un par un.
- L’interaction tactile et petits écrans n’est fournie que par les hôtes d’aperçu, pas par la vue du graphique elle-même.
- Les liaisons d’édition par défaut ne sont pas renvoyées par `bindings()` ; elles ne remplacent ni les liaisons explicites ni les liaisons personnalisées, et l’ancienne action `DeleteSelectedOverlay` n’a pas de touche par défaut en 0.7.0.
- Il n’existe ni éditeur de texte en ligne intégré ni chemin de saisie IME ; l’édition de texte passe par les API requête/retour de l’hôte par fenêtre modale (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`).

## Voir aussi

- [Configuration et mise en page](api-config.md) — `ChartConfig.hotkeys` et les autres champs de configuration de la vue.
- [Dessin et Overlays](overlays.md) — dessin, sélection, glissement et contrôles de la barre d’outils.
- [Marqueurs d’événements](markers.md) — survol, épinglage et fermeture par Échap des marqueurs.
- [Démo Web](web-demo.md) — la disposition tactile et les contrôles de l’hôte de l’aperçu intégré.
- [Événements](events.md) — `CrosshairChanged` et les autres événements du graphique.
