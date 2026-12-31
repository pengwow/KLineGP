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

`ScrollToRealTime` et `ToggleTheme` n’ont pas de liaison par défaut ; liez-les à des touches via `with_binding`. Il n’existe pas de liaison clavier Annuler/Rétablir par défaut ; les hôtes appellent les API `undo`/`redo` de la vue. Les valeurs par défaut d’édition de la plateforme sont résolues comme une couche implicite distincte : `default_action_for(key, modifiers)` les interroge et la liste explicite `bindings()` reste vide. L’ordre de résolution est `with_binding` explicite → `with_custom_binding` applicatif → valeurs par défaut d’édition de la plateforme → navigation intégrée quand `builtin_enabled` est true ; `set_builtin_enabled(false)` désactive aussi les valeurs par défaut d’édition implicites.
- Le défilement au clavier avance de `KEYBOARD_PAN_FRACTION = 0.1` de la largeur de la zone de tracé par pas, et le zoom au clavier multiplie ou divise par `KEYBOARD_ZOOM_FACTOR = 1.2` ; ce sont deux constantes de la machine à états du cœur.

### Liaisons personnalisées et remplacement à l’exécution

- Une liaison associe une `HotkeyKey`, une valeur `Modifiers` et une `HotkeyAction` ; `HotkeyBinding::new(key, modifiers, action)` la construit. La correspondance exige que les cinq indicateurs de modificateur (`control`, `alt`, `shift`, `platform`, `function`) correspondent exactement.
`HotkeyBindings::new()` produit la configuration par défaut. `with_binding` (remplacement de raccourci intégré) associe `key + modifiers` à un `HotkeyAction` intégré ; `custom_bindings()` renvoie les raccourcis d’actions applicatives ajoutés par `with_custom_binding`, et `custom_action_for(key, modifiers)` renvoie le dernier `id` personnalisé correspondant (last-wins : ajouter de nouveau le même `key + modifiers` remplace le précédent).
- `ChartConfig.hotkeys` définit les liaisons initiales ; `hotkeys()` lit la valeur courante et `set_hotkeys(hotkeys) -> bool` la remplace à l’exécution, en renvoyant `false` pour une valeur égale.
Lorsqu’une touche est traitée sur le graphique, l’ordre de résolution est : vérification du focus du graphique → édition clavier du dialogue modal de paramètres / saisie hex du panneau de style / navigation clavier du menu de barre d’outils groupée / Échap des détails de marqueur → liaisons explicites `with_binding` (`action_for` → `execute_hotkey_action`) → liaisons `with_custom_binding` (last-wins) → navigation intégrée flèches, zoom et Échap régie par `builtin_enabled`. `set_builtin_enabled(false)` coupe la navigation intégrée (`builtin_enabled` lit cet interrupteur) sans couper les liaisons personnalisées, testées avant cet interrupteur.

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

## Tactile et petits écrans

- Sous 960 px ou avec un pointeur grossier, le terminal de la page d’accueil de la documentation et l’aperçu intégré passent à la disposition tactile, et les contrôles de l’hôte (lecture/pause, thème, période, vitesse, réinitialisation) pilotent l’iframe intégrée ; la démo complète elle-même n’a pas de disposition tactile.
- L’iframe conserve un viewport logique fixe de 1280×596 et se met à l’échelle proportionnellement, de sorte que les touchers n’opèrent pas directement le graphique dans le cadre.
- L’interaction directe avec le graphique nécessite la démo complète ; voir [Démo Web](web-demo.md).

## Limites

- `with_binding` associe les touches uniquement aux variantes prédéfinies de `HotkeyAction`. `with_custom_binding` n’exécute pas de callback arbitraire dans le graphique et ne change pas directement l’état : il émet `ChartEvent::CustomHotkey` vers les écouteurs de l’hôte, qui réalisent l’action. Il n’y a toujours ni séquences de touches arbitraires ni raccourcis globaux au système d’exploitation.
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
