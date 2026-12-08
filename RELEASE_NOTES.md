# Aura v2.0.0

Aura ahora se distribuye de dos formas para Linux x86_64: el instalador de una línea, que instala el archivo Linux tradicional, y una AppImage AnyLinux portátil. Ambos formatos incluyen Aura, `aura-effects`, `aura-depth` y `mpvpaper`; la AppImage también incorpora FFmpeg, CAVA y las bibliotecas de usuario necesarias. Cada descarga incluye un archivo SHA-256.

## Novedades

- Integración de fondos estáticos y animados con GNOME Shell 51 y mejoras para KDE Plasma 6. En GNOME se corrigió la asignación de fondos a eDP/HDMI cuando el orden lógico difiere del orden físico; «Todas las pantallas» llena el área por defecto. La extensión informa cuándo hay que volver a iniciar sesión y su menú incluye acciones de Aura y la opción de salir.
- En Plasma se muestra el progreso de instalación del componente de vídeo y se reintenta la primera aplicación después de instalarlo.
- Nuevo diseño de navegación, vista previa de estilos del HUD, ajustes de efectos por pestañas y mejoras de respuesta de CAVA.
- Las imágenes importadas reciben su miniatura sin reiniciar Aura. Se mejoraron el reinicio y las actualizaciones desde la aplicación.
- La AppImage se construye para x86-64 básico: puede iniciar en equipos sin AVX. El efecto de profundidad sigue requiriendo una CPU compatible.

## Instalación

Instalador tradicional: `curl -fsSL https://raw.githubusercontent.com/antwny/aura/main/install.sh | bash`

AppImage: descarga `Aura-v2.0.0-x86_64.AppImage` y `Aura-v2.0.0-x86_64.AppImage.sha256`, verifica con `sha256sum -c Aura-v2.0.0-x86_64.AppImage.sha256`, concede permiso de ejecución y abre el archivo. El script `Aura-v2.0.0-x86_64-integrate.sh` permite integrarla opcionalmente en el menú y habilitar `aura-appimage` en la terminal.

GNOME requiere Shell 51 en Wayland y los componentes multimedia del sistema. Plasma requiere Plasma 6 en Wayland y Qt Multimedia del sistema. Los controladores gráficos, el compositor y los servicios de audio siguen siendo los del equipo.
