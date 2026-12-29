---
title: Indicateurs
description: Les 27 indicateurs intégrés avec leurs paramètres et sorties par défaut, les bascules de légende, les boîtes de dialogue de paramètres et la liaison aux axes Y.
---

# Indicateurs

KLineGP fournit 27 indicateurs intégrés ainsi qu’un chemin d’extension Rust à la compilation pour les indicateurs personnalisés. Chaque indicateur est une instance liée à un `PaneId` précis : elle lit la série courante du graphique, dessine ses sorties dans ce panneau et possède sa propre entrée de légende, ses propres indicateurs de visibilité par sortie et sa propre boîte de dialogue de paramètres. Cette page présente le catalogue intégré avec les valeurs par défaut et les sorties, puis couvre la création, la gestion, le paramétrage et la liaison aux axes Y des instances.

## Positionnement

- `ChartConfig::default()` utilise la disposition d’analyse à quatre panneaux et lie cinq instances d’indicateur : MA(20) et MA(60) sur le panneau de prix principal (`PaneId(0)`), VOL sur le panneau de volume, MACD(12, 26, 9) sur le panneau MACD et RSI(6, 12, 24) sur le panneau RSI.
- `ChartConfig::single_pane()` démarre avec un seul panneau et aucun indicateur.
- Les indicateurs sont calculés uniquement à partir de la série courante du graphique. Ils ne couvrent ni d’autres symboles ni d’autres périodes ; quand la série change, chaque instance est reconstruite sur les nouvelles données.
- Les instances d’indicateur sont propres à chaque vue de graphique. L’ensemble intégré est fixe ; les indicateurs personnalisés sont enregistrés en Rust par `KLineChartView` et créés via les mêmes API de la vue.

## Concepts clés

| Type | Rôle |
|---|---|
| `IndicatorKind` | Énumération des 27 types intégrés. `IndicatorKind::ALL` les liste tous dans l’ordre du tableau ; `default_params()` renvoie le tableau des paramètres par défaut ; `name()` renvoie le nom d’affichage court (`MA`, `BOLL`, `MACD`, ...) ; `param_count()` et `param_labels_for(locale)` décrivent les paramètres. |
| `IndicatorParams` | Tableau ordonné de paramètres `f64`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. À construire avec `IndicatorKey::new(kind, params)` (non validé), `IndicatorKey::default_for(kind)` ou les constructeurs raccourcis tels que `IndicatorKey::ma(20)`, `IndicatorKey::macd(12, 26, 9)`, `IndicatorKey::rsi(&[6, 12, 24])`. `validate()` vérifie le nombre, la finitude, les contraintes entières, les plages et les relations ; `display_name()` formate une étiquette comme `MACD(12,26,9)`. |
| `IndicatorId` | Identifiant `u32` (`pub struct IndicatorId(pub u32)`) attribué par la vue/`IndicatorSet`. |
| `IndicatorBinding` | Entrée de liaison initiale : `{ id, pane, key, y_axis_id }`, consommée à la construction de la vue. |
| `IndicatorSpec` | Identité d’une instance : `Builtin(IndicatorKey)` ou `Custom(CustomIndicatorKey)`. |
| `IndicatorSet` | L’ensemble détenu par la vue : entrées, visibilité des sorties et clés de paramètres. À lire avec `view.indicators()` (`len`, `entries`, `entry(id)`, `spec(id)`, `builtin_key(id)`, `is_visible(id, output)`). |
| `Indicator` | Définition du calcul : `outputs()` (liste d’`OutputSpec`), `warmup()`, `create_state()` et un `recompute_all()` par défaut. |
| `IndicatorState` | Machine à états incrémentielle : `step(&Bar, &mut [f64])`, `step_with_turnover` facultatif et un `snapshot()` de taille constante. |
| `OutputSpec` | Une sortie : `id: OutputId`, `name`, `draw: OutputDraw`, `color: OutputColor`. |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` construit un indicateur intégré autonome à partir d’une clé valide (les clés invalides renvoient `None`). Les API de la vue utilisent la même validation en interne, si bien qu’une clé invalide ne crée ni ne remplace jamais une instance.

## Indicateurs intégrés

Le tableau liste les 27 types dans l’ordre de `IndicatorKind::ALL`. Les paramètres par défaut sont présentés dans l’ordre de `IndicatorKind::default_params()` avec les étiquettes `param_labels_for` de cette position ; les sorties sont listées dans l’ordre des indices de sortie.

| Kind | Nom | Paramètres par défaut | Sorties (primitive) |
|---|---|---|---|
| `Ma` | MA | `[20]` (Période) | `MA` (Ligne) |
| `Ema` | EMA | `[20]` (Période) | `EMA` (Ligne) |
| `Vol` | VOL | `[]` | `VOL` (Histogramme, couleur Volume) |
| `Macd` | MACD | `[12, 26, 9]` (Rapide, Lente, Signal) | `DIF` (Ligne), `DEA` (Ligne), `MACD` (Histogramme, couleur Sign) |
| `Boll` | BOLL | `[20, 2]` (Période, Multiplicateur) | `MID`, `UPPER`, `LOWER` (Ligne) |
| `Kdj` | KDJ | `[9, 3, 3]` (Période, Lissage K, Lissage D) | `K`, `D`, `J` (Ligne) |
| `Rsi` | RSI | `[6, 12, 24]` (Période 1, Période 2, Période 3) | `RSI6`, `RSI12`, `RSI24` (Ligne, noms selon les paramètres) |
| `Sma` | SMA | `[12, 2]` (Période, Poids) | `SMA` (Ligne) |
| `Bbi` | BBI | `[3, 6, 12, 24]` (Période 1, Période 2, Période 3, Période 4) | `BBI` (Ligne) |
| `Bias` | BIAS | `[6, 12, 24]` (Période 1, Période 2, Période 3) | `BIAS6`, `BIAS12`, `BIAS24` (Ligne, noms selon les paramètres) |
| `Brar` | BRAR | `[26]` (Période) | `BR`, `AR` (Ligne) |
| `Cci` | CCI | `[20]` (Période) | `CCI` (Ligne) |
| `Dmi` | DMI | `[14, 6]` (Période, Période ADX) | `PDI`, `MDI`, `ADX`, `ADXR` (Ligne) |
| `Cr` | CR | `[26, 10, 20, 40, 60]` (Période, Période MA1, Période MA2, Période MA3, Période MA4) | `CR`, `MA1`, `MA2`, `MA3`, `MA4` (Ligne) |
| `Psy` | PSY | `[12, 6]` (Période, Période MA) | `PSY`, `MAPSY` (Ligne) |
| `Dma` | DMA | `[10, 50, 10]` (Période 1, Période 2, Période MA) | `DMA`, `AMA` (Ligne) |
| `Trix` | TRIX | `[12, 9]` (Période, Période MA) | `TRIX`, `MATRIX` (Ligne) |
| `Obv` | OBV | `[30]` (Période MA) | `OBV`, `MAOBV` (Ligne) |
| `Vr` | VR | `[26, 6]` (Période, Période MA) | `VR`, `MAVR` (Ligne) |
| `Wr` | WR | `[6, 10, 14]` (Période 1, Période 2, Période 3) | `WR1`, `WR2`, `WR3` (Ligne) |
| `Mtm` | MTM | `[12, 6]` (Période, Période MA) | `MTM`, `MAMTM` (Ligne) |
| `Sar` | SAR | `[2, 2, 20]` (Facteur de départ, Pas d’accélération, Facteur maximal) | `SAR` (Cercle, couleur Midpoint) |
| `Ao` | AO | `[5, 34]` (Période courte, Période longue) | `AO` (Histogramme, couleur Rising) |
| `Roc` | ROC | `[12, 6]` (Période, Période MA) | `ROC`, `MAROC` (Ligne) |
| `Pvt` | PVT | `[]` | `PVT` (Ligne) |
| `Emv` | EMV | `[14, 9]` (Période, Période MA) | `EMV`, `MAEMV` (Ligne) |
| `Avp` | AVP | `[]` | `AVP` (Ligne) |

Règles de paramètres imposées par `IndicatorKey::validate` :

- `Ma`, `Ema` : la période est un entier dans `1..=1000`. `Vol` : aucun paramètre. `Pvt`, `Avp` : aucun paramètre.
- `Macd` : les trois paramètres sont des entiers dans `1..=1000` et `fast < slow`.
- `Boll` : la période est un entier dans `2..=1000`, le multiplicateur est un décimal fini dans `0.1..=10.0`.
- `Kdj`, `Rsi` : trois entiers, chacun dans `1..=1000`.
- `Sma` : la période et le poids sont des entiers dans `1..=1000`, et le poids ne doit pas dépasser la période.
- `Ao` : les périodes courte et longue sont des entiers dans `1..=1000`, et la courte doit être inférieure à la longue.
- `Sar` : trois décimaux finis dans `0.01..=100.0`, et le facteur de départ ne doit pas dépasser le facteur maximal.
- Tous les autres paramètres de type période (`Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Roc`, `Emv`) sont des entiers dans `1..=1000`.

Les primitives de dessin des sorties sont `OutputDraw::Line` (polyligne), `OutputDraw::Histogram` (barres depuis une ligne de base zéro) et `OutputDraw::Circle` (un point par valeur finie à la position de la barre). Les couleurs sont résolues par la couche d’affichage par rapport au thème actif :

- `OutputColor::Palette(i)` utilise `theme.series_palette[i % 8]`.
- `OutputColor::Volume` utilise `theme.volume_up` quand la barre clôture à ou au-dessus de son ouverture, sinon `theme.volume_down`.
- `OutputColor::Sign` utilise `theme.up` quand la valeur est `>= 0`, sinon `theme.down`.
- `OutputColor::Midpoint` utilise `theme.up` quand la valeur est inférieure à `(high + low) / 2` de la barre, sinon `theme.down` ; le point est ignoré lorsque la barre est absente.
- `OutputColor::Rising` utilise `theme.up` quand la valeur est supérieure à la sortie brute de la barre précédente (une valeur précédente absente ou non finie compte comme moins l’infini), sinon `theme.down` ; la première barre est donc colorée comme montante.

## Ajouter et gérer des instances dans la vue

| Méthode | Comportement |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | Crée une instance sur l’axe principal du panneau. Échoue (`None`) pour une clé invalide ou un panneau inconnu, sans modifier l’état. |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | Idem, mais lié à un axe Y précis ; un identifiant d’axe inconnu est ramené à l’axe principal. |
| `remove_indicator(id, cx) -> bool` | Supprime l’instance et sa liaison de légende/plage automatique. Si un panneau secondaire n’a plus d’indicateurs, il est supprimé aussi (le panneau principal est toujours conservé). |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | Valide la clé intégrée comme `create_indicator`, puis crée atomiquement un nouveau panneau d’indicateur et son instance. `PaneInsert::After(pane)` insère après un panneau existant (une cible inconnue échoue), `PaneInsert::End` ajoute à la fin de la disposition. Le nouveau panneau prend par défaut un ratio de hauteur de 0.16 et un axe linéaire à droite ; l’indicateur se synchronise immédiatement sur la série courante et appartient à ce nouveau panneau ; les échecs ne changent rien. |
| `remove_pane(pane, cx) -> bool` | Supprime un panneau non principal avec ses indicateurs ; `false` pour le panneau principal ou un identifiant inconnu. Les identifiants restants ne sont pas renumérotés, et la règle de suppression automatique de `remove_indicator` (un panneau non principal sans indicateur restant est aussi supprimé) est conservée. |
| `indicators() -> &IndicatorSet` | Lit les entrées courantes, les clés de paramètres, les sorties et la visibilité par sortie. |
| `toggle_indicator_output(id, output_index, cx) -> bool` | Inverse la visibilité d’une sortie ; identique à un clic sur cette sortie dans la légende. |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

Les nouvelles instances se synchronisent immédiatement sur la série courante et toutes les sorties démarrent visibles. `create_indicator` / `create_indicator_on_axis` ne changent ni la sélection, ni l’outil de dessin actif, ni la fenêtre d’affichage.

## Légende, sorties et paramètres

- **Légende :** chaque panneau affiche le nom court de l’indicateur (`MA(20)`, `MACD(12,26,9)`, `VOL`, ...) avec ses sorties. Cliquer sur une entrée de sortie bascule cette sortie, ce qui équivaut à appeler `toggle_indicator_output` ; les sorties masquées sont ignorées lors du dessin et de la mise à l’échelle automatique de l’axe du panneau. Lorsque le réticule survole le graphique, chaque sortie visible ajoute sa valeur à la barre survolée (par exemple `MA(20): 1203.45`, `DIF: 0.153`) ; les valeurs suivent la barre et la légende revient aux libellés seuls lorsque le pointeur quitte le graphique. Les barres en préchauffage, manquantes ou hors limites n’affichent pas de valeur.
- **Boîte de dialogue de paramètres :** `open_param_dialog(id, cx)` ouvre la boîte de dialogue pour une instance intégrée ou personnalisée enregistrée (renvoie `false` pour un identifiant inconnu ou un indicateur sans paramètres comme `Vol`). `confirm_param_dialog(cx)` valide et applique les valeurs modifiées (des valeurs invalides laissent la boîte ouverte et affichent l’erreur) ; `cancel_param_dialog(cx)` la ferme sans modification ; `param_dialog()` renvoie l’état courant de la boîte de dialogue, ou `None`.
- **Mise à jour des paramètres hors boîte de dialogue :** `set_indicator_key(id, key, cx)` remplace la clé de paramètres en dehors de la boîte de dialogue. Elle valide la nouvelle clé, reconstruit le moteur d’exécution, synchronise sur la série courante, conserve la visibilité existante des sorties (les nouvelles sorties sont visibles par défaut) et ferme la boîte de dialogue de cette instance si elle est ouverte. Une clé invalide ou un identifiant inconnu renvoie `false` et laisse l’ancienne instance intacte.

## Liaison à l’axe Y

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` lie une instance à un axe Y de son panneau. `None` désigne l’axe principal du panneau (le premier axe configuré, linéaire à droite par défaut) ; un identifiant d’axe inconnu est ramené à `None`. La liaison invalide seulement le cache de scène et demande un redessin — elle ne recalcule pas les données de l’indicateur. La disposition multi-axes et la configuration d’axes personnalisés sont décrites avec les API d’axes dans la [Référence de l’API View](api-view.md).

## Indicateurs personnalisés

Les indicateurs personnalisés sont du code Rust ordinaire compilé dans le crate de l’hôte et enregistré par vue. Aucun script, aucune bibliothèque dynamique et aucun rechargement à chaud n’intervient.

- `IndicatorDefinition` fournit un `id()` stable (ASCII non vide jusqu’à 128 octets ; `.`, `_`, `-`, `:` autorisés), un `name()` d’affichage, `parameters() -> &'static [IndicatorParamSpec]` et `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`.
- `IndicatorParamSpec::integer(label, default, min, max)` et `IndicatorParamSpec::decimal(label, default, min, max)` décrivent des paramètres numériques (plage inclusive, métadonnées finies, valeur par défaut dans la plage).
- `Indicator` fournit `outputs()` (`OutputSpec` avec `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band` et sémantique `OutputColor`), `warmup()` et `create_state()` (`IndicatorState` avec mise à jour incrémentale `next(&IndicatorInput)` et `compute_batch` parallèle optionnel).
- `IndicatorRegistry` détient les définitions enregistrées sur une `KLineChartView`. `register_indicator(Arc<dyn IndicatorDefinition>)` valide les métadonnées, construit le prototype avec les paramètres par défaut et valide ses sorties avant de stocker quoi que ce soit ; les doublons et les définitions invalides sont rejetés.
- Après l’enregistrement, créez des instances avec `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` ou `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` ; les deux renvoient `Result<IndicatorId, IndicatorBuildError>` et ne laissent aucune instance partielle en cas d’échec. Les instances enregistrées réutilisent les bascules de sortie de la légende, les boîtes de dialogue de paramètres et la liaison aux axes Y exactement comme les intégrées. `set_registered_indicator_params(id, key, cx)` met à jour les paramètres d’une instance personnalisée existante (même définition uniquement ; une autre définition, des paramètres invalides ou un identifiant inconnu renvoient une erreur et conservent l’ancienne instance).
- `indicator_registry()` renvoie le registre de la vue courante. L’enregistrement n’affecte que cette vue et ne modifie ni les indicateurs existants, ni la disposition, ni la scène.
- Outre l’`IndicatorRegistry` propre à chaque vue, un `IndicatorCatalog` en lecture seule construit avec `IndicatorCatalogBuilder` peut être partagé entre vues via `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` (le registre local est prioritaire). `Step` ajoute la ligne en escalier et `Band { other }` le remplissage entre deux bornes ; `set_indicator_output_style` surcharge couleur/largeur par sortie, et `view.indicator_snapshots()` capture spécifications, rattachements d’axe, visibilité et styles sérialisables (capture seulement, sans API de restauration pour l’instant). Voir [Indicateurs personnalisés](custom-indicators.md).

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

L’exemple complet compilable (définition, état, enregistrement et mise en place de la fenêtre) se trouve dans [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

## Limites

- Paramètres numériques uniquement ; il n’y a ni paramètres de chaîne, ni booléens, ni énumérés.
- Le rendu des sorties utilise les primitives d’`OutputSpec` (Line, Step, Histogram, Circle, Band) ; `Band` remplit entre deux bornes `Line`/`Step`, sans callback de dessin arbitraire.
- Les indicateurs lisent uniquement la série courante du graphique — aucun calcul inter-symboles ou inter-périodes et aucune source de données supplémentaire au-delà de la colonne facultative de chiffre d’affaires.
- Les indicateurs personnalisés sont en Rust à la compilation uniquement : pas de scripts, de DSL ou de Python, pas de bibliothèques dynamiques, pas de rechargement à chaud, pas de primitives personnalisées et pas de protocole de sérialisation tiers.
- L’ensemble intégré est fixé à 27 types ; les types personnalisés sont adressés via `CustomIndicatorKey` et ne sont pas ajoutés à `IndicatorKind`.
- La visibilité des indicateurs et des sorties reste en mémoire. `view.indicator_snapshots()` la capture pour stockage par l’hôte (capture seulement dans cette version ; la persistance de l’espace de travail est différée à une version ultérieure).

## Voir aussi

- [Premiers pas](getting-started.md) — installer le crate et ouvrir la première fenêtre.
- [Fonctionnalités](capabilities.md) — la surface publique complète et les limites connues.
- [Dessin et Overlays](overlays.md) — la couche de dessin qui partage les panneaux et le modèle de style.
- [Référence de l’API View](api-view.md) — tableaux de méthodes groupées pour la gestion des indicateurs et les axes Y.
