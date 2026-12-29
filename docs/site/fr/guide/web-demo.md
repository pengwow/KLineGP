---
title: Démo Web
description: Découvrez la démo Web KLineGP et les commandes du terminal de la page d’accueil pour l’aperçu intégré.
---

# Démo Web

La démo complète se trouve à l’adresse `/KLineGP/preview-web/` : c’est un aperçu statique exécuté dans le navigateur, construit à partir du même code de graphique Rust/GPUI que la bibliothèque. Ouvrez la <a href="../../preview-web/" target="_blank" rel="noopener">démo Web complète</a> dans un nouvel onglet, ou lancez-la depuis le terminal de la page d’accueil pour une session intégrée et guidée.

## Ce que vous pouvez explorer

- **Un graphique Rust/GPUI à quatre panneaux** — interagissez avec le graphique principal et ses panneaux d’indicateurs, déplacez la vue, zoomez et utilisez les outils de dessin du graphique.
- **Neuf périodes et plusieurs symboles synthétiques** — passez de l’une à l’autre parmi `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` et `1M`, et parmi les symboles synthétiques `KLINE-DEMO`, `ALPHA` et `BETA`.
- **Des indicateurs, dont l’indicateur CHANNEL Rust défini à la compilation** — choisissez MA, EMA, BOLL, VOL, MACD, RSI, KDJ, WR et `CHANNEL` ; l’indicateur CHANNEL est défini en Rust et compilé dans l’aperçu.
- **Lecture de ticks et ligne du dernier cours** — jouez des ticks synthétiques à 1×, 4× ou 16× et observez la ligne du dernier cours suivre la dernière clôture.
- **Carnet d’ordres synthétique et transactions récentes** — suivez le carnet d’ordres simulé et les transactions récentes à côté du graphique.
- **Marqueurs d’événements synthétiques d’exemple** — l’espace de travail à graphique unique affiche des marqueurs d’exemple fournis par l’hôte, libellés « Marqueurs d’exemple · pas des signaux de stratégie ». Survolez une bulle pour obtenir une carte récapitulative ou cliquez dessus pour épingler la carte de détail ; ce sont des illustrations synthétiques, pas des signaux de stratégie.
- **Démos 0.4 d’extension et de style** — montez le catalogue partagé d’indicateurs (`CHANNEL` et le canal en escalier/bande STEPBAND), restylez les sorties STEPBAND, essayez le panneau de style v2 avec des couleurs hex personnalisées, enregistrez et rechargez les tracés (y compris la migration v1), utilisez les raccourcis personnalisés (`b` / `Ctrl+L`) pour changer de style ou effacer les tracés non verrouillés, et explorez le formatage des grands nombres côté hôte ainsi que l’export d’instantanés d’indicateurs.
- **Commandes et vues** — changez de thème, exportez le canevas courant en PNG, passez en plein écran, changez la langue et ouvrez la vue Matrix distincte pour observer les performances côté navigateur.

## Prérequis et données

La démo est conçue pour les navigateurs de bureau et nécessite WebGPU ou WebGL2. Toutes les données de marché sont des données synthétiques déterministes générées pour l’aperçu : ce ne sont ni un flux de données de marché réel ni un moteur d’appariement d’ordres réel. La page ne nécessite ni serveur ni clé d’API.

## Commandes du terminal de la page d’accueil

Sur la page d’accueil, le terminal pilote une copie intégrée de la démo. Le panneau de commandes utilise les libellés suivants ; les noms de l’interface chinoise sont indiqués après la barre oblique.

| Commande | Effet |
| --- | --- |
| ALIMENTATION / 电源 | Charge l’aperçu intégré, annule un démarrage en attente ou éteint le terminal ; le rallumer ouvre une nouvelle session. |
| LECTURE/PAUSE / 播放/暂停 | Définit la cible de lecture de l’application intégrée. |
| THÈME / 主题 | Bascule uniquement l’aperçu entre le thème sombre et le thème clair ; ne modifie pas le thème de la documentation. |
| PÉRIODE / 周期 | Fait défiler les périodes 1m, 5m, 15m, 30m, 1h, 4h, 1d, 1w et 1M. Changer de période conserve l’état de lecture courant. |
| VITESSE / 速度 | Fait défiler 1×, 4× et 16× tout en conservant l’état de lecture courant. |
| RÉINITIALISER / 重置 | Redémarre les données tout en conservant l’état de lecture courant, la période, la vitesse et le thème. |
| DÉMO COMPLÈTE / 完整 Demo | Ouvre la démo complète, non intégrée, dans un nouvel onglet. |

Les valeurs affichées proviennent de la véritable application intégrée et non d’estimations locales optimistes ; chaque commande attend une confirmation avant que les contrôles actifs ne se stabilisent. Si le démarrage ou une commande expire, le terminal affiche l’erreur localisée « Aperçu indisponible » avec les actions **Réessayer** et **Ouvrir la démo complète** (en chinois : « 预览不可用 », **重试**, **打开完整 Demo**).

## Écrans étroits et solutions de repli

Aux largeurs inférieures à 960 px, ou avec un pointeur grossier, la page d’accueil utilise une disposition tactile. Elle conserve l’affiche jusqu’à ce que « Lancer l’aperçu en direct » soit activé, puis charge l’aperçu intégré à la demande ; de grandes commandes de l’hôte, situées sous l’écran, gèrent la lecture et la pause, le thème, la période, la vitesse et la réinitialisation. L’iframe conserve sa taille logique fixe de 1280 × 596 et s’adapte par mise à l’échelle ; les entrées tactiles ne manipulent donc pas le graphique à l’intérieur du cadre. Ouvrez la démo complète pour interagir directement avec le graphique.

Les appareils de bureau d’au moins 960 px de large avec un pointeur fin conservent le panneau de commandes de bureau et l’interaction directe avec l’iframe. L’ensemble fonctionne toujours sans JavaScript : la page affiche l’affiche et un lien direct vers la démo complète, et elle ne crée jamais d’iframe. Les largeurs de 960 à 1180 px restent sur une seule colonne ; les écrans de bureau plus larges utilisent deux colonnes.

## URL intégrée

La page d’accueil intègre l’aperçu à l’adresse `/preview-web/?embed=1&lang=en|zh` (`en` pour le site anglais, `zh` pour le chinois), tandis que la démo complète reste à `/preview-web/`. L’URL intégrée masque l’en-tête de l’aperçu et force la vue Graphique. Pour les étapes de compilation, le comportement d’intégration et les détails du protocole, voir le [Guide de la prévisualisation Web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) destiné aux mainteneurs.
