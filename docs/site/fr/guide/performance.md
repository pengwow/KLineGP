---
title: Performances
description: Ce que mesurent les contrôles de performance P7, P8 et P10, comment fonctionne la règle de régression P95 de 15 % et les charges de travail fixes sur lesquelles ils reposent.
---

# Performances

Les contrôles de performance de KLineGP sont des tests de non-régression du graphique lui-même. Elles exécutent des charges de travail synthétiques fixes et comparent le P95 courant à une référence capturée sur la même machine. Ce ne sont ni des comparaisons entre bibliothèques, ni des promesses de FPS, ni des engagements de niveau de service pour mobile ou multi-plateforme.

## Ce que mesurent les contrôles

- **P7 — P95 de construction de scène hors ligne du cœur pur.** La métrique `scene_build_us` sans interface graphique couvre uniquement la construction de scène du cœur pur : disposition, synchronisation et calcul des indicateurs, mise à l’échelle automatique, graduations, panneaux, chandeliers, indicateurs, axes, légende, Overlays et `SceneBuilder::finish()`. Elle s’exécute sans fenêtre GPUI et exclut le dessin et l’encodage GPUI, la présentation, la synchronisation verticale et l’intervalle entre trames de la fenêtre. La charge de travail fixe est de 100,000 barres synthétiques d’une minute dans une fenêtre logique de 1280×720, avec quatre panneaux, cinq liaisons d’indicateurs, sept Overlays, 30 trames de préchauffage et 600 trames échantillonnées.
- **P8 — P95 du travail par trame en fenêtre réelle pour la charge 100k.** `frame_work_us` couvre la construction de scène ainsi que le dessin et l’encodage GPUI, mais pas la présentation, la synchronisation verticale ni l’intervalle entre trames GPU. La charge fixe est de 100,000 barres synthétiques d’une minute dans une fenêtre réelle de 1280×720, avec les quatre panneaux par défaut, cinq liaisons d’indicateurs, sept Overlays et un balayage de 420 trames piloté par l’exemple à fenêtre réelle `basic_candles --frame-bench`.
- **P10 — P95 du travail par trame en fenêtre réelle pour la charge 1M en vue complète.** Cette porte utilise la même métrique `frame_work_us` sur 1,000,000 de barres synthétiques d’une minute à `bar_width = 0.001` (vue entièrement dézoommée, toutes les barres visibles), avec quatre panneaux, cinq indicateurs, sept Overlays et un balayage de 420 trames piloté par `p10_fullview_bench`. La charge fixe en vue complète sollicite le chemin Column LOD ; les notes complètes décrivent cette charge ainsi que les sondes ultérieures sur le LOD, les résumés par blocs et la mise en cache.

P9, P11 et les investigations ultérieures, ainsi que les autres sondes (y compris les charges 1M sans interface, zoom, temps réel et fenêtres alternatives), ne sont pas répétés ici comme de nouveaux résultats. Consultez-les dans les [notes de référence complètes](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Références et règle des 15 %

Les références sont propres à chaque machine et sont générées sur la machine de référence fixe macOS arm64 (Apple M4). Changer le processeur, le système d’exploitation, la chaîne d’outils ou une dépendance clé impose de générer de nouvelles références sur cette machine. P8 et P10 nécessitent en plus une session graphique réelle, ouverte avec un utilisateur connecté et non verrouillée. Les chiffres issus d’exécuteurs hébergés ne sont pas directement comparables aux exécutions de référence locales.

Un contrôle bloque lorsque le P95 courant dépasse le P95 de référence multiplié par `(1 + 0.15)`, soit plus de 15 % au-dessus de la référence. Les seuils ne sont pas relâchés automatiquement. Les scripts signalent séparément une machine non conforme ou une référence invalide, plutôt que de forcer silencieusement le résultat.

`frame_work_us` exclut la présentation GPU et la synchronisation verticale ; il ne prouve donc pas une fréquence d’images de bout en bout. Les résultats appartiennent à l’environnement fixe et à la charge fixe dans lesquels ils ont été capturés, et non à d’autres matériels, d’autres charges de travail ou à des cibles mobiles et multi-plateformes.

## Exécution des contrôles

Les fichiers JSON de référence sont locaux et ignorés par Git sous `docs/benchmarks/`. Générez-les d’abord sur la machine cible, actualisez-les après un changement de machine ou de système d’exploitation, puis exécutez les contrôles :

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

Les scripts de contrôle sont [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh), [frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh) et [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh). P7 utilise [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs), P8 utilise [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs), et P10 utilise [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs). Les définitions complètes des charges de travail, les détails de mesure et les sondes ultérieures se trouvent dans les [notes de référence](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).
