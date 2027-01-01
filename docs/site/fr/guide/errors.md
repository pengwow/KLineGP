---
title: Erreurs et validation
description: Énumérations d’erreurs publiques, points d’entrée de validation, drapeaux de nouvelle tentative et règles de repli lorsque les callbacks ou les données de l’hôte sont invalides.
---

# Erreurs et validation

Cette page est une référence rapide des types d’erreur publics et des points d’entrée de validation. KLineGP exprime les échecs par des valeurs de retour `Result`, `bool` et `Option` ; il n’y a pas de rappel d’erreur global ni de système de journalisation au niveau de la bibliothèque. L’hôte enregistre ou affiche l’erreur et réessaie quand l’erreur est marquée comme réessayable. Pour les définitions de types complètes et leur documentation, voir [docs.rs/klinegp](https://docs.rs/klinegp) et [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Points d’entrée de validation

| Point d’entrée | Type d’erreur |
|---|---|
| `Bar::validate()` et `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` et `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` et `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`, `IndicatorCatalogBuilder::register`, `IndicatorRegistry::build` et création/mise à jour d’indicateurs personnalisés dans View (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError` ; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`, `KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

## Types d’erreur par domaine

### Barres, ticks et séries

| Type d’erreur | Variantes |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }` nomme le champ fautif (`open`, `high`, `low`, `close` ou `volume`). `InvalidOhlc` signale les quatre prix quand `high < max(open, close)` ou `low > min(open, close)`. `SeriesError` enveloppe `Bar` et `InvalidTick` de manière transparente et signale les incohérences d’horodatage et de montant avec les valeurs fautives.

### Indicateurs

| Type d’erreur | Variantes |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

Les contraintes de relation portées par `InvalidRelation` incluent MACD `fast < slow`, SMA `weight <= period`, AO `short < long` et un facteur de départ SAR ne dépassant pas le facteur maximal. Appelez `IndicatorParamError::localized_message(locale)` pour obtenir un message localisé affichable dans le dialogue de paramètres.

La validation de `Band` s’exécute à l’enregistrement (`IndicatorRegistry` / `IndicatorCatalogBuilder`) et à la construction à l’exécution : un `other` hors bornes, une auto-référence (`other` égal à son propre `OutputId`) ou une cible dont le `draw` n’est ni `Line` ni `Step` échoue avec `IndicatorDefinitionError::Invalid` à l’enregistrement et `IndicatorBuildError::Invalid` à la construction. `IndicatorOutputStyle::validate()` renvoie `bool` : `line_width` doit être `None` ou une valeur finie dans `0.5..=8.0`.

### Overlays et persistance

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` refuse les valeurs hors de `0.5..=8.0`. `InvalidColorIndex` est renvoyé par `OverlayColor::validate()` pour `OverlayColor::Palette` avec un indice >= 8 (le champ d’erreur s’appelle toujours `color_index`) ; `OverlayColor::Custom` n’échoue jamais la validation de couleur.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`, avec `OVERLAY_FORMAT_VERSION = 2`. La lecture accepte `1..=2` (`1` et `2`) ; `0` ou `> 2` produit `UnsupportedVersion { found, expected: 2 }`. Les Overlays sémantiquement invalides (ancrages faux, indice de palette >= 8, épaisseur hors `0.5..=8.0`) renvoient `InvalidOverlay { index, source }` avec l’`OverlayError` du cœur en `source`, pas une erreur de parsing JSON.
- `HexColorError` est une énumération d’erreur `thiserror` à une seule variante, `HexColorError::InvalidFormat`. `parse_hex_color` la renvoie pour toute entrée autre que `#RRGGBB` ou `#RRGGBBAA` en hex ASCII rogné. `set_selected_overlay_hex_color` la propage en `Err` sans modifier l’état.
- `HotkeyBindingError` implémente `std::error::Error` via `thiserror` : `CustomHotkeyBinding::new` renvoie `HotkeyBindingError::EmptyId` quand `id.trim()` est vide et `HotkeyBindingError::IdTooLong` quand `id.len() > 128` octets (exactement 128 octets est valide). `with_custom_binding` reçoit un `CustomHotkeyBinding` déjà construit.

### Marqueurs

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}` ; `validate_markers` vérifie aussi l’unicité des identifiants sur toute la liste.
- Limites de texte des marqueurs : `label` au plus 32 caractères, `title` de détail au plus 64, `summary` au plus 120, au plus 8 lignes de détail de 160 caractères chacune, et un indice de palette inférieur à 8 dans `MarkerStyle.color` (les couleurs RGBA personnalisées ne sont pas restreintes). Le texte n’est pas rogné ; un texte composé uniquement d’espaces et les caractères de contrôle sont rejetés. `ChartMarker.pane` n’est pas validé par `MarkerError`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`, avec `MARKER_FORMAT_VERSION = 1`. Seule la version 1 est acceptée ; les champs inconnus sont rejetés à chaque niveau (enveloppe, marqueur, style, détail et à l’intérieur des charges utiles `MarkerAnchor`), tout comme les libellés d’énumération inconnus et les champs manquants. La validation est une seule passe après la vérification de version : chaque marqueur est validé à son index puis vérifié pour un id déjà vu précédemment ; les échecs ne renvoient ni liste ni JSON partiel.

### Chargement, échelles et SVG

- `LoadError { message, retryable }` ; la même paire apparaît dans `LoadStatus::Error { message, retryable }`. `retry_load` ne réessaie que quand `retryable` est vrai, et une nouvelle tentative est refusée sans chargeur.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}` ; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Les avertissements sont renvoyés avec l’échelle dégradée plutôt qu’en erreur.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}` ; `NotRendered` n’est produit par le point d’entrée de la vue que lorsqu’aucun cache de scène peint n’existe encore.

## Règles de dégradation et de repli

- **Formateurs :** un rappel d’étiquette d’axe qui renvoie un texte vide, uniquement composé d’espaces ou de caractères de contrôle revient à l’étiquette intégrée. Un `TooltipFormatter` qui renvoie une liste vide masque l’infobulle ; si une ligne conservée est vide ou contient des caractères de contrôle, tout le résultat revient aux sept lignes intégrées ; au plus les `MAX_TOOLTIP_LINES = 32` premières lignes sont conservées.
- **Marqueurs :** un panneau absent de la disposition effective ou dépourvu d’échelle de prix principale (`skipped_unknown_pane`), une ancre Bar qui n’est pas exactement touchée (`skipped_missing_bar`), une projection non finie (`skipped_non_finite_anchor`), une ancre Point hors de la zone de tracé (`skipped_outside_plot`), une forme d’étiquette plus large que la zone de tracé (`skipped_too_wide`) ou un côté sans espace d’évitement (`skipped_no_slot`) font que ce marqueur est ignoré pour l’image courante seulement ; la liste de l’hôte reste inchangée et `MarkerLayoutStats` compte chaque catégorie. Les identifiants de survol ou épinglés périmés sont effacés automatiquement.
- **Chargement :** un conflit de génération écarte toute la réponse comme `LoadApply::Stale` ; une réponse dupliquée ou forgée sans requête en cours correspondante est `LoadApply::Ignored` sans effets de bord ; `Failed { retryable }` détermine si `retry_load` peut réessayer.
- **Axes :** un `AxisRange::Fixed` invalide revient à `Auto` ; une borne inférieure Log non positive ou une échelle Percent sans référence positive se dégrade en Linear avec un `ScaleWarning`. `add_y_axis` renvoie `false` pour un identifiant en double ou un panneau inconnu ; `create_indicator_on_axis` normalise un identifiant d’axe inconnu vers l’axe principal ; `convert_*_on_axis` renvoie `None` pour un axe inconnu sans repli.
- **Persistance :** `overlay_store` accepte les versions `1..=2` et rejette les versions hors `1..=2`, les Overlays invalides, les ids en double et le JSON mal formé. `marker_store` n’accepte que la version `1` et rejette les champs inconnus, les marqueurs invalides, les ids en double et le JSON mal formé. `replace_overlays` et `replace_markers` valident d’abord toute la liste, donc un échec laisse l’ancien état intact.
- **Points d’entrée sans `Result` :** `set_overlay_style`, `set_overlay_text` et les setters similaires renvoient `bool` et laissent l’état inchangé en cas d’échec ; `create_indicator` renvoie `None` pour une clé invalide ou un panneau inconnu.

## Conseils de gestion côté hôte

- Vérifiez `retryable` avant de proposer un nouvel essai ; un `LoadError` non réessayable doit être affiché comme une erreur permanente.
- Utilisez `IndicatorParamError::localized_message(locale)` pour afficher les erreurs de paramètres dans le dialogue de paramètres de l’indicateur.
- Sur `UnsupportedVersion`, n’écrasez pas silencieusement l’ancien fichier de l’utilisateur ; signalez les versions trouvée et attendue.
- Enregistrez le contexte de l’erreur (`index`, `id`, `field`, `kind`) pour pouvoir identifier l’élément fautif.
- Traitez les erreurs de données de l’hôte comme des échecs de validation d’entrée : rejetez le lot avant de le valider. Ne vous fiez pas à la journalisation de la bibliothèque ni aux hooks de panique.

## Limites

- Cette page ne liste que les types d’erreur publics et les conventions de validation ou de repli ; elle ne remplace pas la documentation API sur docs.rs.
- Certaines API d’exécution renvoient `bool` ou `Option` au lieu d’une erreur typée.
- `LoadError` ne porte que `message` et `retryable`.
- La bibliothèque ne fournit ni énumération de codes d’erreur ni système de journalisation centralisé.

## Voir aussi

- [Types de données de base](api-types.md) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker` et les types d’enveloppe.
- [Référence de l’API View](api-view.md) — types de retour des méthodes d’exécution.
- [Intégration des données](data-integration.md) — chargement, tickets de génération et issues de `LoadApply`.
- [Marqueurs d’événements](markers.md) — limites de texte et validation des marqueurs.
- [Dessin et Overlays](overlays.md) — validation des Overlays et persistance d’`overlay_store`.
