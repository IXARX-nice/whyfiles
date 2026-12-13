# whyfiles

**whyfiles** est un explorateur de fichiers ultra-léger pour Windows 10, écrit en Rust,
inspiré de **Dolphin** (KDE Plasma) et boosté par un **agent IA NVIDIA NIM** qui range
les dossiers tout seul.

> Interface à thèmes (Breeze, Nord, Dracula, Solarized, contraste élevé), onglets,
> fil d'Ariane, aperçu, filtre, tri automatique par IA, corbeille Windows,
> archives ZIP et notification Windows rédigée par le modèle.

---

## Nouveautés 1.5.3

- **Correctif — commandes du terminal** : toute commande échouait avec
  « code de sortie 1 » / « La syntaxe du nom de fichier, de répertoire ou de volume est
  incorrecte ». La sortie est maintenant redirigée par le processus lui-même (plus de
  chaîne `> "chemin"` ré-échappée passée à `cmd`), et les accents sont décodés
  correctement (UTF-8, UTF-16 ou page de code console).
- **Tests** : commande simple, commande entre guillemets, accents et code de sortie non
  nul sont couverts.

## Nouveautés 1.5.2

- **Sélecteurs intégrés** : joindre des fichiers, choisir le dossier de travail de
  WhyCode ou le dossier surveillé se fait désormais dans une fenêtre whyfiles
  (navigation, disques, raccourcis, chemin direct). La dépendance `rfd` est retirée :
  plus aucune boîte de dialogue de l'explorateur Windows n'apparaît.
- **Révélation sans Explorateur** : « Afficher dans whyfiles » (clic droit) et l'action
  `reveal` de WhyCode ouvrent le dossier et sélectionnent l'élément **dans l'application**.
  Le menu « Ouvrir dans l'explorateur Windows » est supprimé.
- **Correctif — terminal WhyCode** : une commande sans `path` n'échoue plus avec
  « chemin interdit ». Les actions `terminal`, `search_web` et `fetch_url`, qui n'ont pas
  de chemin relatif, ne passent plus par la validation des chemins.

## Nouveautés 1.5.1

- **Correctif — fenêtre WhyCode** : la fenêtre ne s'élargit plus toute seule à
  l'ouverture. Les rangées d'en-tête (dossier de travail, boutons, cases à cocher)
  passent à la ligne, la largeur est bornée et les longues lignes (journal, plan
  en attente, commandes) sont tronquées au lieu de pousser la fenêtre.

## Nouveautés 1.5.0

- **Mises à jour OTA (GitHub Releases)** : whyfiles interroge la dernière release du
  dépôt, compare les versions, télécharge l'asset adapté (installateur ou exe portable)
  et vérifie son **SHA-256** avant installation. Vérification automatique une fois par
  24 h, bouton « Vérifier maintenant » dans Paramètres → Mises à jour, notes de version
  et badge discret dans la barre supérieure. L'installation se fait après confirmation,
  via un helper qui attend la fermeture de l'app puis la relance.
- **Clé API chiffrée (DPAPI)** : la clé NVIDIA n'est plus écrite en clair dans
  `config.json`. Elle est stockée dans `%APPDATA%\whyfiles\secrets.bin`, chiffrée pour
  le compte Windows courant, avec migration automatique de l'ancienne clé.
- **Thème personnalisé et modes clair/sombre/système** : en plus des préréglages, un
  éditeur permet de régler chaque couleur (`#RRGGBB`) avec aperçu immédiat.
- **Persistance complète de l'affichage** : mode Détails/Compact/Grille, tri et sens,
  onglets ouverts, onglet actif et taille de fenêtre sont restaurés au démarrage.
- **Configuration atomique** : `config.json` est écrit via un fichier temporaire, avec
  sauvegarde débouncée pour éviter les écritures à chaque image.

## Nouveautés 1.4.0

- **6 thèmes + accent personnalisé** : Breeze sombre, Breeze clair, Nord, Dracula,
  Solarized clair et Contraste élevé. Couleur d'accent libre (`#RRGGBB`) et option
  « suivre le thème clair/sombre de Windows ». Changement immédiat, sans redémarrage.
- **Corbeille Windows** : `Suppr` envoie à la corbeille (restaurable depuis
  l'Explorateur), `Maj+Suppr` supprime définitivement après confirmation. Bouton 🗑
  dans la barre supérieure et entrée dédiée du menu contextuel.
- **Archives ZIP** : clic droit sur une archive → **Extraire dans « nom/ »**, avec
  protection anti zip-slip, limite de 2 Gio et renommage automatique en cas de collision.
- **Déplacer vers…** : sélecteur de destination **intégré** (navigation, disques,
  création de dossier), sans dialogue Windows.
- **WhyCode enrichi** : recherche de fichiers, grep, métadonnées, empreinte, remplacement
  de texte, ZIP, corbeille, ouverture/révélation dans whyfiles, téléchargement
  d'URL, recherche web DuckDuckGo et **terminal** (PowerShell/cmd, confirmation
  obligatoire, délai 30 s). Le prompt décrit les outils réellement disponibles.
- **WhyCode réductible** : bouton « Réduire », option de réduction automatique pendant
  une tâche, et pastille **agent en cours…** dans la barre supérieure.
- **Notifications maîtrisées** : cases à cocher pour la fin du tri et pour WhyCode
  (fin/erreur), historique dans les paramètres. Aucune notification quand l'application
  passe simplement en arrière-plan.

## Fonctionnalités

- **Explorateur façon Dolphin** : onglets, boutons précédent/suivant/parent, fil d'Ariane
  cliquable (Ctrl+L pour saisir un chemin), barre latérale (dossiers personnels, disques,
  favoris épinglés), panneau d'aperçu (métadonnées + aperçu texte), filtre instantané.
- **3 modes d'affichage** : Détails (colonnes triables), Compact, Grille d'icônes.
- **Sélecteurs intégrés** : pièces jointes de WhyCode, dossier de travail et dossier
  surveillé se choisissent dans une fenêtre whyfiles (navigation, disques, raccourcis,
  chemin direct) — aucune boîte de dialogue de l'explorateur Windows.
- **Glisser-déposer** : attrape un fichier ou une sélection (Ctrl/Shift) et dépose-le sur
  un dossier, un favori, un disque, une miette du fil d'Ariane ou la barre latérale.
  Un fantôme suit le curseur et la cible s'illumine. Menu contextuel → **Déplacer vers…**
  pour choisir n'importe quel dossier. Les boutons latéraux de la souris naviguent
  dans l'historique (précédent / suivant).
- **Tri manuel ou automatique par IA** :
  1. l'agent lit les noms, tailles, types, dates et (option) un court extrait des fichiers texte ;
  2. il demande à un modèle NVIDIA NIM de proposer des dossiers thématiques ;
  3. une fenêtre de validation montre le plan, avec cases à cocher par dossier ;
  4. les fichiers sont déplacés (ou copiés), avec gestion des collisions ;
  5. **le modèle rédige lui-même la phrase de notification Windows** ;
  6. le dernier tri est annulable (menu Agent IA → Annuler le dernier tri).
- **Sélection à la souris** : clic, Ctrl+clic, Maj+clic et **rectangle de sélection**
  en glissant sur le fond (ou Maj+glisser au-dessus des lignes). Le clic sur le fond vide
  la sélection.
- **Tri automatique** : analyse périodique toutes les N minutes (10 par défaut) et
  déclenchement immédiat dès que N nouveaux fichiers arrivent. Option **Appliquer
  automatiquement** pour ranger sans confirmation, ou proposition à valider.
- **WhyCode — assistant de fichiers** : chat intégré (menu Agent IA) où l'on décrit ce
  qu'on veut créer, modifier ou organiser. On peut joindre des fichiers pour donner du
  contexte. L'IA travaille par étapes et affiche **en direct et dans l'ordre** sa
  réflexion, ses actions et leurs résultats (horodatés). Outils : créer, écrire, ajouter,
  lire, lister, remplacer, créer un dossier, déplacer/renommer, copier, rechercher,
  grep, métadonnées, hash, ZIP, corbeille, ouverture, web et terminal. Le plan peut être
  appliqué en un clic, ou automatiquement si l'option est cochée (le terminal reste
  toujours confirmé). Toutes les écritures restent dans le dossier de travail choisi.
- **Arrière-plan** : la croix masque la fenêtre dans la zone de notification ; whyfiles
  continue le tri automatique et se rouvre par l'icône (ou se quitte par son menu).
  Une **seule instance** tourne : relancer l'application réaffiche la fenêtre existante
  au lieu d'empiler un second processus en arrière-plan.
- **Léger** : un seul exécutable natif (egui/glow), pas de WebView2, pas d'Electron.
  Les fichiers ne quittent jamais ton PC (seuls les métadonnées et les extraits choisis
  partent vers NVIDIA).

## Démarrage rapide

1. Lance `WhyFiles-Setup.exe` (ou directement `whyfiles.exe`).
2. Ouvre **Paramètres** (⚙ en haut à droite).
3. Colle ta **clé API NVIDIA**, obtenue gratuitement sur
   [build.nvidia.com](https://build.nvidia.com) (bouton *Get API Key*).
4. Choisis un **modèle** (Nemotron 3.5 Super VL est un bon compromis) et clique
   **Tester la connexion**.
5. Ouvre un dossier encombré, clique **✦ Trier avec l'IA**, vérifie le plan et applique.
6. Pour le mode automatique : Paramètres → *Tri automatique* → choisis un dossier,
   l'intervalle et le seuil, ou menu **Agent IA → Tri automatique** pour le dossier affiché.
7. Pour créer des fichiers : menu **Agent IA → WhyCode**, choisis un dossier de travail,
   joins éventuellement des fichiers et décris ta demande.

La clé est chiffrée avec DPAPI dans `%APPDATA%\whyfiles\secrets.bin` (compte Windows
courant) ; `config.json` ne la contient jamais. La variable `NVIDIA_API_KEY` est
prioritaire si elle est définie.

## Modèles proposés

Liste actualisée sur le catalogue NVIDIA NIM 2026. Les anciens modèles
`meta/llama-3.1-*`, `llama-3.3-*`, `deepseek-r1`, etc. ne sont plus servis et
provoquaient des erreurs 404.

| Modèle | Usage |
|---|---|
| `nvidia/nemotron-3.5-super-vl-120b-a12b` | recommandé : rapide (2 à 8 s) et fiable en JSON |
| `nvidia/nemotron-3.5-lightning-30b-a3b` | le plus rapide |
| `nvidia/nemotron-3-nano-omni-30b-a3b-reasoning` | raisonnement compact |
| `nvidia/nemotron-3-ultra-550b-a55b` | le plus puissant, un peu plus lent |

L'identifiant du modèle est libre : tout modèle compatible *OpenAI chat completions*
exposé par NVIDIA NIM fonctionne. L'URL de l'API est modifiable dans les options avancées.
Le raisonnement des modèles Nemotron est désactivé automatiquement pour accélérer le
tri et réserver les tokens à la réponse JSON ; en cas de refus, whyfiles réessaie sans
ce réglage. Les erreurs réseau, les surcharges (429/503) et les réponses tronquées sont
également retentées, et le parseur accepte plusieurs formats de réponse.

## Raccourcis

`Ctrl+T` nouvel onglet · `Ctrl+W` fermer · `Ctrl+L` chemin · `Ctrl+F` filtre ·
`Ctrl+A` tout sélectionner · `Ctrl+Maj+N` nouveau dossier · `F2` renommer ·
`F5` actualiser · `Suppr` corbeille · `Maj+Suppr` suppression définitive ·
`Entrée` ouvrir · `Retour arrière` parent ·
`Alt+←/→` historique · `Échap` fermer.

Souris : boutons latéraux = précédent / suivant · glisser-déposer = déplacer ·
glisser sur le fond (ou **Maj+glisser**) = rectangle de sélection ·
clic droit → **Déplacer vers…**.

## Compilation

Prérequis : Rust stable (toolchain GNU ou MSVC), un MinGW-w64 récent pour la toolchain GNU
(WinLibs, w64devkit, MSYS2…) et **Inno Setup 7** pour fabriquer le setup.

```powershell
cargo build --release
# exe : target\release\whyfiles.exe
```

Sous Windows sans Visual Studio, le plus simple est la toolchain GNU :

```powershell
rustup default stable-x86_64-pc-windows-gnu
# place le bin de MinGW (dlltool.exe, gcc.exe) dans le PATH
cargo build --release
```

Pour générer l'installeur d'un coup (icône + exe + setup) :

```powershell
winget install JRSoftware.InnoSetup.7   # une seule fois
.\build.ps1
# résultat : dist\WhyFiles-Setup.exe
```

Le setup s'installe **sans droits administrateur** dans `%LOCALAPPDATA%\Programs\whyfiles`.

## Structure

```
src/
  main.rs      point d'entrée, icône de fenêtre
  ai.rs        client NVIDIA NIM, prompt de tri, parsing du plan
  config.rs    configuration persistée (%APPDATA%\whyfiles)
  fsutil.rs    lecture de dossiers, tailles, déplacements, noms uniques
  icon.rs      icône bleue générée en code (PNG/ICO sans dépendance)
  notify.rs    toast Windows + AppUserModelID
  archive.rs   extraction/création ZIP sécurisée
  trash.rs     corbeille Windows (SHFileOperationW)
  update.rs    OTA GitHub Releases (version, SHA-256, helper d'installation)
  secrets.rs   clé API chiffrée DPAPI (secrets.bin)
  whycode.rs   assistant de code : prompt, parsing JSON, outils, terminal
  ui/          interface egui (mod.rs, browser.rs, panels.rs, theme.rs)
installer/     script Inno Setup
release.ps1    tests, build, tag Git et publication GitHub Releases
```

## Limites assumées

- Windows 10/11 uniquement (notifications WinRT, chemins Windows).
- La suppression définitive (`Maj+Suppr`) est irréversible ; `Suppr` passe par la
  corbeille Windows.
- L'aperçu est textuel (pas de miniatures d'images) pour rester léger.
- Le tri IA travaille sur les fichiers **à la racine** du dossier choisi, pas en récursif.
- En cas d'échec de parsing JSON, le plan n'est pas appliqué et l'erreur est affichée.
- L'API NVIDIA peut limiter le débit ; le mode automatique attend alors 90 s avant de
  réessayer.
- L'outil terminal exige Windows, confirmation manuelle et s'arrête au bout de 30 s.

---

whyfiles 1.5.3 - Rust · egui · NVIDIA NIM.
