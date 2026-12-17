# Qermesse · Rust

Qermesse organise des sprints sur rouleaux pour un à quatre vélos. Préparez une manche sur le portable, projetez la course sur un second écran et retrouvez les résultats de la soirée dans l’historique.

![Préparation d'une course à deux dans la version Rust](docs/images/rust-accueil.jpg)

## Démarrer

Téléchargez la [préversion Rust sur GitHub](https://github.com/pata27/Qermesse/releases) et décompressez l’archive de votre système.

- **Windows x86-64** — lancez `qermesse.exe`.
- **macOS Intel et Apple Silicon** — ouvrez `Qermesse.app`. La signature est locale et l’application n’est pas notariée par Apple.
- **Linux x86-64** — lancez `./qermesse` depuis le répertoire extrait. Sous X11, installez aussi la bibliothèque `libxkbcommon-x11` (`libxkbcommon-x11-0` sous Ubuntu).

Pour compiler depuis les sources, utilisez **`cargo run --release --locked`**. Il faut un pilote OpenGL 3.3 ou plus récent. Les polices et les shaders sont intégrés au binaire.

1. Choisissez **Distance**, **Temps** ou **Poursuite**. Cliquez sur l’objectif pour le saisir, faites-le glisser ou utilisez les boutons − et +.
2. Activez les pistes occupées puis cliquez sur les noms pour les modifier. Les dossards et les couleurs se règlent dans **Réglages**.
3. Vérifiez la source en haut de l’écran. Au démarrage, **Simulateur** permet d’essayer les réglages sans matériel. Pour utiliser les vélos, ouvrez **Réglages → Boîtier USB**, sélectionnez le port, cliquez sur **Connecter** et vérifiez le diamètre du rouleau.
4. Cliquez sur **Écran public** pour ouvrir la seconde fenêtre. Déplacez-la sur le projecteur et appuyez sur **F11** dans cette fenêtre. Avec un seul écran, la course remplace le formulaire de départ.
5. Cliquez sur **Lancer la course** ou appuyez sur **Espace**. **Échap** ouvre la confirmation d’arrêt. Après l’arrivée, **Espace** prépare la manche suivante. **F2** ouvre ou ferme l’écran public.

**Voir une démonstration** enchaîne des manches sans toucher à l’historique. Une course lancée avec le simulateur depuis le formulaire est enregistrée avec la mention « Simulation ».

![Quatre cyclistes en démonstration, capture réelle du rendu OpenGL](docs/images/rust-course.jpg)

## Règles et matériel

- **Distance** de 50 à 5 000 m. L’arrivée de chaque piste est figée au passage de la cible. La course attend uniquement les pistes actives. Les égalités au même instant sont signalées.
- **Temps** de 10 à 3 600 s. Le classement repose sur la distance parcourue, puis la vitesse de pointe.
- **Poursuite** de 10 à 500 m d’écart. Le dernier est éliminé dès que l’écart avec le premier atteint le seuil. La décision intervient au plus tard au plafond de temps configuré ou à 5 000 m.

Le pilote Rust lit les trames OpenSprints à 115 200 bauds sur un fil dédié. Le départ exige une réponse `V:SS_v…`. Le firmware donne l’heure de course. En temps et en poursuite, le logiciel envoie toujours `t60` et décide de l’arrêt. En distance avec pénalité, la cible du boîtier inclut la pénalité maximale pour garder le compteur actif. Le logiciel applique les seuils individuels.

Le simulateur intégré génère des mesures à 100 Hz. L’émulateur de firmware C++ du dépôt sert uniquement aux essais du port série. Les [spécifications du protocole](docs/01-PROTOCOLE-HARDWARE.md) détaillent le firmware. **Le boîtier physique reste à valider** avant une première soirée.

## Son

Le thème original **Circuit** est intégré à l’application. La course démarre sur le premier temps et la mélodie prend de l’ampleur avec la progression de la manche. Chaque rouleau suit la vitesse de sa piste en stéréo. Les signaux du décompte, du départ, du faux départ et de l’arrivée partagent le même motif musical.

Dans **Réglages → Image et son**, réglez **Musique** et **Ambiance et signaux** séparément. Pour conserver le décompte sans accompagnement, laissez **Son** coché et ramenez **Musique** à zéro. Le banc d’essai reste silencieux.

Les [sources de la bande-son](audio/neon/README.md) décrivent la génération des pistes et les crédits.

## Rendu et mesures

Le rendu est écrit dans [src/render](src/render). Il utilise OpenGL via `glow`, les calculs vectoriels de `glam` et les fenêtres et commandes de `eframe/egui`. Les maillages du vélodrome et des vélos restent sur le GPU. Les jambes suivent le pédalier, les roues tournent selon la distance et la caméra se recentre quand les écarts augmentent. Les écarts visuels sont comprimés pour conserver toutes les pistes dans le cadre. Le simulateur interpole les positions entre deux échantillons de 10 ms pour animer les vélos. Les compteurs et le classement utilisent toujours les mesures du rouleau.

Le mode **Automatique** démarre en **Équilibré** et bascule en **Éco** si le débit reste bas. Les chronos, les noms et les commandes gardent la résolution de l’écran. **Élevé** utilise la pleine résolution jusqu’à 1 800 pixels de hauteur. **Équilibré** limite la scène à 90 % et 900 pixels de hauteur. **Éco** limite la scène à 70 % et 720 pixels et coupe les reflets et les halos. La seconde fenêtre partage les données avec l’opérateur et la scène 3D est dessinée une seule fois.

Avec le binaire optimisé, lancez par exemple les commandes suivantes.

```sh
./target/release/qermesse --demo
./target/release/qermesse --bench 600 --fullscreen --auto
./target/release/qermesse --bench 600 --fullscreen
```

Le banc d’essai désactive la synchronisation verticale, anime quatre coureurs et ignore les 30 premières images. Il mesure le temps entre images rendues et attend le GPU aux deux bornes. Il affiche la résolution de sortie, la dernière résolution interne, la moyenne et les 95e et 99e centiles. Par défaut le test utilise **Élevé**. Les options `--auto`, `--balanced` et `--eco` permettent de changer de profil.

## Données et rejeu

Les réglages, les traces JSON et le CSV récapitulatif sont conservés dans le dossier local de données de Qermesse, sous `rust/`. Sous Linux, le chemin par défaut est `~/.local/share/qermesse/rust/`. **Historique** affiche le chemin utilisé. La variable `QERMESSE_DATA` permet d’en choisir un autre. La soirée change à 5 h locales.

La nouvelle version utilise un format distinct. Les anciennes données restent en place. La commande de rejeu vérifie le classement recalculé des traces historiques et contrôle aussi les mesures des nouvelles traces.

```sh
cargo run --release --locked -- --replay tests/fixtures/course-distance-4-coureurs.json
```

## Développement

Rust stable avec l’édition 2024. Sous Linux, prévoir le compilateur système, pkg-config et les en-têtes ALSA (`libasound2-dev` sous Ubuntu). La première compilation récupère les dépendances épinglées dans `Cargo.lock`. L’exécutable fonctionne ensuite hors ligne.

```sh
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
```

Test série sous Linux, depuis la racine du dépôt, avec CMake et un compilateur C++17 pour l’émulateur.

```sh
cmake -S tools/ss_emu -B target/emu
cmake --build target/emu --parallel 2
mkdir -p .run
target/emu/ss_emu --pty --link .run/ttyRust --riders 2 --profile egaux --quiet &
emu=$!
sleep 1
QERMESSE_PORT=.run/ttyRust cargo test --locked --release race_over_serial -- --ignored
kill "$emu"
```

La version Godot est conservée pour référence avec son [ancien guide](README-godot.md). Cargo n’utilise aucun des scripts Godot ni son extension C++. Les anciens documents de conception et de recette se rapportent à cette version. Le nouveau cadrage commun remplace l’écran scindé. Le son est synthétisé et le port série se sélectionne manuellement.

Licence MIT. Les polices DejaVu sont distribuées avec leur [licence](art/fonts/DejaVu-LICENSE.txt).
