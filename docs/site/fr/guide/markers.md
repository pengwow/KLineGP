---
title: Marqueurs d’événements
description: Marqueurs d’événements en lecture seule appartenant à l’hôte — panneaux ChartMarker, formes Bubble/Dot/Flag, JSON marker_store, statistiques de disposition, validation et navigation clavier.
---

# Marqueurs d’événements

La couche de marqueurs d’événements dessine des annotations facultatives en lecture seule que l’hôte possède et fournit. Les marqueurs sont des données d’affichage : chaque `ChartMarker` nomme le panneau auquel il appartient via `pane` (par défaut `PaneId(0)`, le panneau de prix principal), de sorte qu’un marqueur peut s’attacher au panneau principal ou à tout panneau d’indicateur/de volume de la disposition effective. Ils sont totalement distincts d’`Overlay`, de la barre d’outils de dessin et d’`overlay_store`, et ne portent aucune sémantique intégrée d’achat, de vente, d’ordre ou de stratégie.

## Positionnement

- L’hôte possède les données de marqueurs et transmet une liste complète à la vue. Rien n’est affiché tant que l’hôte n’appelle pas `replace_markers`.
- Les marqueurs sont des données d’affichage pures et n’entrent jamais dans la liste d’`Overlay`, les outils de dessin, `overlay_store` ni `workspace_store`.
- Un marqueur n’est dessiné que si son `pane` existe dans la disposition effective, possède une zone de tracé valide et dispose d’un `PriceScale` principal. Les panneaux inconnus, les panneaux masqués par la maximisation d’un autre panneau et les panneaux sans échelle de prix principale sont ignorés pour cette image (voir [Statistiques de disposition](#statistiques-de-disposition)).
- La vue n’attribue jamais d’ids de marqueur, ne réécrit pas la liste, ne la trie pas et ne la persiste pas ; l’hôte attribue les ids et conserve son propre ordre.

## Modèle de données

`ChartMarker` est l’unité de données. Ses champs sont :

| Champ | Type | Signification |
|---|---|---|
| `id` | `MarkerId` | Identifiant stable attribué par l’hôte (`MarkerId(pub u64)`) ; il doit être unique dans la liste. |
| `pane` | `PaneId` | Panneau auquel le marqueur appartient ; `PaneId(0)` est le panneau de prix principal. `ChartMarker::new` définit `PaneId(0)` ; `with_pane(pane)` le modifie. |
| `anchor` | `MarkerAnchor` | Point d’attache du marqueur : le point haut ou bas d’une barre, ou un point exact de temps et de prix. |
| `label` | `String` | Texte court affiché dans les formes Bubble/Flag ; pour Dot, il n’est pas dessiné mais reste le titre de repli de la carte de détail. |
| `style` | `MarkerStyle` | Couleur (`OverlayColor`) et forme (`MarkerShape`). |
| `detail` | `Option<MarkerDetail>` | Texte structuré facultatif pour le résumé au survol et le détail épinglé ; les marqueurs sans détail ne sont pas interactifs. |

`MarkerAnchor` choisit l’un des deux modes d’attache :

| Variante | Champs | Signification |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | S’attache au plus haut ou au plus bas de la barre dont l’horodatage vaut exactement `time_ms`. Si aucune barre de la `Series` courante n’a exactement cet horodatage, le marqueur est ignoré pour cette image seulement. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | S’attache à un point exact de temps continu et de prix en utilisant l’échelle de prix principale du panneau. |

Types de support :

- `MarkerSide::{Above, Below}` place le marqueur au-dessus ou au-dessous de l’ancrage ; un ancrage `Bar` utilise le plus haut de la barre pour `Above` et son plus bas pour `Below`.
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` sélectionne la couleur et la forme. `MarkerStyle::default()` est `OverlayColor::Palette(0)` avec `MarkerShape::Bubble`. `MarkerStyle::validate()` accepte `OverlayColor::Palette(index)` avec `index < 8` et toute valeur RGBA `OverlayColor::Custom(Color)` ; un index de palette hors limites correspond à `MarkerError::InvalidColorIndex { color_index }`. Le champ hérité `color_index: u8` a été supprimé en 0.8.0 — utilisez `color: OverlayColor::Palette(n)` à la place.
- `MarkerShape::{Bubble, Dot, Flag}` : `Bubble` (par défaut) est l’étiquette en capsule arrondie ; `Dot` est un point fixe 8×8 à l’ancrage ; `Flag` est une étiquette rectangulaire compacte avec marge intérieure. Voir [Disposition et évitement des collisions](#disposition-et-evitement-des-collisions) pour la géométrie et les règles d’évitement.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` contient le texte de la carte. Un `title` absent revient sur le `label` du marqueur ; un `summary` absent utilise la première entrée de `lines` ; au moins un élément de texte doit être présent.

`ChartMarker::new(id, anchor, label)` construit et valide un marqueur avec `pane: PaneId(0)`, un style par défaut et sans détail. `with_pane`, `with_style` et `with_detail` attachent ces valeurs ; `validate()` vérifie chaque champ.

## Limites de validation

| Règle | Limite |
|---|---|
| Id de marqueur | Unique dans la liste ; les ids en double échouent avec `MarkerError::DuplicateId`. |
| Libellé de bulle | Texte sur une seule ligne, non vide et sans caractères de contrôle, au plus 32 caractères. |
| Titre du détail | Au plus 64 caractères. |
| Résumé du détail | Au plus 120 caractères. |
| Lignes du détail | Au plus 8 entrées, chacune au plus 160 caractères. |
| Couleur | `MarkerStyle::color` doit passer `OverlayColor::validate()` : `Palette(index)` exige `index < 8`, sinon `MarkerError::InvalidColorIndex { color_index }` ; `Custom` RGBA est toujours accepté. |
| Nombres d’ancrage | `time_ms` et `price` doivent être finis ; sinon `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` valide chaque marqueur et rejette les ids en double, en renvoyant la première erreur. Les erreurs peuvent désigner les champs par `MarkerTextField::{Label, Title, Summary, DetailLine}` et `MarkerAnchorField::{TimeMs, Price}`. Le champ `pane` n’est pas validé par `validate_markers` : `MarkerError` n’acquiert pas de variante de panneau, et la disposition ignore les panneaux indisponibles dans la disposition effective.

| Variante `MarkerError` | Signification |
|---|---|
| `DuplicateId { id }` | Le même `MarkerId` apparaît plus d’une fois dans la liste. |
| `InvalidLabel` | Le libellé est vide, composé uniquement d’espaces, sur plusieurs lignes ou contient des caractères de contrôle. |
| `InvalidDetail` | Le détail ne contient aucun texte, une ligne vide ou avec caractère de contrôle, ou trop de lignes. |
| `TextTooLong { field, max_chars }` | Un champ de texte dépasse sa limite de caractères. |
| `InvalidColorIndex { color_index }` | L’index de palette est supérieur ou égal à 8. |
| `NonFiniteAnchor { field }` | Une coordonnée d’ancrage n’est pas finie. |

## Soumission et validation

| Méthode de la vue | Comportement |
|---|---|
| `replace_markers(markers, cx)` | Valide d’abord la liste complète avec `validate_markers` et renvoie `Result<(), MarkerError>`. En cas d’échec, les anciens marqueurs, l’état d’interaction, le cache et les événements restent inchangés. Une liste identique ne fait rien. En cas de succès, la révision des marqueurs augmente ; les ids survolés ou épinglés ne survivent que si l’id existe encore et possède encore un `MarkerDetail`, et un marqueur épinglé existant efface le marqueur survolé. |
| `clear_markers(cx)` | Efface tous les marqueurs ainsi que l’état de survol et d’épinglage ; renvoie `false` quand la liste est déjà vide. |
| `markers()` | Renvoie les marqueurs courants dans l’ordre de l’hôte ; vide tant que `replace_markers` n’est pas appelé. |
| `marker_layout_stats()` | Renvoie `MarkerLayoutStats` de la scène la plus récemment construite ; valeurs par défaut avant qu’une scène ait été construite (GPUI `KLineChartView`). |
| `hovered_marker()` | Id de marqueur affichant actuellement un résumé au survol, ou `None`. |
| `active_marker()` | Id de marqueur dont la carte de détail est épinglée, ou `None`. |
| `dismiss_marker_detail(cx)` | Ferme uniquement la carte de détail épinglée ; renvoie `false` quand aucun marqueur n’est épinglé. Elle ne modifie pas la liste de marqueurs et ne définit pas de marqueur survolé. |

- La validation est transactionnelle : la vue calcule et valide toute la liste avant de toucher à un état, ainsi un seul marqueur invalide rejette la soumission entière.
- La vue conserve l’ordre de l’hôte et ne réattribue ni ne réordonne jamais les ids.
- Une soumission réussie invalide le cache de scène, demande un nouveau rendu et émet les événements de marqueur appropriés.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## Disposition et évitement des collisions

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` dispose chaque panneau effectif ; `layout_marker_frame` et `layout_marker_bubbles` restent des enveloppes monopanneau pour `PaneId(0)`. Toutes les coordonnées sont des pixels logiques locaux à la scène.

- **Bubble** (par défaut) : texte 12 px, hauteur 22 px, marge intérieure gauche/droite 8 px, rayon d’arrondi 11 px, espace de 8 px jusqu’à l’ancrage et ligne de rappel de 1 px. Le libellé est centré sur l’abscisse de l’ancrage et serré à 4 px à l’intérieur de la zone de tracé horizontalement ; le haut Above est `anchor.y - 8 - 22`, le haut Below est `anchor.y + 8`. Bubble est une forme d’étiquette et participe à l’évitement.
- **Dot** : un point fixe `8 × 8` (rayon 4) centré sur la projection de l’ancrage. Il ne dessine ni texte ni ligne de rappel, n’évite ni ne repousse d’autres formes, et son rectangle de collision est la boîte englobante du point. Son `label` reste requis et sert de titre de repli à la carte de détail.
- **Flag** : une étiquette rectangulaire compacte, haute de 18 px, avec marge intérieure gauche/droite de 6 px, rayon d’arrondi 2 px, centrée sur l’abscisse de l’ancrage et serrée à 4 px à l’intérieur de la zone de tracé horizontalement ; elle utilise le même espace de 8 px et la même ligne de rappel d’ancrage à étiquette de 1 px que Bubble. Flag est une forme d’étiquette et participe à l’évitement.
- Constantes de géométrie exportées par `klinegp-core` : `MARKER_DOT_DIAMETER` (8.0), `MARKER_FLAG_HEIGHT` (18.0), `MARKER_FLAG_PAD_X` (6.0), `MARKER_FLAG_RADIUS` (2.0), `MARKER_BUBBLE_HEIGHT` (22.0), `MARKER_BUBBLE_PAD_X` (8.0), `MARKER_BUBBLE_RADIUS` (11.0), `MARKER_ANCHOR_GAP` (8.0), `MARKER_STACK_GAP` (4.0), `MARKER_EDGE_MARGIN` (4.0) et `MARKER_LEADER_WIDTH` (1.0).
- L’évitement est groupé par `(pane, side)` : les marqueurs de panneaux différents n’entrent jamais en collision, et chaque panneau se divise en groupes `Above` et `Below`. Les formes d’étiquette (Bubble et Flag) sont placées une par une dans l’**ordre de la liste de l’hôte** ; quand un rectangle coupe un rectangle déjà placé, il est repoussé à l’écart de l’ancrage jusqu’à ce qu’il se dégage ou dépasse le retrait de 4 px de la zone de tracé. Pour des hauteurs égales, chaque pas vaut la hauteur de la forme elle-même plus `MARKER_STACK_GAP` (26 px pour Bubble, 22 px pour Flag) ; avec des hauteurs mixtes, le bord extérieur du bloqueur sert de base : haut Above = `blocker.top - MARKER_STACK_GAP - own height`, haut Below = `blocker.bottom + MARKER_STACK_GAP`, en conservant au moins 4 px entre voisins. Un marqueur sans place est ignoré pour cette image (`no_slot`) ; il ne change jamais de côté et ne déplace jamais une forme déjà placée. Dot n’évite ni ne bloque d’autres formes, aussi les points et les étiquettes peuvent se chevaucher.
- Une étiquette plus large que `plot.width - 2 × 4px` est ignorée et comptée comme `too_wide`.
- `MarkerFrameLayout.bubbles` conserve son nom et contient chaque forme de marqueur placée : triée par ordre effectif de panneau, puis par ordre de la liste de l’hôte dans chaque panneau (la forme ne réordonne pas les marqueurs). `hit_marker_bubble` parcourt cette liste en sens inverse, de sorte que la forme visuellement la plus haute l’emporte. Le test de collision utilise la disposition finale, ainsi les rectangles de dessin et de collision ne divergent jamais.
- Au plus une carte de détail est disposée par image ; l’actif l’emporte sur le survolé. La carte est positionnée à l’intérieur de la zone de tracé du panneau propriétaire selon les règles existantes (14 px à droite de la forme, à gauche quand elle ne tient pas, puis serrée à une marge de 6 px), et sa couleur d’accent/bordure utilise l’`OverlayColor` résolue du marqueur ; le dimensionnement et la troncature du texte sont inchangés.
- Les raisons d’ignorance sont propres à chaque image et ne modifient jamais la liste de l’hôte. Priorité par marqueur : `unknown_pane` (panneau absent de la disposition effective ou sans `PriceScale` principal) → `missing_bar` (l’ancrage Bar n’a pas d’horodatage exact / données manquantes) → `non_finite_anchor` (projection non finie) → `outside_plot` (ancrage hors de la zone de tracé du panneau) → formes d’étiquette uniquement : `too_wide` → `no_slot`.

## Statistiques de disposition

`MarkerLayoutStats` est produit à chaque image et exposé comme `MarkerFrameLayout.stats` ; `KLineChartView::marker_layout_stats()` renvoie les statistiques de la scène la plus récemment construite (valeurs par défaut avant toute scène).

| Champ | Signification |
|---|---|
| `total` | Marqueurs dans la liste de l’hôte. |
| `placed` | Formes placées pour cette image. |
| `skipped` | Marqueurs ignorés pour cette image. |
| `bubbles` / `dots` / `flags` | Formes placées par forme. |
| `skipped_unknown_pane` | Panneau absent de la disposition effective ou dépourvu d’échelle principale. |
| `skipped_missing_bar` | Ancrage Bar sans horodatage exact ou avec données manquantes. |
| `skipped_non_finite_anchor` | Projection/conversion non finie (y compris une fenêtre d’affichage non finie). |
| `skipped_outside_plot` | Ancrage hors de la zone de tracé de son panneau ; un `bar_width` fini non positif est également classé ici. |
| `skipped_too_wide` | Forme d’étiquette plus large que ne le permet le retrait de la zone de tracé. |
| `skipped_no_slot` | Aucune position d’évitement dans la zone de tracé. |
| `max_stack_depth` | Plus grand nombre de formes d’étiquette placées avec succès sur un `(pane, side)`, y compris la première ; 0 s’il n’y a aucune forme d’étiquette. Il s’agit d’un compte de placements, non d’une affirmation sur la profondeur de la chaîne de collisions. |

- Invariants pour chaque image : `total == placed + skipped`, `skipped == sum of skipped_* fields`, et `placed == bubbles + dots + flags`.
- Cycle de vie : `layout_marker_frame*` attache les statistiques à `MarkerFrameLayout.stats` ; `BuiltScene.marker_layout` les met en cache avec la scène. `replace_markers`/`clear_markers` et les changements de fenêtre d’affichage ne réinitialisent pas les statistiques ; elles sont mises à jour après le prochain préaffichage réussi. Un changement de disposition qui efface le cache de scène renvoie les valeurs par défaut jusqu’à ce que cette scène soit reconstruite.

## Interaction

- Seuls les marqueurs dotés d’un `MarkerDetail` sont interactifs. Les marqueurs sans détail sont quand même dessinés mais ignorent le survol et le clic.
- Survoler un marqueur placé interactif affiche une carte de résumé ; le rectangle de collision est le rectangle final de la forme (la boîte englobante Dot pour Dot). Un clic gauche épingle le marqueur et ouvre la carte complète avec le titre, le résumé et chaque ligne de détail.
- Cliquer sur un autre marqueur interactif bascule le marqueur épinglé. Cliquer sur le marqueur actuellement épinglé le désépingle et revient au survol.
- Un clic à l’intérieur de la carte est consommé et garde la carte ouverte. Un clic à l’extérieur ou `Escape` ferme la carte épinglée.
- Tant qu’une carte de marqueur est visible, l’infobulle OHLC est supprimée ; après la fermeture de la carte, le `TooltipFormatter` d’origine revient.
- Quitter le pointeur ou perdre le focus efface uniquement le survol et conserve le marqueur épinglé.
- Quand un marqueur est supprimé, perd son détail ou ne peut pas être dessiné (ignoré, hors écran ou sans place), l’état de survol ou d’épinglage invalide est effacé sans réécrire la liste de l’hôte.
- **Navigation clavier** (GPUI) : `HotkeyAction::PreviousMarker` et `HotkeyAction::NextMarker` sont liés à `[` et `]` par défaut parmi les touches non modifiées. L’ensemble navigable est constitué des marqueurs placés dans la disposition courante (toute forme, tout panneau) qui portent un `MarkerDetail` ; ils sont ordonnés par heure d’ancrage croissante, les ex æquo suivant l’ordre de la liste de l’hôte, avec bouclage aux deux extrémités. Avec un marqueur actif dans l’ensemble, Précédent/Suivant passe à son voisin ; sans (ou quand le marqueur actif est périmé ou absent de l’ensemble), Suivant sélectionne le premier et Précédent le dernier. La sélection définit `active_marker`, efface `hovered_marker` et émet une fois l’événement existant `MarkerInteractionChanged` ; elle n’écrit pas dans l’historique et ne modifie ni la fenêtre d’affichage ni les Overlays. Sans cible, la touche n’est pas consommée. Les cartes épinglées suivent les règles existantes de carte/cession des entrées (`marker_cards_allowed`) ; voir [Interaction et raccourcis](interaction.md).

## Persistance : `marker_store`

`klinegp::marker_store` (réexporté aussi à la racine de la caisse `klinegp`) convertit une liste complète de marqueurs en JSON versionné et inversement. C’est un codec pur : il n’effectue aucune E/S de fichiers, ne charge rien automatiquement et n’appelle jamais `replace_markers` sur une vue.

- `MARKER_FORMAT_VERSION = 1` ; le document est `{"version":1,"markers":[...]}` avec un objet par `ChartMarker` utilisant les champs `id`, `pane`, `anchor`, `label`, `style` et `detail`. Formes JSON : ancrages `{"bar":{"time_ms":...,"side":"above"}}` ou `{"point":{"time_ms":...,"price":...,"side":"below"}}` ; style `{"color":{"palette":2},"shape":"bubble"}` ou `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}` ; côtés et formes en snake_case (`above`/`below`, `bubble`/`dot`/`flag`).
- API publique : `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` avec `new` et `validate`, `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` et `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}` ; `index` est la position 0-based dans `markers`.
- Rigueur : seule `version == 1` est acceptée (`0` et `2+` renvoient `UnsupportedVersion`) ; les champs inconnus sont rejetés à chaque niveau (enveloppe, marqueur, style, détail et à l’intérieur des charges utiles `MarkerAnchor`), tout comme les libellés d’énumération inconnus et les champs manquants. La validation correspond à celle d’`overlay_store` : d’abord la version, puis une seule passe sur `markers` qui valide le marqueur à sa position 0-based et vérifie son id par rapport aux entrées précédentes ; la première défaillance l’emporte (`InvalidMarker { index, source }` ou `DuplicateId { index, id }` pour l’entrée ultérieure). `serialize_markers` valide d’abord ; tout échec renvoie `Err` et aucune liste ni JSON partiel.
- `marker_store` v1 est un nouveau format sans versions antérieures à migrer. `overlay_store` v1/v2 sont inchangés, `workspace_store` écrit la v2 tout en lisant encore la v1, et les marqueurs ne font pas partie des instantanés d’espace de travail.

## Règles de cession

L’interaction des marqueurs cède devant les interactions plus prioritaires :

- Un outil de dessin actif, des objets ou poignées d’Overlay et toute session active de dessin ou de glissement.
- Le glissement d’un séparateur entre panneaux, une boîte de dialogue de paramètres ouverte et le panneau de style des Overlays.
- Un menu groupé de la barre d’outils déployé.

Tant que l’une de ces interactions est active, le survol est effacé et les clics passent par le chemin normal de test de collision. La boîte de dialogue de paramètres et le champ hexadécimal du panneau de style consomment l’entrée clavier avant les raccourcis, de sorte que `[`/`]` ne naviguent pas tant qu’ils sont actifs ; avec le menu groupé de la barre d’outils déployé, la navigation des marqueurs sélectionne quand même un marqueur actif lorsqu’une cible existe, mais la carte épinglée reste masquée tant que `marker_cards_allowed` est faux (boîte de dialogue de paramètres, menu groupé ou panneau de style ouvert), conformément aux règles existantes de cession des cartes.

## Événements

Les changements de marqueurs sont rapportés par deux variantes de `ChartEvent` :

- `MarkersChanged { markers: Vec<ChartMarker> }` est émis quand `replace_markers` ou `clear_markers` change réellement la liste ; la charge utile porte les nouveaux champs (`pane`, `style.color`, `style.shape`).
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` est émis quand l’état de survol ou d’épinglage change, y compris lors de la navigation clavier.

Consultez [Événements](events.md) pour les charges utiles, l’ordre de diffusion et les API d’abonnement. Les hôtes qui n’appellent jamais `replace_markers` ne reçoivent aucun événement de marqueur. Les groupes liés n’échangent jamais de marqueurs, de marqueurs actifs ni de cartes.

## Limites

- Les marqueurs sont en lecture seule : il n’y a ni création, ni édition, ni glissement, ni suppression de marqueur depuis le graphique.
- Les marqueurs peuvent cibler n’importe quel panneau de la disposition effective, mais l’ancrage n’utilise que l’axe de prix principal de ce panneau ; les axes Y secondaires n’ancrent pas de marqueurs. Les panneaux masqués par la maximisation d’un autre panneau sont ignorés pour l’image.
- Seules les trois formes intégrées sont disponibles (`Bubble`, `Dot`, `Flag`) ; il n’y a ni formes personnalisées, ni icônes, ni images, ni texte enrichi, ni animations, et Dot ne dessine intentionnellement aucun texte de libellé.
- Les couleurs sont `OverlayColor::Palette(index)` pour la `series_palette` à 8 couleurs ou `OverlayColor::Custom(Color)` RGBA.
- La navigation clavier (`[`/`]`), les cartes de résumé au survol et les cartes de détail épinglées sont réservées à GPUI ; la TUI suit l’état de survol des marqueurs sans dessiner de carte de résumé au survol, et n’a ni carte de détail fixe, ni navigation clavier des marqueurs, ni liaison `ChartLinkGroup` (voir [Terminal TUI](terminal.md)). Il n’y a ni focus Tab, ni sémantique d’accessibilité par marqueur, ni API d’ouverture/sélection programmatique.
- Les marqueurs ne sont pas écrits dans `overlay_store` ni `workspace_store`. Après un changement de `Series`, l’hôte doit soumettre à nouveau les marqueurs selon la sémantique temporelle ; les ancrages périmés sont ignorés pour l’image. Utilisez `marker_store` (côté hôte) si la persistance est nécessaire.
- Le texte des cartes utilise des largeurs estimées et la troncature, sans défilement ; les marqueurs denses peuvent être ignorés aux bords de la zone de tracé.

## Voir aussi

- [Événements](events.md) — les 16 événements de graphique et la façon dont les événements de marqueur sont diffusés.
- [Dessin et Overlays](overlays.md) — objets dessinés par l’utilisateur, distincts des marqueurs en lecture seule.
- [Fonctionnalités](capabilities.md) — la surface complète des fonctionnalités et les limites globales.
- [Référence de l’API View](api-view.md) — les méthodes groupées de marqueurs et `marker_layout_stats()` sur `KLineChartView`.
- [Interaction et raccourcis](interaction.md) — liaisons par défaut `[`/`]` et liaison `ChartLinkGroup`.
