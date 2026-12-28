# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.3.0] - 2026-12-28

### Added
- Letras sincronizadas desde MPRIS y LRCLIB en GNOME Shell 51 y en escritorios Wayland con layer-shell (COSMIC, KDE Plasma, Niri y otros), con caché local y ajustes de tamaño, posición, ancho y desplazamiento.
- Página Acerca de con contribuidores de GitHub y avatares en caché.
- Confirmación al activar letras o paralaje de profundidad cuando el otro efecto está activo, para alternar entre ambos sin conflictos.

### Changed
- La pausa automática se controla por efecto: letras, paralaje y espectro pueden pausarse de forma independiente.
- El visualizador de audio se muestra como «Visualizador de audio» en la pestaña Efectos.
- El documento de contribución refleja el flujo de trabajo actual del proyecto.

### Fixed
- En GNOME, las letras sincronizadas quedan por encima del visualizador CAVA cuando ambos efectos están activos.
- Se elimina el parpadeo a la línea anterior en letras sincronizadas cuando una muestra MPRIS retrocede ligeramente; las búsquedas reales siguen funcionando.
- Se corrigen los estados de carga y error de contribuidores y los textos de la extensión GNOME.

## [2.2.0] - 2026-12-26

### Added
- Parallax de profundidad disponible también en GNOME Shell 51 mediante el componente de Aura.
- Sitio y documentación Astro/Starlight en español, inglés y francés.

### Changed
- Los ajustes de Energía y Apariencia y los controles de efectos presentan una organización y respuesta más claras.
- Mejoras de respuesta y estabilidad en los renderizadores de parallax y espectro de GNOME.
- La detección de AppImage identifica correctamente el formato de instalación.

### Fixed
- Se elimina la indicación incorrecta de que GNOME 51 no admite parallax.
- Se corrige el procesamiento del efecto de profundidad en el componente de fondos de GNOME.

## [2.1.0] - 2026-12-20

### Added
- Rotación opcional con una imagen distinta en cada monitor, tanto automática como desde «Siguiente».
- Pestaña Energía para los controles de rendimiento, pausa automática y ahorro de batería.

### Changed
- La barra de reproducción muestra el destino seleccionado; «Todos» reemplaza el recuento de monitores.
- La Biblioteca muestra «Todas las pantallas» sin el texto adicional.

### Fixed
- KDE conserva los fondos por monitor al reiniciar y los coloca en la pantalla correcta.
- GNOME aplica desde el HUD al destino seleccionado y descarta resultados tardíos que podían restablecer un fondo anterior.
- La rotación evita imágenes repetidas y cambios innecesarios cuando hay suficientes fondos para las pantallas conectadas.

## [2.0.0] - 2026-12-08

### Added
- AppImage AnyLinux x86_64 junto al instalador de una línea, con integración opcional, actualizaciones propias y checksum SHA-256.
- Integración de fondos estáticos y animados con GNOME Shell 51 y acciones de Aura en su menú.
- Vista previa de estilos del HUD y ajustes de efectos organizados en pestañas.

### Changed
- Rediseño de navegación y mejoras de respuesta de CAVA.
- Valor predeterminado «llenar» para fondos sin escala elegida expresamente.
- El instalador verifica obligatoriamente el checksum del archivo Linux.

### Fixed
- Asociación de monitores eDP/HDMI en GNOME cuando el orden lógico difiere del físico.
- Aviso de activación de la extensión GNOME y ajuste del fondo cuando cambia la geometría.
- Aviso y reintento de la primera aplicación de vídeo tras instalar el componente de Plasma.
- Miniaturas de imágenes importadas sin reiniciar Aura.
- Portabilidad de la AppImage en procesadores x86_64 sin AVX.

## [1.15.0] - 2026-12-05

### Added
- Componente de fondos animados propio para KDE Plasma 6, instalado desde Aura y reproducido con Qt Multimedia del sistema.
- Comando `aura uninstall` para quitar la instalación de usuario o sistema; `--purge` elimina también ajustes y caché si se solicita.

### Changed
- KDE Plasma puede pausar y reanudar los fondos por pantalla cuando una ventana cubre el escritorio o el usuario cambia el estado de reproducción.
- El estado y los avisos de KDE distinguen el motor de Plasma de `mpvpaper`.
- La documentación de KDE y desinstalación refleja el nuevo componente integrado.

### Packaging
- El archivo Linux incluye `mpvpaper` 1.9 precompilado y una suma SHA-256.

## [1.14.0] - 2026-12-03

### Added
- Integración de fondos y apariencia con Dux sobre Niri.

### Changed
- Explore muestra miniaturas de resultados nuevos de forma progresiva.
- El reinicio tras actualizar espera el cierre de la instancia anterior y abre el ejecutable recién instalado, incluso en rutas con espacios o fuera de `~/.local/bin`.

### Packaging
- El archivo Linux incluye `mpvpaper` 1.9 precompilado y una suma SHA-256.

## [1.13.0] - 2026-11-29

### Added
- Acciones para ocultar fondos de la biblioteca sin borrar sus archivos, abrir la carpeta de cada elemento y actualizar la lista.
- Registro de la fecha de importación manual para ordenar los fondos recientes por cuándo se añadieron a Aura.
- La descripción unificada de Explore se oculta automáticamente para dejar más espacio a los resultados.
- Nuevo logo de Aura en la aplicación, el sitio web y el icono instalado.

### Changed
- La detección de rutas resuelve enlaces simbólicos y ubicaciones antiguas de XDG para reconocer correctamente las descargas.
- Al volver a la biblioteca o enfocar la ventana se actualiza el contenido; las eliminaciones fallidas ahora muestran el error real.

### Fixed
- Los fondos detectados dentro de carpetas escaneadas ahora se pueden ocultar de forma persistente.
- Las importaciones manuales aparecen como recientes aunque el archivo tenga una fecha de modificación antigua.
- Los archivos borrados fuera de Aura desaparecen tras actualizar o volver a la biblioteca.

### Packaging
- El archivo Linux incluye `mpvpaper` 1.9 precompilado y su checksum SHA-256.

## [1.12.0] - 2026-11-23

### Added
- Silenciado automático del audio del fondo cuando un reproductor MPRIS inicia la reproducción, conservando la preferencia manual.
- Acción de silenciar o activar el audio del fondo desde el menú del panel.
- Progreso de descarga en el aviso inferior y en Acerca de durante la instalación de actualizaciones.
- Resultados parciales de los catálogos en Explore a medida que responde cada fuente.

### Changed
- Control de audio coherente en mpvpaper, GNOME y KDE; la política de audio se separa de la aplicación principal.
- Menos consultas periódicas cuando solo hay imágenes o Aura está oculta sin fondos.
- Guardado del volumen tras finalizar el ajuste y verificación de Clippy en CI.

### Fixed
- La migración de fondos antiguos conserva el archivo original si falla la copia o existe un archivo distinto con el mismo nombre.

### Packaging
- El archivo Linux incluye `mpvpaper` 1.9 precompilado y una suma SHA-256.

## [1.11.2] - 2026-11-20

### Added
- Explore ofrece ordenamientos de Wallhaven para fondos estáticos: más votados, tendencias y aleatorio.

### Changed
- Las categorías de Explore se adaptan al tipo de medio; «General» se reserva para fondos estáticos y ya no se confunde con «Naturaleza».
- «Cargar más» recorre páginas adicionales cuando la resolución deja pocos resultados, con un límite para evitar solicitudes indefinidas.

### Fixed
- Se mejora la recuperación de fondos tras reconectar salidas y la continuidad de los efectos de paralaje al cambiar fondos.
- La auto-pausa por juegos toma en cuenta ventanas visibles.

### Packaging
- El paquete Linux incluye el binario `mpvpaper` 1.9 precompilado.

## [1.11.1] - 2026-11-19

### Fixed
- Se evita el cierre al iniciar en procesadores sin AVX al aislar ONNX Runtime en el proceso opcional `aura-depth`.
- El paralaje informa cuando la CPU no admite AVX y se mantiene Aura funcional si falta el proceso auxiliar.

### Packaging
- Los instaladores y el actualizador incluyen el nuevo proceso auxiliar `aura-depth`.

## [1.11.0] - 2026-11-19

### Added
- Efecto de paralaje 3D interactivo accionado por cursor de raton con mapas de profundidad y renderizador aura-effects dedicado.
- Rastreo de cursor compatible con Wayland (ext-pointer-constraints / layer-shell) y KDE Plasma mediante D-Bus.
- Nuevos catalogos en linea integrados en Explore: Lively, DesktopHut, MoeWalls y WallpaperWaifu.
- Filtros unificados por categoria, resolucion y tipo de medio.

### Fixed
- Resiliencia y fallback en Wallhaven: conexion forzada por HTTP/1.1 para evitar errores 502 de Cloudflare, reintentos con backoff y eliminacion de parametros que sobrecargaban la base de datos remota.

### Packaging
- El archivo de lanzamiento incluye el ejecutable precompilado mpvpaper 1.9 y su suma de verificacion SHA-256.

## [1.10.0] - 2026-11-06

### Added
- Nuevo catálogo LiveWallpapers4Free en Explore con búsqueda, categorías, resolución HD a 8K/ultrawide y descargas MP4 integradas.

### Packaging
- El archivo de lanzamiento incluye el binario `mpvpaper` 1.9 precompilado y su checksum SHA-256.

## [1.9.2] - 2026-10-29

### Fixed
- Las categorías inactivas de Ajustes usan el color de texto del tema y mantienen un contraste legible en modo claro y oscuro.
- KDE Plasma 6 comprueba directamente el objeto `PlasmaShell`, evita la introspección recursiva de D-Bus y aplica fondos mediante `qdbus`, `gdbus` o `busctl`.

## [1.9.1] - 2026-10-28

### Added
- **Auto-pausa por cobertura en COSMIC**: un watcher nativo de toplevels mide cuánto cubre cada ventana en cada monitor y pausa el fondo cuando el escritorio queda oculto por ventanas en mosaico, no solo maximizadas.
- **Sensibilidad configurable**: `Solo pantalla completa`, `Ventanas maximizadas`, `Ventanas en mosaico (≥25%)` y `Cualquier ventana`, con detección automática y una pausa manual por monitor que se mantiene hasta que cambia la disposición de las ventanas.
- Acción de escritorio `Open Quick Switcher`, `TryExec` y configuración de `PATH` en `environment.d` para que los atajos de KDE encuentren `aura switcher` tras reiniciar sesión.

### Changed
- Las notificaciones usan un único espacio: los avisos rutinarios se reemplazan entre sí y los errores o acciones pendientes tienen prioridad, sin apilar mensajes.
- La salida de la terminal sigue el idioma guardado en Ajustes; `aura status`, la ayuda y los errores dejan de mostrarse en español cuando la interfaz está en otro idioma.
- El acento del fondo se aplica a la interfaz de Aura sin alterar el acento del sistema fuera de COSMIC y conservando el efecto frosted glass del tema activo.
- Ajustes muestra el estado real de la auto-pausa, explica las limitaciones de cada backend y oculta el selector cuando el motor no puede pausar.

### Fixed
- La auto-pausa de COSMIC ya reacciona a ventanas en mosaico y a la cobertura parcial por monitor, resolviendo el consumo innecesario descrito en el issue #24.
- La restauración del fondo al iniciar espera a que el compositor publique las salidas y reintenta sin dejar la reproducción bloqueada.
- El estado de reproducción por monitor se reconcilia tras aplicar fondos, cambios de topología, pausas manuales y comandos IPC fallidos.
- KDE aplica correctamente `VideoUrls`, espera a `plasmashell`, recarga la configuración y respeta el modo de pausa configurado.
- `mpvpaper --auto-mode` solo se usa en compositores wlroots compatibles y el autostart apunta al ejecutable actual.
- El Quick Switcher mantiene un estado de reproducción coherente cuando aún no hay datos por pantalla.

## [1.9.0] - 2026-10-27

### Added
- **Backend nativo para KDE Plasma**: detección automática de Plasma y aplicación de fondos mediante D-Bus, con vídeo por pantalla a través de Smart Video Wallpaper Reborn y fondos estáticos mediante el plugin de imagen nativo.
- **Selector manual de backend** con las opciones `Auto`, `mpvpaper`, `GNOME`, `KDE` y `Static`, además del override `AURA_BACKEND`. Aura nunca inicia `mpvpaper` sobre Plasma, evitando que KWin oculte el vídeo.
- **Fallback visual en Plasma**: si Smart Video Wallpaper Reborn no está instalado, el vídeo se muestra como póster de alta resolución con un acceso directo a la página del plugin.
- **Filtros de rotación por tipo**: la rotación combina origen (`Todos`/`Favoritos`) con tipo (`Todos`/`Animados`/`Estáticos`), muestra el tamaño exacto del grupo y conserva la selección entre sesiones.
- **HUD de alta densidad**: caché de pósteres de 1280 px, recursos específicos por escala generados con Lanczos3, escrituras atómicas y una caché de texturas ponderada de 192 MiB con precarga diferida.

### Changed
- El diagnóstico y la interfaz muestran el escritorio real, el backend activo, el estado de `qdbus` y la disponibilidad del plugin de Plasma.
- `aura status` y la ayuda de CLI reflejan el entorno detectado y los filtros de rotación activos.

### Fixed
- Se eliminó la duplicación del nombre del motor activo en el diagnóstico de Ajustes y Acerca de.

## [1.8.2] - 2026-10-24

### Fixed
- Con varios monitores, ya no se inicia un reproductor `mpvpaper` global oculto cuando cada pantalla conectada tiene su propio fondo, evitando decodificación y uso de GPU duplicados.
- Al aplicar un fondo a la última pantalla que faltaba, o al cambiar la topología, el reproductor global redundante se detiene en caliente.
- Al conectar un monitor nuevo con el reproductor global detenido, se crea un reproductor para esa pantalla en lugar de reactivar el global sobre todas.

## [1.8.1] - 2026-10-23

### Fixed
- Se evita ejecutar un reproductor `mpvpaper` global debajo del fondo específico cuando solo hay una pantalla conectada, reduciendo el consumo de recursos.
- Los cambios de topología detienen el reproductor global redundante al quedar una pantalla con un fondo propio y mantienen el fallback al conectar pantallas adicionales.
- Al iniciar, solo se intentan aplicar los fondos específicos de pantallas conectadas.

## [1.8.0] - 2026-10-23

### Added
- Controles de reproducción y pausa independientes por monitor, con indicación de estado mixto.
- Navegación por categorías en Ajustes y conservación del desplazamiento por página.

### Changed
- La barra de reproducción permanece visible y adapta sus controles al tamaño de la ventana; en ventanas amplias, anterior, pausa y siguiente quedan agrupados y el volumen se controla directamente.
- El selector de pantalla vuelve al monitor principal disponible cuando se desconecta la pantalla seleccionada.

### Fixed
- La selección guardada se valida al iniciar y después de cambios de topología, evitando quedarse apuntando a una pantalla desconectada.
- La reproducción y los fondos se sincronizan al conectar o desconectar monitores sin detener la capa predeterminada compartida.

## [1.7.2] - 2026-10-20

### Added
- Comprobación SHA-256 y verificación del paquete antes de instalar actualizaciones, con límite de tamaño y extracción segura.
- Copia de seguridad `config.json.bak`, cuarentena de configuraciones corruptas y migraciones de versión explícitas.
- Validación de descargas online: tipo de contenido, tamaño máximo, firmas de imagen y nombres de archivo sin colisiones.
- Pruebas aisladas con directorios XDG temporales.

### Changed
- El volumen se aplica con debounce de 250 ms para no saturar el socket IPC durante el arrastre del control.
- La reproducción de audio usa `--mute` y `--volume` en lugar de desactivar la pista de audio.
- La aplicación de fondos en GNOME se ejecuta fuera del hilo de interfaz y descarta resultados obsoletos.
- El autostart escapa correctamente rutas con espacios y caracteres especiales.
- El release fija mpvpaper 1.9, valida metadatos y usa notas generadas automáticamente.

### Fixed
- `stop_all`, pausa y reanudación solo afectan a los procesos gestionados por Aura.
- Los sockets IPC no se eliminan por un timeout temporal.
- El fondo anterior se restaura si falla la validación o el arranque del nuevo fondo.
- La espera de arranque de mpvpaper confirma el socket IPC y obtiene el PID real del proceso.
- Los iconos de navegación y controles de ventana se incluyen en el binario y se publican mediante un overlay hicolor temporal, evitando que queden vacíos sin los temas Cosmic o Adwaita.
- El tray tolera mutex envenenados en lugar de entrar en pánico.
- Se evita bloquear la interfaz al aplicar vídeos con Hanabi o al reconectar monitores en GNOME.

## [1.7.1] - 2026-10-17

### Added
- Localización completa de la interfaz en francés, detección del idioma del sistema y selector de idioma.
- Iconos simbólicos para mostrar u ocultar la barra lateral, instalados en los paquetes y en Flatpak.

### Changed
- Los atajos del Quick Switcher indican cómo configurarlos tanto en GNOME como en COSMIC.

### Fixed
- El backend GNOME espera a que Hanabi confirme el inicio del vídeo y muestra un error localizado si no comienza la reproducción.
- Se ajustó la opacidad del fondo del switcher en GNOME.

## [1.7.0] - 2026-10-15

### Added
- **Soporte de GNOME Wayland (Mutter)**:
  - Nuevo backend nativo para GNOME con deteccion automatica via `XDG_CURRENT_DESKTOP=GNOME` y seleccion de motor anulable con `AURA_BACKEND=gnome|mpvpaper`.
  - Fondos estaticos aplicados de forma nativa mediante GSettings (`org.gnome.desktop.background`).
  - Fondos de video mediante la extension Hanabi (gnome-ext-hanabi) con comunicacion D-Bus para reproduccion, volumen y escalado.
  - Notificacion proactiva en la app con accion directa de instalacion cuando se aplica un video sin Hanabi.
- **HUD interactivo en GNOME**: los tres estilos del Quick Switcher (Clasico, Cinematico y Panal de Abeja) se renderizan con paridad visual en GNOME mediante ventanas toplevel transparentes sin bordes.

### Changed
- Ajustes: pestana reestructurada en siete tarjetas semanticas con deteccion del entorno en tiempo real e iconos simbolicos nativos.
- Iconos: respaldo automatico al tema Adwaita en escritorios donde el tema de iconos de Cosmic no esta instalado.

### Fixed
- Sincronizacion del mapa de fondos: la logica de aplicacion con comodin mantiene los mapas por salida sincronizados al alternar entre aplicacion global y por pantalla.
- Migracion de configuracion: los archivos de la version 1.7.0 ya no se tratan como configuraciones heredadas, preservando el estilo de switcher elegido por el usuario.

## [1.6.1] - 2026-10-08

### Changed
- Quick Switcher: animaciones de escala progresiva (lerp 60 FPS) e interaccion hover en estilo clasico.
- Quick Switcher: ampliacion del factor de hover (+16px) en modo panal de abeja con deteccion acolchada para evitar parpadeos.
- Quick Switcher: deslizamiento elastico con margen constante para mantener fija la estructura del pod.
- Biblioteca: unificacion visual del boton de carga de fondos con flecha inferior y estilo sugerido.
- Ajustes: eliminacion de la tarjeta informativa de persistencia para una interfaz mas limpia.

### Performance
- Memoria RAM: integracion de trim_memory con malloc_trim y purga de cache LRU al cerrar ventanas o HUD, reduciendo la huella residente en reposo.

## [1.6.0] - 2026-10-04

### Added
- **HUD Panal de Abeja (Honeycomb Hexagonal HUD)**:
  - Nuevo estilo visual de switcher heads-up display (`SwitcherStyle::Honeycomb`) con mosaico geométrico hexagonal flotante inspirado en la arquitectura de panal de abeja.
  - Distribución matemática de rejilla con separación uniforme e independiente (15px constante entre hexágonos sin solapamientos ni colisiones en esquinas).
  - Geometría de hexágono regular vertical simétrica (180×155px) con recorte geométrico directo por hardware en GPU (`Path::polygon` de 6 vértices a 60°), optimizando la visibilidad y nitidez de las miniaturas de cada fondo.
  - Desplazamiento y paneo continuo e intuitivo: soporte para rueda de ratón, touchpad y desplazamiento dinámico por proximidad del cursor a los extremos laterales de la pantalla.
  - Aplicación instantánea con un clic sobre cualquier hexágono y cierre suave del overlay.
- **Iluminación Ambiental Reactiva (Halo Glow)**:
  - Resplandor ambiental atmosférico (*ambient halo glow*) que se proyecta dinámicamente detrás del fondo seleccionado en los estilos Honeycomb y Cinematic.
  - Difusión multicapa que aporta profundidad inmersiva y resalta la selección activa de forma sutil y elegante.
- **Multi-Monitor Dinámico (Pointer-Focused Display Spawn)**:
  - Detección precisa de la pantalla activa según la posición global del puntero al invocar `aura switcher`.
  - El HUD se proyecta de forma inmediata en el monitor donde se encuentra el cursor del ratón, facilitando un flujo de trabajo natural en escritorios multimonitor y ultrapanorámicos.
- **Caché de Texturas Decodificadas en Memoria (LRU Handle Cache)**:
  - Caché de texturas decodificadas en memoria con desalojo LRU para miniaturas del HUD, eliminando lecturas repetitivas a disco I/O.
  - Navegación fluida y consistente a 60+ FPS sin tirones visuales al deslizarse por grandes bibliotecas de fondos.
- **Migración Transparente de Configuración**:
  - Migración inteligente al actualizar a v1.6.0 que activa por defecto el estilo Honeycomb para dar a conocer la nueva experiencia a todos los usuarios.
  - Preservación estricta de todas las opciones personalizadas existentes (listas de reproducción, orden, intervalos, escalado, volumen, favoritos), permitiendo alternar entre Clásico, Cinemático y Panal de Abeja desde Ajustes.

## [1.5.0] - 2026-09-29

### Added
- **HUD Cinemático (Cinematic HUD Carousel)**:
  - Nuevo diseño inmersivo a pantalla completa (`SwitcherStyle::Cinematic`) con carrusel horizontal centrado y perspectiva 3D visual.
  - Escalado dinámico de tarjetas: la tarjeta central seleccionada destaca con una escala prominente (1.12x), acompañada por tarjetas adyacentes en perspectiva decreciente (0.92x y 0.75x).
  - Borde reactivo con el color de acento dinámico de COSMIC (`palette.accent` / `Button::Suggested`) y elevación con sombras multicapa.
  - Fondo atenuado translúcido (*backdrop scrim*) que cubre suavemente la pantalla permitiendo cerrar el HUD al hacer clic en cualquier área externa.
  - Selector de estilo en la pestaña de Ajustes: alternancia entre **HUD Clásico** (barra flotante adaptable) y **HUD Cinemático** (inmersivo).
  - Establecido como estilo predeterminado para nuevas instalaciones (`SwitcherStyle::Cinematic`), respetando en todo momento las configuraciones previas de los usuarios existentes mediante `#[serde(default)]`.

### Improved & Optimized
- **Transiciones Fluidas Sin Parpadeo (Zero-Flicker Transitions)**:
  - Unificación de opciones del reproductor `mpv` (`--loop-file=inf --image-display-duration=inf`) y reutilización universal del socket IPC (`can_reuse = true`).
  - Eliminación total del parpadeo momentáneo del fondo de pantalla original de COSMIC al alternar entre fondos animados (video) y fondos estáticos (imágenes), manteniendo una reproducción continua e instantánea.
- **Rendimiento 60+ FPS en el Switcher**:
  - Generación de miniaturas totalmente asíncrona y no bloqueante mediante tareas en segundo plano (`tokio::task::spawn_blocking`) con desduplicación de peticiones en vuelo.
  - Precalentamiento predictivo de tarjetas vecinas (`prewarm_switcher_around`) al navegar por el carrusel.
  - Codificación rápida de imágenes PNG (`CompressionType::Fast`) para reducir drásticamente el consumo de CPU y asegurar transiciones suaves sin tirones.
- **Distribución con mpvpaper Precompilado**:
  - Inclusión del binario nativo de 64 bits de `mpvpaper` empaquetado directamente en el archivo de lanzamiento `tar.gz`.
  - Instalación automática de `mpvpaper` en `~/.local/bin/mpvpaper` mediante el instalador oficial, eliminando dependencias de compilación externa en cualquier distribución Linux.

### Fixed
- **Alineación del HUD Clásico en Posición Superior**:
  - Corregido el solapamiento visual con la barra o dock superior de COSMIC restaurando `exclusive_zone: 0` para el HUD clásico, garantizando espacio adecuado y posición correcta.

## [1.4.1] - 2026-09-29

### Added
- **Intervalos de Rotación Personalizados (Arbitrary Custom Rotation Duration)**:
  - Posibilidad de definir cualquier duración personalizada de intervalo en minutos para la rotación automática de fondos, además de los preajustes habituales (1m, 5m, 15m, 30m, 1h).
  - Campo numérico interactivo en la sección de Ajustes con validación en tiempo real (rango de 1 a 1440 minutos / 24 horas).
  - Persistencia automática en `config.json` y sincronización inmediata con el temporizador de rotación de fondos de pantalla.
  - Soporte bilingüe completo (español e inglés) para etiquetas, descripciones y mensajes de ayuda.

### Fixed
- **Sensibilidad y Control del Touchpad en Quick Switcher HUD**:
  - Resuelto el problema de inercia en touchpads (deslizamiento con dos dedos) donde un solo gesto pasaba a toda velocidad por múltiples tarjetas sin control.
  - Implementado acumulador de umbral de desplazamiento continuo (`TOUCHPAD_SCROLL_THRESHOLD = 32.0`) y tiempo de enfriamiento (`TOUCHPAD_COOLDOWN = 110ms`).
  - Navegación precisa y deliberada fondo por fondo tanto en touchpad como en ratón tradicional con rueda de desplazamiento.

## [1.4.0] - 2026-09-25

### Added
- **Quick Switcher HUD (Wayland Layer-Shell Overlay)**:
  - Floating heads-up display overlay (`Layer::Overlay`) with live multi-card carousel preview, allowing rapid background cycling without interrupting open applications.
  - Global shortcut integration: registered CLI command `aura switcher` designed to bind in COSMIC Settings (e.g. `Super+Alt+W`).
  - 4 Dock Screen Positions: customizable placement in Settings for **Arriba** (Top), **Abajo** (Bottom), **Izquierda** (Left vertical dock), and **Derecha** (Right vertical dock).
  - Multi-input navigation: keyboard navigation (Arrow keys, `WASD`, `Enter` to apply, `Space` to toggle pause/play, `F` to toggle favorite, `Esc` to dismiss) and mouse scroll wheel support.
  - 1-Click apply on any card: clicking any preview card in the carousel immediately applies the wallpaper and dismisses the HUD.
  - Transparent outside-click dismiss area: clicking anywhere outside the floating card pod seamlessly closes the overlay.
  - Instant opening: opens immediately upon trigger without artificial animation delays.
- **Dual-Pillar Kinetic A Official Branding**:
  - High-resolution official vector logo with dual pillar geometry, luminous apex bridge, and rounded squircle container.
  - Synchronized across the application (`src/ui/about.rs`), desktop launcher entries, online documentation, web app manifest, and hicolor icon themes (SVG and PNG formats from 16x16 to 512x512).

### Fixed
- **Visual Teardown Protection**:
  - Eliminated transient single-frame flash of the Aura main window during layer-shell destruction.
  - Added dedicated window ID lifecycle tracking (`closing_switcher_window_id`) and strict container transparency guarantees preventing iced from falling back to `self.view()` while Wayland unmaps the surface.

## [1.3.3] - 2026-09-21

- **Wallpaper Favorites System & Dedicated Auto-Rotation**:
  - Added favorite heart toggle button on library cards with COSMIC accent color highlighting (`Button::Suggested`) when active.
  - Dedicated "Favoritos" category filter in the Library toolbar with real-time count.
  - Quick-action Favorites rotation banner in Library: 1-click start/stop auto-rotation exclusively for favorite wallpapers (`StartFavoritesRotation`).
  - Settings rotation source selector: choose between "Toda la biblioteca" (All wallpapers) and "Solo favoritos" (Favorites only) with live count badge and helpful empty state guidance.
  - Safe pool fallback: if favorite rotation is enabled but no favorites are marked, auto-rotation gracefully falls back to all wallpapers without interruption.
  - Now playing bar rotation indicator: shows interval and active pool badge (e.g. `• ♥ 15m` for favorites or `• ⟳ 15m` for library).
  - CLI `aura next`, `prev`, and `status` support for favorite rotation pools.
  - Silent, instant state toggling with persistent configuration in `config.json`.
- **Responsive Now-Playing Status Bar**:
  - Re-architected the global bottom status bar with adaptive 3-tier breakpoint sizing:
    - *Wide Desktop (>= 960px)*: Spacious 3-column layout with full labeled buttons, volume percentage, and comprehensive hardware/Wayland badges.
    - *Standard Window (680px - 959px)*: Streamlined 3-column single row with compact icon buttons and tooltips, ensuring the wallpaper title never gets crushed.
    - *Compact / Tiled / Narrow (< 680px)*: Adaptive 2-row layout with wallpaper title and GPU status on top, and centered touch-friendly playback and volume controls below, completely eliminating clipping and horizontal overflow.
  - Added bilingual tooltips for previous and next wallpaper buttons (`Fondo anterior` / `Siguiente fondo`).
- **Library Sorting & Responsive Navigation**:
  - Added sorting toggle by "Más recientes" (newest first) and "Más antiguos" (oldest first).
  - Horizontal smooth scrolling for category chips and monitor selectors across Library and Explore views.
  - Centered responsive card grid alignment across ultra-wide, standard, and tiled window dimensions.

### Fixed
- **COSMIC Desktop Icons & Right-Click Accessibility (PR #3)**:
  - Switched `mpvpaper` layer-shell target from `bottom` to `background`.
  - Ensures COSMIC desktop icons (`cosmic-files-applet`) and desktop context menus remain fully visible and clickable above video wallpapers (thanks to @gavindsouza).
- **Persistent Background Wallpaper Process (Fedora, Pop!_OS, CachyOS, Arch Linux)**:
  - Resolved an issue where closing the Aura application window or terminal tab terminated active video wallpapers on Fedora and other distributions.
  - Decoupled `mpvpaper` execution into an independent user-level systemd scope (`systemd-run --user --scope --quiet`) with automatic fallback to direct execution on non-systemd systems, isolating the wallpaper engine from transient desktop cgroups and `KillMode=control-group`.
  - Added POSIX session detachment (`pre_exec` with `setsid()` and `SIGHUP` signal ignoring), ensuring that closing the terminal or shell tab from which Aura was launched never interrupts active wallpapers.
  - Removed explicit engine termination (`stop_all()`) on window close (`WindowCloseRequested`), maintaining live wallpaper playback continuously while closing the GUI.
  - Implemented seamless IPC socket re-adoption (`ipc_is_alive` and `ipc_get_pid`), allowing subsequent Aura sessions to detect and control active wallpapers without restarting them or causing display flicker.
  - Added graceful `quit` command signaling via IPC in `stop_output` and `stop_all` for adopted background processes.

## [1.3.2] - 2026-09-18

### Added
- **Dynamic Linux Distribution Detection**:
  - Added `detect_os_pretty_name()` parsing `/etc/os-release` to dynamically identify the host distribution (e.g. CachyOS, Arch Linux, Pop!_OS, Fedora, openSUSE).
  - The "Acerca de" (About) view now dynamically displays the active distribution alongside COSMIC Desktop (e.g. `Versión 1.3.2 • Arch Linux • COSMIC Desktop`).
  - Generalized Settings autostart label from Pop!_OS to COSMIC Desktop.
  - Updated CLI help header to reference COSMIC Desktop generically.

### Fixed
- **In-App Binary Update & Restart (`RestartApp`)**:
  - Fixed an issue where clicking "Restart" after updating Aura through the UI or toast notification would terminate Aura without reopening.
  - Replaced immediate synchronous spawning with a detached process launcher and a 400ms delay (`sh -c "sleep 0.4 && exec '$EXE' &"`), ensuring the dying parent fully unbinds from Wayland and relinquishes the D-Bus `io.github.antwny.aura` single-instance lock before the new instance initializes.
  - Added path resolution targeting `~/.local/bin/aura` and stripping Linux kernel `/proc/self/exe` ` (deleted)` suffixes when the binary was replaced in-place.

### Changed & Documentation
- **Universal COSMIC Desktop Ecosystem**:
  - Updated `README.md`, badges, and landing page documentation to emphasize universal COSMIC support across CachyOS, Arch Linux, Fedora, openSUSE, and Pop!_OS.
  - Added interactive tabs for Arch/CachyOS (`pacman`), Pop!_OS/Ubuntu (`apt`), Fedora (`dnf`), and openSUSE (`zypper`) in the web documentation prerequisites.
  - Refined `install.sh` platform checks to welcome all Linux distributions running COSMIC Desktop.

## [1.3.1] - 2026-09-17

### Added
- **Multi-Distribution COSMIC Support (CachyOS, Arch Linux, Fedora, openSUSE, Pop!_OS)**:
  - Added smart distro detection (`/etc/os-release` and package manager probes) across both installation scripts and the application runtime.
  - Tailored installation instructions for Arch Linux & CachyOS (`sudo pacman -S --needed mpv ffmpeg`), Debian/Pop!_OS (`sudo apt install -y libmpv2 ffmpeg`), Fedora (`sudo dnf install -y mpv-libs ffmpeg-free`), and openSUSE (`sudo zypper install -y mpv ffmpeg`).
  - Interactive dependency installer: when run interactively, the installer prompts to automatically install missing multimedia dependencies with `sudo`.
  - Unmissable end-of-terminal alert box ensuring dependency commands are never lost in terminal scrollback.
- **Engine Diagnostics & Health Verification**:
  - `aura status` now checks and reports true multimedia runtime health (verifying `mpvpaper` executable and `libmpv` shared library linkage).
  - Dynamic detection of active `mpvpaper` PIDs in `/proc` to report genuine playback vs paused vs stopped engine states.
  - Startup verification in `set_wallpaper`: catches early dynamic linker failures (exit 127) within 25ms and displays actionable distro-specific install hints via desktop toasts instead of silent failures.

### Fixed & Improved
- **Robust Process Management & Zombie Elimination**:
  - `stop_all` now cleans up running `mpvpaper` processes discovered via `/proc` and wipes orphaned IPC sockets even when invoked from separate CLI instances.
  - Added periodic process reaping in the 1-second tick loop (`reap_dead_processes`), automatically synchronizing tray and UI state if an external process terminates.
  - Added automatic IPC socket auto-discovery to `set_volume`, `set_mute`, and `set_scaling`.
- **CLI & Input Validation**:
  - `aura apply` and flag parsing now strictly validate that target files are regular files (`is_file()`) and match supported video/image extensions, preventing crashes or invalid arguments when given directories.
- **Atomic Configuration & Filesystem Reliability**:
  - `Config::save()` upgraded to atomic write via temporary file (`config.json.tmp.<pid>`) and POSIX `rename`, preventing 0-byte corrupt configs on unexpected reboot or termination.
  - Startup sweep to automatically clean orphaned partial download artifacts (`.tmp`, `.tmp.jpg`) in the online wallpapers directory.
- **Display Hotplug Resilience**:
  - Monitor hotplug handler now resets `selected_output` if a connected monitor is unplugged and terminates engine processes associated with disconnected displays.
- **Theme Palette & Explore Improvements**:
  - Low-vibrancy and monochrome/black-and-white wallpapers now produce an elegant neutral slate tone instead of default neon orange.
  - Online catalog pagination rolled back safely on network/API failure to avoid drifted page offsets.
  - Bundled `mpvpaper` binary is now automatically kept up to date alongside `aura` during `aura update`.

## [1.3.0] - 2026-09-13

### Added
- **Online Live Wallpapers Catalog (MotionBGS Integration)**:
  - Curated animated live wallpapers catalog in Explore tab with custom fire iconography (`fire-symbolic.svg`).
  - Full resolution selection for 4K and 1080p live wallpapers with accurate badge indicators.
  - Multi-category filters, live search, and paginated lazy-loading.
- **Interactive Download Progress & Dynamic Streaming**:
  - Live progress bar showing exact download percentage, MBs transferred, and total file size for both live and static wallpapers.
  - Interactive cancel button (`✕`) to cleanly abort ongoing downloads.
  - Dynamic chunk-idle timeout ensuring resilient streaming without premature aborts on slow networks.
  - Sanitized unique filenames avoiding overwrite collisions between downloaded live wallpapers.
- **Seamless MPV IPC Socket Engine Integration**:
  - Dedicated per-output UNIX IPC sockets (`/tmp/aura_mpv_<output>.sock`).
  - Zero-flicker live wallpaper switching via `loadfile <path> replace` without destroying Wayland surfaces or restarting `mpvpaper`.
  - Instant hot-adjustment for volume and audio mute in Settings via JSON IPC properties.
  - Dynamic aspect ratio and panscan control (`fit`, `fill`, `stretch`) in real-time.
- **Native Auto-Pause on Desktop Hidden**:
  - Direct integration with `mpvpaper -p` to automatically halt video rendering when windows obscure the desktop.
  - Delivers true 0% CPU and GPU utilization during active application use.
  - User-configurable toggle in Settings: *"Pausar automáticamente si el escritorio está oculto"* with bilingual ES/EN descriptions.

### Fixed
- **CLI `aura toggle-pause` Signal Bug**:
  - Fixed issue where repeated `aura toggle-pause` calls continuously sent `SIGSTOP` because `pkill -STOP` always returns exit code 0 in Linux.
  - Prioritized JSON IPC `cycle pause` commands with a robust fallback inspecting `/proc/<PID>/status` for `State: T (stopped)` before alternating between `SIGCONT` and `SIGSTOP`.
- **Explore Tab Applied Check Indicators**:
  - Fixed visual bug where all live wallpaper cards erroneously displayed the active checkmark.

## [1.2.2] - 2026-09-13

### Fixed
- **Library Toast Notification Stacking & Spam Elimination**:
  - Eliminated notification flooding when rapidly testing and applying multiple wallpapers in the Library.
  - Implemented immediate toast replacement (`notify_applied`): applying a new wallpaper cleans up previous toasts, ensuring at most one notification is active at any time.
  - Reduced toast display duration from 15 seconds (`Duration::Long`) to 5 seconds (`Duration::Short`).
  - Added duplicate check in `Message::ApplyWallpaper`: skips redundant re-applications, mpv respawns, and toast spam if the selected wallpaper is already running on that monitor.
  - Disabled redundant clicks on the active wallpaper card in the Library.
- **Automated mpvpaper Wayland Engine Compilation in CI**:
  - Configured GitHub Actions release workflow to install build tools (`meson`, `ninja`, `libwlroots-dev`) and compile `mpvpaper` from source on release, ensuring it is always bundled in release tarballs.

## [1.2.1] - 2026-09-12

### Added
- **Native 4K/UHD Static Wallpaper Rendering & Spline36 Filtering**:
  - Direct unconstrained GPU rendering of ultra-high-resolution wallpapers in `mpvpaper` without downscaling to 1440p.
  - Enhanced scaling pipeline with `--scale=spline36 --cscale=spline36 --dscale=mitchell` for sharp, artifact-free presentation on high-DPI displays.
  - High-definition Lanczos3 thumbnail generation preserving PNG transparency and 95% JPEG quality for safety caps on extreme (>8K) images.
  - Automatic thumbnail promotion in scanner: detects legacy low-resolution web previews (<16 KB) and regenerates crisp 480x270 Lanczos3 thumbnails directly from downloaded master files.
- **Reliable Update Lifecycle Notifications**:
  - Background update checks run seamlessly on boot and autostart (`--hidden`), preserving update status in memory.
  - Restoring or opening Aura from the system tray, dock, or D-Bus (`ShowMainWindow`) immediately triggers the update notification banner if an update is available.
  - Added smart 45-minute window reactivation check cooldown and a periodic 4-hour background subscription to notify about new releases during long uptime sessions.

### Changed
- **Streamlined Explore Download & Apply Flow**:
  - Consolidated redundant notifications into a single clear toast ("Fondo de pantalla aplicado") with an actionable `[ Mostrar en Archivos ]` button.
  - Prevented race conditions and wallpaper overriding when clicking multiple items in Explore (`pending_auto_apply_id`).
  - Disabled download interactions on in-progress items to prevent duplicate requests.

## [1.2.0] - 2026-09-11

### Added
- **COSMIC v2 Dynamic Desktop Accent Color Synchronization**:
  - Full compatibility with the modern COSMIC Desktop `v2` theming specification (`com.system76.CosmicTheme.Dark/v2`, `Light/v2`, and `Builder/v2`) alongside retrocompatible `v1` fallbacks.
  - Dynamic extraction of dominant accent colors from active video frames and static wallpapers.
  - Computes complete component palettes including `hover`, `pressed`, `disabled_border`, and WCAG relative luminance-based text contrast (`on` foreground in solid white or black).
  - Atomic temporary-file-and-rename writes ensuring instant inotify recognition by `cosmic-settings-daemon` (theme regenerates in ~40ms across GTK3, GTK4, Qt, and COSMIC apps).
  - Instant theme synchronization when toggling Auto-Theme or Auto-Dark in Settings, and across CLI commands (`aura apply`, `aura next`, `aura prev`).
- **DenverCoder1 Minimalistic Flat Art Catalog in Explore**:
  - Added new online wallpaper provider featuring the curated DenverCoder1 Minimalistic collection with multi-category filters (Landscape, City, Nature, Minimalistic, Anime, Abstract, Animals, Misc).
  - Parallel background thumbnail streaming via high-speed global CDN (`cdn.jsdelivr.net`).
  - Resilient Git LFS pointer validation with automatic raw fallback to prevent corrupt image downloads.

## [1.1.4] - 2026-09-11

### Fixed
- **0.5s Playback Freeze Resolved**:
  - Bound `mpvpaper` to Wayland layer `bottom` (`-l bottom`), ensuring it renders permanently above `cosmic-bg` (`background`) and preventing dynamic theme palette updates from occluding wallpaper playback.
- **Excluded Downloads & Generic Directories**:
  - Removed `~/Downloads`, `~/Descargas`, and root `~/Videos`/`~/Pictures` from default library directories, preventing UI hangs and excessive thumbnail generation on startup.
  - Automatically sanitizes existing configurations on load to strip legacy Downloads paths.
- **Opaque Letterbox on Ultrawide Displays**:
  - Configured mpv with `--background-color=#000000` so pillarboxed videos render solid black margins rather than leaking the desktop wallpaper on ultrawide monitors.
- **Auto-Rotation i18n Translations**:
  - Translated the playlist auto-rotation toggle and status notification messages for both English and Spanish.
- **Displays Tab Localization**:
  - Fixed untranslated "Destino activo" string displaying in Spanish when English is selected.
  - Fully localized scaling mode buttons ("Fit" / "Ajustar", "Fill" / "Rellenar", "Stretch" / "Estirar") and monitor status toasts.

### Changed
- **Optimized Library Header Button**:
  - Shortened "Abrir carpeta en el Gestor de Archivos" to "Abrir carpeta" (ES) and "Open folder" (EN) for a clean, non-cluttered header.

## [1.1.3] - 2026-09-10

### Changed
- **About View UI Refinements & Visual Polish**:
  - Simplified GitHub and YouTube action buttons with clean, concise labels ("Github", "YouTube") and removed extraneous icons.
  - Kept PayPal donation button intact with iconic heart glyph.
  - Removed lengthy license description paragraph beneath GPL-3.0 for a cleaner and more readable details card.
  - Removed icon box next to the "Actualizaciones de Software" heading to ensure aesthetic harmony with the rest of the application sections.
  - Streamlined version status typography (`v1.1.3 • Tu versión está al día`), removing the emoji checkmark.

## [1.1.2] - 2026-09-10

### Added
- **Integrated In-App GUI Updater**:
  - Automatic background update check on application startup querying GitHub Releases API with zero impact on cold startup times.
  - Non-intrusive floating action toast notification (`🚀 ¡Nueva versión disponible! [ Actualizar ]`) using `cosmic::widget::toaster`.
  - Dedicated Software Updates card in the "Acerca de" (About) view showing current status, release notes summary preview, manual "Buscar actualizaciones" button, and one-click atomic update & restart (`[ Actualizar a v1.1.2 ]` -> `[ Reiniciar Aura ]`).
  - Automatic Flatpak runtime detection directing users to the COSMIC Store / Flathub when running sandboxed.
- **White Monochrome Symbolic Action Icons**:
  - Added clean monochrome symbolic icons to external links in the About view (`web-browser-symbolic` for GitHub, `video-x-generic-symbolic` for YouTube, and `emblem-favorite-symbolic` for Donate).
  - Standardized styling and removed emoji clash to harmonize with Pop!_OS COSMIC design guidelines.

## [1.1.1] - 2026-09-10

### Fixed
- **Human-Readable Bing Wallpaper Naming**:
  - Bing wallpapers now retain their descriptive names when downloaded (e.g. `Fields of gold.jpg` instead of `bing_adfdb411e...jpg`), displaying clean titles in Library, File Manager, and Now Playing bar.
  - Implemented cross-platform title sanitization (`clean_title_filename`) for safe storage across Linux, NTFS, and FAT filesystems.
- **Automatic Legacy Wallpaper Migration**:
  - Automatically identifies legacy `bing_<hash>.jpg` files in the user's wallpaper directory and renames them to their human titles using cached metadata archives.
  - Cleans up obsolete duplicate files from legacy hidden data paths.
- **Instant Thumbnail Linking**:
  - Pre-links cached online thumbnails upon download to avoid frame extraction delays when first viewing downloaded wallpapers in Library.

## [1.1.0] - 2026-09-10

### Added
- **Multi-Monitor Topology & Output Selector**:
  - Per-display target output selector chips in Library view (`*` all, or specific monitor).
  - Direct "Elegir pantalla" (Set as target) button in Monitors canvas.
  - Per-output child process isolation in `mpvpaper` engine without global `pkill`.
- **Multimedia Audio Controls**:
  - Global bottom Now Playing bar volume slider (0-100%) and percentage readout.
  - Instant audio mute toggle with previous volume level restoration memory.
  - Engine level `--volume={vol}` dynamic argument generation.
- **Floating Toaster Notifications (Overlay)**:
  - Integration with official `cosmic::widget::toaster` floating overlay.
  - 100% elimination of top banner vertical layout shift (Cumulative Layout Shift = 0).
  - Interactive toast action buttons (e.g. `[ Ver en archivos ]` upon downloading wallpapers).
- **User-Accessible Wallpapers Directory**:
  - Online downloads now save directly to standard user pictures folder (`~/Pictures/Wallpapers/Aura` / `~/Imágenes/Wallpapers/Aura`).
  - Automatic migration of any legacy wallpapers from hidden `~/.local/share/aura/` or Flatpak data paths.
  - "Abrir carpeta en el Gestor de Archivos" header button in Library and quick folder shortcut on each wallpaper card.
- **Advanced Engine & Power Settings**:
  - Automatic playlist wallpaper rotation with configurable timer (minutes) and order (Random or Sequential).
  - Hardware-accelerated GPU decoding selector (`auto-safe`, `vaapi`, `nvdec`).
  - Laptop battery saver automatically pausing wallpapers when unplugged (via UPower D-Bus).
  - Real-time non-blocking Feral GameMode querying to suspend wallpaper rendering while gaming.
- **CLI & Auto-Update Subcommands**:
  - `aura check-update`: Queries GitHub Releases API to verify if a newer version is available.
  - `aura update`: One-command atomic binary update and desktop database refresh directly from GitHub Releases.
- **Enhanced Flatpak Manifest**:
  - Integrated PulseAudio/PipeWire audio socket (`--socket=pulseaudio`).
  - System bus permissions for UPower (`--system-talk-name=org.freedesktop.UPower`) and GameMode (`com.feralinteractive.GameMode`).
  - Direct COSMIC theme configuration and autostart filesystem access.

### Changed
- Refactored monolithic `src/app.rs` into modular UI architecture (`src/ui/library.rs`, `src/ui/monitors.rs`, `src/ui/settings.rs`, `src/ui/bar.rs`, `src/ui/explore.rs`, `src/ui/about.rs`).
- Replaced dangerous global `pkill -x mpvpaper` with direct POSIX signal management (`libc::kill` with `SIGSTOP`, `SIGCONT`, and `SIGTERM`).
- Differentiated online download deletion from user-imported video unlinking to guarantee zero accidental user data loss.

## [1.0.0] - 2026-09-05

### Added
- **Official Flathub & COSMIC Store Release**:
  - Official Flatpak packaging manifest using System76 `com.system76.Cosmic.BaseApp` runtime and Wayland layer-shell protocol.
  - AppStream metainfo specification (`io.github.antwny.aura.metainfo.xml`) with `com.system76.CosmicApplication` categorization.
  - Standardized showcase screenshots adhering to Flathub store guidelines (16:9 aspect, window decorations, no maximization).
  - Offline Cargo dependency manifest (`cargo-sources.json`) and architecture configuration (`flathub.json`) targeting `x86_64`.
  - First production GA release consolidating pure Rust live wallpaper management, online 4K catalogs, and COSMIC desktop auto-theming.

## [0.2.0] - 2026-09-04

### Added
- **Online Wallpaper Explorer**:
  - Integrated Microsoft Bing Daily UHD archive with infinite pagination.
  - Integrated Wallhaven 4K/UHD API with categories (All, Anime, Nature/General) and sorting (Top Rated, Hot, Random).
  - Multi-resolution filtering for Wallhaven (All, 4K UHD, 2K QHD, Ultrawide 21:9).
  - Asynchronous non-blocking download with local caching and morphing action buttons.
- **Unified Smart Library**:
  - Quick filter bar with real-time counters: `[ Todos ]`, `[ Animados ]`, `[ Estáticos ]`, `[ Descargados ]`.
  - In-app wallpaper deletion and unlinking (`user-trash-symbolic`) with auto-stop if currently playing.
  - Automatic self-healing scanner for downloaded wallpapers.
- **Static Wallpaper Support**:
  - Full playback and multi-monitor canvas preview for static images (`.jpg`, `.png`, `.webp`).
  - True 0.0% CPU usage optimization for static images using `--image-display-duration=inf` and `--pause=yes`.
- **System Integration & Engine**:
  - Native Wayland auto-pause (`-p` / `--auto-pause`) pausing mpvpaper when windows obscure the wallpaper.
  - CLI flags: `aura --version`, `aura -v`, `aura version`.
  - PayPal donation support in About page and README.
  - Standardized pure COSMIC symbolic vector icons across all UI views (zero emojis).

## [0.1.0] - 2026-09-04

### Added
- Initial release of Aura live wallpaper manager for Pop!_OS COSMIC Desktop.
- 100% native Rust engine using `libcosmic`, `wgpu`, and `mpvpaper`.
- Hardware-accelerated GPU decoding with auto-detection (`auto-safe`, `vaapi`, `nvdec`).
- Dynamic COSMIC auto-theming (palette extraction syncing with system accent).
- Multi-monitor interactive layout and scaling control (Fit, Fill, Stretch).
- Asynchronous thumbnail generation engine with SHA-256 caching.
- System tray integration via D-Bus StatusNotifierItem (ksni).
- Smart Pause mode detecting fullscreen games and heavy processes.
- Command-line interface (`aura next`, `aura prev`, `aura toggle-pause`, `aura stop`, `aura apply`, `aura status`).
- Bilingual localization (Spanish & English) with auto-detection.
