---
title: Dessin et Overlays
description: Les 18 Overlays intégrés, la sémantique des ancrages, l’édition et l’aimantation, les options de style, les barres d’outils, la sélection, l’historique d’annulation, le presse-papiers, l’édition de texte par fenêtre modale de l’hôte, les instantanés d’espace de travail et la persistance JSON versionnée d’overlay_store.
---

# Dessin et Overlays

KLineGP fournit 18 outils Overlay intégrés pour dessiner sur le graphique. Chaque Overlay est stocké sous forme d’ancrages en coordonnées de données (temps en millisecondes UTC plus prix en unités brutes), jamais en pixels d’écran, de sorte qu’il reste attaché aux bonnes barres lors du défilement, du zoom, du redimensionnement et du préfixage d’historique. La barre d’outils de dessin et le panneau de style de l’Overlay sélectionné s’activent explicitement via `ChartConfig` et sont désactivés par défaut. Les marqueurs d’événements sont une couche séparée en lecture seule et ne sont pas des Overlays ; ils ne sont jamais écrits dans `overlay_store`.

## Outils intégrés

`OverlayKind::ALL` liste les 18 outils dans l’ordre de la barre d’outils. Les nombres d’ancrages correspondent à `OverlayKind::anchor_count()` ; `Brush` est de longueur variable (`is_freehand()`), les autres sont fixes.

| Kind | Ancrages | Description |
|---|---|---|
| `TrendLine` | 2 | Segment de tendance entre deux ancrages. |
| `Ray` | 2 | Rayon démarrant au premier ancrage et se prolongeant par le second. |
| `HorizontalLine` | 1 | Ligne horizontale au prix de l’ancrage sur toute la zone de tracé principale. |
| `VerticalLine` | 1 | Ligne verticale au temps de l’ancrage à travers la zone de tracé principale. |
| `Rect` | 2 | Rectangle aligné sur les axes ; prend en charge `fill`. |
| `Fibonacci` | 2 | Niveaux d’extension de Fibonacci (0, 0.618, 1, 1.272, 1.618, 2.618) ; prend en charge `fill` et les étiquettes en pourcentage. |
| `FibRetracement` | 2 | Niveaux de retracement de Fibonacci (0, 0.236, 0.382, 0.5, 0.618, 0.786, 1) ; prend en charge `fill` et les étiquettes en pourcentage. |
| `HorizontalRay` | 2 | Rayon horizontal : démarre au premier ancrage, le second ancrage choisit gauche ou droite. |
| `HorizontalSegment` | 2 | Segment horizontal : prix du premier ancrage, étendue horizontale couvrant les temps des deux ancrages. |
| `VerticalRay` | 2 | Rayon vertical : démarre au premier ancrage, le second ancrage choisit haut ou bas. |
| `VerticalSegment` | 2 | Segment vertical : temps du premier ancrage, étendue verticale couvrant les prix des deux ancrages. |
| `StraightLine` | 2 | Ligne infinie dans les deux directions, limitée à la zone de tracé principale. |
| `PriceLine` | 1 | Ligne de prix sur la zone de tracé principale avec une étiquette de valeur formatée sur l’axe des prix. |
| `ParallelChannel` | 3 | Canal parallèle : les deux premiers ancrages fixent la ligne de base, le troisième fixe la ligne parallèle ; prend en charge `fill`. |
| `ParallelStraightLine` | 3 | Lignes droites parallèles : les deux premiers ancrages fixent la première ligne infinie, le troisième fixe la parallèle. |
| `Brush` | 1..=1024 | Pinceau à main levée : suite continue d’ancrages temps/prix, sans poignées par point ; le trait entier peut être glissé, verrouillé, masqué ou supprimé. |
| `SimpleAnnotation` | 1 | Annotation texte : point d’ancrage, ligne de rappel et texte sans fond ; une seule ligne, jusqu’à 160 caractères. |
| `SimpleTag` | 1 | Étiquette : point d’ancrage, ligne de rappel et étiquette arrondie à fond de couleur du thème ; une seule ligne, jusqu’à 160 caractères. |

Pour `HorizontalRay` et `VerticalRay`, le second ancrage ne choisit que la direction (à droite ou confondu signifie droite pour les rayons horizontaux ; en dessous ou confondu signifie bas pour les rayons verticaux). `ParallelChannel` et `ParallelStraightLine` prennent leurs trois ancrages dans l’ordre : les deux premiers définissent la direction, le troisième place la ligne parallèle.

## Création et édition

### Interrupteurs de barre d’outils

Toute l’interface de barre d’outils et de panneaux s’active explicitement via `ChartConfig` :

| Champ | Défaut | Effet |
|---|---|---|
| `overlay_toolbar` | `false` | Dessine la barre d’outils Overlay qui s’enroule au-dessus du graphique (30 px logiques par ligne). |
| `overlay_toolbar_groups` | `false` | Avec `overlay_toolbar`, replie les 18 outils de dessin en quatre groupes déroulants. |
| `theme_toggle` | `false` | Avec `overlay_toolbar`, ajoute un bouton de bascule de thème à la fin de la barre d’outils. |
| `overlay_style_editor` | `false` | Affiche le panneau d’édition de style en haut à droite de la zone du graphique pendant qu’un Overlay est sélectionné. |

### API programmatique

| Méthode | Comportement |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | Crée un Overlay terminé avec des ancrages de données, attribue un nouvel identifiant, utilise le style par défaut (non verrouillé, visible) et renvoie l’identifiant. Un échec de validation ne change rien. |
| `overlays() -> &[Overlay]` | Tous les Overlays dans l’ordre de dessin. |
| `overlay(id) -> Option<&Overlay>` | Recherche un Overlay par identifiant. |
| `selected_overlay() -> Option<OverlayId>` | Identifiant de l’Overlay actuellement sélectionné. |
| `select_overlay(id, cx) -> bool` | Sélectionne un Overlay visible. |
| `delete_selected_overlay(cx) -> bool` | Supprime l’Overlay sélectionné à moins qu’il ne soit verrouillé. |
| `remove_overlay(id, cx) -> bool` | Supprime l’Overlay ayant l’identifiant donné s’il n’est pas verrouillé. Un identifiant inconnu ou un objet verrouillé renvoie `false` sans effet de bord. Supprimer l’Overlay sélectionné efface la sélection ; l’outil de dessin actif est conservé, tout brouillon de dessin en cours est abandonné, les états transitoires du pointeur et le réticule sont réinitialisés et le menu groupé ouvert se ferme. Le reste du nettoyage est identique à `delete_selected_overlay`. |
| `set_overlay_locked(id, locked, cx) -> bool` | Verrouille ou déverrouille ; les objets verrouillés ne peuvent être glissés, restylés ni supprimés. |
| `set_overlay_visible(id, visible, cx) -> bool` | Affiche ou masque ; les objets masqués ne sont ni dessinés ni testés au ciblage. Masquer l’objet sélectionné efface la sélection. |
| `clear_overlays(cx) -> bool` | Supprime de force tous les Overlays (y compris verrouillés) et efface la sélection et l’outil actif. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | Remplace atomiquement la liste entière (le chemin d’import) ; un échec de validation laisse l’état courant inchangé. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | Active un outil de dessin à usage unique, ou `None` pour revenir au mode sélection. |
| `active_overlay_tool() -> Option<OverlayKind>` | L’outil de dessin actif, s’il y en a un. |

### Interaction

- Un outil de dessin se place ancrage par ancrage : choisissez un outil, placez chaque ancrage à son tour, et l’Overlay est créé quand le nombre requis d’ancrages est atteint. Changer ou annuler l’outil abandonne tout brouillon inachevé.
- Le test de ciblage vérifie d’abord les poignées d’ancrage de l’Overlay sélectionné, puis les corps d’objet dans l’ordre inverse de dessin. Le glissement de l’objet entier déplace tous les ancrages ensemble, et les poignées d’ancrage permettent d’éditer un ancrage individuel (le pinceau n’a pas de poignées par point ; le trait entier se déplace ensemble).
- Les objets verrouillés peuvent encore être sélectionnés et ciblés sur leur corps, mais ne peuvent être glissés, restylés ni supprimés.
- Les objets masqués ne sont ni dessinés ni pris en compte par le test de ciblage.
- `overlay_hit_at(position)` et `overlay_handle_rects()` exposent le test de ciblage et la géométrie des poignées pour les hôtes qui dessinent leurs propres contrôles ou pilotent une entrée automatisée.

### Aimantation

Lors du placement ou du glissement d’ancrages, la vue aimante les positions d’écran dans les coordonnées de données à l’aide de `SnapOptions` :

| Champ | Défaut | Signification |
|---|---|---|
| `snap_ohlc` | `true` | Aimante verticalement sur l’open/high/low/close de la barre la plus proche dans `tolerance_px`. |
| `price_step` | `Some(1.0)` | Aimante le prix sur le multiple le plus proche du pas ; `Some(1.0)` signifie des prix entiers, `None` le désactive. |
| `bar_center` | Selon le type d’outil | Aimante le temps sur le `ts` de début de la barre la plus proche ; la famille des lignes horizontales/verticales vaut `true` par défaut, les autres outils `false` (mappage temporel continu). |
| `crosshair` | `None` | Cible de réticule facultative ; priorité la plus élevée dans la tolérance, en adoptant à la fois son temps et son prix. |
| `tolerance_px` | `8.0` | Tolérance de distance à l’écran partagée pour l’aimantation OHLC, au pas de prix et au réticule, en px logiques. |

`SnapOptions::for_kind(kind)` construit les valeurs par défaut par outil : les outils à ancrages fixes reçoivent l’aimantation OHLC plus des pas de prix entiers (avec `bar_center = true` pour la famille des lignes horizontales et verticales), tandis que `Brush` désactive à la fois l’aimantation OHLC et l’aimantation au pas de prix pour que le trait glissé conserve son tracé brut. La priorité d’aimantation est réticule (dans la tolérance) → valeur OHLC la plus proche → pas de prix le plus proche → prix brut.

### Données structurées

`Overlay` est le modèle sérialisable stocké dans l’état du graphique :

| Champ | Type | Signification |
|---|---|---|
| `id` | `OverlayId` | Identifiant stable ; les nouveaux Overlays reçoivent des identifiants croissants à partir de 1. |
| `kind` | `OverlayKind` | Type d’outil, qui détermine le nombre d’ancrages et la géométrie. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | Ancrages en coordonnées de données (`DataPoint { time_ms: f64, price: f64 }`, tous deux finis) ; les outils fixes exigent exactement `anchor_count()` ancrages, `Brush` accepte de 1 à 1024. |
| `text` | `Option<String>` | Requis pour `SimpleAnnotation` et `SimpleTag` (une seule ligne non vide, au plus 160 caractères) ; doit être absent pour tous les autres outils. |
| `style` | `OverlayStyle` | Apparence (voir ci-dessous). |
| `locked` | `bool` | État de verrouillage. |
| `visible` | `bool` | Visibilité. |

### Exemple de création

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` valide le nombre d’ancrages, leur finitude et le style avant d’insérer quoi que ce soit ; en cas d’échec, l’état, la sélection et l’outil actif restent inchangés. Les outils textuels (`SimpleAnnotation`, `SimpleTag`) démarrent avec le texte d’espace réservé `"Text"` puis sont mis à jour avec `set_overlay_text`.

## Style

`OverlayStyle` contrôle l’apparence de chaque Overlay :

| Champ | Type | Règle et défaut |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)` (`0..8` dans la `series_palette` de 8 couleurs, défaut `Palette(0)`) ou `Custom(Color)` (tout RVBA sRGB). JSON : `{"palette":0}` ou `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | Largeur de ligne en px logiques, `0.5..=8.0` ; défaut `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` par défaut ; JSON `"solid"` / `"dashed"` / `"dotted"`, lecture acceptant aussi `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` trace `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). Tout `match` externe sur cet énum `#[non_exhaustive]` exige une branche `_`. |
| `fill` | `bool` | Défaut `true` ; seuls `Rect`, `Fibonacci`, `FibRetracement` et `ParallelChannel` l’utilisent. |
| `show_labels` | `bool` | Défaut `true` ; seuls `Fibonacci` et `FibRetracement` l’utilisent. |

`set_overlay_style(id, style, cx) -> bool` valide et applique un nouveau style ; un style invalide, un identifiant inconnu ou un objet verrouillé renvoie `false` sans modifier l’état. `set_overlay_text(id, text, cx) -> bool` met à jour le texte d’un Overlay textuel non verrouillé ; le texte doit être non vide, sur une seule ligne et compter au plus 160 caractères.

`OverlayColor::resolve(theme)` associe `Palette(index)` à `theme.series_palette[index % 8]` (protégé contre le dépassement) et renvoie `Custom(color)` tel quel. `OverlayColor::validate()` rejette `Palette(index)` pour `index >= 8` via `OverlayError::InvalidColorIndex` ; le RVBA de `Custom` est libre et le remplissage garde sa règle d’alpha fixe. L’ancien `color_index: 0` équivaut à `OverlayColor::Palette(0)`. Utilitaires hex : `parse_hex_color(&str) -> Result<Color, HexColorError>` rogne les espaces et n’accepte que `#RRGGBB` (alpha 255) ou `#RRGGBBAA` en hex ASCII, sinon `HexColorError::InvalidFormat` (sûr sur l’UTF-8 multioctet) ; `format_hex_color(Color) -> String` renvoie `#RRGGBB` en majuscules sans l’alpha.

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

Avec `ChartConfig::overlay_style_editor` activé, sélectionner un Overlay affiche le panneau de style en haut à droite. Il mesure `316 × 166` px logiques (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, hauteur `166` au lieu de `132`) avec une marge de `8`, et est masqué sous `332 × 182` de zone disponible ou quand la boîte de paramètres est ouverte.

- Le panneau compte 18 contrôles d’action (`controls.len() == 18`, `Close` en dernier) : 8 pastilles de palette, 3 boutons de style de ligne de même largeur (`Solid` / `Dashed` / `Dotted`), 3 préréglages d’épaisseur (`1.5`, `3.0`, `6.0`), remplissage, étiquettes de pourcentage et réinitialisation. `OverlayStyleEditorAction::SetCustomColor(Color)` applique une couleur personnalisée ; `SetLineWidth(width)` accepte toute valeur finie dans `0.5..=8.0` et renvoie `false` pour NaN ou hors bornes. Les contrôles non applicables ou sur objet verrouillé sont désactivés.
- La zone hex en bas (`OverlayStyleEditorLayout::hex_input_rect`) donne le focus au graphique au clic et part d’un tampon vide. Elle accepte `#RRGGBB` ou `#RRGGBBAA` (Entrée ajoute `#` s’il manque). Entrée valide valide et quitte la saisie ; une saisie invalide passe la bordure en rouge, reste en saisie et ne modifie pas l’Overlay. Backspace efface et réinitialise l’erreur, Échap annule. Pendant la saisie, Delete et les flèches sont consommées pour ne pas supprimer ni déplacer l’Overlay. Cliquer un autre bouton, fermer le panneau, changer la sélection, ouvrir la boîte de paramètres ou réduire la fenêtre jusqu’à masquer le panneau quitte la saisie. Sur un objet verrouillé, la zone hex est translucide et non cliquable.
- Méthodes hôte : `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` renvoie `Err` (sans effet) sur format invalide, `Ok(false)` sans sélection, sur objet verrouillé ou couleur inchangée, et `Ok(true)` après application d’une nouvelle couleur. Les lectures `overlay_style_hex_input_rect()` et `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(buffer, has_error)`) renvoient `None` quand le panneau est caché, jamais de tampon résiduel.

## Requêtes et suppression par lot

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` a un `Default` tout à `None` ; `matches(&Overlay)` fait le ET de tous les champs `Some`. `view.overlay_ids(&filter) -> Vec<OverlayId>` renvoie les ids correspondants dans l’ordre de dessin, en lecture seule.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` déduplique selon la première occurrence en entrée et renvoie `OverlayRemoval { removed, skipped_locked, skipped_unknown }`, chaque liste ordonnée par première apparition en entrée et sans doublon. Les ids verrouillés vont dans `skipped_locked` sans jamais être supprimés de force, les ids inconnus dans `skipped_unknown`. Seulement si `removed` n’est pas vide, une seule finalisation émet un seul `OverlaysChanged` et au plus un `SelectionChanged` (sélection vidée uniquement si l’Overlay sélectionné est supprimé), `OverlaysChanged` avant `SelectionChanged`. Entrée vide ou tout ignoré : aucun effet (ni revision, ni `notify`, ni événement, ni effacement du réticule ou du brouillon).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` appelle `overlay_ids(&filter)` puis `remove_overlays`. Avec `locked: None`, les objets verrouillés correspondants apparaissent dans `skipped_locked` ; pour ne supprimer que les objets non verrouillés, passez `OverlayFilter { locked: Some(false), ..Default::default() }`. Contrairement à ces méthodes, `clear_overlays` supprime toujours de force tous les Overlays, verrouillés inclus.

## Barre d’outils

- Avec `overlay_toolbar = true` et `overlay_toolbar_groups = false` (valeur par défaut), la barre d’outils est une rangée à plat de 21 boutons (22 lorsque `theme_toggle` est activé) : Sélectionner, les 18 outils, Supprimer et Verrouiller, plus la bascule de thème facultative. Les boutons reviennent à la ligne selon la largeur disponible.
- Avec `overlay_toolbar_groups = true`, les 18 outils sont repliés en quatre groupes déroulants (Lignes, Niveaux, Formes, Texte) et le niveau supérieur ne conserve que Sélectionner, les quatre groupes, Supprimer, Verrouiller et le bouton de thème facultatif.
- Dans un menu de groupe déployé, ArrowDown / Tab avancent, ArrowUp / Shift+Tab reculent, Home / End sautent aux extrémités, Enter ou Space valide l’outil en surbrillance et Escape ferme le menu.
- La barre d’outils à plat et la barre d’outils groupée sont toutes deux facultatives ; les hôtes qui dessinent leur propre interface peuvent déclencher les mêmes actions par programme via `apply_overlay_toolbar_action`.

## Persistance avec overlay_store

`klinegp::overlay_store` enregistre et restaure les Overlays au format JSON versionné, qui ne contient que des coordonnées de données et le style, jamais de pixels d’écran ni d’indices de barres.

- `OVERLAY_FORMAT_VERSION` vaut `2` ; `serialize_overlays` écrit `"version": 2`, `"color": {"palette": ...}` (plus de `color_index` en sortie v2) et des styles de ligne snake_case `"solid"` / `"dashed"` / `"dotted"`. Le champ de version appartient à l’enveloppe, pas à chaque Overlay.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` valide d’abord chaque Overlay et produit l’enveloppe JSON ; un échec ne produit aucune sortie partielle.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` accepte les versions `1..=2` (`1` et `2`). La version `0` ou `> 2` renvoie `UnsupportedVersion { found, expected: 2 }`. La lecture v1 convertit `color_index` en `OverlayColor::Palette(...)` et accepte `"Solid"` / `"Dashed"` ; si `color` et `color_index` sont présents, `color` l’emporte. Le prochain `serialize_overlays` enregistre automatiquement au format v2.
- Les erreurs sont `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }` et `DuplicateId { index, id }`, de sorte que les versions inconnues, les Overlays invalides et les identifiants en double sont rejetés plutôt que réparés silencieusement.

En JSON v2, `OverlayId` est un nombre, `kind` garde des noms de variantes comme `"TrendLine"`, `line_style` est en snake_case et `color` est un objet ; `text` n’apparaît que sur les outils textuels :

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

Un aller-retour d’enregistrement/restauration tient en trois appels :

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

La persistance du texte JSON (un fichier, une colonne de base de données, des réglages de l’hôte) incombe à l’hôte ; `overlay_store` n’effectue aucune E/S.

## Sélection, rectangle de sélection et glissement groupé

- La sélection est ordonnée selon l’ordre de dessin. `selected_overlays()` renvoie tous les ids sélectionnés, tandis que `selected_overlay()` est l’id principal (le dernier sélectionné, ou l’objet affichant les poignées). Les objets masqués ne sont jamais sélectionnés ; les ids candidats sont dédupliqués et filtrés sur les objets visibles.
- `select_overlays(ids, primary, cx)` remplace atomiquement la sélection ; `toggle_overlay_selection(id, cx)` bascule un objet visible ; `clear_overlay_selection(cx)` et `select_all_overlays(cx)` assurent la sélection en masse. Chacune renvoie si l’état a changé.
- Maintenez le modificateur principal de la plateforme (Command sur macOS, Control ailleurs) et cliquez sur un Overlay pour le basculer sans démarrer de glissement. Shift+glisser sur une zone vide du tracé trace un rectangle de sélection et sélectionne au relâchement les Overlays visibles qui l’intersectent ; un rectangle vide efface la sélection. Un clic simple sur une zone vide efface toujours la sélection.
- Glisser n’importe quel objet sélectionné non verrouillé déplace tout le groupe sélectionné du même delta temps/prix aimanté ; les membres verrouillés restent fixes. Les poignées d’ancrage restent disponibles pour l’édition d’un objet seul.
- Éditions en masse : `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected` et `delete_selected_overlays`. Les correctifs de style ne modifient que les champs fournis ; les objets verrouillés sont ignorés le cas échéant. Verrouiller, masquer ou supprimer des objets sélectionnés met à jour la sélection principale (repli sur le dernier id sélectionné ou `None`).

## Annuler, rétablir et transactions

- Chaque mutation d’Overlay qui change l’état enregistre un historique hors transaction : création, suppression, glissement d’ancrage, dessin, style, texte, verrouillage, visibilité, changements de sélection causés par ces opérations, éditions en masse, couper/coller/dupliquer et restauration d’espace de travail (qui vide l’historique).
- `history_depth()` renvoie `(undo, redo)` ; `can_undo()` / `can_redo()` interrogent la disponibilité ; `undo(cx)` / `redo(cx)` restaurent les Overlays et la sélection ; `clear_edit_history(cx)` vide les deux piles. `ChartConfig::history_capacity` vaut par défaut `DEFAULT_HISTORY_CAPACITY` (100) ; `0` désactive l’enregistrement tout en autorisant les éditions directes.
- Les éditions multi-étapes de l’hôte appellent `begin_edit_transaction()` puis `commit_edit_transaction(cx)` pour regrouper tous les changements en une seule entrée d’annulation, ou `cancel_edit_transaction(cx)` pour restaurer l’instantané d’avant transaction. Les glissements au pointeur, le dessin et les gestes de sélection rectangulaire utilisent le même mécanisme de transaction.
- `undo` et `redo` renvoient false et ne changent rien tant qu’une boîte de dialogue de paramètres est ouverte, qu’une édition de texte attend l’hôte, qu’une session de pointeur ou une transaction de geste est active, ou qu’un séparateur de panneau est en cours de glissement. Les nouvelles éditions vident la pile de rétablissement. Les changements réels émettent `OverlaysChanged` et/ou `SelectionChanged`, plus `HistoryChanged` quand la profondeur des piles change.

## Presse-papiers, décalages et duplication

- `copy_selected_overlays()` renvoie `Option<OverlayClipboard>` pour la sélection courante (y compris les objets verrouillés ou masqués) sans modifier l’historique ; aucune sélection renvoie `None`. La copie dans la vue est aussi la source du raccourci de collage.
- `cut_selected_overlays(cx)` copie et supprime la sélection atomiquement uniquement quand chaque objet sélectionné est déverrouillé et que la sélection est non vide ; une sélection mixte avec verrouillage renvoie `None` avec zéro effet de bord. `paste_overlays(&clipboard, offset, cx)` valide d’abord l’ensemble de la charge utile, alloue de nouveaux ids après le maximum courant, conserve les ancrages relatifs, le style, le texte et la visibilité, déverrouille les copies, les sélectionne (la principale est le dernier nouvel id) et enregistre une entrée d’historique. `duplicate_selected_overlays(cx)` copie et colle avec un décalage temporel fixe, indépendamment du réticule.
- Choix de `PasteOffset` : `None` conserve les ancrages inchangés ; `Data { time_ms, price }` décale chaque ancrage du même delta fini (les résultats non finis ou en débordement sont rejetés) ; `Auto` utilise le réticule principal lorsqu’il est présent, en faisant correspondre le centre de la boîte englobante des ancrages du presse-papiers au temps et au prix du réticule ; sans réticule, il décale de 10 × l’espacement médian des barres clôturées adjacentes, avec repli sur `Period::nominal_ms() × 10` lorsqu’il y a moins de deux barres et retour de `OverlayClipboardError::InsufficientBarSpacing` pour les périodes semaine/mois/année sans portée nominale. Tout échec laisse l’état, la sélection et l’historique intacts.
- `OverlayClipboard { version, overlays }` utilise `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1` ; `OverlayClipboard::new` rejette les listes vides, les Overlays invalides et les ids en double tout en conservant les ids d’origine dans la charge utile. Via la façade, `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` produisent et analysent l’enveloppe JSON et renvoient `ClipboardEnvelopeError` pour les erreurs JSON, de version, de liste vide, d’Overlay invalide ou d’id en double ; les anciens champs d’Overlay v1 tels que `color_index` restent lisibles.
- Le JSON du presse-papiers est géré par l’hôte : celui-ci peut le faire transiter par le presse-papiers du système ou un stockage et le coller dans cette vue ou une autre. Coller dans une vue dont l’id maximal diffère alloue quand même de nouveaux ids. L’emplacement de copie interne n’est pas persisté et ne fait pas partie des instantanés d’espace de travail.

## Édition de texte et verrouillage IME

Le spike IME de 0.7.0 n’a pas achevé la vérification réelle de l’IME CJK sur les plateformes prises en charge ; le verrouillage IME a donc échoué et la version livre le repli par fenêtre modale fournie par l’hôte plutôt qu’un éditeur en ligne limité à l’ASCII.

- `begin_overlay_text_edit(id, cx)` n’accepte qu’un `SimpleAnnotation` ou `SimpleTag` existant, visible et non verrouillé ; sinon il renvoie false sans effet de bord. En cas de succès, il active un état d’édition en attente de l’hôte, bloque annuler/rétablir et les gestes du canevas, et émet `OverlayTextEditRequested { overlay, current_text }`. Double-cliquer sur un Overlay textuel utilise la même entrée.
- L’hôte édite avec n’importe quel contrôle de saisie modal (y compris sa propre gestion de l’IME) et appelle `commit_overlay_text_edit(id, text, cx)` ou `cancel_overlay_text_edit(cx)`. La validation du commit utilise `validate_overlay_text` et `Overlay::validate` (non vide, une seule ligne sans caractères de contrôle, au plus 160 scalaires Unicode ; les sauts de ligne sont rejetés) et écrit via `ChartState::set_overlay_text`, en enregistrant une entrée d’historique. En cas de succès, l’état d’édition est effacé et `OverlaysChanged` est émis avant `OverlayTextEditClosed { overlay, committed: true }` ; un texte invalide, un objet masqué/verrouillé ou un id non concordant renvoie false et conserve l’état d’édition. Valider le texte courant ferme avec `committed: false` et sans historique. Annuler n’écrit jamais et émet `OverlayTextEditClosed { overlay, committed: false }`.
- Échap, un clic à l’extérieur (tout appui souris sur le canevas), la suppression/masquage/verrouillage de l’objet et une restauration d’espace de travail réussie annulent automatiquement l’édition et émettent exactement un `OverlayTextEditClosed { committed: false }`. La perte de focus n’annule pas l’édition, car la fenêtre modale de l’hôte s’ouvre généralement dans sa propre fenêtre et prend le focus ; l’hôte termine la session par commit ou annulation. Une restauration d’espace de travail échouée conserve l’état d’édition. En attendant, les autres gestes clavier, molette et pointeur sont bloqués ; `editing_overlay_text()` renvoie l’id cible.
- Le texte reste du texte brut sur une seule ligne à 12 px fixe ; il n’y a ni texte enrichi, ni multiligne, ni contrôle de police/taille. Les règles de `Overlay::validate` sont inchangées.

## Instantanés d’espace de travail

`klinegp::workspace_store` capture et restaure l’espace de travail éditable sous forme de JSON versionné (`WORKSPACE_FORMAT_VERSION = 2`, version du document d’Overlay imbriqué `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`). La version 2 stocke le fuseau horaire du graphique sous la forme `WorkspaceTimeZone` (`fixed` ou `iana`) ; les documents v1 restent lisibles (`display.timezone_minutes` est mappé vers un fuseau fixe) et sont réécrits en v2. Lire ou appliquer un fuseau IANA nécessite la feature `iana-timezone`.

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` inclut les Overlays, les instances et configurations d’indicateurs, la disposition des panneaux (ratios de hauteur et axes Y), `chart_style`, les options `display`, `time_zone` et `theme_overrides`. Les résolveurs personnalisés renvoient `WorkspaceError::UnsupportedTimeZone`. Il exclut les données de marché, la fenêtre d’affichage, le suivi automatique, la sélection, l’outil actif, le survol/l’épinglage des marqueurs, la langue, les raccourcis, `SymbolMeta` et la structure de fenêtre.
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` et `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` valident strictement l’enveloppe complète ; les champs inconnus, les versions non prises en charge, les Overlays invalides, les ids en double et les valeurs invalides sont rejetés sans résultat partiel.
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` restaure atomiquement. `RestoreStrategy::Strict` (défaut) rejette toute incohérence ; `RestoreStrategy::SkipUnknown` n’ignore que les définitions d’indicateurs personnalisés non enregistrées et les signale dans `RestoreReport.skipped_indicators` ; un indicateur ignoré encore référencé par un panneau ou une disposition constitue une erreur. Tout échec de validation/construction laisse la vue intacte. En cas de succès, il remplace les champs de l’espace de travail, efface la sélection, l’outil actif, la boîte de dialogue de paramètres, la saisie du panneau de style, le survol/l’épinglage des marqueurs, le réticule, les transitoires d’interaction et l’historique d’édition, annule une édition de texte en attente, et conserve les données de série, la fenêtre d’affichage, le suivi automatique, le thème de base, la langue, les raccourcis et les marqueurs de l’hôte.

## Limites

- Aucun enregistrement d’Overlay personnalisé : les 18 outils intégrés sont fixes ; les marqueurs d’événements sont une couche séparée et ne sont pas stockés dans `overlay_store`.
- L’édition de texte est le repli par fenêtre modale de l’hôte en 0.7.0 car le verrouillage IME n’a pas réussi ; il n’y a ni éditeur en ligne dans le canevas ni composition IME. Le texte est du texte brut sur une seule ligne, fixé à 12 px, jusqu’à 160 caractères, sans contrôle de police ni de taille.
- `Brush` contient au plus 1024 ancrages et n’a ni poignées par point, ni sensibilité à la pression, ni gomme.
- Les épaisseurs de ligne doivent être finies dans `0.5..=8.0` (préréglages du panneau 1.5 / 3 / 6, ou toute valeur de la plage via `SetLineWidth` ou le code) ; `OverlayColor::Custom` définit un RVBA personnalisé, tandis que l’opacité du remplissage reste fixe et il n’y a pas de contrôle d’opacité globale séparé.
- L’historique d’annulation est uniquement en mémoire (capacité par défaut 100, non persisté dans les instantanés d’espace de travail) ; il n’y a ni raccourci Annuler/Rétablir par défaut, les hôtes appellent directement `undo`/`redo`.
- La barre d’outils groupée n’ajoute ni regroupement personnalisé, ni réordonnancement, ni recherche.
- Les modifications de style, les modifications de texte et les changements de verrouillage ne sont pas persistés automatiquement ; appelez `serialize_overlays` ou `capture_workspace` lorsque l’hôte veut les enregistrer.

## Voir aussi

- [Fonctionnalités](capabilities.md) — la surface publique complète, y compris la couche séparée des marqueurs d’événements.
- [Indicateurs](indicators.md) — les instances d’indicateur qui partagent les panneaux et les panneaux de style.
- [Référence de l’API View](api-view.md) — tableaux de méthodes groupées pour les API Overlay et barre d’outils.
- [Démo Web](web-demo.md) — l’aperçu navigateur qui exerce interactivement les outils de dessin.
