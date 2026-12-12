# AGENTS.md

## Projet
- `whyfiles/` est le dépôt Git **et** la crate Rust ; la racine du workspace n'est qu'un conteneur.
- Application Windows 10/11 uniquement, binaire unique eframe/egui/glow, interface **en français** (libellés, erreurs, notifications).
- Modules : `ai.rs` (NVIDIA NIM), `whycode.rs` (agent), `trash.rs` (corbeille), `archive.rs` (ZIP), `ui/{mod,browser,panels,theme}.rs`, `config.rs`, `instance.rs` (mono-instance).
- Pas de CI, ni formateur/linter configuré ; la release est construite et testée localement.

## Build
- Le chemin du projet contient des caractères non-ASCII (`Projet par défaut`) : ne pas se fier à un `cargo build` nu.
  Utiliser `.\build.ps1` ou définir `$env:CARGO_TARGET_DIR='C:\wf-target'`.
- `build.ps1` ajoute w64devkit/WinLibs au `PATH`, compile en release, génère `installer/assets/whyfiles.ico` via `whyfiles.exe --export-icon`, puis lance Inno Setup 7.
- Inno Setup attendu : `%LOCALAPPDATA%\Programs\Inno Setup 7\ISCC.exe` (sinon Inno 6 / Program Files).
- `installer/whyfiles.iss` préfère `C:\wf-target\release\whyfiles.exe`, sinon `..\target\release\whyfiles.exe`. Copier l'exe au bon endroit avant ISCC.
- Lancer l'app : `cargo run --release` (ou l'exe compilé). Options utiles : `--test-toast`, `--export-icon`.

## Tests
- `cargo test --release` : 15 tests unitaires, 5 tests live `#[ignore]`.
- Les tests live exigent une clé NVIDIA dans `%APPDATA%\whyfiles\config.json` :
  `cargo test --release live_create_file -- --ignored --nocapture`
- Noms live : `live_connection_from_saved_config`, `live_sort_demo`, `live_create_file`, `live_autonomous_create`, `live_modify_attached`. Ils créent/nettoient des dossiers dans `%TEMP%`.
- `live_modify_attached` accepte un `write` complet **ou** un `append` : ne pas coder en dur l'op attendue.

## Version et release
- Version à synchroniser partout : `Cargo.toml`, `installer/whyfiles.iss` (`MyAppVersion`, `VersionInfoVersion`, `VersionInfoProductVersion`) et pied de `README.md`.
- `target/` et `dist/` sont gitignorés ; l'asset publié est `dist/WhyFiles-Setup.exe`.
- Dépôt public `IXARX-nice/whyfiles`, branche `main`, pas de workflow de release automatisé.

## Pièges vérifiés
- Corbeille : passer par `trash::to_recycle_bin` (`SHFileOperationW`, chemins absolus, double `\0`), jamais `fs::remove_*` pour `Suppr`. `Maj+Suppr` utilise `trash::delete_permanently`.
- Fermeture : avec `close_to_tray`, la fenêtre est déplacée hors écran et non détruite ; le tray et `auto_tick` dépendent de ce comportement.
- WhyCode : `resolve` interdit chemins absolus et `..` ; `MAX_STEPS = 6` ; le terminal n'est **jamais** auto-appliqué (confirmation obligatoire, timeout 30 s).
- Nouvel outil WhyCode : mettre à jour `system_prompt`, le mapping de `parse_reply` et `execute_action_opts` ; garder les actions sensibles confirmées.
- Thèmes : toute couleur passe par `ui::theme::p()` ; ne pas réintroduire de constantes `C_*`.
- La config (clé API incluse) vit dans `%APPDATA%\whyfiles` ; ne jamais la copier dans le dépôt.
