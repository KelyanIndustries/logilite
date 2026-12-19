# Ajouter un appareil (même sans savoir coder)

[English version](ADDING_A_DEVICE.md)

Dans logilite, **un appareil = un petit fichier** dans `src/devices/`. Pour une souris ou un clavier proche de ceux déjà pris en charge, il suffit de décrire l'appareil : le code qui lui parle existe déjà. Une IA peut écrire ce fichier à ta place, à condition de lui donner le diagnostic de ton matériel et de tester toi-même.

## Est-ce que mon appareil est compatible ?

Branche-le **en USB, avec un câble**, et lance le diagnostic (étape 2).

| Le diagnostic indique | Difficulté |
|---|---|
| `HID++ 2.0: yes`, avec les fonctions 2201, 8110 ou 8070 marquées « used by logilite » | Facile : un fichier de description |
| `HID++ 2.0: yes`, mais 2202, 8061, 8071, 8080 ou 8081 à la place | Moyen : il faut aussi écrire le code de cette fonction |
| `HID++ 2.0: no` | Difficile : il faut connaître le protocole de l'appareil, comme pour le G29 |
| Rien, ou seulement un récepteur sans fil | Pas possible pour l'instant : logilite ne gère ni les récepteurs, ni le Bluetooth |

`046D:C232` n'est pas un vrai appareil : c'est le clavier virtuel de G HUB.

## Les étapes

### 1. Préparer le projet

1. Installe [Git](https://git-scm.com) et [Rust](https://rustup.rs). Si Rust demande les « Build Tools » de Visual Studio, accepte.
2. Sur GitHub, clique sur **Fork** en haut de la page du projet.
3. Dans un terminal, avec ton nom d'utilisateur :

```
git clone https://github.com/TON-PSEUDO/logilite
cd logilite
git switch -c mon-appareil
```

### 2. Faire le diagnostic

Quitte G HUB et logilite, puis :

```
cargo run -- --diagnostic
```

Le rapport est en anglais. La commande ne fait que lire, et le rapport ne contient aucun numéro de série.

Pour une souris, trouve aussi le numéro de chaque bouton. Appuie sur les boutons un par un et note à quoi correspond chaque numéro :

```
cargo run -- --buttons
```

### 3. Donner le prompt à l'IA

Le plus simple est d'utiliser une IA qui a accès au dossier du projet (Claude Code, Cursor, Copilot…). Avec une IA dans le navigateur, joins aussi `src/devices/mod.rs`, `src/devices/g502_hero.rs`, `src/devices/g213.rs` et ce guide.

Copie ce prompt et remplis les trois parties entre crochets :

````text
Tu vas ajouter la prise en charge d'un appareil Logitech à logilite, un
remplaçant léger de G HUB pour Windows, écrit en Rust sans dépendance.

MON APPAREIL : [nom exact, par exemple : souris G203 Lightsync, en USB]

DIAGNOSTIC :
[colle ici la sortie de : cargo run -- --diagnostic]

BOUTONS (souris seulement) :
[par exemple : 6 = bouton DPI derrière la molette]

Commence par lire docs/AJOUTER_UN_APPAREIL.md, src/devices/mod.rs et les
fichiers g502_hero.rs et g213.rs du même dossier.

Avant de coder, dis-moi en quelques phrases simples ce qui marchera, ce qui ne
marchera pas, et si une description suffit ou s'il faut du nouveau code.

Règles :
1. Crée un seul fichier src/devices/<modele>.rs, puis ajoute dans mod.rs la
   ligne « mod » et l'entrée à la FIN de MODELS.
2. Sers-toi uniquement du diagnostic et de mes réponses. N'invente jamais un
   identifiant, un numéro de bouton, une zone ou une commande. S'il manque une
   information, demande-la-moi.
3. Ne déclare que ce que le diagnostic confirme : « buttons » seulement avec la
   fonction 8110, « lights » seulement avec la fonction 8070.
4. S'il faut une fonction pas encore gérée, cite la documentation sur laquelle
   tu t'appuies. Ne copie pas de code sous licence GPL (Solaar, noyau Linux) :
   ce projet est sous licence MIT. Utilise la fonction seulement si l'appareil
   l'annonce (d.has), pour ne rien changer aux autres modèles.
5. N'écris JAMAIS dans la mémoire permanente de l'appareil (profils internes,
   options de persistance) et ne touche jamais au micrologiciel (fonctions 00C0
   à 00D0). Débrancher l'appareil doit tout annuler.
6. N'ajoute pas de dépendance et ne modifie pas les autres modèles. Écris les
   commentaires en anglais. Les textes affichés dans l'appli (label) sont en
   anglais, puis en français.
7. Ajoute l'appareil au tableau de README.md et de README.fr.md.

À la fin, lance « cargo test » et corrige jusqu'à ce que tout passe. Ne me dis
pas que l'appareil marche : donne-moi la liste précise de ce que je dois
vérifier à la main.
````

### 4. Tester sur le vrai appareil

`cargo test` vérifie la description, mais seul ton matériel dit si ça marche. G HUB et logilite doivent être fermés :

```
cargo test
cargo run
```

Ouvre **Réglages…** depuis l'icône près de l'horloge, puis vérifie :

- [ ] « Appliquer » affiche `OK` pour ton appareil ;
- [ ] les clics et la molette marchent toujours normalement ;
- [ ] chaque bouton réglable fait la bonne action ;
- [ ] le DPI change vraiment ;
- [ ] chaque zone lumineuse est la bonne, dans chaque mode ;
- [ ] après **Quitter**, l'appareil se comporte comme avant.

Un problème ? Quitte logilite, débranche et rebranche l'appareil, puis colle l'erreur à l'IA.

### 5. Proposer ton ajout

```
git add .
git commit -m "Add the NOM-DE-L-APPAREIL"
git push -u origin mon-appareil
```

Ouvre ensuite ton fork sur GitHub et clique sur **Compare & pull request**. Dans la description, mets le diagnostic, la liste ci-dessus avec ce que tu as vraiment testé, et l'IA utilisée. Ce qui n'est pas testé n'est pas un problème, tant que c'est écrit.

## Comment décrire un appareil

Exemple avec une souris **fictive** :

```rust
use super::{Button, Kind, Model, Zone};

pub const MODEL: Model = Model {
    pid: 0x1234,
    name: "G000",
    kind: Kind::Mouse,
    buttons: &[Button { number: 6, label: ("DPI button", "Bouton DPI") }],
    lights: &[Zone { key: "mouse_logo", label: ("Mouse: logo", "Souris : logo"), default: "cycle 8000", id: 0, parts: &[] }],
    custom: None,
};
```

| Champ | Où trouver la valeur |
|---|---|
| `pid` | Dans le diagnostic, après `046D:` |
| `kind` | `Mouse`, `Keyboard` ou `Wheel` |
| `buttons` | Numéros donnés par `--buttons`, de 6 à 16. Les boutons 1 à 5 gardent leur rôle normal |
| `label` | Texte affiché dans l'appli : en anglais, puis en français |
| `lights` → `id` | Numéro de la zone dans le diagnostic, 4 zones au plus |
| `lights` → `key` | Nom du réglage dans le fichier. Reprends une clé existante si elle convient (`keyboard`, `mouse_dpi`, `mouse_logo`), avec le même `default` |
| `lights` → `parts` | Les 5 zones d'un clavier comme le G213, sinon vide |
| `custom` | `None`, sauf pour un appareil sans HID++ 2.0 (voir `g29.rs`) |

La fenêtre de réglages, le fichier de réglages et l'icône s'adaptent tout seuls.

Limite actuelle : si deux souris connues sont branchées, une seule est gérée. C'est pareil pour les claviers et les volants.
