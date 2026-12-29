---
title: Indicateurs personnalisés
description: Implémenter, enregistrer, créer et reconfigurer des indicateurs personnalisés en Rust à la compilation dans une KLineChartView.
---

# Indicateurs personnalisés

Les indicateurs personnalisés étendent l’ensemble fixe des indicateurs intégrés avec du code Rust ordinaire compilé dans le crate de l’hôte. Une définition implémente `IndicatorDefinition`, fournit les métadonnées des paramètres numériques et construit un `Indicator` incrémental. L’hôte enregistre la définition sur une `KLineChartView` précise, crée des instances à partir de celle-ci et peut ensuite remplacer les paramètres d’une instance sans reconstruire la vue.

Cette page décrit le contrat d’extension, parcourt l’exemple `HighLowChannelDef` et liste les API de la vue ainsi que les limites. Le comportement des indicateurs intégrés est traité dans [Indicateurs](indicators.md).

## Positionnement

- Les indicateurs personnalisés sont compilés dans le crate Rust de l’hôte lui-même, à la compilation. Il n’existe ni script, ni bibliothèque dynamique, ni rechargement à chaud, ni protocole d’enregistrement à l’exécution.
- Le registre appartient à une seule instance `KLineChartView`, pas à une table globale. Enregistrer une définition sur un graphique ne la rend pas visible dans une autre vue.
- La première version ne prend en charge que les paramètres numériques et réutilise les primitives de sortie existantes (ligne, histogramme et cercle) ainsi que la sémantique de couleur de thème existante.
- Les instances enregistrées se comportent comme les instances intégrées : elles rejoignent la légende du panneau, participent au calcul automatique de portée des axes, ouvrent la boîte de dialogue de paramètres partagée et se lient aux axes Y par les mêmes méthodes de la vue.

## Interfaces

### IndicatorDefinition

`IndicatorDefinition` est la description à la compilation d’un indicateur personnalisé. Son `id` est l’identité stable stockée dans `IndicatorSpec` ; son `name` est le nom d’affichage de base montré dans la légende et la boîte de dialogue de paramètres, sans le suffixe automatique des paramètres.

| Méthode | Contrat |
|---|---|
| `id(&self) -> &str` | Identifiant stable de la définition. Il doit être un identificateur ASCII non vide d’au plus 128 octets ; `.`, `_`, `-` et `:` sont autorisés, par exemple `example.high-low-channel`. |
| `name(&self) -> &str` | Nom d’affichage de base non vide. Les valeurs de paramètres sont ajoutées par le registre (`NAME(p1,p2)`), le nom ne doit donc pas les inclure. |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | Métadonnées des paramètres numériques dans l’ordre des instances. L’implémentation par défaut renvoie une tranche vide. |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | Construit une instance de calcul à partir de paramètres déjà validés. Renvoie `IndicatorBuildError::Invalid` quand la fabrique rejette les valeurs. |

### Indicator

`Indicator` décrit les sorties et crée la machine à états incrémentale qui les calcule. Le trait est `Send + Sync` et partagé par les indicateurs intégrés et personnalisés.

| Méthode | Contrat |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | Au moins une sortie. Les valeurs `OutputId` doivent commencer à 0 et être consécutives ; les noms de sortie doivent être non vides et uniques. |
| `warmup(&self) -> usize` | Les `warmup` premières barres (`0..warmup`) signalent des valeurs manquantes pour chaque sortie. |
| `create_state(&self) -> Box<dyn IndicatorState>` | Crée un état incrémental qui part du vide et avance d’une barre à la fois. |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | Résultat de référence complet dans l’ordre des sorties. L’implémentation par défaut rejoue le même `step_with_turnover` incrémental et le `snapshot` de la barre en formation depuis un état neuf ; ne la redéfinissez que si vous voulez une référence mathématique indépendante à recouper. |

### IndicatorState

`IndicatorState` est l’unité de calcul incrémentale. La vue l’avance une fois par barre et utilise un instantané pour recalculer la barre en formation sans modifier l’état validé.

| Méthode | Contrat |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | Avance d’une barre. `out.len()` est égal au nombre de sorties ; écrivez `f64::NAN` pour une valeur manquante. |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | Avance d’une barre avec la valeur d’appoint de chiffre d’affaires connue et facultative pour cette barre. L’implémentation par défaut délègue à `step`, les indicateurs indépendants du chiffre d’affaires n’ont donc pas besoin de la redéfinir. |
| `snapshot(&self) -> Box<dyn IndicatorState>` | Copie de taille constante de l’état utilisée pour recalculer une barre en formation. Elle ne doit pas copier les tableaux de sortie historiques. |

### Sorties et couleurs

`OutputSpec` est une déclaration de sortie : `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. `OutputId` est l’index basé sur zéro dans `outputs()`.

- `OutputDraw::Line` trace une polyligne des valeurs finies ; `OutputDraw::Step` trace une ligne en escalier (horizontale d’abord, puis verticale), rompue aux NaN, avec la résolution de couleur de `Line` et la prise en charge des surcharges `IndicatorOutputStyle` (largeur et couleur).
- `OutputDraw::Histogram` dessine des barres depuis une base à zéro.
- `OutputDraw::Circle` place un point à la position de chaque barre de valeur finie.
- `OutputDraw::Band { other: OutputId }` ne demande que 2 canaux de sortie. Visible, elle trace toujours sa propre frontière en `Line` (avec sa propre surcharge de style). Si `other` est valide et visible et que le zoom n’est pas dense (`bar_width >= INDICATOR_BAND_DENSE_BAR_WIDTH`, soit `1.0`), elle trace en plus le polygone fermé de remplissage entre sa frontière et celle de `other` : couleur de remplissage = sa couleur résolue avec `INDICATOR_BAND_FILL_ALPHA` et contour transparent (`a = 0`, `<polygon>` SVG avec `fill-opacity` et `stroke-opacity="0"`), sans bord vertical de fermeture ni masquage de la ligne `other`. Si `other` est aussi `Step`, le bord inverse épouse exactement les marches ; si `other` est masqué, Band ne trace que sa propre ligne `Line`.
- `Band` est validé à l’enregistrement et à la construction à l’exécution : `other` doit être dans les bornes, non auto-référencé (différent de l’`OutputId` propre du Band) et viser un `draw` de type `Line` ou `Step` (pas Histogram, Circle ni Band imbriqué), sinon l’enregistrement renvoie `IndicatorDefinitionError` et la construction `IndicatorBuildError`. Les builders de scène exportent `build_indicator_step` / `_with_blocks` et `build_indicator_band` / `_with_blocks` (`style: IndicatorOutputStyle` avant `theme` ; le `_with_blocks` de band prend seulement `self_blocks: &OutputBlocks`, sans `other_blocks`) ainsi que les variantes `_with_style` / `_with_blocks_and_style` pour Line/Histogram/Circle.

`OutputColor` est résolu par la couche d’affichage par rapport au thème actif :

| Valeur | Sémantique de couleur résolue |
|---|---|
| `OutputColor::Palette(u8)` | Utilise `theme.series_palette[index % 8]`. |
| `OutputColor::Volume` | Utilise `theme.volume_up` quand la barre clôture au-dessus ou à l’ouverture, sinon `theme.volume_down`. |
| `OutputColor::Sign` | Utilise `theme.up` quand la valeur est `>= 0`, sinon `theme.down`. |
| `OutputColor::Midpoint` | Utilise `theme.up` quand la valeur est inférieure au `(high + low) / 2` de la barre, sinon `theme.down` ; le point est ignoré quand la barre est absente. |
| `OutputColor::Rising` | Utilise `theme.up` quand la valeur est supérieure à la sortie brute de la barre précédente (une valeur absente ou non finie compte comme moins l’infini), sinon `theme.down`. |

#### Surcharge de style par sortie

- `IndicatorOutputStyle { pub color: Option<Color>, pub line_width: Option<f64> }` vaut `None` partout par `Default` (`is_default()`) ; `validate()` n’accepte pour `line_width` que `None` ou une valeur finie dans `0.5..=8.0` (`MIN_INDICATOR_LINE_WIDTH` = `0.5`, `MAX_INDICATOR_LINE_WIDTH` = `8.0`).
- `color` s’applique à `Line`, `Step`, `Histogram`, `Circle` et `Band` (couleur de base du remplissage et ligne de frontière propre) ; à `None`, la sémantique `OutputColor` habituelle s’applique (couleurs par barre de `Sign`/`Volume`, règles de saut de `Histogram`/`Circle`). `line_width` ne vaut que pour `Line`/`Step` (y compris la frontière propre d’un Band) et est ignoré par `Histogram`, `Circle` et le polygone de remplissage.
- API View : `set_indicator_output_style(id, output, style, cx) -> bool` renvoie `false` sans notify pour largeur invalide, id/sortie inconnus ou valeur identique ; sinon `true`, vide le cache de scène et notifie (aucun `ChartEvent` supplémentaire). `clear_indicator_output_style(id, output, cx) -> bool` équivaut à passer `default()` et renvoie `false` sans surcharge. `indicator_output_style(id, output) -> Option<IndicatorOutputStyle>` renvoie `None` si l’indicateur ou la sortie n’existe pas et `Some(default)` sans surcharge. La légende d’une sortie visible prend la couleur surchargée (une sortie masquée reste en `theme.axis_text`). Lors de `set_key`/`replace_runtime`, les surcharges sont conservées si le nombre de sorties ne change pas et réinitialisées sinon.

### Paramètres

`IndicatorParamSpec` décrit un paramètre numérique. Sa table de champs est partagée par la boîte de dialogue de paramètres et la validation :

| Champ | Type | Signification |
|---|---|---|
| `label` | `&'static str` | Libellé du champ dans la boîte de dialogue de paramètres. Il ne doit pas être vide. |
| `default` | `f64` | Valeur utilisée pour les nouvelles instances et lors de l’enregistrement du prototype de définition. |
| `min` | `f64` | Borne inférieure incluse. |
| `max` | `f64` | Borne supérieure incluse. |
| `integer` | `bool` | Indique si les valeurs et les métadonnées doivent être entières. |

Construisez une spécification avec `IndicatorParamSpec::new(label, default, min, max, integer)`, `IndicatorParamSpec::integer(label, default, min, max)` ou `IndicatorParamSpec::decimal(label, default, min, max)`.

- L’enregistrement valide les métadonnées : le libellé n’est pas vide, toutes les bornes et la valeur par défaut sont finies, `min <= max`, la valeur par défaut se trouve dans la plage incluse et les paramètres entiers portent des métadonnées entières.
- La création ou la mise à jour d’une instance valide chaque valeur : elle doit être finie, entière lorsque c’est requis et comprise dans la plage incluse.

### Identité, registre et erreurs

| Type | Rôle |
|---|---|
| `CustomIndicatorKey` | Clé d’instance `{ definition: IndicatorDefId, params: IndicatorParams }`, construite avec `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorSpec` | Identité d’instance : `Builtin(IndicatorKey)` ou `Custom(CustomIndicatorKey)`. |
| `IndicatorDefId` | Identifiant de définition validé ; `is_valid()` vérifie les règles d’identificateur ASCII. |
| `IndicatorRegistry` | Table de définitions par vue avec `new`, `len`, `is_empty`, `definition`, `register` et `build`. Les indicateurs intégrés n’y figurent pas. |
| `IndicatorDefinitionError` | Échec d’enregistrement : métadonnées `Invalid` ou identifiant de définition `Duplicate`. Rien n’est stocké quand l’enregistrement échoue. |
| `IndicatorBuildError` | Échec de création ou de reconfiguration d’instance : `UnknownDefinition` ou paramètres `Invalid`. |

## Implémenter une définition

L’exemple compilable dans [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) construit un canal glissant des plus hauts et plus bas. Sa forme est le modèle recommandé pour tout indicateur personnalisé :

- La structure de définition `HighLowChannelDef` renvoie l’identifiant `example.high-low-channel` et le nom d’affichage `CHANNEL`.
- Elle déclare un paramètre entier, `Window`, avec la valeur par défaut `20` et la plage incluse `2..=240`.
- L’exemple du dépôt utilise le libellé localisé `"窗口"` ; le bloc de code ci-dessous utilise `"Window"` pour que le code reste identique entre les langues. Le libellé est un `&'static str` de compilation et il est affiché tel quel.
- Le calcul `HighLowChannel` déclare trois sorties : `UPPER` (`Line`, `Palette(0)`), `LOWER` (`Line`, `Palette(1)`) et `MID` (`Circle`, `Palette(2)`).
- `warmup()` renvoie `period - 1`, les premières `period - 1` barres signalent donc des valeurs manquantes pendant que la fenêtre se remplit.
- L’état conserve une `VecDeque` de paires `(high, low)` limitée à la longueur de la fenêtre et écrit `UPPER`, `LOWER` et leur milieu dès que la fenêtre est pleine.
- `snapshot()` clone l’état de taille constante (la fenêtre avec sa longueur), et `recompute_all` reste sur l’implémentation par défaut.

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## Enregistrer, créer et mettre à jour

| Méthode de la vue | Comportement |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | Enregistre la définition dans le registre de cette vue. Un identifiant en double, des métadonnées invalides, des paramètres par défaut rejetés ou une construction par défaut en échec renvoient `IndicatorDefinitionError` et n’écrivent rien. L’enregistrement rend seulement la définition disponible pour création ultérieure ; il ne touche pas aux indicateurs existants, à la disposition ni à la scène. |
| `create_registered_indicator(pane, key, cx)` | Crée une instance sur l’axe principal du panneau et renvoie `Result<IndicatorId, IndicatorBuildError>`. Une définition inconnue, des paramètres invalides, un panneau inconnu ou un épuisement d’identifiants renvoient une erreur sans laisser d’instance partielle. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | Identique à ci-dessus, mais lié à un axe Y précis (`Some` lie à cet axe ; `None` ou un identifiant d’axe inconnu est normalisé vers l’axe principal, comme pour la création d’indicateurs intégrés). |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | Crée atomiquement un nouveau panneau d’indicateur et son instance enregistrée et renvoie `Result<(PaneId, IndicatorId), IndicatorBuildError>`. Une définition inconnue ou des paramètres invalides conservent leur `IndicatorBuildError` d’origine (`UnknownDefinition` ou `Invalid`) ; une cible `PaneInsert::After` inconnue ou des identifiants de panneau/indicateur épuisés renvoient `Invalid`. Les échecs ne laissent ni panneau ni instance partielle, et en cas de succès l’indicateur se synchronise immédiatement sur la série courante. |
| `set_registered_indicator_params(id, key, cx)` | Remplace les paramètres d’une instance personnalisée existante et renvoie `Result<bool, IndicatorBuildError>`. Seule la même définition est acceptée ; des paramètres identiques renvoient `Ok(false)`. |
| `indicator_registry()` | Renvoie une référence à l’`IndicatorRegistry` de la vue, afin que l’hôte puisse inspecter `len`, `is_empty` et les définitions enregistrées. |
| `set_indicator_catalog(catalog: Option<Arc<IndicatorCatalog>>)` | Attache un `IndicatorCatalog` en lecture seule partagé entre vues ; renvoie `bool`. |

- En cas de succès, `set_registered_indicator_params` reconstruit l’exécution à partir de la série courante, réinitialise l’état incrémental, conserve le panneau, la liaison d’axe et la visibilité des sorties, ferme la boîte de dialogue de paramètres de cette instance et demande un nouveau rendu. Des paramètres invalides, un autre identifiant de définition ou un indicateur inconnu renvoient une erreur et laissent l’ancienne instance intacte.
- Les instances enregistrées réutilisent la légende intégrée, les bascules de sortie, l’entrée de la boîte de dialogue de paramètres et la liaison aux axes Y. Lors de la confirmation de la boîte de dialogue, les valeurs éditées sont remises au registre, qui les valide par rapport aux métadonnées `IndicatorParamSpec` (finitude, contrainte d’entier et plage) ; en cas d’échec, la boîte de dialogue reste ouverte et affiche l’erreur tandis que l’ancienne instance reste inchangée.
- Le registre n’affecte que la vue courante ; les autres vues conservent leurs propres définitions et instances.

### Catalogue partagé en lecture seule

- `IndicatorCatalog` est un répertoire de définitions en lecture seule partagé entre vues. Construisez-le avec `IndicatorCatalog::builder()` ou `IndicatorCatalogBuilder::new()` ; `builder.register(definition: Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` prend `&mut self` et renvoie `Result` (pas un `Self` chaînable). `builder.build() -> IndicatorCatalog` finalise le catalogue. Interrogez-le avec `catalog.get(&id)`, `catalog.len()`, `catalog.is_empty()`, `catalog.ids()`, ou construisez une instance via `catalog.build(&CustomIndicatorKey)`.
- `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>)) -> bool` attache le catalogue, `view.set_indicator_catalog(None)` le détache et `view.indicator_catalog() -> Option<&Arc<IndicatorCatalog>>` l’emprunte. `set_indicator_catalog` ne renvoie `true` que si le pointeur `Arc` diffère de l’ancien ; il ne reconstruit ni ne modifie les instances existantes, ne vide pas le cache de scène et n’appelle pas `notify()`.
- Priorité de résolution : `IndicatorRegistry` local de `view.register_indicator(...)` > `IndicatorCatalog`. Si le registre local possède l’id mais refuse les paramètres, son erreur locale est renvoyée sans repli vers le catalogue. Le catalogue s’applique aux créations suivantes (`create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)`, `create_registered_indicator_pane(key, insert, cx)`), aux modifications de paramètres (`set_registered_indicator_params`) et aux métadonnées du dialogue (local d’abord, puis catalogue). Les instances du catalogue se modifient aussi dans le dialogue.

```rust
use std::sync::Arc;
use klinegp_core::{
    Color, CustomIndicatorKey, IndicatorCatalog, IndicatorOutputStyle, PaneId,
};

let mut builder = IndicatorCatalog::builder(); // or IndicatorCatalogBuilder::new()
builder.register(Arc::new(HighLowChannelDef))?; // &mut self, not chainable
let catalog = Arc::new(builder.build());
view.set_indicator_catalog(Some(catalog)); // true only if the Arc pointer changed

let id = view.create_registered_indicator(
    PaneId(0), CustomIndicatorKey::new("example.high-low-channel", [20.0]), cx,
)?;
view.set_indicator_output_style(
    id, 0,
    IndicatorOutputStyle {
        color: Some(Color { r: 51, g: 102, b: 204, a: 255 }),
        line_width: Some(2.0),
    },
    cx,
);
let snapshots = view.indicator_snapshots(); // capture only; no notify or cache clear
```

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

### Instantanés d’indicateurs (capture seulement)

`view.indicator_snapshots() -> Vec<IndicatorSnapshot>` (et `IndicatorSet::snapshots()`) renvoie une capture en lecture seule dans l’ordre d’ajout des indicateurs, sans effet sur `notify`, la révision ni le cache. Contenu de `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` :

- `IndicatorSnapshotSpec` (`#[serde(tag = "type", rename_all = "snake_case")]`) : `Builtin { kind: IndicatorKind, params: Vec<f64> }` (`kind` parmi les 27 noms snake_case minuscules comme `"ma"` ou `"macd"`) ou `Custom { definition: IndicatorDefId, params: Vec<f64> }` (`IndicatorDefId` est une chaîne transparente comme `"acme.xxx"`).
- `IndicatorOutputSnapshot { visible: bool, style: Option<IndicatorOutputStyle> }` : `visible` vaut `true` par défaut à la désérialisation, et `style` est omis du JSON lorsqu’il vaut la valeur par défaut.
- Aides : `IndicatorSnapshotSpec::to_indicator_spec()` (`From<&IndicatorSpec>` pour le sens inverse) et `builtin_key()`. `to_indicator_spec()` ne vérifie pas les bornes des paramètres, vérifiées lors de la reconstruction de l’indicateur.

Limite : cette version fournit **uniquement la capture d’instantanés**, sans API de restauration groupée ni d’application à la View ; la persistance d’espace de travail via `workspace_store` est reportée à une version ultérieure (0.5). `params` doivent être finis (`NaN`/`inf` deviennent `null` en JSON et échouent à la désérialisation). Pour reconstruire plus tard un indicateur personnalisé depuis un instantané, l’hôte doit d’abord enregistrer le même `definition` ou attacher un catalogue qui le contient. Exemple de fragment :

```json
{
  "spec": { "type": "builtin", "kind": "ma", "params": [10.0] },
  "pane": 0,
  "y_axis_id": null,
  "outputs": [{ "visible": true }]
}
```

## Limites

- Paramètres numériques uniquement ; il n’existe pas de types de paramètres chaîne, booléen ou énumération.
- Les sorties utilisent `OutputDraw::Line`, `Step`, `Histogram`, `Circle` ou `Band` (deux lignes de bord et un remplissage de zone) ; Band reste composé de lignes/polygones, sans primitives de dessin arbitraires ni callbacks sur canvas.
- Les indicateurs lisent uniquement la série courante du graphique. Le calcul croisé entre symboles ou périodes n’est pas disponible, et l’appoint facultatif de chiffre d’affaires est la seule entrée supplémentaire.
- Les indicateurs personnalisés sont exclusivement du Rust à la compilation : pas de langage de script, de DSL ni de Python, pas de bibliothèques dynamiques, pas de rechargement à chaud, pas de primitives graphiques personnalisées et pas de protocole de sérialisation tiers.
- Le registre local `IndicatorRegistry` est isolé par `KLineChartView` et `register_indicator` ne touche jamais une autre vue. Un `IndicatorCatalog` en lecture seule peut être partagé explicitement via `Arc`, mais il n’existe pas de registre global mutable implicite.
- La persistance reste à la charge de l’hôte : `indicator_snapshots()` capture en mémoire spécifications, ids d’axes, visibilité et styles des sorties, mais leur restauration dans les vues incombe à l’hôte dans cette version.

## Voir aussi

- [Indicateurs](indicators.md) — les 27 indicateurs intégrés, légendes, bascules de sortie et boîtes de dialogue de paramètres.
- [Référence de l’API View](api-view.md) — tableaux de méthodes groupées pour la gestion des indicateurs et la liaison aux axes Y.
- [Premiers pas](getting-started.md) — installer les crates et exécuter l’exemple `custom_indicator`.
