<div align="center">
  <img src="docs/readme/banner.png" alt="Aura Engine — Fondos animados, detrás de los iconos de tu escritorio" width="100%" />

  <h3>Fondos animados, detrás de los iconos de tu escritorio.</h3>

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
  <a href="README.md">English</a> · <b>Español</b> · <a href="README.fr.md">Français</a>
</p>

**Aura Engine** convierte Windows en un escritorio vivo: reproduce vídeos y fondos
estáticos **detrás de los iconos del escritorio**, con soporte multi-monitor real,
pausa automática inteligente por pantalla, catálogos online y una interfaz moderna
localizada en **español, inglés y francés**. Es un port no oficial de
[Aura](https://github.com/antwny/aura) (COSMIC Desktop) para Windows, construido con
**Rust + egui + mpv**.

```text
UI (egui) ──► ventana anfitriona WorkerW / Progman ──► mpv --wid ──► vídeo
    │                        ▲
    └── IPC (named pipe) ────┘  configuración JSON + estado en memoria
```

---

## 📥 Descarga · Release 1.5.1

| Archivo | Descripción |
|---|---|
| **[`aura-v1.5.1-windows-x64-setup.exe`](https://github.com/Amaru221/AuraEngine/releases)** | **Instalador recomendado**: grupo en el menú Inicio, acceso directo opcional, inicio con Windows opcional, entrada en **Aplicaciones instaladas** y desinstalador. |
| `aura-v1.5.1-windows-x64.exe` | Ejecutable portable. |
| `aura-v1.5.1-windows-x64.zip` | Paquete portable con documentación, `install.ps1` / `uninstall.ps1` y el certificado público. |

Cada artefacto incluye su propio archivo `.sha256`. Descargas:
<https://github.com/Amaru221/AuraEngine/releases>

```powershell
# Instalación silenciosa
.\aura-v1.5.1-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

> **Nota:** los paquetes oficiales **no incluyen mpv ni ffmpeg**. Aura descarga mpv
> en el primer uso y ffmpeg solo si decides crear proxies 1080p.

**Novedades de 1.5.1:** botón de carpeta en las tarjetas de Biblioteca que muestra
el archivo en el Explorador con el elemento seleccionado, pie de paginación
rediseñado en Explorar con botón **Cargar más** siempre visible y estado de carga,
diálogos nativos de archivo/carpeta ahora dependientes de la ventana principal
(nunca quedan ocultos detrás) y el icono de carpeta corregido. Las actualizaciones
automáticas consultan la última [release de GitHub](https://github.com/Amaru221/AuraEngine/releases)
y verifican su SHA-256.

---

## ✨ Qué hace especial a Aura Engine

- **Fondo detrás de tus iconos.** Cada pantalla recibe una ventana hija sin bordes y
  click-through reparentada en la capa de escritorio `WorkerW`/`Progman`; mpv
  renderiza en ella con `--wid`. Ninguna ventana flota sobre tu escritorio.
- **Multi-monitor real.** Una instancia de mpv por pantalla, con resolución, DPI y
  posición independientes. Las ventanas anfitrionas se reconectan automáticamente al
  conectar/desconectar pantallas o al reiniciar Explorer.
- **Asignaciones persistentes por panel.** Los fondos se guardan con la identidad PnP
  de cada monitor y no con `\\.\DISPLAYn`, por lo que sobreviven a actualizaciones del
  driver de GPU, cambios de puerto y renumeraciones de pantallas.
- **Auto-pausa inteligente por pantalla.** Solo pausa la pantalla afectada cuando hay
  un juego o app D3D a pantalla completa (`SHQueryUserNotificationState`) o cuando una
  ventana tapa realmente ese escritorio; el estado de batería pausa de forma global.
  Los atajos y el selector se desactivan mientras una app a pantalla completa está en
  primer plano.
- **Proxies 1080p bajo petición.** Copias H.264 reducidas (máximo 1920×1080) de vídeos
  4K, creadas una sola vez con el mejor codificador disponible —NVENC, QSV, AMF o
  libx264—, cacheadas y usadas automáticamente en pantallas de 1920×1080 o menores sin
  modificar el original.
- **Fondos estáticos nativos.** Aplicados mediante `IDesktopWallpaper`, incluido el
  restaurado del fondo original al salir de Aura.
- **Interfaz rápida y sin bloqueos.** mpv arranca y se detiene fuera del hilo de la UI,
  la oclusión se comprueba en otro hilo, los filtros de biblioteca y las búsquedas de
  proxies se cachean en memoria, las miniaturas se cargan en paralelo y el repintado
  es adaptativo.
- **CLI completa e instancia única.** Un named pipe garantiza una sola instancia y
  expone todas las acciones, incluido `doctor`, lotes de proxies y búsqueda/descarga de
  MotionBGS.

---

## 📸 Capturas de pantalla

### Biblioteca

<p align="center">
  <img src="docs/readme/library.png" width="860" alt="Biblioteca de Aura Engine con tarjetas de miniaturas, chips de proxy, favoritos y botón de carpeta" />
</p>

<p align="center"><sub>Biblioteca local con miniaturas extraídas con mpv, búsqueda, filtros por tipo, ordenación, favoritos, selección múltiple, badges por pantalla y chips de proxy 1080p — además del botón de carpeta que muestra el archivo en el Explorador.</sub></p>

### Explorar

<p align="center">
  <img src="docs/readme/explore.png" width="860" alt="Explorar de Aura Engine con el catálogo MotionBGS, categorías y el pie con Cargar más" />
</p>

<p align="center"><sub>Catálogos online (Wallhaven, Bing Daily, MotionBGS, Pexels) con categorías, búsqueda global y la barra de paginación rediseñada: proveedor y número de resultados a la izquierda, <b>Cargar más</b> siempre visible a la derecha.</sub></p>

### Ajustes, proxies 1080p y pantallas

| Ajustes | Proxy 1080p | Pantallas |
|:---:|:---:|:---:|
| <img src="docs/readme/settings.png" width="280" alt="Ajustes de Aura Engine: secciones General y Apariencia" /> | <img src="docs/readme/proxy.png" width="280" alt="Ajustes de Aura Engine: sección Proxy 1080p con estado de ffmpeg y codificador" /> | <img src="docs/readme/displays.png" width="280" alt="Pantallas de Aura Engine: vista previa por monitor y selector de fondo" /> |

<p align="center"><sub>Cambio de idioma en caliente (ES/EN/FR), temas y opacidad en Ajustes; gestión de proxies 1080p bajo petición con detección de ffmpeg/codificador; asignación de fondos por pantalla con vistas previas del panel y modos de escalado.</sub></p>

---

## 🧩 Características

| Área | Qué incluye |
|---|---|
| **Escritorio y reproducción** | Vídeo animado detrás de los iconos mediante `WorkerW`/`Progman`; fondos estáticos nativos con `IDesktopWallpaper`; volumen y silencio de audio por IPC de mpv; barra de reproducción inferior con controles y selector de pantalla. |
| **Multi-monitor** | Instancia de mpv, resolución, DPI y posición independientes por pantalla; reconexión automática al conectar pantallas, cambiar la topología o reiniciar Explorer; asignaciones guardadas por identidad PnP y numeradas como `1..=N` (primaria primero). |
| **Auto-pausa** | Pausa por pantalla para juegos/apps D3D a pantalla completa y oclusión real por ventanas; pausa global con batería; atajos en pausa mientras hay apps a pantalla completa en foco. |
| **Rendimiento** | Límite de FPS (`0/24/30/60`) y calidad de escalado (Alta, Equilibrada, Ahorro) en caliente; generación de proxies 1080p bajo petición con NVENC/QSV/AMF/libx264, progreso por lotes, cancelación y limpieza de caché; caché de proxies en memoria con revalidación de baja frecuencia. |
| **Biblioteca** | Tarjetas con miniaturas extraídas con mpv, búsqueda, filtros por tipo, ordenación, favoritos, selección múltiple, aplicar a todas las pantallas o a una concreta, badges por pantalla, chips de proxy (`+ Proxy 1080p`, progreso, `PROXY 1080p`, `1080p nativo`) y botón de carpeta para mostrar en el Explorador. |
| **Explorar** | Wallhaven, Bing Daily, MotionBGS (Anime, Games, 4K, Superhero, Nature) y Pexels (clave gratuita opcional); búsqueda por texto; pie de paginación rediseñado con proveedor, contador, estado de carga y **Cargar más**. |
| **Selector rápido (HUD)** | Estilos cuadrícula, cinematográfico y dock; navegación con teclado, rueda y ratón; respeta el filtro/búsqueda activo de Biblioteca y lo muestra en su cabecera. |
| **Temas e interfaz** | Temas Aura Oscuro, Medianoche, Claro y Personalizado con color de acento y opacidad independiente para contenedor, barra lateral y barra de título; acento dinámico extraído del fondo (tinte del acento de Windows opcional); ventana translúcida sin marco con barra arrastrable y esquinas redondeadas; icono de bandeja con menú completo y cierre limpio. |
| **Online y actualizaciones** | Auto-descarga de mpv portable y ffmpeg opcional desde GitHub; actualizaciones automáticas desde GitHub Releases con verificación SHA-256; logs acotados (`aura.log` rota a 2 MB, logs antiguos de mpv se limpian). |
| **CLI y sistema** | Instancia única mediante named pipe; CLI completa; atajos globales; atajos por página; interfaz localizada en español, inglés y francés con cambio inmediato. |

---

## 🏗️ Arquitectura

```mermaid
flowchart LR
    UI["UI egui<br/>Biblioteca · Explorar · Pantallas · Ajustes · Acerca de"] -->|IPC named pipe| APP["Estado de la app<br/>config + motor + ventanas"]
    APP --> HOST["Ventanas anfitrionas<br/>WorkerW / Progman"]
    HOST --> MPV["mpv --wid<br/>una instancia por pantalla"]
    MPV --> DESK["Vídeos detrás de los iconos"]
    APP --> STATIC["IDesktopWallpaper<br/>fondos estáticos"]
    APP --> ONLINE["Catálogos online<br/>Wallhaven · Bing · MotionBGS · Pexels"]
    APP --> PROXY["Caché de proxies 1080p<br/>ffmpeg · NVENC/QSV/AMF"]
    APP --> TRAY["Bandeja · atajos<br/>selector rápido HUD"]
```

- **Capa anfitriona** (`src/platform/host.rs`): crea ventanas hijas sin bordes y
  click-through, envía `0x052C` a `Progman` para que Explorer cree `WorkerW` y
  reparenta cada anfitrión en la capa de escritorio (en Windows 11 24H2+ suele ser un
  `WorkerW` hijo de `Progman`).
- **Motor** (`src/engine/`): lanza `mpv.exe --wid=<HWND> --loop-file=inf --no-config --input-ipc-server=\\.\pipe\aura-…`
  por pantalla, habla JSON por el named pipe en hilos aparte y extrae miniaturas.
- **App** (`src/app/`): propietaria única del estado, configuración, motor, descargas,
  orquestación de lotes de proxies, ventanas, bandeja y atajos; expone comandos al
  servidor IPC y a la CLI.
- **Plataforma** (`src/platform/`): enumeración de monitores, DPI y energía,
  detección de pantalla completa/oclusión, `IDesktopWallpaper` y el servidor/cliente
  named pipe.
- **¿Por qué no `mpvpaper`?** Depende de `wlr-layer-shell` (Wayland) y sockets Unix.
  El equivalente en Windows es `mpv --wid` sobre `WorkerW`, que es lo que implementa
  este port.

---

## 🚀 Compilar y ejecutar

**Requisitos:** Windows 10/11 x64 con Direct3D 11. Opcional: Rust stable (MSVC) con
Visual Studio Build Tools y el SDK de Windows; [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install --id JRSoftware.InnoSetup -e`) para empaquetar el instalador.

```powershell
git clone https://github.com/Amaru221/AuraEngine.git AuraEngine
cd AuraEngine
cargo build --release
.\target\release\aura.exe

# Controles de calidad usados por CI y Release
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets

# ZIP portable (dist\aura-v1.5.1-windows-x64.zip)
.\scripts\build.ps1 -Sign

# Instalador Inno Setup (dist\aura-v1.5.1-windows-x64-setup.exe)
.\scripts\build-installer.ps1 -Sign
```

### Otras opciones de instalación

- **Portable:** ejecuta `aura.exe` desde la carpeta del ZIP; si hay un `mpv.exe` junto
  a él, se detecta automáticamente. La configuración vive en `%APPDATA%\Aura`.
- **Script de PowerShell:** `powershell -ExecutionPolicy Bypass -File .\install.ps1 -TrustCertificate`
  instala en `%LOCALAPPDATA%\Aura\bin` y crea un acceso directo en el menú Inicio
  (opciones: `-NoStart`, `-NoShortcut`, `-DownloadMpv`).

### Firma de código

El ejecutable incluido está firmado con un certificado **autofirmado**
(`CN=Aura Engine (Self-Signed)`, sello de tiempo de DigiCert). Una firma autofirmada
**no elimina SmartScreen** en otros equipos; solo es válida donde se importa el
`.cer`. Para confiar en ella durante pruebas:

```powershell
.\install.ps1 -TrustCertificate
# o manualmente
certutil -addstore -f -user Root .\certs\aura-selfsigned.cer
certutil -addstore -f -user TrustedPublisher .\certs\aura-selfsigned.cer
```

Para distribución pública usa un certificado emitido por una CA (Azure Trusted
Signing, SignPath.io para OSS, Certum/Sectigo/DigiCert); consulta `scripts/sign.ps1`.
Desde 2023 las CA exigen que la clave privada resida en un token/HSM o servicio cloud.

---

## 📊 Rendimiento, calidad y GPU

| Métrica | Resultado | Dónde |
|---|---|---|
| Tests unitarios | **74 en verde** | `cargo test --all-targets` |
| Lints / formato | `clippy -D warnings` y `rustfmt` limpios | Workflows CI + Release |
| Video Decode · RTX 3060 · 2× 1080p · 4K H.264 30 fps | **~31,6 %** total (15,6 % + 16,1 %) | streams originales 3840×2160 |
| Video Decode · misma configuración con proxies | **~7,7 %** total (3,6 % + 4,1 %) | proxies 1080p (1920×1080) |

En fondos 4K la mayor parte del consumo de GPU corresponde a la **decodificación de
vídeo** (motor *Video Decode*). Aura lo reduce sin tocar los originales:

1. Abre **Ajustes → Proxy 1080p**.
2. Si no hay ffmpeg, pulsa **Descargar ffmpeg** (build portable, ~35 MB) o elige uno
   existente.
3. Pulsa **Generar proxies de la biblioteca**, o crea/elimina proxies individuales
   desde el chip de cada vídeo en la Biblioteca (`+ Proxy 1080p` → progreso → `PROXY 1080p`).

Detalles del proxy: copia reducida (máximo 1920×1080, H.264) creada **una sola vez**
con el mejor codificador disponible (NVENC, QSV, AMF, respaldo libx264); guardada en
`%LOCALAPPDATA%\Aura\cache\proxies` y usada automáticamente en pantallas de 1920×1080 o
menores mientras las mayores mantienen el 4K; los vídeos que ya son 1080p o menores se
marcan como `1080p nativo` y no se procesan de nuevo; los originales nunca se
modifican; la cancelación de un lote o de un trabajo individual es inmediata.

El **Límite de FPS** y la **Calidad de escalado** de Ajustes → Rendimiento se aplican en
caliente. El límite de FPS actúa sobre los fotogramas presentados, no sobre la
decodificación: el proxy es la palanca principal para fondos 4K.

---

## 📁 Estructura del repositorio

```text
AuraEngine/
├── src/
│   ├── main.rs                 # arranque, CLI vs GUI, instancia única
│   ├── app/
│   │   ├── mod.rs              # estado de la app, motor, ventanas, updates
│   │   ├── commands.rs         # comandos IPC, bandeja y atajos
│   │   ├── downloads.rs        # descargas online y eventos
│   │   └── proxy_ops.rs        # orquestación de proxies 1080p y ffmpeg
│   ├── cli.rs                  # interfaz de línea de comandos
│   ├── config.rs               # configuración serde, normalización y rutas
│   ├── proxy.rs                # almacén de proxies, sondeo ffmpeg, worker y caché
│   ├── engine/
│   │   ├── mpv.rs              # proceso mpv, IPC por named pipe, extracción de frames
│   │   ├── installer.rs        # descarga/checksum/extracción de mpv y ffmpeg
│   │   └── mod.rs              # motor multi-monitor
│   ├── platform/
│   │   ├── host.rs             # ventanas WorkerW, reparentado, diagnóstico
│   │   ├── ipc.rs              # servidor/cliente named pipe
│   │   ├── static_wallpaper.rs # IDesktopWallpaper
│   │   └── win.rs              # monitores, DPI, energía, fullscreen/oclusión
│   ├── scanner/                # escaneo de biblioteca y miniaturas
│   ├── online/
│   │   ├── mod.rs              # Wallhaven, Bing, Pexels
│   │   └── motionbgs.rs        # scraping y caché del catálogo MotionBGS
│   ├── theme.rs                # paleta, fuentes Segoe UI/MDL2, estilos egui
│   ├── ui/
│   │   ├── mod.rs              # shell, navegación, overlays
│   │   ├── card.rs             # tarjeta de medios y helpers de dibujo
│   │   ├── playback.rs         # barra de reproducción y controles
│   │   └── library.rs / explore.rs / monitors.rs / settings.rs / about.rs / switcher.rs
│   └── util.rs                 # rutas, logs rotados, hashes, limpieza de cachés
├── assets/                     # icono de la app y capturas
├── docs/readme/                # recursos curados para este README
├── certs/                      # certificado público autofirmado
├── installer/                  # script de Inno Setup
├── scripts/                    # build, firma, source info, instalador
├── .github/workflows/          # CI y Release
├── CHANGELOG.md
└── README.md · README.es.md · README.fr.md
```

---

## ⌨️ CLI y atajos

### CLI

```text
aura [comando]
aura <archivo> [--monitor \\.\DISPLAY1]

next                 Siguiente fondo de la biblioteca
prev                 Fondo anterior
apply <archivo>      Aplica un vídeo o imagen
pause | resume       Pausa / reanuda
toggle-pause         Alterna la pausa
stop                 Detiene y restaura el fondo original
proxy <archivo>      Crea un proxy 1080p para un vídeo 4K
proxy-all            Crea proxies 1080p para los vídeos de la biblioteca
proxies-clear        Borra todos los proxies 1080p generados
switcher             Abre/cierra el selector rápido
show                 Muestra la ventana
settings             Abre Ajustes
library | explore | monitors | about   Abre esa sección
rescan               Reescanear la biblioteca
status               Estado actual
doctor               Diagnóstico (pantallas, mpv, ffmpeg, proxies, WorkerW)
install-mpv          Descarga mpv portable
install-ffmpeg       Descarga ffmpeg portable para proxies 1080p
set-wallpaper <img> [índice]   Fondo estático (prueba/diagnóstico)
motionbgs <categoría>          Abre Explorar en una categoría de MotionBGS
search-motionbgs <texto> [--category id]    Busca en MotionBGS
download-motionbgs <texto> [--category id]  Descarga el primer resultado
                              ids: all, anime, games, 4k, superhero, nature
quit                 Cierra Aura
```

Si Aura no está en ejecución, los comandos que lo necesitan arrancan una instancia
oculta en la bandeja.

### Atajos globales

| Acción | Atajo |
|---|---|
| Selector rápido | `Ctrl + Alt + W` (abrir/cerrar) |
| Siguiente fondo | `Ctrl + Alt + →` |
| Fondo anterior | `Ctrl + Alt + ←` |
| Pausa / reanudar | `Ctrl + Alt + Espacio` |
| Detener fondo | `Ctrl + Alt + S` |

### Selector rápido (HUD) y ventana principal

- HUD: flechas/WASD para mover, `RePág`/`AvPág` para paginar, `Enter` para aplicar,
  `Espacio` para pausar, `F` para favorito, `Esc` para cerrar. `Ctrl+Alt+W` lo abre/cierra.
- Ventana principal: `Ctrl + 1..5` cambia de página (Biblioteca, Explorar, Pantallas,
  Ajustes, Acerca de); `Ctrl + Tab` recorre las páginas; `Ctrl + F` enfoca la búsqueda
  de Biblioteca.
- Los builds portables muestran el aviso de actualización con enlace a la release en
  lugar de auto-instalar el setup.

---

## ⚙️ Configuración y rutas

| Ruta | Contenido |
|---|---|
| `%APPDATA%\Aura\config.json` | Configuración y asignaciones por monitor |
| `%LOCALAPPDATA%\Aura\bin\mpv.exe` | mpv portable descargado |
| `%LOCALAPPDATA%\Aura\bin\ffmpeg.exe` | ffmpeg portable opcional para proxies 1080p |
| `%LOCALAPPDATA%\Aura\cache\proxies` | Proxies 1080p (`index.json`, `native.json`, `.mp4`) |
| `%LOCALAPPDATA%\Aura\cache\thumbs` | Miniaturas |
| `%LOCALAPPDATA%\Aura\cache\online` | Resultados de MotionBGS en caché (20 min) |
| `%LOCALAPPDATA%\Aura\wallpapers\online` | Descargas de los catálogos |
| `%LOCALAPPDATA%\Aura\logs` | `aura.log` (rota a 2 MB) y logs de mpv |

La configuración se guarda de forma atómica y se recupera automáticamente si se
corrompe. El menú de bandeja ofrece Abrir Aura, Siguiente/Anterior fondo, Pausar/Reanudar,
Selector rápido, Detener fondo y Salir. Cerrar la ventana mantiene Aura en la bandeja
(configurable en Ajustes).

---

## 🧯 Solución de problemas

**El fondo aparece por encima de los iconos** — Ajustes → Rendimiento → *Modo de
composición* → **Progman**; vuelve a aplicar el fondo.

**No se reproducen vídeos** — Ajustes → Motor: comprueba que mpv está detectado; usa
*Descargar mpv* o indica un `mpv.exe`. Revisa `%LOCALAPPDATA%\Aura\logs\mpv-*.log`.

**El fondo se pausa constantemente** — desactiva *Pausar pantallas tapadas* o *Pausar
en juegos a pantalla completa* en Ajustes → Rendimiento. La pausa es por pantalla: solo
se detiene la pantalla cubierta mientras el resto sigue reproduciéndose.

**El fondo animado consume demasiada GPU** — la mayor parte del consumo en 4K es la
decodificación de vídeo. Crea un **proxy 1080p** (Ajustes → Proxy 1080p, o el chip
`+ Proxy 1080p` de la tarjeta en Biblioteca): se genera una vez y se usa automáticamente
en pantallas de 1080p o menos. Como alternativa baja *Límite de FPS* (limita los
fotogramas mostrados, no la decodificación) o *Calidad de escalado*. Si el consumo sigue
alto con la pantalla tapada, comprueba que *Pausar pantallas tapadas* esté activado.

**MotionBGS bloquea la búsqueda** — MotionBGS está detrás de Cloudflare y puede bloquear
una IP completa. Si la web tampoco abre en el navegador, Aura mostrará un aviso
específico: necesitas una VPN o un proxy con otra IP. No se reintenta automáticamente
para no empeorar el bloqueo. Los resultados ya cargados se guardan en caché durante
20 minutos; **Actualizar** y **Reintentar** sí consultan el sitio de nuevo.

**La UI va lenta** — Aura evita el trabajo pesado por frame: la versión de mpv se
consulta una sola vez, las miniaturas usan claves cacheadas y un límite de memoria, el
filtro de la biblioteca solo se recalcula cuando cambia la búsqueda y **Explorar**
descarga sus catálogos la primera vez que entras. Si persiste, revisa el consumo de CPU:

```powershell
$p = Get-Process aura | Select-Object -First 1
$c = $p.CPU
Start-Sleep 6
$p.Refresh()
"CPU en 6 s: $([math]::Round($p.CPU - $c, 2))"
```

**Windows Defender / SmartScreen** — el ejecutable está firmado con un certificado
autofirmado. Usa `install.ps1 -TrustCertificate` o compila desde el código.

**Tras actualizar el driver de la GPU aparecen números de pantalla de más o se pierden los fondos**
— Windows renumera los dispositivos (`\\.\DISPLAY1` → `\\.\DISPLAY6`) al actualizar el
driver. Aura guarda la identidad del panel y revincula la asignación a la pantalla
correcta al arrancar y en cada cambio de topología; las entradas de pantallas que ya no
existen se ignoran en Biblioteca y Pantallas. Si la configuración es anterior a este
comportamiento, vuelve a aplicar el fondo una vez. `aura doctor` muestra la identidad
de cada pantalla y cuántas rutas ve `IDesktopWallpaper`.

---

## 📚 Documentación

- [`README.md`](README.md) · [`README.fr.md`](README.fr.md) — este README en inglés y francés.
- [`CHANGELOG.md`](CHANGELOG.md) — historial detallado de versiones.
- [`LICENSE`](LICENSE) · [`NOTICE`](NOTICE) · [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md) · [`THIRD_PARTY_LICENSES.txt`](THIRD_PARTY_LICENSES.txt).
- [`SOURCE.txt`](SOURCE.txt) — información de código fuente y build de la release.

### Diferencias con Aura (Linux)

| Aura (Linux) | Aura Engine (Windows) |
|---|---|
| `libcosmic` (Wayland) | `egui`/`eframe` |
| `mpvpaper` + `wlr-layer-shell` | `WorkerW` + `mpv --wid` |
| Sockets Unix | Named pipes |
| `cosmic-randr` / `wlr-randr` | `EnumDisplayMonitors` |
| D-Bus GameMode / UPower | `SHQueryUserNotificationState` / `GetSystemPowerStatus` |
| `ksni` (StatusNotifier) | `tray-icon` |
| GSettings / tema COSMIC | `IDesktopWallpaper` + acento de Windows (opt-in) |
| Actualizador `.tar.gz` | ZIP + instalador Inno Setup |

### Créditos

- UI: **egui/eframe**; reproducción: **mpv**; proxies: **ffmpeg** (NVENC/QSV/AMF/libx264).
- Aura original: [antwny/aura](https://github.com/antwny/aura) (GPL-3.0-or-later).
- Aura Engine es un **port no oficial**, sin afiliación ni respaldo del proyecto
  original; se distribuye **sin garantía**.

---

## ⚖️ Licencia y atribución

**GPL-3.0-or-later**. Consulta [LICENSE](LICENSE), [NOTICE](NOTICE) y los textos
completos en [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Código fuente de una release: `https://github.com/Amaru221/AuraEngine/tree/vX`
(sustituye `vX` por la etiqueta de la versión).

mpv y ffmpeg **no se incluyen** en los assets oficiales; Aura los descarga bajo
petición. mpv está bajo GPL-2.0-or-later (algunas partes LGPL-2.1-or-later); su código
en [mpv-player/mpv](https://github.com/mpv-player/mpv) y los builds en
[shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake). ffmpeg
se descarga desde [GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) bajo su propia
licencia.

<p align="center"><sub>Hecho con Rust, egui y mpv — fondos detrás de tus iconos, donde pertenecen.</sub></p>
