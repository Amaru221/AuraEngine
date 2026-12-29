<div align="center">
  <img src="docs/readme/banner.png" alt="Aura Engine — Des fonds d'écran animés, derrière les icônes de votre bureau" width="100%" />

  <h3>Des fonds d'écran animés, derrière les icônes de votre bureau.</h3>

  <p>
    <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/Windows-10%2F11%20x64-0078D6?style=for-the-badge&logo=windows11&logoColor=white">
    <img alt="Rust stable" src="https://img.shields.io/badge/Rust-stable-000000?style=for-the-badge&logo=rust&logoColor=white">
    <img alt="egui + mpv" src="https://img.shields.io/badge/egui%20%2B%20mpv-FF6B6B?style=for-the-badge">
  </p>
  <p>
    <img alt="74 tests passing" src="https://img.shields.io/badge/tests-74%20passing-2EA043?style=flat-square">
    <img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square">
    <img alt="Release v1.5.1" src="https://img.shields.io/github/v/release/Amaru221/AuraEngine?style=flat-square&color=7C5CFF">
  </p>
</div>

<p align="center">
  <a href="README.md">English</a> · <a href="README.es.md">Español</a> · <b>Français</b>
</p>

**Aura Engine** transforme Windows en un bureau vivant : il lit des vidéos et des fonds
statiques **derrière les icônes du bureau**, avec un vrai support multi-écran, une
pause automatique intelligente par écran, des catalogues en ligne et une interface
moderne localisée en **espagnol, anglais et français**. C'est un portage non officiel
d'[Aura](https://github.com/antwny/aura) (COSMIC Desktop) pour Windows, construit avec
**Rust + egui + mpv**.

```text
UI (egui) ──► fenêtre hôte WorkerW / Progman ──► mpv --wid ──► vidéo
    │                        ▲
    └── IPC (named pipe) ────┘  configuration JSON + état en mémoire
```

---

## 📥 Téléchargement · Version 1.5.1

| Fichier | Description |
|---|---|
| **[`aura-v1.5.1-windows-x64-setup.exe`](https://github.com/Amaru221/AuraEngine/releases)** | **Installateur recommandé** : groupe dans le menu Démarrer, raccourci bureau optionnel, lancement avec Windows optionnel, entrée dans **Applications installées** et désinstallateur. |
| `aura-v1.5.1-windows-x64.exe` | Exécutable portable. |
| `aura-v1.5.1-windows-x64.zip` | Paquet portable avec documentation, `install.ps1` / `uninstall.ps1` et le certificat public. |

Chaque artefact est accompagné de son propre fichier `.sha256`. Téléchargements :
<https://github.com/Amaru221/AuraEngine/releases>

```powershell
# Installation silencieuse
.\aura-v1.5.1-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

> **Remarque :** les paquets officiels **n'incluent ni mpv ni ffmpeg**. Aura télécharge mpv
> au premier usage et ffmpeg uniquement si vous décidez de créer des proxies 1080p.

**Nouveautés de la 1.5.1 :** bouton dossier sur les cartes de la Bibliothèque qui
révèle le fichier dans l'Explorateur avec l'élément sélectionné, pied de pagination
repensé dans Explorer avec bouton **Charger plus** toujours visible et état de
chargement, boîtes de dialogue natives de fichiers/dossiers désormais rattachées à la
fenêtre principale (jamais cachées derrière) et glyphe d'icône de dossier corrigé. Les
mises à jour automatiques consultent la dernière [release GitHub](https://github.com/Amaru221/AuraEngine/releases)
et vérifient son SHA-256.

---

## ✨ Ce qui rend Aura Engine unique

- **Un fond derrière vos icônes.** Chaque écran reçoit une fenêtre enfant sans bordure et
  click-through reparentée dans la couche du bureau `WorkerW`/`Progman` ; mpv y dessine
  avec `--wid`. Aucune fenêtre ne flotte au-dessus de votre bureau.
- **Vrai multi-écran.** Une instance mpv par écran, avec résolution, DPI et position
  indépendants. Les fenêtres hôtes se reconnectent automatiquement au branchement/retrait
  d'écrans ou au redémarrage d'Explorer.
- **Attributions persistantes par dalle.** Les fonds sont enregistrés avec l'identité
  PnP de chaque écran et non avec `\\.\DISPLAYn` : ils survivent aux mises à jour du
  pilote GPU, aux changements de port et à la renumérotation des écrans.
- **Pause automatique intelligente par écran.** Ne met en pause que l'écran concerné
  lorsqu'un jeu ou une app D3D est en plein écran (`SHQueryUserNotificationState`) ou
  lorsqu'une fenêtre recouvre réellement ce bureau ; l'état de la batterie met en pause
  globalement. Les raccourcis et le sélecteur sont désactivés tant qu'une app plein
  écran est au premier plan.
- **Proxies 1080p à la demande.** Copies H.264 réduites (max 1920×1080) de vidéos 4K,
  créées une seule fois avec le meilleur encodeur disponible — NVENC, QSV, AMF ou
  libx264 —, mises en cache et utilisées automatiquement sur les écrans de 1920×1080 ou
  moins sans toucher à l'original.
- **Fonds statiques natifs.** Appliqués via `IDesktopWallpaper`, y compris la
  restauration du fond d'origine à la fermeture d'Aura.
- **Interface rapide et non bloquante.** mpv démarre et s'arrête hors du thread de l'UI,
  l'occlusion est vérifiée séparément, les filtres de bibliothèque et les recherches de
  proxies sont mis en cache en mémoire, les miniatures se chargent en parallèle et le
  rendu est adaptatif.
- **CLI complète et instance unique.** Un named pipe garantit une instance unique et
  expose toutes les actions, dont `doctor`, les lots de proxies et la
  recherche/téléchargement MotionBGS.

---

## 📸 Captures d'écran

### Bibliothèque

<p align="center">
  <img src="docs/readme/library.png" width="860" alt="Bibliothèque Aura Engine avec cartes de miniatures, puces de proxy, favoris et bouton dossier" />
</p>

<p align="center"><sub>Bibliothèque locale avec miniatures extraites par mpv, recherche, filtres par type, tri, favoris, sélection multiple, badges par écran et puces de proxy 1080p — plus le bouton dossier qui révèle le fichier dans l'Explorateur.</sub></p>

### Explorer

<p align="center">
  <img src="docs/readme/explore.png" width="860" alt="Explorer Aura Engine avec le catalogue MotionBGS, les catégories et le pied Charger plus" />
</p>

<p align="center"><sub>Catalogues en ligne (Wallhaven, Bing Daily, MotionBGS, Pexels) avec catégories, recherche globale et la barre de pagination repensée : fournisseur et nombre de résultats à gauche, <b>Charger plus</b> toujours visible à droite.</sub></p>

### Paramètres, proxies 1080p et écrans

| Paramètres | Proxy 1080p | Écrans |
|:---:|:---:|:---:|
| <img src="docs/readme/settings.png" width="280" alt="Paramètres Aura Engine : sections Général et Apparence" /> | <img src="docs/readme/proxy.png" width="280" alt="Paramètres Aura Engine : section Proxy 1080p avec état de ffmpeg et encodeur" /> | <img src="docs/readme/displays.png" width="280" alt="Écrans Aura Engine : aperçu par écran et sélecteur de fond" /> |

<p align="center"><sub>Changement de langue à chaud (ES/EN/FR), thèmes et opacité dans les Paramètres ; gestion des proxies 1080p à la demande avec détection ffmpeg/encodeur ; attribution des fonds par écran avec aperçus et modes de mise à l'échelle.</sub></p>

---

## 🧩 Fonctionnalités

| Domaine | Ce qu'il comprend |
|---|---|
| **Bureau et lecture** | Vidéo animée derrière les icônes via `WorkerW`/`Progman` ; fonds statiques natifs via `IDesktopWallpaper` ; volume et sourdine audio par IPC mpv ; barre de lecture inférieure avec contrôles et sélecteur d'écran. |
| **Multi-écran** | Instance mpv, résolution, DPI et position indépendants par écran ; reconnexion automatique au branchement d'écrans, changement de topologie ou redémarrage d'Explorer ; attributions stockées par identité PnP et numérotées `1..=N` (primaire d'abord). |
| **Pause auto** | Pause par écran pour jeux/apps D3D plein écran et occlusion réelle par fenêtres ; pause globale sur batterie ; raccourcis en pause quand une app plein écran a le focus. |
| **Performance** | Limite FPS (`0/24/30/60`) et qualité de mise à l'échelle (Élevée, Équilibrée, Économie) à chaud ; génération de proxies 1080p à la demande avec NVENC/QSV/AMF/libx264, progression par lot, annulation et nettoyage du cache ; cache de proxies en mémoire avec revalidation peu fréquente. |
| **Bibliothèque** | Cartes à miniatures extraites par mpv, recherche, filtres par type, tri, favoris, sélection multiple, application à tous les écrans ou à un seul, badges par écran, puces de proxy (`+ Proxy 1080p`, progression, `PROXY 1080p`, `1080p natif`) et bouton dossier pour révéler dans l'Explorateur. |
| **Explorer** | Wallhaven, Bing Daily, MotionBGS (Anime, Games, 4K, Superhero, Nature) et Pexels (clé gratuite optionnelle) ; recherche textuelle ; pied de pagination repensé avec fournisseur, compteur, état de chargement et **Charger plus**. |
| **Sélecteur rapide (HUD)** | Styles grille, cinématographique et dock ; navigation clavier, molette et souris ; respecte le filtre/recherche actif de la Bibliothèque et l'affiche dans son en-tête. |
| **Thèmes et interface** | Thèmes Aura Sombre, Minuit, Clair et Personnalisé avec couleur d'accent et opacité indépendante pour conteneur, barre latérale et barre de titre ; accent dynamique extrait du fond (teinte de l'accent Windows en option) ; fenêtre translucide sans cadre avec barre déplaçable et coins arrondis ; icône de zone de notification avec menu complet et fermeture propre. |
| **En ligne et mises à jour** | Téléchargement auto de mpv portable et de ffmpeg optionnel depuis GitHub ; mises à jour automatiques depuis GitHub Releases avec vérification SHA-256 ; journaux bornés (`aura.log` tourne à 2 Mo, anciens journaux mpv nettoyés). |
| **CLI et système** | Instance unique via named pipe ; CLI complète ; raccourcis globaux ; raccourcis par page ; interface localisée en espagnol, anglais et français avec changement immédiat. |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    UI["UI egui<br/>Bibliothèque · Explorer · Écrans · Paramètres · À propos"] -->|IPC named pipe| APP["État de l'app<br/>config + moteur + fenêtres"]
    APP --> HOST["Fenêtres hôtes<br/>WorkerW / Progman"]
    HOST --> MPV["mpv --wid<br/>une instance par écran"]
    MPV --> DESK["Vidéos derrière les icônes"]
    APP --> STATIC["IDesktopWallpaper<br/>fonds statiques"]
    APP --> ONLINE["Catalogues en ligne<br/>Wallhaven · Bing · MotionBGS · Pexels"]
    APP --> PROXY["Cache de proxies 1080p<br/>ffmpeg · NVENC/QSV/AMF"]
    APP --> TRAY["Zone de notification · raccourcis<br/>sélecteur rapide HUD"]
```

- **Couche hôte** (`src/platform/host.rs`) : crée des fenêtres enfants sans bordure et
  click-through, envoie `0x052C` à `Progman` pour qu'Explorer crée `WorkerW` et
  reparente chaque hôte dans la couche du bureau (sur Windows 11 24H2+, c'est
  généralement un `WorkerW` enfant de `Progman`).
- **Moteur** (`src/engine/`) : lance `mpv.exe --wid=<HWND> --loop-file=inf --no-config --input-ipc-server=\\.\pipe\aura-…`
  par écran, échange du JSON sur le named pipe dans des threads séparés et extrait les
  miniatures.
- **App** (`src/app/`) : propriétaire unique de l'état, de la configuration, du moteur,
  des téléchargements, de l'orchestration des lots de proxies, des fenêtres, de la zone
  de notification et des raccourcis ; expose les commandes au serveur IPC et à la CLI.
- **Plateforme** (`src/platform/`) : énumération des écrans, DPI et énergie, détection
  plein écran/occlusion, `IDesktopWallpaper` et le serveur/client named pipe.
- **Pourquoi pas `mpvpaper` ?** Il dépend de `wlr-layer-shell` (Wayland) et de sockets
  Unix. L'équivalent sous Windows est `mpv --wid` sur `WorkerW`, ce que ce portage
  implémente.

---

## 🚀 Compiler et exécuter

**Prérequis :** Windows 10/11 x64 avec Direct3D 11. Optionnel : Rust stable (MSVC) avec
Visual Studio Build Tools et le SDK Windows ; [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install --id JRSoftware.InnoSetup -e`) pour empaqueter l'installateur.

```powershell
git clone https://github.com/Amaru221/AuraEngine.git AuraEngine
cd AuraEngine
cargo build --release
.\target\release\aura.exe

# Contrôles qualité utilisés par CI et Release
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets

# ZIP portable (dist\aura-v1.5.1-windows-x64.zip)
.\scripts\build.ps1 -Sign

# Installateur Inno Setup (dist\aura-v1.5.1-windows-x64-setup.exe)
.\scripts\build-installer.ps1 -Sign
```

### Autres options d'installation

- **Portable :** exécutez `aura.exe` depuis le dossier du ZIP ; si un `mpv.exe` se
  trouve à côté, il est détecté automatiquement. La configuration vit dans
  `%APPDATA%\Aura`.
- **Script PowerShell :** `powershell -ExecutionPolicy Bypass -File .\install.ps1 -TrustCertificate`
  installe dans `%LOCALAPPDATA%\Aura\bin` et crée un raccourci dans le menu Démarrer
  (options : `-NoStart`, `-NoShortcut`, `-DownloadMpv`).

### Signature du code

L'exécutable fourni est signé avec un certificat **auto-signé**
(`CN=Aura Engine (Self-Signed)`, horodatage DigiCert). Une signature auto-signée
**n'élimine pas SmartScreen** sur les autres machines ; elle n'est valide que là où le
`.cer` est importé. Pour lui faire confiance lors des tests :

```powershell
.\install.ps1 -TrustCertificate
# ou manuellement
certutil -addstore -f -user Root .\certs\aura-selfsigned.cer
certutil -addstore -f -user TrustedPublisher .\certs\aura-selfsigned.cer
```

Pour une distribution publique, utilisez un certificat émis par une AC (Azure Trusted
Signing, SignPath.io pour l'OSS, Certum/Sectigo/DigiCert) ; voir `scripts/sign.ps1`.
Depuis 2023, les AC exigent que la clé privée réside dans un token/HSM ou un service
cloud.

---

## 📊 Performance, qualité et GPU

| Métrique | Résultat | Où |
|---|---|---|
| Tests unitaires | **74 réussis** | `cargo test --all-targets` |
| Lints / format | `clippy -D warnings` et `rustfmt` propres | Workflows CI + Release |
| Video Decode · RTX 3060 · 2× 1080p · 4K H.264 30 fps | **~31,6 %** total (15,6 % + 16,1 %) | flux originaux 3840×2160 |
| Video Decode · même configuration avec proxies | **~7,7 %** total (3,6 % + 4,1 %) | proxies 1080p (1920×1080) |

Sur les fonds 4K, l'essentiel de la consommation GPU vient du **décodage vidéo** (moteur
*Video Decode*). Aura le réduit sans toucher aux originaux :

1. Ouvrez **Paramètres → Proxy 1080p**.
2. S'il n'y a pas de ffmpeg, cliquez sur **Télécharger ffmpeg** (build portable, ~35 Mo)
   ou choisissez-en un existant.
3. Cliquez sur **Générer les proxies de la bibliothèque**, ou créez/supprimez des proxies
   individuels depuis la puce de chaque vidéo dans la Bibliothèque
   (`+ Proxy 1080p` → progression → `PROXY 1080p`).

Détails du proxy : copie réduite (max 1920×1080, H.264) créée **une seule fois** avec le
meilleur encodeur disponible (NVENC, QSV, AMF, repli libx264) ; stockée dans
`%LOCALAPPDATA%\Aura\cache\proxies` et utilisée automatiquement sur les écrans de
1920×1080 ou moins tandis que les plus grands gardent la 4K ; les vidéos déjà en 1080p ou
moins sont marquées `1080p natif` et ne sont plus traitées ; les originaux ne sont jamais
modifiés ; l'annulation d'un lot ou d'une tâche individuelle est immédiate.

La **Limite FPS** et la **Qualité de mise à l'échelle** des Paramètres → Performance
s'appliquent à chaud. La limite FPS plafonne les images présentées, pas le décodage : le
proxy est le levier principal pour les fonds 4K.

---

## 📁 Structure du dépôt

```text
AuraEngine/
├── src/
│   ├── main.rs                 # démarrage, CLI vs GUI, instance unique
│   ├── app/
│   │   ├── mod.rs              # état de l'app, moteur, fenêtres, updates
│   │   ├── commands.rs         # commandes IPC, zone de notification, raccourcis
│   │   ├── downloads.rs        # téléchargements en ligne et événements
│   │   └── proxy_ops.rs        # orchestration proxies 1080p et ffmpeg
│   ├── cli.rs                  # interface en ligne de commande
│   ├── config.rs               # configuration serde, normalisation et chemins
│   ├── proxy.rs                # stockage proxies, sonde ffmpeg, worker, cache
│   ├── engine/
│   │   ├── mpv.rs              # processus mpv, IPC named pipe, extraction d'images
│   │   ├── installer.rs        # téléchargement/checksum/extraction mpv et ffmpeg
│   │   └── mod.rs              # moteur multi-écran
│   ├── platform/
│   │   ├── host.rs             # fenêtres WorkerW, reparentage, diagnostic
│   │   ├── ipc.rs              # serveur/client named pipe
│   │   ├── static_wallpaper.rs # IDesktopWallpaper
│   │   └── win.rs              # écrans, DPI, énergie, fullscreen/occlusion
│   ├── scanner/                # scan de la bibliothèque et miniatures
│   ├── online/
│   │   ├── mod.rs              # Wallhaven, Bing, Pexels
│   │   └── motionbgs.rs        # scraping et cache du catalogue MotionBGS
│   ├── theme.rs                # palette, polices Segoe UI/MDL2, styles egui
│   ├── ui/
│   │   ├── mod.rs              # shell, navigation, overlays
│   │   ├── card.rs             # carte média et aides de dessin
│   │   ├── playback.rs         # barre de lecture et contrôles
│   │   └── library.rs / explore.rs / monitors.rs / settings.rs / about.rs / switcher.rs
│   └── util.rs                 # chemins, logs rotatifs, hashes, nettoyage cache
├── assets/                     # icône de l'app et captures
├── docs/readme/                # ressources soignées pour ce README
├── certs/                      # certificat public auto-signé
├── installer/                  # script Inno Setup
├── scripts/                    # build, signature, source info, installateur
├── .github/workflows/          # CI et Release
├── CHANGELOG.md
└── README.md · README.es.md · README.fr.md
```

---

## ⌨️ CLI et raccourcis

### CLI

```text
aura [commande]
aura <fichier> [--monitor \\.\DISPLAY1]

next                 Fond suivant de la bibliothèque
prev                 Fond précédent
apply <fichier>      Applique une vidéo ou une image
pause | resume       Pause / reprise
toggle-pause         Bascule la pause
stop                 Arrête et restaure le fond d'origine
proxy <fichier>      Crée un proxy 1080p pour une vidéo 4K
proxy-all            Crée des proxies 1080p pour la bibliothèque
proxies-clear        Supprime tous les proxies 1080p générés
switcher             Ouvre/ferme le sélecteur rapide
show                 Affiche la fenêtre
settings             Ouvre les Paramètres
library | explore | monitors | about   Ouvre cette section
rescan               Rescanne la bibliothèque
status               État actuel
doctor               Diagnostic (écrans, mpv, ffmpeg, proxies, WorkerW)
install-mpv          Télécharge mpv portable
install-ffmpeg       Télécharge ffmpeg portable pour les proxies 1080p
set-wallpaper <img> [index]   Fond statique (test/diagnostic)
motionbgs <catégorie>          Ouvre Explorer dans une catégorie MotionBGS
search-motionbgs <texte> [--category id]    Recherche dans MotionBGS
download-motionbgs <texte> [--category id]  Télécharge le premier résultat
                              ids: all, anime, games, 4k, superhero, nature
quit                 Quitte Aura
```

Si Aura ne tourne pas, les commandes qui en ont besoin démarrent une instance cachée
dans la zone de notification.

### Raccourcis globaux

| Action | Raccourci |
|---|---|
| Sélecteur rapide | `Ctrl + Alt + W` (ouvrir/fermer) |
| Fond suivant | `Ctrl + Alt + →` |
| Fond précédent | `Ctrl + Alt + ←` |
| Pause / reprise | `Ctrl + Alt + Espace` |
| Arrêter le fond | `Ctrl + Alt + S` |

### Sélecteur rapide (HUD) et fenêtre principale

- HUD : flèches/WASD pour déplacer, `PgPréc`/`PgSuiv` pour paginer, `Entrée` pour
  appliquer, `Espace` pour mettre en pause, `F` pour favori, `Échap` pour fermer.
  `Ctrl+Alt+W` l'ouvre/ferme.
- Fenêtre principale : `Ctrl + 1..5` change de page (Bibliothèque, Explorer, Écrans,
  Paramètres, À propos) ; `Ctrl + Tab` parcourt les pages ; `Ctrl + F` focus la recherche
  de la Bibliothèque.
- Les builds portables affichent l'avis de mise à jour avec un lien vers la release au
  lieu d'installer automatiquement le setup.

---

## ⚙️ Configuration et chemins

| Chemin | Contenu |
|---|---|
| `%APPDATA%\Aura\config.json` | Configuration et attributions par écran |
| `%LOCALAPPDATA%\Aura\bin\mpv.exe` | mpv portable téléchargé |
| `%LOCALAPPDATA%\Aura\bin\ffmpeg.exe` | ffmpeg portable optionnel pour proxies 1080p |
| `%LOCALAPPDATA%\Aura\cache\proxies` | Proxies 1080p (`index.json`, `native.json`, `.mp4`) |
| `%LOCALAPPDATA%\Aura\cache\thumbs` | Miniatures |
| `%LOCALAPPDATA%\Aura\cache\online` | Résultats MotionBGS en cache (20 min) |
| `%LOCALAPPDATA%\Aura\wallpapers\online` | Téléchargements des catalogues |
| `%LOCALAPPDATA%\Aura\logs` | `aura.log` (rotation à 2 Mo) et journaux mpv |

La configuration est enregistrée de façon atomique et récupérée automatiquement si elle
est corrompue. Le menu de la zone de notification propose Ouvrir Aura, Fond
suivant/précédent, Pause/Reprise, Sélecteur rapide, Arrêter le fond et Quitter. Fermer
la fenêtre garde Aura dans la zone de notification (configurable dans les Paramètres).

---

## 🧯 Dépannage

**Le fond apparaît au-dessus des icônes** — Paramètres → Performance → *Mode de
composition* → **Progman**, puis réappliquez le fond.

**Les vidéos ne se lisent pas** — Paramètres → Moteur : vérifiez que mpv est détecté ;
utilisez *Télécharger mpv* ou indiquez un `mpv.exe`. Consultez
`%LOCALAPPDATA%\Aura\logs\mpv-*.log`.

**Le fond se met en pause en permanence** — désactivez *Mettre en pause les écrans
recouverts* ou *Mettre en pause en jeu plein écran* dans Paramètres → Performance. La
pause est par écran : seul l'écran recouvert s'arrête, les autres continuent.

**Le fond animé consomme trop de GPU** — l'essentiel de la consommation en 4K est le
décodage vidéo. Créez un **proxy 1080p** (Paramètres → Proxy 1080p, ou la puce
`+ Proxy 1080p` de la carte dans la Bibliothèque) : il est généré une fois et utilisé
automatiquement sur les écrans 1080p ou moins. Sinon, baissez la *Limite FPS* (plafonne
les images affichées, pas le décodage) ou la *Qualité de mise à l'échelle*. Si la
consommation reste élevée écran recouvert, vérifiez que *Mettre en pause les écrans
recouverts* est activé.

**MotionBGS bloque la recherche** — MotionBGS est derrière Cloudflare et peut bloquer une
IP entière. Si le site ne s'ouvre pas non plus dans le navigateur, Aura affiche un
avertissement spécifique : il faut un VPN ou un proxy avec une autre IP. Il ne réessaie
pas automatiquement pour ne pas aggraver le blocage. Les résultats déjà chargés sont mis
en cache 20 minutes ; **Actualiser** et **Réessayer** interrogent bien le site à nouveau.

**L'UI est lente** — Aura évite le travail lourd par image : la version de mpv n'est
interrogée qu'une fois, les miniatures utilisent des clés en cache et une limite mémoire,
le filtre de bibliothèque n'est recalculé que lorsque la recherche change et **Explorer**
ne télécharge ses catalogues qu'à la première ouverture. Si cela persiste, vérifiez l'CPU :

```powershell
$p = Get-Process aura | Select-Object -First 1
$c = $p.CPU
Start-Sleep 6
$p.Refresh()
"CPU en 6 s : $([math]::Round($p.CPU - $c, 2))"
```

**Windows Defender / SmartScreen** — l'exécutable est signé avec un certificat
auto-signé. Utilisez `install.ps1 -TrustCertificate` ou compilez depuis les sources.

**Numéros d'écran en trop ou fonds perdus après une mise à jour du pilote GPU** — Windows
renumérote les périphériques (`\\.\DISPLAY1` → `\\.\DISPLAY6`) lors des mises à jour de
pilote. Aura stocke l'identité de la dalle et relie l'attribution au bon écran au
démarrage et à chaque changement de topologie ; les entrées d'écrans disparus sont
ignorées dans Bibliothèque et Écrans. Si la configuration précède ce comportement,
réappliquez le fond une fois. `aura doctor` affiche l'identité de chaque écran et combien
de chemins `IDesktopWallpaper` voit.

---

## 📚 Documentation

- [`README.md`](README.md) · [`README.es.md`](README.es.md) — ce README en anglais et espagnol.
- [`CHANGELOG.md`](CHANGELOG.md) — historique détaillé des versions.
- [`LICENSE`](LICENSE) · [`NOTICE`](NOTICE) · [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md) · [`THIRD_PARTY_LICENSES.txt`](THIRD_PARTY_LICENSES.txt).
- [`SOURCE.txt`](SOURCE.txt) — informations source et build de la release.

### Différences avec Aura (Linux)

| Aura (Linux) | Aura Engine (Windows) |
|---|---|
| `libcosmic` (Wayland) | `egui`/`eframe` |
| `mpvpaper` + `wlr-layer-shell` | `WorkerW` + `mpv --wid` |
| Sockets Unix | Named pipes |
| `cosmic-randr` / `wlr-randr` | `EnumDisplayMonitors` |
| D-Bus GameMode / UPower | `SHQueryUserNotificationState` / `GetSystemPowerStatus` |
| `ksni` (StatusNotifier) | `tray-icon` |
| GSettings / thème COSMIC | `IDesktopWallpaper` + accent Windows (opt-in) |
| Mise à jour `.tar.gz` | ZIP + installateur Inno Setup |

### Crédits

- UI : **egui/eframe** ; lecture : **mpv** ; proxies : **ffmpeg** (NVENC/QSV/AMF/libx264).
- Aura original : [antwny/aura](https://github.com/antwny/aura) (GPL-3.0-or-later).
- Aura Engine est un **portage non officiel**, sans affiliation ni approbation du projet
  original ; distribué **sans garantie**.

---

## ⚖️ Licence et attribution

**GPL-3.0-or-later**. Voir [LICENSE](LICENSE), [NOTICE](NOTICE) et les textes complets
dans [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Code source d'une release : `https://github.com/Amaru221/AuraEngine/tree/vX`
(remplacez `vX` par le tag de la version).

mpv et ffmpeg **ne sont pas inclus** dans les assets officiels ; Aura les télécharge à la
demande. mpv est sous GPL-2.0-or-later (certaines parties LGPL-2.1-or-later) ; source
sur [mpv-player/mpv](https://github.com/mpv-player/mpv) et builds sur
[shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake). ffmpeg
est téléchargé depuis [GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) sous sa
propre licence.

<p align="center"><sub>Fait avec Rust, egui et mpv — des fonds derrière vos icônes, là où ils ont leur place.</sub></p>
