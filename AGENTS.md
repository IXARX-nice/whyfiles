# AGENTS.md

## Projet
- `whyfiles/` est le dépôt Git **et** la crate Rust ; la racine du workspace n'est qu'un conteneur.
- Application Windows 10/11 uniquement, binaire unique eframe/egui/glow, interface **en français** (libellés, erreurs, notifications).
- Modules : `ai.rs` (NVIDIA NIM), `whycode.rs` (agent), `trash.rs` (corbeille), `archive.rs` (ZIP), `update.rs` (OTA GitHub), `secrets.rs` (clé DPAPI), `ui/{mod,browser,panels,picker,theme}.rs`, `config.rs`, `instance.rs` (mono-instance).
- Pas de CI, ni formateur/linter configuré ; la release est construite et testée localement.

## Build
- Le chemin du projet contient des caractères non-ASCII (`Projet par défaut`) : ne pas se fier à un `cargo build` nu.
  Utiliser `.\build.ps1` ou définir `$env:CARGO_TARGET_DIR='C:\wf-target'`.
- `build.ps1` ajoute w64devkit/WinLibs au `PATH`, compile en release, génère `installer/assets/whyfiles.ico` via `whyfiles.exe --export-icon`, puis lance Inno Setup 7.
- Inno Setup attendu : `%LOCALAPPDATA%\Programs\Inno Setup 7\ISCC.exe` (sinon Inno 6 / Program Files).
- `installer/whyfiles.iss` préfère `C:\wf-target\release\whyfiles.exe`, sinon `..\target\release\whyfiles.exe`. Copier l'exe au bon endroit avant ISCC.
- Lancer l'app : `cargo run --release` (ou l'exe compilé). Options : `--test-toast`, `--export-icon`, `--version`, `--check-update`, `--apply-update <pid> <asset> <setup|portable> <exe>` (helper interne).

## Tests
- `cargo test --release` : tests unitaires (config, versions OTA, DPAPI) + 5 tests live `#[ignore]`.
- Les tests live exigent une clé NVIDIA dans `%APPDATA%\whyfiles\secrets.bin` (ou `NVIDIA_API_KEY`) :
  `cargo test --release live_create_file -- --ignored --nocapture`
- Noms live : `live_connection_from_saved_config`, `live_sort_demo`, `live_create_file`, `live_autonomous_create`, `live_modify_attached`. Ils créent/nettoient des dossiers dans `%TEMP%`.
- `live_modify_attached` accepte un `write` complet **ou** un `append` : ne pas coder en dur l'op attendue.

## Version, OTA et release
- Version actuelle : **1.5.3** (correctif des commandes du terminal WhyCode : redirection et accents ; voir « Pièges vérifiés »).
- Version à synchroniser partout : `Cargo.toml`, `installer/whyfiles.iss` (`MyAppVersion`, `VersionInfoVersion`, `VersionInfoProductVersion`) et pied de `README.md`.
- **Le tag Git `vX.Y.Z` est la source de vérité de l'OTA.** `src/update.rs` lit `releases/latest` de `IXARX-nice/whyfiles`, refuse les versions égales/antérieures et les pré-releases, puis télécharge :
  - installé (`%LOCALAPPDATA%\Programs\whyfiles`) → `WhyFiles-Setup.exe`, installation silencieuse Inno ;
  - portable → `whyfiles.exe`, remplacement du binaire avec sauvegarde `.exe.old`.
- Le SHA-256 fourni par GitHub (`digest`) est **obligatoire** : jamais d'exécution d'un asset non vérifié. Vérification auto au maximum une fois par 24 h (ETag).
- L'installation passe par un helper copié dans `%TEMP%\whyfiles-update\whyfiles-updater.exe`, qui attend la fin du PID, applique la mise à jour, relance l'app puis se nettoie. `quitting = true` contourne `close_to_tray`.
- Publier avec `$env:GITHUB_TOKEN = "..."` puis `.\release.ps1` (options `-SkipTests`, `-Draft`, `-Force`). Le script vérifie la cohérence des versions, teste, construit, tague, publie `WhyFiles-Setup.exe`, `whyfiles.exe` et `latest.json`.
- **Aucun token GitHub en dur** dans le code ou le dépôt. La 1.4.0 ne connaît pas l'OTA : la première version mise à jour automatiquement est ≥ 1.5.0.
- `target/`, `dist/` et `*.exe.old` sont gitignorés.

## Sécurité de la clé API
- `Config.api_key` est `#[serde(skip)]` : la clé ne doit **jamais** apparaître dans `config.json`.
- Elle est chiffrée avec DPAPI (`CryptProtectData`, entropie fixe) dans `%APPDATA%\whyfiles\secrets.bin`, liée au compte Windows.
- Au chargement, migration automatique de l'ancien champ `api_key` en clair : chiffrement puis réécriture du JSON sans la clé. `NVIDIA_API_KEY` est prioritaire (tests/CI).
- Ne jamais logguer la clé, ne jamais la copier dans le dépôt. `secrets::clear()` efface le fichier.

## Persistance
- Toute préférence passe par `Config` (`config.rs`) ; sauvegarde débouncée (500 ms) et **atomique** (`.json.tmp` puis remplacement).
- L'affichage est persistant : `view_mode`, `sort_key`, `sort_desc`, `open_tabs`, `active_tab`, `window_size`, `show_preview`, `show_hidden`, `folders_first`.
- Un nouvel onglet hérite du mode d'affichage et du tri courants (`Tab::new(path, &cfg)`).
- Thème : `theme_mode` = `light` / `dark` / `system`, plus le thème `custom` dont la palette est dans `theme_custom` (`#RRGGBB`, repli couleur par couleur sur Breeze sombre).

## Pièges vérifiés
- Corbeille : passer par `trash::to_recycle_bin` (`SHFileOperationW`, chemins absolus, double `\0`), jamais `fs::remove_*` pour `Suppr`. `Maj+Suppr` utilise `trash::delete_permanently`.
- Fermeture : avec `close_to_tray`, la fenêtre est déplacée hors écran et non détruite ; le tray et `auto_tick` dépendent de ce comportement. L'OTA force `quitting` avant `ViewportCommand::Close`.
- Fenêtres egui (correctif 1.5.1) : une `egui::Window` redimensionnable **s'élargit pour contenir son contenu et ne rétrécit jamais** — c'est ce qui faisait grossir la fenêtre WhyCode à l'ouverture. Ne pas empiler deux `with_layout(right_to_left)` dans un `ui.horizontal` (chaque sous-rangée réclame la largeur restante) ; utiliser `horizontal_wrapped`, borner la taille (`default_size`, `min_size`, `max_width`) et `ui.set_max_width(ui.available_width())`, puis tronquer les longues lignes (journal, chemins) avec `egui::Label::new(...).truncate()`.
- WhyCode : `resolve` interdit chemins absolus et `..` ; `MAX_STEPS = 6` ; le terminal n'est **jamais** auto-appliqué (confirmation obligatoire, timeout 30 s).
- Actions sans chemin : `terminal`, `search_web` et `fetch_url` ne doivent **pas** passer par `resolve` dans `execute_action_opts`, sinon elles échouent avec « chemin interdit » (chemin vide).
- Terminal : la sortie est redirigée par `Stdio::from(File)` vers `%TEMP%\whyfiles-term-<pid>.log`, **jamais** par une chaîne `> "chemin"` passée à `cmd` (Rust échappe les guillemets avec des antislashs que `cmd` refuse : « syntaxe du nom de fichier… incorrecte », code 1 pour toute commande). La commande passe par `.raw_arg` et la sortie est décodée par `decode_cmd_output` (UTF-16LE/BOM, UTF-8, puis page de code OEM) pour conserver les accents.
- Aucune fenêtre de l'explorateur Windows : ne pas réintroduire `rfd` ni de dialogue natif — utiliser `ui/picker.rs` (`open_picker`, `draw_picker`) pour les fichiers et dossiers. Ne jamais lancer `explorer.exe`, et ne pas appeler `open::that` sur un dossier : `Action::Reveal` / `reveal_in_app` ouvre le dossier dans un onglet et sélectionne l'élément.
- Nouvel outil WhyCode : mettre à jour `system_prompt`, le mapping de `parse_reply` et `execute_action_opts` ; garder les actions sensibles confirmées.
- Thèmes : toute couleur passe par `ui::theme::p()` ; ne pas réintroduire de constantes `C_*`.
- La config et `secrets.bin` vivent dans `%APPDATA%\whyfiles` ; ne jamais les copier dans le dépôt.
