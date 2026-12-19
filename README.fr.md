# logilite

[English version](README.md)

Un remplaçant léger de Logitech G HUB pour Windows, écrit en Rust. Un seul exe de moins de 1 Mo, une icône près de l'horloge, et c'est tout.

> [!WARNING]
> **Cette appli est vibe codée.** Le code a été écrit par une IA (Claude) à partir de mes demandes, pour mon propre matériel. Elle marche chez moi, mais elle n'a pas été testée sur d'autres configurations. Utilise-la à tes risques.

## Appareils pris en charge

| Appareil | Ce qu'on peut régler |
|---|---|
| Souris G502 HERO (filaire) | DPI (affiché sur les voyants), fréquence, boutons G6 à G9, molette gauche/droite, éclairage |
| Clavier G213 | Couleur fixe, 5 zones, cycle de couleurs, respiration |
| Volant G29 | Angle de rotation (pas encore testé sur un vrai volant) |

Les autres appareils Logitech sont ignorés, mais **tu peux ajouter le tien**, même sans savoir coder : le [guide](docs/AJOUTER_UN_APPAREIL.md) contient un prompt à donner à une IA. Il n'y a ni macros complexes, ni profils par jeu.

Windows 10 (1703 ou plus récent) ou Windows 11. Pas de version Mac ni Linux : l'appli utilise directement les fonctions de Windows.

## Installation

1. Télécharge l'exe depuis la [dernière release](https://github.com/KelyanIndustries/logilite/releases/latest) : `x64` pour presque tous les PC, `arm64` pour les PC ARM (Snapdragon).
2. Range-le dans un dossier où il restera.
3. Quitte G HUB depuis son icône près de l'horloge. Les deux pilotent les mêmes appareils, donc logilite refuse de démarrer si G HUB est ouvert.
4. Lance logilite.

L'exe n'est pas signé : Windows peut afficher un avertissement SmartScreen au premier lancement.

Pour le garder au démarrage, coche **Lancer avec Windows** dans le menu de l'icône, et désactive G HUB dans le Gestionnaire des tâches, onglet **Applications de démarrage**.

## Réglages

Clique sur l'icône, puis sur **Réglages…**. Relancer l'exe quand logilite tourne déjà ouvre aussi cette fenêtre.

L'appli est en français si Windows est en français, sinon en anglais. Pour choisir, mets `en` ou `fr` dans la variable d'environnement `LOGILITE_LANG`.

Tout est enregistré dans `%APPDATA%\logilite\logilite.conf`, un fichier texte commenté que tu peux aussi modifier à la main (menu **Ouvrir le fichier de réglages**, puis **Recharger**).

Pour un bouton, choisis une action dans la liste ou tape un raccourci, par exemple `ctrl+c`, `f13`, `muet` ou `volume_haut`.

Rien n'est écrit dans la mémoire permanente des appareils : quand tu quittes logilite, la souris et le clavier reprennent leur mémoire interne.

## En ligne de commande

```
logilite --status      affiche les appareils détectés et le DPI actuel
logilite --apply       applique les réglages, puis se ferme
logilite --diagnostic  décrit le matériel Logitech branché, sans rien modifier
logilite --buttons     affiche le numéro des boutons pressés sur la souris
```

## Compiler

Avec [Rust](https://rustup.rs), sans autre dépendance :

```
cargo test
cargo build --release
```

L'exe se trouve dans `target/release/logilite.exe`.

## Contribuer

La branche `main` est protégée : fais un fork, puis une pull request. Pour un nouvel appareil, suis le [guide](docs/AJOUTER_UN_APPAREIL.md).

## Publier une version

1. Change `version` dans `Cargo.toml`, lance `cargo build` pour mettre `Cargo.lock` à jour, puis fais un commit et pousse-le.
2. Crée le tag du même numéro et pousse-le :

```
git tag v0.3.0
git push origin v0.3.0
```

GitHub Actions lance les tests, compile les exe x64 et ARM64, puis publie la release avec leurs sommes SHA-256.

## Licence

[MIT](LICENSE)

---

Projet indépendant, sans lien avec Logitech. Logitech, G HUB et les noms des appareils appartiennent à Logitech.
