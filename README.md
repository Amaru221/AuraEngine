# Aura Engine

![Plataforma](https://img.shields.io/badge/plataforma-Windows%2010%2F11%20x64-0078D6?logo=windows)
![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust)
![Licencia](https://img.shields.io/badge/licencia-GPL--3.0--or--later-blue)
![Release](https://img.shields.io/github/v/release/Amaru221/AuraEngine)

**Aura Engine** es un motor nativo de fondos de pantalla animados para
**Windows 10/11 (x64)**, port de [Aura](https://github.com/antwny/aura) (COSMIC
Desktop). Reproduce vídeos y fondos estáticos **detrás de los iconos del
escritorio**, con soporte multi-monitor real, pausa automática inteligente,
catálogos online y una interfaz moderna en español, inglés y francés.

```text
UI (egui) ──► ventana anfitriona WorkerW/Progman ──► mpv --wid ──► vídeo
    │                         ▲
    └── IPC (named pipe) ─────┘  configuración JSON + estado en memoria
```

---

## Contenido

- [Características](#características)
- [Capturas de pantalla](#capturas-de-pantalla)
- [Descargas](#descargas)
- [Instalación](#instalación)
- [Uso](#uso)
- [Rendimiento y proxies 1080p](#rendimiento-y-proxies-1080p)
- [Catálogos online](#catálogos-online)
- [CLI](#cli)
- [Atajos](#atajos)
- [Configuración y rutas](#configuración-y-rutas)
- [Cómo funciona](#cómo-funciona)
- [Solución de problemas](#solución-de-problemas)
- [Desarrollo](#desarrollo)
- [Firma de código](#firma-de-código)
- [Diferencias con Aura (Linux)](#diferencias-con-aura-linux)
- [Licencia y atribución](#licencia-y-atribución)

---

## Características

### Escritorio y reproducción

- **Vídeo animado detrás de los iconos** mediante `WorkerW`/`Progman`; sin
  ventanas superpuestas al escritorio.
- **Multi-monitor real**: una instancia de mpv por pantalla, con resolución, DPI
  y posición independientes. Reconexión automática al conectar/desconectar
  pantallas o al reiniciar Explorer.
- **Asignaciones persistentes por panel**: se guardan con la identidad PnP del
  monitor, no con `\\.\DISPLAYn`, por lo que sobreviven a renumeraciones de
  Windows tras actualizar el driver de GPU, cambiar de puerto o reconectar.
- **Fondos estáticos nativos** con `IDesktopWallpaper`, incluido el restaurado
  del fondo original al salir.
- **Auto-pausa inteligente por pantalla**:
  - juegos o apps D3D a pantalla completa (`SHQueryUserNotificationState` +
    enumeración de ventanas): solo se pausa la pantalla ocupada;
  - escritorio cubierto por ventanas (oclusión real): solo la pantalla tapada;
  - batería (`GetSystemPowerStatus`, global).
- **Audio** con volumen y silencio por IPC de mpv, y barra de reproducción
  inferior con controles y selector de pantalla.
- **Selector rápido (HUD)** con tres estilos: cuadrícula, cinematográfico y
  dock; navegación con teclado, rueda y ratón.

### Rendimiento

- **Límite de FPS** (`0/24/30/60`) y **calidad de escalado** (alta,
  equilibrada, ahorro) modificables en caliente.
- **Proxies 1080p bajo petición** para vídeos 4K en pantallas de 1080p o
  menores: se generan una vez con ffmpeg/NVENC, se guardan en caché y se usan
  automáticamente sin modificar el original.
- Arranque/parada de mpv en segundo plano, detección de oclusión en un hilo
  aparte, filtros de biblioteca cacheados, miniaturas en paralelo y repintado
  adaptativo: la interfaz nunca se bloquea.
- **Caché de proxies en memoria** en la ruta caliente de la UI y revalidación
  periódica de baja frecuencia para detectar cambios externos.

### Interfaz y experiencia

- **Biblioteca local** con miniaturas (extraídas con mpv), búsqueda, filtros,
  ordenación, favoritos y selección múltiple. Cada tarjeta incluye un botón de
  carpeta para mostrar el archivo en el Explorador con el elemento seleccionado.
- **Badges de pantalla** (`1`, `2`, …) sobre las tarjetas de Biblioteca para
  indicar en qué pantallas conectadas está aplicado cada fondo.
- **Explorar** con catálogos online, paginación y pie de resultados con botón
  **Cargar más** siempre visible y estados de carga claros.
- **Temas** en Ajustes → Apariencia: Aura Oscuro, Medianoche, Claro y
  Personalizado, con color de acento y opacidad independiente para contenedor,
  barra lateral y barra de título.
- **Tema dinámico**: extrae el color dominante del fondo y adapta la interfaz;
  opcionalmente tiñe el acento de Windows (best-effort).
- **Ventana translúcida** sin marco nativo, con barra de título arrastrable,
  esquinas redondeadas y arranque sin parpadeo.
- **Bandeja del sistema** con menú completo y cierre limpio (watchdog incluido).
- **Actualizaciones automáticas** desde GitHub Releases con verificación
  SHA-256.
- **Interfaz en español, inglés y francés**, con cambio inmediato.

### Catálogos y sistema

- **Catálogos online**: Wallhaven, Bing Daily, MotionBGS (live wallpapers
  4K/1080p) y Pexels (clave opcional).
- **CLI completa** e **instancia única** mediante named pipe.
- **Auto-descarga opcional** de mpv y ffmpeg portables desde GitHub.
- **Logs acotados**: rotación de `aura.log` y limpieza de logs antiguos de mpv.

---

## Capturas de pantalla

| Biblioteca | Explorar | Ajustes |
| :---: | :---: | :---: |
| ![Biblioteca](assets/screenshots/library.png) | ![Explorar](assets/screenshots/explore.png) | ![Ajustes](assets/screenshots/settings.png) |

---

## Descargas

Cada release publica tres artefactos para Windows x64:

| Archivo | Descripción |
| --- | --- |
| `aura-vX-windows-x64-setup.exe` | **Instalador recomendado**: menú Inicio, acceso directo, inicio con Windows opcional, entrada en Aplicaciones instaladas y desinstalador. |
| `aura-vX-windows-x64.exe` | Ejecutable portable. |
| `aura-vX-windows-x64.zip` | Paquete portable con documentación, `install.ps1`/`uninstall.ps1` y certificado público. |

Cada artefacto incluye su archivo `.sha256`. Descargas:
<https://github.com/Amaru221/AuraEngine/releases>

> **Nota:** los paquetes oficiales **no incluyen mpv ni ffmpeg**. Aura descarga
> mpv en el primer uso y ffmpeg solo si el usuario decide crear proxies 1080p.

---

## Instalación

### Requisitos

- Windows 10/11 x64 con Direct3D 11.
- Opcional para compilar: Rust stable (MSVC) y Visual Studio Build Tools con el
  SDK de Windows.
- Opcional para empaquetar: [Inno Setup 6](https://jrsoftware.org/isinfo.php)
  (`winget install --id JRSoftware.InnoSetup -e`).

### Opción A — Instalador (recomendada)

Ejecuta `aura-v1.5.1-windows-x64-setup.exe`. El asistente permite:

- instalar solo para el usuario actual (sin UAC) o para todos los usuarios;
- crear acceso directo en el escritorio;
- iniciar Aura con Windows;
- confiar en el certificado autofirmado del build (opcional);
- elegir el idioma de la interfaz.

El instalador crea el grupo **Aura Engine** en el menú Inicio, registra la app
en **Configuración → Aplicaciones → Aplicaciones instaladas** y añade un
desinstalador que puede borrar también configuración, caché y fondos
descargados.

Instalación silenciosa:

```powershell
.\aura-v1.5.1-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

### Opción B — Portable

```powershell
cd .\dist\aura-v1.5.1-windows-x64
.\aura.exe
```

Funciona sin instalar. Si existe un `mpv.exe` junto al ejecutable, se detecta
automáticamente. La configuración se guarda en `%APPDATA%\Aura`.

### Opción C — Script de PowerShell

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1 -TrustCertificate
```

Instala en `%LOCALAPPDATA%\Aura\bin` y crea un acceso directo en el menú Inicio.
Opciones: `-NoStart`, `-NoShortcut`, `-DownloadMpv`.

### Opción D — Compilar desde el código

```powershell
git clone https://github.com/Amaru221/AuraEngine.git AuraEngine
cd AuraEngine
cargo build --release
.\target\release\aura.exe
```

### Opción E — Generar instalador y ZIP

```powershell
.\scripts\build.ps1 -Sign             # ZIP portable
.\scripts\build-installer.ps1 -Sign   # instalador Inno Setup
```

Genera `dist\aura-v1.5.1-windows-x64.zip` y
`dist\aura-v1.5.1-windows-x64-setup.exe`.

---

## Uso

### Primeros pasos

1. Abre Aura Engine: la ventana principal muestra tu **Biblioteca**.
2. Añade carpetas con vídeos o imágenes, o descarga fondos desde **Explorar**.
3. Haz clic en **Aplicar** en una tarjeta para usar el fondo en todas las
   pantallas, o usa el desplegable para elegir una pantalla concreta.
4. Ajusta el comportamiento por pantalla en **Pantallas** y las preferencias en
   **Ajustes**.

### Bandeja del sistema

- **Clic izquierdo o doble clic**: abrir Aura.
- **Clic derecho**: Abrir Aura, Siguiente fondo, Fondo anterior, Pausar /
  Reanudar, Selector rápido, Detener fondo y Salir.
- Al cerrar la ventana (**X** o **Cerrar ventana**), Aura permanece en la
  bandeja: motor, atajos globales y selector rápido siguen activos. El
  comportamiento se puede cambiar en Ajustes.
- Para cerrar Aura por completo usa **Salir** en la bandeja.

### Idioma

Cambia el idioma en **Ajustes → General → Idioma**: español, inglés o francés.
La interfaz, la bandeja y los textos de estado se actualizan al instante y la
elección se guarda en `config.json`.

### Desinstalación

**Configuración → Aplicaciones → Aplicaciones instaladas → Aura Engine →
Desinstalar**. El desinstalador cierra la aplicación y pregunta si deseas
eliminar también `%APPDATA%\Aura` y `%LOCALAPPDATA%\Aura` (configuración, caché,
miniaturas, proxies y fondos descargados).

---

## Rendimiento y proxies 1080p

En fondos 4K la mayor parte del consumo de GPU corresponde a la
**decodificación de vídeo** (motor *Video Decode*). Aura permite reducirla sin
tocar los archivos originales:

1. Abre **Ajustes → Proxy 1080p**.
2. Si no hay ffmpeg, pulsa **Descargar ffmpeg** (build portable de ~35 MB) o
   elige uno existente.
3. Pulsa **Generar proxies de la biblioteca**, o crea/elimina proxies
   individuales desde el chip de cada vídeo en la Biblioteca
   (`+ Proxy 1080p` → progreso → `PROXY 1080p`).

Detalles:

- El proxy es una copia reducida (máximo 1920×1080, H.264) que se crea **una
  sola vez** con el mejor codificador disponible: NVENC, QSV, AMF o libx264
  como respaldo.
- Se guarda en `%LOCALAPPDATA%\Aura\cache\proxies` y se usa automáticamente en
  pantallas de 1920×1080 o menores; en pantallas mayores se mantiene el 4K.
- Los vídeos que ya son 1080p o menores se marcan como `1080p nativo` y no se
  vuelven a procesar.
- Los proxies se pueden borrar en cualquier momento desde Ajustes o con
  `aura proxies-clear`. El archivo original nunca se modifica.
- La cancelación de un lote o de un trabajo individual es inmediata desde
  Ajustes → Proxy 1080p.

Referencia medida en una RTX 3060 con dos pantallas 1080p y streams 4K H.264 de
30 fps:

| Configuración | Video Decode por pantalla | Total Video Decode |
| --- | ---: | ---: |
| Originales 4K (3840×2160) | 15,6 % + 16,1 % | ~31,6 % |
| Proxies 1080p (1920×1080) | 3,6 % + 4,1 % | ~7,7 % |

El **Límite de FPS** y la **Calidad de escalado** de vídeo también están
disponibles en Ajustes → Rendimiento y se aplican en caliente. Ten en cuenta
que el límite de FPS actúa sobre los fotogramas presentados, no sobre la
decodificación: el proxy es la palanca principal para reducir el consumo en
fondos 4K.

---

## Catálogos online

| Fuente | Contenido | Clave |
| --- | --- | --- |
| **MotionBGS** | Live wallpapers 4K y 1080p, categorías Anime, Games, 4K, Superhero y Nature | No |
| **Wallhaven** | Fondos estáticos UHD | Opcional (SFW sin clave) |
| **Bing Daily** | 8 fondos UHD del día | No |
| **Pexels** | Vídeos y fotos | Sí (gratuita) |

- MotionBGS se obtiene mediante scraping de sus tarjetas HTML y la descarga usa
  los endpoints `/dl/4k/{id}/` y `/dl/hd/{id}/`.
- Categorías de MotionBGS en **Explorar**: Todos (`motionbgs.com/`), Anime
  (`/tag:anime/`), Games (`/tag:games/`), 4K (`/4k/`), Superhero
  (`/tag:superhero/`) y Nature (`/tag:nature/`).
- La búsqueda por texto es global; al escribir una búsqueda se vuelve a la
  categoría *Todos*.
- En proveedores paginados, el pie de resultados muestra el número de
  resultados y el botón **Cargar más**, siempre visible bajo la cuadrícula.

---

## CLI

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

Si Aura no está en ejecución, los comandos que lo necesitan arrancan una
instancia oculta en la bandeja.

---

## Atajos

### Atajos globales

| Acción | Atajo |
| --- | --- |
| Selector rápido | `Ctrl + Alt + W` (abrir/cerrar) |
| Siguiente fondo | `Ctrl + Alt + →` |
| Fondo anterior | `Ctrl + Alt + ←` |
| Pausa / reanudar | `Ctrl + Alt + Espacio` |
| Detener fondo | `Ctrl + Alt + S` |

Los atajos globales se desactivan automáticamente mientras hay un juego o app a
pantalla completa en primer plano y se reactivan al salir.

### Selector rápido (HUD)

Flechas/WASD para mover, `RePág`/`AvPág` para paginar, `Enter` para aplicar,
`Espacio` para pausar, `F` para favorito y `Esc` para cerrar. `Ctrl+Alt+W`
vuelve a abrir/cerrar el HUD.

### Ventana principal

- `Ctrl + 1..5`: cambiar de página (Biblioteca, Explorar, Pantallas, Ajustes,
  Acerca de).
- `Ctrl + Tab`: recorrer las páginas.
- `Ctrl + F`: enfocar la búsqueda de la Biblioteca.

El selector rápido solo muestra los elementos que cumplen el filtro o la
búsqueda activa de la Biblioteca y lo indica en su cabecera. Los builds
portables muestran el aviso de actualización con enlace a la release en lugar
de auto-instalar el setup.

---

## Configuración y rutas

| Ruta | Contenido |
| --- | --- |
| `%APPDATA%\Aura\config.json` | Configuración y asignaciones por monitor |
| `%LOCALAPPDATA%\Aura\bin\mpv.exe` | mpv portable descargado |
| `%LOCALAPPDATA%\Aura\bin\ffmpeg.exe` | ffmpeg portable opcional para proxies 1080p |
| `%LOCALAPPDATA%\Aura\cache\proxies` | Proxies 1080p (`index.json`, `native.json` y `.mp4`) |
| `%LOCALAPPDATA%\Aura\cache\thumbs` | Miniaturas |
| `%LOCALAPPDATA%\Aura\cache\online` | Resultados de MotionBGS en caché (20 min) |
| `%LOCALAPPDATA%\Aura\wallpapers\online` | Descargas de los catálogos |
| `%LOCALAPPDATA%\Aura\logs` | `aura.log` (rotado a 2 MB) y logs de mpv |

La configuración se guarda de forma atómica y se recupera automáticamente si
se corrompe.

---

## Cómo funciona

1. **Ventana anfitriona**: por cada monitor con vídeo se crea una ventana hija
   sin bordes y click-through.
2. **Capa del escritorio**: se envía `0x052C` a `Progman` para que Explorer cree
   la capa `WorkerW`; la ventana se reparenta a esa capa (en Windows 11 24H2+
   suele ser un `WorkerW` hijo de `Progman`).
3. **mpv embebido**: se lanza `mpv.exe --wid=<HWND>` con `--loop-file=inf`,
   `--no-config` y `--input-ipc-server=\\.\pipe\aura-…`.
4. **IPC**: comandos JSON por named pipe. La conexión y el escritor corren en
   hilos aparte, así que la UI nunca espera a mpv.
5. **Pausa**: un hilo independiente consulta fullscreen, oclusión y batería en
   una sola enumeración de ventanas; la UI solo aplica el último estado.
   Fullscreen y oclusión se aplican **por pantalla**; la batería es global.
6. **Estáticos**: se aplican con `IDesktopWallpaper::SetWallpaper` una sola vez.
   El monitor se localiza por la identidad PnP del panel (las rutas de
   `IDesktopWallpaper` no comparten el orden de `EnumDisplayMonitors` y pueden
   incluir pantallas fantasma). No se recrean hosts ni se reaplican, evitando
   el bucle con `WorkerW`.

### Por qué no se reutilizó `mpvpaper`

`mpvpaper` depende de `wlr-layer-shell` (Wayland) y de sockets Unix. En Windows
el equivalente es `mpv --wid` sobre `WorkerW`, que es lo que implementa este
port.

---

## Solución de problemas

**El fondo aparece por encima de los iconos**
Ajustes → Rendimiento → *Modo de composición* → **Progman**. Vuelve a aplicar
el fondo.

**No se reproducen vídeos**
Ajustes → Motor: comprueba que mpv está detectado. Usa *Descargar mpv* o indica
un `mpv.exe`. Revisa `%LOCALAPPDATA%\Aura\logs\mpv-*.log`.

**El fondo se pausa constantemente**
Desactiva *Pausar pantallas tapadas* o *Pausar en juegos a pantalla completa* en
Ajustes → Rendimiento. La pausa automática es por pantalla: solo se detiene el
fondo de la pantalla cubierta (por una app a pantalla completa o por una
ventana maximizada); el resto sigue reproduciéndose.

**El fondo animado consume demasiada GPU**
La mayor parte del consumo en fondos 4K es la decodificación de vídeo. Lo más
eficaz es crear un **proxy 1080p** (Ajustes → Proxy 1080p, o el chip
`+ Proxy 1080p` de la tarjeta en Biblioteca): se genera una vez y se usa
automáticamente en pantallas de 1080p o menos. Como alternativa, baja *Límite
de FPS* (solo limita los fotogramas mostrados, no la decodificación) o *Calidad
de escalado*. Si el consumo sigue alto con la pantalla tapada, comprueba que
*Pausar pantallas tapadas* esté activado.

**MotionBGS bloquea la búsqueda**
MotionBGS está detrás de Cloudflare y puede bloquear una IP completa. Si la web
tampoco abre en el navegador, Aura mostrará un aviso específico: necesitas una
VPN o un proxy con otra IP. No se reintenta automáticamente para no empeorar el
bloqueo. Los resultados ya cargados se guardan en caché durante 20 minutos;
**Actualizar** y **Reintentar** sí consultan el sitio de nuevo.

**La UI va lenta**
Aura evita el trabajo pesado por frame: la versión de mpv se consulta una sola
vez, las miniaturas usan claves cacheadas y un límite de memoria, el filtro de
la biblioteca solo se recalcula cuando cambia la búsqueda y **Explorar**
descarga sus catálogos la primera vez que entras (no al arrancar). Si persiste,
revisa el consumo con:

```powershell
$p = Get-Process aura | Select-Object -First 1
$c = $p.CPU
Start-Sleep 6
$p.Refresh()
"CPU en 6 s: $([math]::Round($p.CPU - $c, 2))"
```

**Windows Defender / SmartScreen**
El ejecutable está firmado con un certificado autofirmado. Usa
`install.ps1 -TrustCertificate` o compila desde el código.

**Tras actualizar el driver de la GPU aparecen números de pantalla de más o se pierden los fondos**
Windows renumera los dispositivos (`\\.\DISPLAY1` → `\\.\DISPLAY6`) al
actualizar el driver. Aura guarda la identidad del panel y revincula la
asignación a la pantalla correcta al arrancar y en cada cambio de topología;
las entradas de pantallas que ya no existen se ignoran en la Biblioteca y en
Pantallas. La interfaz numera siempre las pantallas conectadas como `1..=N`
(primaria primero). Si la configuración es anterior a este comportamiento,
vuelve a aplicar el fondo una vez: a partir de ahí la asignación seguirá al
monitor. `aura doctor` muestra la identidad de cada pantalla y cuántas rutas ve
`IDesktopWallpaper` (puede conservar monitores fantasma del driver anterior).

---

## Desarrollo

### Requisitos y comandos

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

El proyecto se mantiene limpio de formato (`rustfmt`) y de lints (`clippy`); los
workflows de CI y Release ejecutan esas comprobaciones, los tests y la
validación de artefactos/checksums antes de publicar.

### Estructura

```text
src/
  main.rs                arranque, CLI vs GUI, instancia única
  app/
    mod.rs               estado de la aplicación, motor, ventanas, update
    commands.rs          comandos IPC, bandeja y atajos
    downloads.rs         descargas online y eventos
    proxy_ops.rs         orquestación de proxies 1080p y ffmpeg
  cli.rs                 interfaz de línea de comandos
  config.rs              configuración serde, normalización y rutas
  proxy.rs               almacén de proxies, sondeo ffmpeg, worker y caché
  engine/
    mpv.rs               proceso mpv, IPC por named pipe, extracción de frames
    installer.rs         descarga/checksum/extracción de mpv y ffmpeg
    mod.rs               motor multi-monitor
  platform/
    host.rs              ventanas WorkerW, reparentado, diagnóstico
    ipc.rs               servidor/cliente named pipe
    static_wallpaper.rs  IDesktopWallpaper
    win.rs               monitores, DPI, energía, fullscreen/oclusión, registro
  scanner/               escaneo de biblioteca y miniaturas
  online/
    mod.rs               Wallhaven, Bing, Pexels
    motionbgs.rs         scraping y caché del catálogo MotionBGS
  theme.rs               paleta, fuentes Segoe UI/MDL2, estilos egui
  ui/
    mod.rs               shell, navegación, overlays
    card.rs              tarjeta de medios y helpers de dibujo
    playback.rs          barra de reproducción y controles
    library.rs / explore.rs / monitors.rs / settings.rs / about.rs / switcher.rs
  util.rs                rutas, logging rotado, hashes, limpieza de cachés
```

Los tests unitarios cubren configuración, escalado, paleta, hashes, rutas,
extensiones, parser de MotionBGS, geometría del chip de proxy, lotes de proxies,
parseo de progreso de ffmpeg, caché de proxies e integridad de metadatos de
release.

---

## Firma de código

El ejecutable incluido está firmado con un certificado **autofirmado**
(`CN=Aura Engine (Self-Signed)`), SHA-256 y sello de tiempo de DigiCert.

```powershell
Get-AuthenticodeSignature .\aura.exe
# Status: Valid (si el certificado está en el almacén de confianza del usuario)
```

### Confiar en el certificado (solo para pruebas)

```powershell
.\install.ps1 -TrustCertificate
```

O manualmente:

```powershell
certutil -addstore -f -user Root .\certs\aura-selfsigned.cer
certutil -addstore -f -user TrustedPublisher .\certs\aura-selfsigned.cer
```

> **Importante:** una firma autofirmada **no elimina SmartScreen** en otros
> equipos. Solo es válida donde se importe el `.cer`. Para distribución pública
> se necesita un certificado emitido por una CA.

### Firma real para distribución

Desde 2023 las CA exigen que la clave privada resida en un token/HSM o servicio
cloud:

| Opción | Coste | Notas |
| --- | --- | --- |
| **Azure Trusted Signing** | ~9,99 USD/mes | Validación de identidad; integración con GitHub Actions |
| **SignPath.io** | Gratis para OSS | Firma en CI para proyectos open source |
| **Certum / Sectigo / DigiCert** | 200–600 USD/año | OV/EV, token físico o HSM cloud |

```powershell
.\scripts\sign.ps1 -Path .\target\release\aura.exe -Thumbprint <THUMBPRINT>

# o con PFX (CI):
.\scripts\sign.ps1 -Path .\target\release\aura.exe -Pfx .\cert.pfx -PfxPassword $env:PFX_PASSWORD
```

### Quitar el certificado autofirmado

```powershell
Get-ChildItem Cert:\CurrentUser\My,Cert:\CurrentUser\Root,Cert:\CurrentUser\TrustedPublisher |
    Where-Object { $_.Subject -like "*Aura Engine (Self-Signed)*" } |
    Remove-Item
```

---

## Diferencias con Aura (Linux)

| Aura (Linux) | Aura Engine (Windows) |
| --- | --- |
| `libcosmic` (Wayland) | `egui`/`eframe` |
| `mpvpaper` + `wlr-layer-shell` | `WorkerW` + `mpv --wid` |
| Sockets Unix | Named pipes |
| `cosmic-randr` / `wlr-randr` | `EnumDisplayMonitors` |
| D-Bus GameMode / UPower | `SHQueryUserNotificationState` / `GetSystemPowerStatus` |
| `ksni` (StatusNotifier) | `tray-icon` |
| GSettings / COSMIC theme | `IDesktopWallpaper` + acento de Windows (opt-in) |
| Actualizador `.tar.gz` | ZIP + instalador Inno Setup |

---

## Licencia y atribución

**GPL-3.0-or-later**. Consulta [LICENSE](LICENSE), [NOTICE](NOTICE),
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) (textos completos) y
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

Código fuente de la release:
`https://github.com/Amaru221/AuraEngine/tree/vX` (sustituye `vX` por la
etiqueta de la versión).

Aura original: [antwny/aura](https://github.com/antwny/aura)
(GPL-3.0-or-later). Aura Engine es un **port no oficial**, sin afiliación ni
respaldo del proyecto original. Se distribuye **sin garantía**.

mpv y ffmpeg **no se incluyen** en los assets oficiales: Aura los descarga bajo
petición. mpv está bajo GPL-2.0-or-later (algunas partes LGPL-2.1-or-later);
su código está en [mpv-player/mpv](https://github.com/mpv-player/mpv) y los
builds en
[shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake).
ffmpeg se descarga desde
[GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) y queda sujeto a su
propia licencia.
