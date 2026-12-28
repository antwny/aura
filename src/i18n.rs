use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "es")]
    Es,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "fr")]
    Fr,
}

impl Default for Language {
    fn default() -> Self {
        detect_system_language()
    }
}

pub fn detect_system_language() -> Language {
    // Explicit override for scripts, tests and unusual sessions.
    if let Ok(value) = std::env::var("AURA_LANG") {
        if let Some(language) = parse_language(&value) {
            return language;
        }
    }

    // POSIX precedence for message translations. `LANGUAGE` is a
    // colon-separated priority list and is only honored for non-C locales.
    for key in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        let Ok(value) = std::env::var(key) else {
            continue;
        };
        let candidates: Vec<&str> = if key == "LANGUAGE" {
            value.split(':').collect()
        } else {
            vec![value.as_str()]
        };
        for candidate in candidates {
            if let Some(language) = parse_language(candidate) {
                return language;
            }
        }
    }

    Language::En
}

/// Parses `es_ES.UTF-8`, `en_US`, `fr` or a `LANGUAGE` entry. Returns `None`
/// for `C`, `POSIX` and unsupported locales so callers keep looking.
pub fn parse_language(value: &str) -> Option<Language> {
    let base = value
        .trim()
        .to_lowercase()
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('-', "_");
    if base.starts_with("es") {
        Some(Language::Es)
    } else if base.starts_with("fr") {
        Some(Language::Fr)
    } else if base.starts_with("en") {
        Some(Language::En)
    } else {
        None
    }
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        match code.to_lowercase().as_str() {
            "es" | "spanish" | "español" => Language::Es,
            "fr" | "french" | "français" | "francais" => Language::Fr,
            _ => Language::En,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Language::Es => "es",
            Language::En => "en",
            Language::Fr => "fr",
        }
    }

    // --- Navigation ---
    pub fn nav_library(&self) -> &'static str {
        match self {
            Language::Es => "Biblioteca",
            Language::En => "Library",
            Language::Fr => "Bibliothèque",
        }
    }

    pub fn nav_explore(&self) -> &'static str {
        match self {
            Language::Es => "Explorar",
            Language::En => "Explore",
            Language::Fr => "Explorer",
        }
    }

    pub fn nav_monitors(&self) -> &'static str {
        match self {
            Language::Es => "Pantallas",
            Language::En => "Displays",
            Language::Fr => "Écrans",
        }
    }

    pub fn nav_settings(&self) -> &'static str {
        match self {
            Language::Es => "Ajustes",
            Language::En => "Settings",
            Language::Fr => "Paramètres",
        }
    }

    pub fn nav_effects(&self) -> &'static str {
        match self {
            Language::Es => "Efectos",
            Language::En => "Effects",
            Language::Fr => "Effets",
        }
    }

    pub fn nav_lyrics(&self) -> &'static str {
        match self {
            Language::Es => "Letras",
            Language::En => "Lyrics",
            Language::Fr => "Paroles",
        }
    }

    pub fn nav_about(&self) -> &'static str {
        match self {
            Language::Es => "Acerca de",
            Language::En => "About",
            Language::Fr => "À propos",
        }
    }

    // --- Header ---
    pub fn header_wallpapers_count(&self, count: usize) -> String {
        match self {
            Language::Es => format!("({} fondos)", count),
            Language::En => format!("({} wallpapers)", count),
            Language::Fr => format!("({} fonds d’écran)", count),
        }
    }

    pub fn header_add_video(&self) -> &'static str {
        match self {
            Language::Es => "Añadir Video",
            Language::En => "Add Video",
            Language::Fr => "Ajouter une vidéo",
        }
    }

    pub fn header_add_folder(&self) -> &'static str {
        match self {
            Language::Es => "Añadir Carpeta",
            Language::En => "Add Folder",
            Language::Fr => "Ajouter un dossier",
        }
    }

    // --- Library View ---
    pub fn library_search_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "Buscar fondos por nombre...",
            Language::En => "Search wallpapers by name...",
            Language::Fr => "Rechercher des fonds d’écran par nom...",
        }
    }

    pub fn library_empty_title(&self) -> &'static str {
        match self {
            Language::Es => "Tu Biblioteca de Fondos está vacía",
            Language::En => "Your Wallpaper Library is empty",
            Language::Fr => "Votre bibliothèque de fonds d’écran est vide",
        }
    }

    pub fn library_empty_desc(&self) -> &'static str {
        match self {
            Language::Es => "Añade videos o carpetas para empezar a personalizar tu escritorio:",
            Language::En => "Add videos or folders to start customizing your desktop:",
            Language::Fr => {
                "Ajoutez des vidéos ou des dossiers pour commencer à personnaliser votre bureau :"
            }
        }
    }

    pub fn library_btn_add_video(&self) -> &'static str {
        self.header_add_video()
    }

    pub fn library_btn_add_folder(&self) -> &'static str {
        self.header_add_folder()
    }

    pub fn library_extracting_frame(&self) -> &'static str {
        match self {
            Language::Es => "Extrayendo fotograma...",
            Language::En => "Extracting frame...",
            Language::Fr => "Extraction d’une image...",
        }
    }

    pub fn library_active(&self) -> &'static str {
        match self {
            Language::Es => "En uso",
            Language::En => "Active",
            Language::Fr => "Actif",
        }
    }

    pub fn library_apply(&self) -> &'static str {
        match self {
            Language::Es => "Aplicar",
            Language::En => "Apply",
            Language::Fr => "Appliquer",
        }
    }

    pub fn library_filter_all(&self) -> &'static str {
        match self {
            Language::Es => "Todos",
            Language::En => "All",
            Language::Fr => "Tous",
        }
    }

    pub fn library_filter_live(&self) -> &'static str {
        match self {
            Language::Es => "Animados",
            Language::En => "Live",
            Language::Fr => "Animés",
        }
    }

    pub fn library_filter_static(&self) -> &'static str {
        match self {
            Language::Es => "Estáticos",
            Language::En => "Static",
            Language::Fr => "Statiques",
        }
    }

    pub fn library_filter_downloaded(&self) -> &'static str {
        match self {
            Language::Es => "Descargados",
            Language::En => "Downloaded",
            Language::Fr => "Téléchargés",
        }
    }

    pub fn library_filter_favorites(&self) -> &'static str {
        match self {
            Language::Es => "Favoritos",
            Language::En => "Favorites",
            Language::Fr => "Favoris",
        }
    }

    pub fn library_favorites_empty(&self) -> &'static str {
        match self {
            Language::Es => "No tienes fondos favoritos aún",
            Language::En => "No favorite wallpapers yet",
            Language::Fr => "Vous n’avez encore aucun fond d’écran favori",
        }
    }

    pub fn library_favorites_empty_desc(&self) -> &'static str {
        match self {
            Language::Es => "Haz clic en el corazón de cualquier fondo para guardarlo aquí",
            Language::En => "Click the heart icon on any wallpaper to add it here",
            Language::Fr => {
                "Cliquez sur l’icône en forme de cœur d’un fond d’écran pour l’ajouter ici"
            }
        }
    }

    pub fn library_fav_add(&self) -> &'static str {
        match self {
            Language::Es => "Añadir a favoritos",
            Language::En => "Add to favorites",
            Language::Fr => "Ajouter aux favoris",
        }
    }

    pub fn library_fav_remove(&self) -> &'static str {
        match self {
            Language::Es => "Quitar de favoritos",
            Language::En => "Remove from favorites",
            Language::Fr => "Retirer des favoris",
        }
    }

    pub fn library_sort_newest(&self) -> &'static str {
        match self {
            Language::Es => "Más recientes",
            Language::En => "Newest",
            Language::Fr => "Plus récents",
        }
    }

    pub fn library_sort_oldest(&self) -> &'static str {
        match self {
            Language::Es => "Más antiguos",
            Language::En => "Oldest",
            Language::Fr => "Plus anciens",
        }
    }

    pub fn library_filter_empty(&self) -> &'static str {
        match self {
            Language::Es => "No se encontraron fondos en esta categoría o búsqueda",
            Language::En => "No wallpapers found in this category or search",
            Language::Fr => {
                "Aucun fond d’écran trouvé dans cette catégorie ou pour cette recherche"
            }
        }
    }

    #[allow(dead_code)]
    pub fn library_btn_delete(&self) -> &'static str {
        match self {
            Language::Es => "Eliminar",
            Language::En => "Delete",
            Language::Fr => "Supprimer",
        }
    }

    pub fn library_deleted_toast(&self) -> &'static str {
        match self {
            Language::Es => "Fondo eliminado de la biblioteca",
            Language::En => "Wallpaper removed from library",
            Language::Fr => "Fond d’écran supprimé de la bibliothèque",
        }
    }

    // --- Monitors View ---
    pub fn monitors_title(&self) -> &'static str {
        match self {
            Language::Es => "Visualizador Interactivo de Pantallas",
            Language::En => "Interactive Display Visualizer",
            Language::Fr => "Visualiseur interactif des écrans",
        }
    }

    pub fn monitors_desc(&self) -> &'static str {
        match self {
            Language::Es => "Representación a escala de tus pantallas detectadas. Configura fondos y escalado independiente:",
            Language::En => "True-to-scale layout of detected displays. Configure wallpapers and scaling independently:",
            Language::Fr => "Disposition à l’échelle des écrans détectés. Configurez indépendamment les fonds d’écran et leur mise à l’échelle :",
        }
    }

    pub fn monitors_screen_name(&self, name: &str) -> String {
        match self {
            Language::Es => format!("Pantalla {}", name),
            Language::En => format!("Display {}", name),
            Language::Fr => format!("Écran {}", name),
        }
    }

    pub fn monitors_stop(&self) -> &'static str {
        match self {
            Language::Es => "Detener",
            Language::En => "Stop",
            Language::Fr => "Arrêter",
        }
    }

    // --- Bottom Bar ("Now Playing") ---
    pub fn bar_idle_title(&self) -> &'static str {
        match self {
            Language::Es => "Ningún fondo en reproducción",
            Language::En => "No wallpaper playing",
            Language::Fr => "Aucun fond d’écran en cours",
        }
    }

    pub fn bar_idle_desc(&self) -> &'static str {
        match self {
            Language::Es => "Escritorio COSMIC estándar",
            Language::En => "Standard COSMIC desktop",
            Language::Fr => "Bureau COSMIC standard",
        }
    }

    pub fn bar_active_title_default(&self) -> &'static str {
        match self {
            Language::Es => "Fondo Activo",
            Language::En => "Active Wallpaper",
            Language::Fr => "Fond d’écran actif",
        }
    }

    pub fn bar_all_monitors(&self) -> &'static str {
        match self {
            Language::Es => "Todos los monitores",
            Language::En => "All monitors",
            Language::Fr => "Tous les écrans",
        }
    }

    pub fn bar_all_short(&self) -> &'static str {
        match self {
            Language::Es => "Todos",
            Language::En => "All",
            Language::Fr => "Tous",
        }
    }

    pub fn bar_this_monitor(&self) -> &'static str {
        match self {
            Language::Es => "Solo este monitor",
            Language::En => "This monitor only",
            Language::Fr => "Cet écran uniquement",
        }
    }

    pub fn bar_details(&self) -> &'static str {
        match self {
            Language::Es => "Detalles y opciones",
            Language::En => "Details and options",
            Language::Fr => "Détails et options",
        }
    }

    pub fn bar_target_label(&self) -> &'static str {
        match self {
            Language::Es => "Destino",
            Language::En => "Target",
            Language::Fr => "Cible",
        }
    }

    pub fn bar_display_label(&self, outputs: &str) -> String {
        match self {
            Language::Es => format!("Pantalla: {}", outputs),
            Language::En => format!("Display: {}", outputs),
            Language::Fr => format!("Écran : {}", outputs),
        }
    }

    pub fn bar_resume(&self) -> &'static str {
        match self {
            Language::Es => "Reanudar",
            Language::En => "Resume",
            Language::Fr => "Reprendre",
        }
    }

    pub fn bar_pause(&self) -> &'static str {
        match self {
            Language::Es => "Pausar",
            Language::En => "Pause",
            Language::Fr => "Mettre en pause",
        }
    }

    pub fn bar_prev(&self) -> &'static str {
        match self {
            Language::Es => "Fondo anterior",
            Language::En => "Previous wallpaper",
            Language::Fr => "Fond d’écran précédent",
        }
    }

    pub fn bar_next(&self) -> &'static str {
        match self {
            Language::Es => "Siguiente fondo",
            Language::En => "Next wallpaper",
            Language::Fr => "Fond d’écran suivant",
        }
    }

    pub fn bar_muted(&self) -> &'static str {
        match self {
            Language::Es => "Silenciado",
            Language::En => "Muted",
            Language::Fr => "Muet",
        }
    }

    pub fn bar_audio_active(&self) -> &'static str {
        match self {
            Language::Es => "Sonido Activo",
            Language::En => "Audio On",
            Language::Fr => "Son activé",
        }
    }

    pub fn bar_stop(&self) -> &'static str {
        match self {
            Language::Es => "Detener",
            Language::En => "Stop",
            Language::Fr => "Arrêter",
        }
    }

    pub fn bar_gpu_accel(&self, hwdec: &str) -> String {
        match self {
            Language::Es => format!("Aceleración GPU: {}", hwdec),
            Language::En => format!("GPU Acceleration: {}", hwdec),
            Language::Fr => format!("Accélération GPU : {}", hwdec),
        }
    }

    pub fn bar_wayland_tag(&self) -> &'static str {
        "Wayland Layer-Shell"
    }

    // --- Settings View ---
    pub fn settings_title(&self) -> &'static str {
        match self {
            Language::Es => "Ajustes del Sistema",
            Language::En => "System Settings",
            Language::Fr => "Paramètres système",
        }
    }

    pub fn settings_lang_title(&self) -> &'static str {
        match self {
            Language::Es => "Idioma",
            Language::En => "Language",
            Language::Fr => "Langue",
        }
    }

    pub fn settings_lang_desc(&self) -> &'static str {
        match self {
            Language::Es => "Selecciona el idioma de la aplicación. El cambio se aplica inmediatamente sin reiniciar.",
            Language::En => "Select the application language. Changes take effect instantly without restarting.",
            Language::Fr => "Sélectionnez la langue de l’application. Le changement s’applique immédiatement, sans redémarrage.",
        }
    }

    pub fn settings_section_general(&self) -> &'static str {
        match self {
            Language::Es => "General y Sistema",
            Language::En => "General & System",
            Language::Fr => "Général et système",
        }
    }

    pub fn settings_section_engine(&self) -> &'static str {
        match self {
            Language::Es => "Entorno y Motor",
            Language::En => "Environment & Engine",
            Language::Fr => "Environnement et moteur",
        }
    }

    pub fn settings_tab_energy(&self) -> &'static str {
        match self {
            Language::Es => "Energía",
            Language::En => "Energy",
            Language::Fr => "Énergie",
        }
    }

    pub fn settings_section_performance(&self) -> &'static str {
        match self {
            Language::Es => "Rendimiento y Energía",
            Language::En => "Performance & Energy",
            Language::Fr => "Performances et énergie",
        }
    }

    pub fn settings_section_appearance(&self) -> &'static str {
        match self {
            Language::Es => "Apariencia y Colores",
            Language::En => "Appearance & Colors",
            Language::Fr => "Apparence et couleurs",
        }
    }

    pub fn settings_section_effects(&self) -> &'static str {
        match self {
            Language::Es => "Efectos",
            Language::En => "Effects",
            Language::Fr => "Effets",
        }
    }

    pub fn settings_effects_desc(&self) -> &'static str {
        match self {
            Language::Es => "Fondos con profundidad 3D que siguen el mouse, espectro de audio estilo CAVA y letras sincronizadas.",
            Language::En => "Mouse-following 3D depth wallpapers, a CAVA-style audio spectrum, and synced lyrics.",
            Language::Fr => "Fonds à profondeur 3D qui suivent la souris, spectre audio façon CAVA et paroles synchronisées.",
        }
    }

    pub fn settings_effects_parallax(&self) -> &'static str {
        match self {
            Language::Es => "Paralaje de profundidad",
            Language::En => "Depth parallax",
            Language::Fr => "Parallaxe de profondeur",
        }
    }

    pub fn settings_effects_parallax_desc(&self) -> &'static str {
        match self {
            Language::Es => "Da profundidad a imágenes estáticas que siguen el mouse suavemente, sin interceptar los clics del escritorio.",
            Language::En => "Add depth to still images that smoothly follow the mouse, without intercepting desktop clicks.",
            Language::Fr => "Donne de la profondeur aux images fixes qui suivent doucement la souris, sans intercepter les clics du bureau.",
        }
    }

    pub fn settings_effects_diagnostics(&self) -> &'static str {
        match self {
            Language::Es => "Diagnóstico",
            Language::En => "Diagnostics",
            Language::Fr => "Diagnostic",
        }
    }

    pub fn settings_effects_advanced(&self) -> &'static str {
        match self {
            Language::Es => "Opciones técnicas",
            Language::En => "Technical options",
            Language::Fr => "Options techniques",
        }
    }

    pub fn settings_effects_parallax_presets(&self) -> &'static str {
        match self {
            Language::Es => "Sensación de profundidad",
            Language::En => "Depth feel",
            Language::Fr => "Sensation de profondeur",
        }
    }

    pub fn settings_effects_parallax_preset(&self, index: u8) -> &'static str {
        match (self, index) {
            (Language::Es, 0) => "Suave",
            (Language::Es, 1) => "Equilibrado",
            (Language::Es, _) => "Intenso",
            (Language::En, 0) => "Subtle",
            (Language::En, 1) => "Balanced",
            (Language::En, _) => "Strong",
            (Language::Fr, 0) => "Doux",
            (Language::Fr, 1) => "Équilibré",
            (Language::Fr, _) => "Intense",
        }
    }

    pub fn settings_effects_parallax_auto_pause(&self) -> &'static str {
        match self {
            Language::Es => "Pausar cuando el fondo está cubierto",
            Language::En => "Pause when the wallpaper is covered",
            Language::Fr => "Mettre en pause lorsque le fond est couvert",
        }
    }

    pub fn settings_effects_parallax_auto_pause_desc(&self) -> &'static str {
        match self {
            Language::Es => "Conserva la última imagen con ventanas maximizadas, a pantalla completa o cobertura total, incluso si son translúcidas. Reanuda suavemente al volver a mostrar el fondo.",
            Language::En => "Keep the last image behind maximized or fullscreen windows, or full coverage, even with translucency. Resume smoothly when the wallpaper is visible again.",
            Language::Fr => "Conserve la dernière image derrière les fenêtres maximisées, en plein écran ou une couverture totale, même translucides. Reprend doucement lorsque le fond redevient visible.",
        }
    }

    pub fn settings_effects_parallax_pause_unavailable(&self) -> &'static str {
        match self {
            Language::Es => "La detección de ventanas funciona en COSMIC y Niri; no está disponible en esta sesión. El seguimiento del cursor tiene compatibilidad independiente.",
            Language::En => "Window detection works on COSMIC and Niri; it is unavailable in this session. Cursor tracking has separate compatibility requirements.",
            Language::Fr => "La détection des fenêtres fonctionne sur COSMIC et Niri ; elle est indisponible dans cette session. Le suivi du curseur a une compatibilité distincte.",
        }
    }

    pub fn settings_effects_parallax_resources(&self) -> &'static str {
        match self {
            Language::Es => "La pausa evita redibujar el paralaje por movimientos del mouse. Conserva la memoria y el seguimiento del cursor; el espectro de audio sigue funcionando por separado.",
            Language::En => "Pausing avoids parallax redraws caused by mouse movement. Memory and cursor tracking remain allocated; the audio spectrum continues independently.",
            Language::Fr => "La pause évite de redessiner la parallaxe lors des mouvements de souris. La mémoire et le suivi du curseur sont conservés ; le spectre audio continue indépendamment.",
        }
    }

    pub fn settings_effects_parallax_status(&self, status: crate::app::EffectsParallaxStatus) -> &'static str {
        use crate::app::EffectsParallaxStatus;
        match status {
            EffectsParallaxStatus::Disabled => match self {
                Language::Es => "Desactivado",
                Language::En => "Disabled",
                Language::Fr => "Désactivé",
            },
            EffectsParallaxStatus::Unsupported => match self {
                Language::Es => "Requiere un compositor compatible y una CPU con AVX",
                Language::En => "Requires a supported compositor and an AVX-capable CPU",
                Language::Fr => "Nécessite un compositeur compatible et un processeur AVX",
            },
            EffectsParallaxStatus::NoImage => match self {
                Language::Es => "Requiere un fondo estático",
                Language::En => "Requires a still wallpaper",
                Language::Fr => "Nécessite un fond fixe",
            },
            EffectsParallaxStatus::ModelMissing => match self {
                Language::Es => "Descarga el modelo para preparar la profundidad",
                Language::En => "Download the model to prepare depth",
                Language::Fr => "Téléchargez le modèle pour préparer la profondeur",
            },
            EffectsParallaxStatus::Generating => match self {
                Language::Es => "Preparando profundidad…",
                Language::En => "Preparing depth…",
                Language::Fr => "Préparation de la profondeur…",
            },
            EffectsParallaxStatus::Ready => match self {
                Language::Es => "Listo",
                Language::En => "Ready",
                Language::Fr => "Prêt",
            },
            EffectsParallaxStatus::Paused => match self {
                Language::Es => "Pausado automáticamente · imagen congelada",
                Language::En => "Automatically paused · frozen image",
                Language::Fr => "En pause automatique · image figée",
            },
            EffectsParallaxStatus::Failed => match self {
                Language::Es => "No disponible · revisa el diagnóstico",
                Language::En => "Unavailable · check diagnostics",
                Language::Fr => "Indisponible · consultez le diagnostic",
            },
        }
    }

    pub fn settings_effects_model_details(&self) -> &'static str {
        match self {
            Language::Es => "Detalles del modelo",
            Language::En => "Model details",
            Language::Fr => "Détails du modèle",
        }
    }

    pub fn settings_effects_spectrum_appearance(&self) -> &'static str {
        match self {
            Language::Es => "Aspecto",
            Language::En => "Appearance",
            Language::Fr => "Apparence",
        }
    }

    pub fn settings_effects_spectrum_geometry(&self) -> &'static str {
        match self {
            Language::Es => "Tamaño y posición",
            Language::En => "Size and position",
            Language::Fr => "Taille et position",
        }
    }

    pub fn settings_effects_strength(&self) -> &'static str {
        match self {
            Language::Es => "Intensidad del paralaje",
            Language::En => "Parallax strength",
            Language::Fr => "Intensité de la parallaxe",
        }
    }

    pub fn settings_effects_depth_status_label(&self) -> &'static str {
        match self {
            Language::Es => "Mapa de profundidad",
            Language::En => "Depth map",
            Language::Fr => "Carte de profondeur",
        }
    }

    pub fn settings_effects_depth_status(
        &self,
        status: crate::app::EffectsDepthStatus,
    ) -> &'static str {
        match (self, status) {
            (_, crate::app::EffectsDepthStatus::Idle) => match self {
                Language::Es => "sin imagen estática activa",
                Language::En => "no active still image",
                Language::Fr => "aucune image fixe active",
            },
            (_, crate::app::EffectsDepthStatus::ModelMissing) => match self {
                Language::Es => "falta el modelo",
                Language::En => "model missing",
                Language::Fr => "modèle manquant",
            },
            (_, crate::app::EffectsDepthStatus::Generating) => match self {
                Language::Es => "generando…",
                Language::En => "generating…",
                Language::Fr => "génération…",
            },
            (_, crate::app::EffectsDepthStatus::Ready) => match self {
                Language::Es => "listo",
                Language::En => "ready",
                Language::Fr => "prête",
            },
            (_, crate::app::EffectsDepthStatus::Failed) => match self {
                Language::Es => "no disponible",
                Language::En => "unavailable",
                Language::Fr => "indisponible",
            },
        }
    }

    pub fn settings_effects_spectrum(&self) -> &'static str {
        match self {
            Language::Es => "Visualizador de audio",
            Language::En => "Audio visualizer",
            Language::Fr => "Visualiseur audio",
        }
    }

    pub fn settings_effects_spectrum_desc(&self) -> &'static str {
        match self {
            Language::Es => "Barras reactivas al audio del sistema. Requiere CAVA instalado.",
            Language::En => "Bars react to system audio. Requires CAVA to be installed.",
            Language::Fr => "Les barres réagissent au son du système. CAVA doit être installé.",
        }
    }

    pub fn settings_effects_bars(&self) -> &'static str {
        match self {
            Language::Es => "Barras",
            Language::En => "Bars",
            Language::Fr => "Barres",
        }
    }

    pub fn settings_effects_height(&self) -> &'static str {
        match self {
            Language::Es => "Altura",
            Language::En => "Height",
            Language::Fr => "Hauteur",
        }
    }

    pub fn settings_effects_opacity(&self) -> &'static str {
        match self {
            Language::Es => "Opacidad",
            Language::En => "Opacity",
            Language::Fr => "Opacité",
        }
    }

    pub fn settings_effects_color_mode(&self) -> &'static str {
        match self {
            Language::Es => "Color de las barras",
            Language::En => "Bar colors",
            Language::Fr => "Couleur des barres",
        }
    }

    pub fn settings_effects_color_auto(&self) -> &'static str {
        match self {
            Language::Es => "Automático",
            Language::En => "Automatic",
            Language::Fr => "Automatique",
        }
    }

    pub fn settings_effects_color_manual(&self) -> &'static str {
        match self {
            Language::Es => "Manual",
            Language::En => "Manual",
            Language::Fr => "Manuel",
        }
    }

    pub fn settings_effects_color_auto_desc(&self) -> &'static str {
        match self {
            Language::Es => "Toma el tono de la zona inferior del fondo activo y lo ajusta para que las barras mantengan buen contraste. Si el fondo es claro usa barras oscuras y viceversa.",
            Language::En => "Samples the lower area of the active wallpaper and adjusts it so the bars keep good contrast. Light wallpapers get darker bars and vice versa.",
            Language::Fr => "Échantillonne le bas du fond actif et l'ajuste pour que les barres gardent un bon contraste. Les fonds clairs reçoivent des barres sombres et inversement.",
        }
    }

    pub fn settings_effects_color_manual_desc(&self) -> &'static str {
        match self {
            Language::Es => "Elige los dos extremos del degradado. El halo de contraste se calcula automáticamente a partir de su luminosidad.",
            Language::En => "Pick both ends of the gradient. The contrast halo is derived automatically from their brightness.",
            Language::Fr => "Choisissez les deux extrémités du dégradé. Le halo de contraste est calculé automatiquement selon leur luminosité.",
        }
    }

    pub fn settings_effects_color1(&self) -> &'static str {
        match self {
            Language::Es => "Color inicial (base)",
            Language::En => "Start color (base)",
            Language::Fr => "Couleur de départ (base)",
        }
    }

    pub fn settings_effects_color2(&self) -> &'static str {
        match self {
            Language::Es => "Color final (punta)",
            Language::En => "End color (tip)",
            Language::Fr => "Couleur de fin (pointe)",
        }
    }

    pub fn settings_effects_position(&self) -> &'static str {
        match self {
            Language::Es => "Posición",
            Language::En => "Position",
            Language::Fr => "Position",
        }
    }

    pub fn settings_effects_style(&self) -> &'static str {
        match self {
            Language::Es => "Estilo",
            Language::En => "Style",
            Language::Fr => "Style",
        }
    }

    pub fn settings_effects_style_bars(&self) -> &'static str {
        match self {
            Language::Es => "Barras",
            Language::En => "Bars",
            Language::Fr => "Barres",
        }
    }

    pub fn settings_effects_style_wave(&self) -> &'static str {
        match self {
            Language::Es => "Onda",
            Language::En => "Wave",
            Language::Fr => "Onde",
        }
    }

    pub fn settings_effects_style_dots(&self) -> &'static str {
        match self {
            Language::Es => "Puntos",
            Language::En => "Dots",
            Language::Fr => "Points",
        }
    }

    pub fn settings_effects_style_mirror(&self) -> &'static str {
        match self {
            Language::Es => "Espejo",
            Language::En => "Mirror",
            Language::Fr => "Miroir",
        }
    }

    pub fn settings_effects_bands(&self) -> &'static str {
        match self {
            Language::Es => "Bandas",
            Language::En => "Bands",
            Language::Fr => "Bandes",
        }
    }

    pub fn settings_effects_cava_ready(&self) -> &'static str {
        match self {
            Language::Es => "CAVA detectado: las barras reaccionan al audio del sistema.",
            Language::En => "CAVA detected: the bars react to system audio.",
            Language::Fr => "CAVA détecté : les barres réagissent au son du système.",
        }
    }

    pub fn settings_effects_cava_missing(&self) -> &'static str {
        match self {
            Language::Es => "CAVA no está instalado: solo verás la animación de reposo. Instálalo con el gestor de paquetes de tu distribución para que reaccione al audio.",
            Language::En => "CAVA is not installed: only the idle animation will play. Install it with your distribution's package manager to react to audio.",
            Language::Fr => "CAVA n'est pas installé : seule l'animation de repos sera visible. Installez-le via le gestionnaire de paquets de votre distribution pour réagir au son.",
        }
    }

    pub fn settings_effects_enable_cava_required(&self) -> &'static str {
        match self {
            Language::Es => "Instala CAVA para activar el visualizador de audio.",
            Language::En => "Install CAVA to enable the audio visualizer.",
            Language::Fr => "Installez CAVA pour activer le visualiseur audio.",
        }
    }

    pub fn settings_effects_position_bottom(&self) -> &'static str {
        match self {
            Language::Es => "Abajo",
            Language::En => "Bottom",
            Language::Fr => "Bas",
        }
    }

    pub fn settings_effects_position_top(&self) -> &'static str {
        match self {
            Language::Es => "Arriba",
            Language::En => "Top",
            Language::Fr => "Haut",
        }
    }

    pub fn settings_effects_bar_width(&self) -> &'static str {
        match self {
            Language::Es => "Grosor de las barras",
            Language::En => "Bar width",
            Language::Fr => "Largeur des barres",
        }
    }

    pub fn settings_effects_glow(&self) -> &'static str {
        match self {
            Language::Es => "Halo de contraste",
            Language::En => "Contrast halo",
            Language::Fr => "Halo de contraste",
        }
    }

    pub fn settings_effects_glow_desc(&self) -> &'static str {
        match self {
            Language::Es => "Añade un contorno suave que separa las barras del fondo, útil con fondos claros o muy detallados.",
            Language::En => "Adds a soft outline that separates the bars from the wallpaper. Useful on bright or busy backgrounds.",
            Language::Fr => "Ajoute un contour doux qui sépare les barres du fond. Utile sur les fonds clairs ou chargés.",
        }
    }

    pub fn settings_effects_height_compact(&self) -> &'static str {
        match self {
            Language::Es => "Compacta",
            Language::En => "Compact",
            Language::Fr => "Compacte",
        }
    }

    pub fn settings_effects_height_normal(&self) -> &'static str {
        match self {
            Language::Es => "Normal",
            Language::En => "Normal",
            Language::Fr => "Normale",
        }
    }

    pub fn settings_effects_height_large(&self) -> &'static str {
        match self {
            Language::Es => "Grande",
            Language::En => "Large",
            Language::Fr => "Grande",
        }
    }

    pub fn settings_effects_height_huge(&self) -> &'static str {
        match self {
            Language::Es => "Enorme",
            Language::En => "Huge",
            Language::Fr => "Énorme",
        }
    }

    pub fn settings_effects_height_hint(&self) -> &'static str {
        match self {
            Language::Es => "El porcentaje se mide sobre la altura de cada pantalla, así que se adapta a cualquier resolución.",
            Language::En => "The percentage is relative to each display's height, so it adapts to any resolution.",
            Language::Fr => "Le pourcentage est relatif à la hauteur de chaque écran, il s'adapte donc à toute résolution.",
        }
    }

    pub fn settings_effects_renderer_status(&self) -> &'static str {
        match self {
            Language::Es => "Renderizador de efectos",
            Language::En => "Effects renderer",
            Language::Fr => "Moteur d'effets",
        }
    }

    pub fn settings_effects_renderer_running(&self) -> &'static str {
        match self {
            Language::Es => "activo",
            Language::En => "running",
            Language::Fr => "actif",
        }
    }

    pub fn settings_effects_unsupported(&self) -> &'static str {
        match self {
            Language::Es => "Este escritorio no expone layer-shell en Wayland. Los efectos solo pueden dibujarse en compositores compatibles (COSMIC, KDE Plasma, niri, Sway, Hyprland, etc.). Puedes probarlos de todos modos con AURA_EFFECTS_FORCE=1.",
            Language::En => "This desktop does not expose layer-shell over Wayland. Effects can only be drawn on compatible compositors (COSMIC, KDE Plasma, niri, Sway, Hyprland, etc.). You can still experiment with AURA_EFFECTS_FORCE=1.",
            Language::Fr => "Ce bureau n'expose pas layer-shell sous Wayland. Les effets ne peuvent être dessinés que sur des compositeurs compatibles (COSMIC, KDE Plasma, niri, Sway, Hyprland, etc.). Vous pouvez tout de même essayer avec AURA_EFFECTS_FORCE=1.",
        }
    }

    pub fn settings_effects_renderer_disabled(&self) -> &'static str {
        match self {
            Language::Es => "detenido",
            Language::En => "stopped",
            Language::Fr => "arrêté",
        }
    }

    pub fn settings_effects_renderer_failed(&self) -> &'static str {
        match self {
            Language::Es => "error",
            Language::En => "error",
            Language::Fr => "erreur",
        }
    }

    pub fn settings_effects_restart(&self) -> &'static str {
        match self {
            Language::Es => "Reiniciar efectos",
            Language::En => "Restart effects",
            Language::Fr => "Redémarrer les effets",
        }
    }

    pub fn settings_effects_open_log(&self) -> &'static str {
        match self {
            Language::Es => "Abrir registro",
            Language::En => "Open log",
            Language::Fr => "Ouvrir le journal",
        }
    }

    pub fn settings_effects_model_title(&self) -> &'static str {
        match self {
            Language::Es => "Modelo de profundidad (IA)",
            Language::En => "Depth model (AI)",
            Language::Fr => "Modèle de profondeur (IA)",
        }
    }

    pub fn settings_effects_model_desc(&self) -> &'static str {
        match self {
            Language::Es => "Descarga única de 27 MB necesaria para el paralaje. Se guarda en la caché de Aura.",
            Language::En => "One-time 27 MB download required for parallax. Stored in Aura's cache.",
            Language::Fr => "Téléchargement unique de 27 Mo requis pour la parallaxe. Stocké dans le cache d'Aura.",
        }
    }

    pub fn settings_effects_model_absent(&self) -> &'static str {
        match self {
            Language::Es => "No descargado",
            Language::En => "Not downloaded",
            Language::Fr => "Non téléchargé",
        }
    }

    pub fn settings_effects_model_downloading(&self) -> &'static str {
        match self {
            Language::Es => "Descargando",
            Language::En => "Downloading",
            Language::Fr => "Téléchargement",
        }
    }

    pub fn settings_effects_model_ready(&self) -> &'static str {
        match self {
            Language::Es => "Listo",
            Language::En => "Ready",
            Language::Fr => "Prêt",
        }
    }

    pub fn settings_effects_model_failed(&self) -> &'static str {
        match self {
            Language::Es => "Error",
            Language::En => "Error",
            Language::Fr => "Erreur",
        }
    }

    pub fn settings_effects_model_download(&self) -> &'static str {
        match self {
            Language::Es => "Descargar modelo (27 MB)",
            Language::En => "Download model (27 MB)",
            Language::Fr => "Télécharger le modèle (27 Mo)",
        }
    }

    pub fn settings_effects_enable_model_required(&self) -> &'static str {
        match self {
            Language::Es => "Descarga primero el modelo de profundidad para activar este efecto.",
            Language::En => "Download the depth model first to enable this effect.",
            Language::Fr => "Téléchargez d’abord le modèle de profondeur pour activer cet effet.",
        }
    }

    pub fn settings_effects_download_action(&self) -> &'static str {
        match self {
            Language::Es => "Descargar",
            Language::En => "Download",
            Language::Fr => "Télécharger",
        }
    }

    pub fn settings_effects_enable_model_downloading(&self) -> &'static str {
        match self {
            Language::Es => "El modelo se está descargando. El efecto quedará disponible al terminar.",
            Language::En => "The model is downloading. The effect will be available when it finishes.",
            Language::Fr => "Le modèle est en cours de téléchargement. L’effet sera disponible à la fin.",
        }
    }

    pub fn settings_effects_enable_unsupported(&self) -> &'static str {
        match self {
            Language::Es => "Este efecto requiere una CPU compatible con AVX y un compositor Wayland compatible.",
            Language::En => "This effect requires an AVX-capable CPU and a supported Wayland compositor.",
            Language::Fr => "Cet effet nécessite un processeur compatible AVX et un compositeur Wayland pris en charge.",
        }
    }

    pub fn settings_effects_enable_image_required(&self) -> &'static str {
        match self {
            Language::Es => "Aplica primero un fondo estático para activar la profundidad.",
            Language::En => "Apply a still wallpaper first to enable depth.",
            Language::Fr => "Appliquez d’abord un fond fixe pour activer la profondeur.",
        }
    }

    pub fn settings_effects_model_cancel(&self) -> &'static str {
        match self {
            Language::Es => "Cancelar",
            Language::En => "Cancel",
            Language::Fr => "Annuler",
        }
    }

    pub fn settings_effects_model_delete(&self) -> &'static str {
        match self {
            Language::Es => "Eliminar modelo",
            Language::En => "Delete model",
            Language::Fr => "Supprimer le modèle",
        }
    }

    pub fn settings_effects_model_retry(&self) -> &'static str {
        match self {
            Language::Es => "Reintentar",
            Language::En => "Retry",
            Language::Fr => "Réessayer",
        }
    }

    pub fn settings_effects_model_path(&self) -> &'static str {
        match self {
            Language::Es => "Ruta",
            Language::En => "Path",
            Language::Fr => "Chemin",
        }
    }

    pub fn settings_effects_spectrum_cava_hint(&self) -> &'static str {
        match self {
            Language::Es => "Sin audio se muestra una onda suave de espera. Si no ves barras con sonido, revisa el registro de efectos.",
            Language::En => "A soft idle wave is shown without audio. If bars stay hidden with sound, check the effects log.",
            Language::Fr => "Une onde douce s'affiche sans audio. Si les barres restent invisibles avec du son, consultez le journal.",
        }
    }

    pub fn settings_effects_lyrics(&self) -> &'static str {
        match self {
            Language::Es => "Letras sincronizadas",
            Language::En => "Synced lyrics",
            Language::Fr => "Paroles synchronisées",
        }
    }

    pub fn settings_effects_lyrics_desc(&self) -> &'static str {
        match self {
            Language::Es => "Muestra la letra sincronizada de la canción que suena sobre el fondo animado, usando el reproductor MPRIS activo (Spotify, VLC, etc.) y las letras de LRCLIB.",
            Language::En => "Shows the synced lyrics of the currently playing song over the live wallpaper, using the active MPRIS player (Spotify, VLC, etc.) and lyrics from LRCLIB.",
            Language::Fr => "Affiche les paroles synchronisées de la chanson en cours sur le fond d’écran animé, à partir du lecteur MPRIS actif (Spotify, VLC, etc.) et des paroles de LRCLIB.",
        }
    }

    pub fn settings_effects_lyrics_hint(&self) -> &'static str {
        match self {
            Language::Es => "Activa esta opción para mostrar la letra sobre el fondo.",
            Language::En => "Enable this option to show lyrics over the wallpaper.",
            Language::Fr => "Activez cette option pour afficher les paroles sur le fond d’écran.",
        }
    }

    pub fn settings_effects_lyrics_gnome_ready(&self) -> &'static str {
        match self {
            Language::Es => "Las letras se dibujan sobre el fondo en todas las pantallas mediante el componente de Aura para GNOME.",
            Language::En => "Lyrics are drawn over the wallpaper on every display through Aura’s GNOME component.",
            Language::Fr => "Les paroles sont dessinées sur tous les écrans, par-dessus le fond d’écran, via le composant GNOME d’Aura.",
        }
    }

    pub fn settings_effects_lyrics_gnome_restart(&self) -> &'static str {
        match self {
            Language::Es => "El componente GNOME debe actualizarse: cierra sesión y vuelve a entrar o vuelve a aplicar el fondo.",
            Language::En => "The GNOME component needs an update: log out and back in, or re-apply the wallpaper.",
            Language::Fr => "Le composant GNOME doit être mis à jour : déconnectez-vous puis reconnectez-vous, ou appliquez à nouveau le fond d’écran.",
        }
    }

    pub fn settings_effects_lyrics_layer_ready(&self) -> &'static str {
        match self {
            Language::Es => "Las letras se dibujan sobre el fondo en cada pantalla mediante una superficie layer-shell del compositor.",
            Language::En => "Lyrics are drawn over the wallpaper on every display through a compositor layer-shell surface.",
            Language::Fr => "Les paroles sont dessinées sur le fond d’écran de chaque écran via une surface layer-shell du compositeur.",
        }
    }

    pub fn settings_effects_lyrics_unavailable_saved(&self) -> &'static str {
        match self {
            Language::Es => "La opción está guardada como activada, pero el backend aún no está disponible; las letras aparecerán cuando lo esté.",
            Language::En => "The option is saved as enabled, but the backend is not available yet; lyrics will appear once it is.",
            Language::Fr => "L’option est enregistrée comme activée, mais le backend n’est pas encore disponible ; les paroles apparaîtront dès qu’il le sera.",
        }
    }

    pub fn settings_effects_lyrics_unsupported(&self) -> &'static str {
        match self {
            Language::Es => "Las letras sincronizadas necesitan el componente de Aura en GNOME o un compositor Wayland con layer-shell (zwlr_layer_shell_v1).",
            Language::En => "Synced lyrics require Aura’s component on GNOME or a Wayland compositor with layer-shell (zwlr_layer_shell_v1).",
            Language::Fr => "Les paroles synchronisées nécessitent le composant d’Aura sous GNOME ou un compositeur Wayland avec layer-shell (zwlr_layer_shell_v1).",
        }
    }

    pub fn settings_effects_lyrics_auto_pause(&self) -> &'static str {
        match self {
            Language::Es => "Pausar cuando el escritorio está cubierto",
            Language::En => "Pause when desktop is covered",
            Language::Fr => "Mettre en pause lorsque le bureau est couvert",
        }
    }

    pub fn settings_effects_lyrics_auto_pause_desc(&self) -> &'static str {
        match self {
            Language::Es => "Oculta las letras y detiene la consulta y la sincronización cuando una ventana cubre el escritorio. Se reanudan al volver a mostrarlo. Si el compositor no ofrece cobertura por pantalla, solo se pausan con bloqueo de sesión, juego, batería o vista general.",
            Language::En => "Hides the lyrics and stops polling and synchronization when a window covers the desktop. They resume when it is visible again. If the compositor does not expose per-display coverage, they only pause on session lock, games, battery or overview.",
            Language::Fr => "Masque les paroles et arrête l’interrogation et la synchronisation lorsqu’une fenêtre couvre le bureau. Elles reprennent dès qu’il redevient visible. Si le compositeur n’expose pas la couverture par écran, elles ne se mettent en pause que pour verrouillage, jeu, batterie ou vue d’ensemble.",
        }
    }

    pub fn settings_effects_lyrics_parallax_notice(&self) -> &'static str {
        match self {
            Language::Es => "Con Paralaje de profundidad activo, las letras no se dibujan en fondos estáticos; los vídeos sí las muestran.",
            Language::En => "With Depth Parallax on, lyrics are not drawn on static wallpapers; videos still show them.",
            Language::Fr => "Avec la parallaxe de profondeur active, les paroles ne sont pas affichées sur les fonds statiques ; les vidéos les affichent toujours.",
        }
    }

    pub fn settings_effects_lyrics_disable_parallax(&self) -> &'static str {
        match self {
            Language::Es => "Desactivar paralaje de profundidad",
            Language::En => "Disable Depth Parallax",
            Language::Fr => "Désactiver la parallaxe de profondeur",
        }
    }

    pub fn settings_effects_lyrics_switch_notice(&self) -> &'static str {
        match self {
            Language::Es => "Para mostrar letras sobre fondos estáticos, se desactivará el paralaje de profundidad.",
            Language::En => "To show lyrics over static wallpapers, Depth Parallax will be turned off.",
            Language::Fr => "Pour afficher les paroles sur les fonds statiques, la parallaxe de profondeur sera désactivée.",
        }
    }

    pub fn settings_effects_lyrics_switch_action(&self) -> &'static str {
        match self {
            Language::Es => "Activar letras",
            Language::En => "Enable lyrics",
            Language::Fr => "Activer les paroles",
        }
    }

    pub fn settings_effects_parallax_switch_notice(&self) -> &'static str {
        match self {
            Language::Es => "Para activar el paralaje de profundidad, se desactivarán las letras sincronizadas.",
            Language::En => "To turn on Depth Parallax, synced lyrics will be turned off.",
            Language::Fr => "Pour activer la parallaxe de profondeur, les paroles synchronisées seront désactivées.",
        }
    }

    pub fn settings_effects_parallax_switch_action(&self) -> &'static str {
        match self {
            Language::Es => "Activar paralaje",
            Language::En => "Enable Parallax",
            Language::Fr => "Activer la parallaxe",
        }
    }

    pub fn settings_effects_lyrics_preview_hint(&self) -> &'static str {
        match self {
            Language::Es => "Arrastra las letras en cualquier punto de la vista previa para moverlas; los deslizadores ajustan el tamaño y el ancho.",
            Language::En => "Drag the lyrics anywhere in the preview to move them; the sliders adjust size and width.",
            Language::Fr => "Faites glisser les paroles n’importe où dans l’aperçu pour les déplacer ; les curseurs règlent la taille et la largeur.",
        }
    }

    pub fn settings_effects_lyrics_reset(&self) -> &'static str {
        match self {
            Language::Es => "Restablecer",
            Language::En => "Reset",
            Language::Fr => "Réinitialiser",
        }
    }

    pub fn settings_effects_lyrics_preset(&self, index: u8) -> &'static str {
        match (self, index) {
            (Language::Es, 0) => "Arriba izq.",
            (Language::Es, 1) => "Arriba centro",
            (Language::Es, 2) => "Arriba der.",
            (Language::Es, 3) => "Centro izq.",
            (Language::Es, 4) => "Centro",
            (Language::Es, 5) => "Centro der.",
            (Language::Es, 6) => "Abajo izq.",
            (Language::Es, 7) => "Abajo centro",
            (Language::Es, _) => "Abajo der.",
            (Language::En, 0) => "Top left",
            (Language::En, 1) => "Top center",
            (Language::En, 2) => "Top right",
            (Language::En, 3) => "Middle left",
            (Language::En, 4) => "Center",
            (Language::En, 5) => "Middle right",
            (Language::En, 6) => "Bottom left",
            (Language::En, 7) => "Bottom center",
            (Language::En, _) => "Bottom right",
            (Language::Fr, 0) => "Haut gauche",
            (Language::Fr, 1) => "Haut centre",
            (Language::Fr, 2) => "Haut droite",
            (Language::Fr, 3) => "Milieu gauche",
            (Language::Fr, 4) => "Centre",
            (Language::Fr, 5) => "Milieu droite",
            (Language::Fr, 6) => "Bas gauche",
            (Language::Fr, 7) => "Bas centre",
            (Language::Fr, _) => "Bas droite",
        }
    }

    pub fn settings_effects_lyrics_size(&self) -> &'static str {
        match self {
            Language::Es => "Tamaño del texto",
            Language::En => "Text size",
            Language::Fr => "Taille du texte",
        }
    }

    pub fn settings_effects_lyrics_width(&self) -> &'static str {
        match self {
            Language::Es => "Ancho máximo",
            Language::En => "Maximum width",
            Language::Fr => "Largeur maximale",
        }
    }

    pub fn settings_effects_lyrics_position(&self) -> &'static str {
        match self {
            Language::Es => "Posición",
            Language::En => "Position",
            Language::Fr => "Position",
        }
    }

    pub fn settings_effects_lyrics_offset(&self) -> &'static str {
        match self {
            Language::Es => "Desfase de sincronización",
            Language::En => "Sync offset",
            Language::Fr => "Décalage de synchronisation",
        }
    }

    pub fn settings_engine_desktop_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Entorno detectado:",
            Language::En => "Detected environment:",
            Language::Fr => "Environnement détecté :",
        }
    }

    pub fn settings_engine_backend_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Motor activo:",
            Language::En => "Active engine:",
            Language::Fr => "Moteur actif :",
        }
    }

    pub fn settings_backend_choice_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Preferencia de motor:",
            Language::En => "Backend preference:",
            Language::Fr => "Moteur préféré :",
        }
    }

    pub fn settings_backend_auto(&self) -> &'static str {
        match self {
            Language::Es => "Automático",
            Language::En => "Auto",
            Language::Fr => "Automatique",
        }
    }

    pub fn settings_backend_static(&self) -> &'static str {
        match self {
            Language::Es => "Estático",
            Language::En => "Static",
            Language::Fr => "Statique",
        }
    }

    pub fn settings_kde_plugin_ok(&self) -> &'static str {
        match self {
            Language::Es => "Motor de vídeo Aura listo: reproducción integrada en Plasma con Qt Multimedia.",
            Language::En => "Aura video engine ready: playback inside Plasma using Qt Multimedia.",
            Language::Fr => "Moteur vidéo Aura prêt : lecture dans Plasma avec Qt Multimedia.",
        }
    }

    pub fn settings_kde_dbus_missing(&self) -> &'static str {
        match self {
            Language::Es => "KDE Plasma detectado, pero faltan las herramientas D-Bus de Qt (qdbus6 o qdbus). Instala qt6-tools o qdbus para cambiar fondos.",
            Language::En => "KDE Plasma detected, but Qt D-Bus tools (qdbus6 or qdbus) are missing. Install qt6-tools or qdbus to change wallpapers.",
            Language::Fr => "KDE Plasma détecté, mais les outils D-Bus Qt (qdbus6 ou qdbus) sont absents. Installez qt6-tools ou qdbus pour changer de fond.",
        }
    }

    pub fn settings_kde_plugin_missing(&self) -> &'static str {
        match self {
            Language::Es => "El componente Plasma de Aura se instala automáticamente al aplicar un vídeo. También puedes instalarlo ahora.",
            Language::En => "Aura's Plasma component installs automatically when you apply a video. You can install it now too.",
            Language::Fr => "Le composant Plasma d’Aura s’installe automatiquement à la lecture d’une vidéo. Vous pouvez aussi l’installer maintenant.",
        }
    }

    pub fn settings_kde_plugin_install_btn(&self) -> &'static str {
        match self {
            Language::Es => "Instalar componente Aura",
            Language::En => "Install Aura component",
            Language::Fr => "Installer le composant Aura",
        }
    }

    pub fn settings_kde_plugin_installing(&self) -> &'static str {
        match self {
            Language::Es => "Instalando…",
            Language::En => "Installing…",
            Language::Fr => "Installation…",
        }
    }

    pub fn kde_plugin_installing_toast(&self) -> &'static str {
        match self {
            Language::Es => "Instalando el componente de fondos animados de Plasma. El vídeo se aplicará al terminar.",
            Language::En => "Installing Aura's Plasma video wallpaper component. The video will apply when ready.",
            Language::Fr => "Installation du composant vidéo Plasma d’Aura. La vidéo sera appliquée ensuite.",
        }
    }

    pub fn settings_engine_gnome_status_ok(&self) -> &'static str {
        match self {
            Language::Es => "Componente GNOME de Aura instalado para fondos animados.",
            Language::En => "Aura GNOME component installed for animated wallpapers.",
            Language::Fr => {
                "Le composant GNOME d’Aura est installé pour les fonds d’écran animés."
            }
        }
    }

    pub fn settings_engine_gnome_status_missing(&self) -> &'static str {
        match self {
            Language::Es => "Instala el componente GNOME de Aura para usar fondos animados.",
            Language::En => "Install Aura's GNOME component for animated wallpapers.",
            Language::Fr => {
                "Installez le composant GNOME d’Aura pour les fonds d’écran animés."
            }
        }
    }

    pub fn settings_engine_gnome_status_wait(&self) -> &'static str {
        match self {
            Language::Es => "Componente instalado. Cierra sesión y vuelve a entrar para que GNOME lo cargue.",
            Language::En => "Component installed. Log out and back in so GNOME can load it.",
            Language::Fr => "Composant installé. Déconnectez-vous et reconnectez-vous pour que GNOME le charge.",
        }
    }

    pub fn settings_engine_gnome_install_btn(&self) -> &'static str {
        match self {
            Language::Es => "Instalar componente",
            Language::En => "Install component",
            Language::Fr => "Installer le composant",
        }
    }

    pub fn settings_autostart_desktop(&self) -> &'static str {
        match self {
            Language::Es => "Iniciar fondo animado automáticamente al iniciar sesión",
            Language::En => "Launch animated wallpaper automatically upon login",
            Language::Fr => "Lancer automatiquement le fond d’écran animé à l’ouverture de session",
        }
    }

    pub fn settings_autostart(&self) -> &'static str {
        match self {
            Language::Es => "Iniciar fondo animado automáticamente al iniciar sesión",
            Language::En => "Launch animated wallpaper automatically upon login",
            Language::Fr => "Lancer automatiquement le fond d’écran animé à l’ouverture de session",
        }
    }

    pub fn settings_performance_desc(&self) -> &'static str {
        match self {
            Language::Es => {
                "Reduce el consumo de GPU, CPU y batería deteniendo la decodificación cuando el fondo no está visible."
            }
            Language::En => {
                "Reduce GPU, CPU and battery use by stopping video decoding when the wallpaper is not visible."
            }
            Language::Fr => {
                "Réduit l’utilisation du GPU, du CPU et de la batterie en arrêtant le décodage lorsque le fond n’est pas visible."
            }
        }
    }

    pub fn settings_smart_pause(&self) -> &'static str {
        match self {
            Language::Es => "Pausa inteligente",
            Language::En => "Smart pause",
            Language::Fr => "Pause intelligente",
        }
    }

    pub fn settings_smart_pause_desc(&self) -> &'static str {
        match self {
            Language::Es => {
                "Pausa al abrir un juego a pantalla completa o bloquear la sesión, y se reanuda al salir."
            }
            Language::En => {
                "Pauses for fullscreen games or a locked session, and resumes when you return."
            }
            Language::Fr => {
                "Met en pause pendant les jeux en plein écran ou le verrouillage de session, puis reprend au retour."
            }
        }
    }

    pub fn settings_auto_pause(&self) -> &'static str {
        match self {
            Language::Es => "Auto-pausa por ventanas",
            Language::En => "Window-based auto-pause",
            Language::Fr => "Pause auto selon les fenêtres",
        }
    }

    pub fn settings_auto_pause_desc(&self) -> &'static str {
        match self {
            Language::Es => {
                "Detiene el vídeo cuando las ventanas cubren el fondo. En COSMIC y Niri se reevalúa al cambiar de workspace o mover ventanas."
            }
            Language::En => {
                "Stops the video when windows cover the wallpaper. On COSMIC and Niri it is re-evaluated when switching workspaces or moving windows."
            }
            Language::Fr => {
                "Arrête la vidéo lorsque des fenêtres couvrent le fond. Sous COSMIC et Niri, l’état est réévalué lors d’un changement d’espace de travail ou de déplacement de fenêtre."
            }
        }
    }

    pub fn settings_auto_pause_disabled_hint(&self) -> &'static str {
        match self {
            Language::Es => "Actívala para elegir cuánta pantalla debe cubrir una ventana antes de pausar.",
            Language::En => "Enable it to choose how much of the screen a window must cover before pausing.",
            Language::Fr => "Activez-la pour choisir la part de l’écran qu’une fenêtre doit couvrir avant la pause.",
        }
    }

    pub fn settings_auto_pause_status_paused(self) -> &'static str {
        match self {
            Language::Es => "Ahora: pausado por ventanas en el workspace actual.",
            Language::En => "Now: paused by windows on the current workspace.",
            Language::Fr => "Actuellement : en pause à cause des fenêtres de l’espace de travail courant.",
        }
    }

    pub fn settings_auto_pause_status_playing(self) -> &'static str {
        match self {
            Language::Es => "Ahora: reproduciendo; ninguna ventana alcanza la sensibilidad elegida.",
            Language::En => "Now: playing; no window reaches the selected sensitivity.",
            Language::Fr => "Actuellement : lecture en cours ; aucune fenêtre n’atteint le seuil choisi.",
        }
    }

    pub fn settings_auto_pause_status_overridden(self) -> &'static str {
        match self {
            Language::Es => {
                "Ahora: reproduciendo; reanudaste manualmente hasta que cambien las ventanas."
            }
            Language::En => {
                "Now: playing; you resumed manually until the window layout changes."
            }
            Language::Fr => {
                "Actuellement : lecture en cours ; vous avez repris manuellement jusqu’au prochain changement de fenêtres."
            }
        }
    }

    pub fn settings_auto_pause_status_paused_other(self) -> &'static str {
        match self {
            Language::Es => "Ahora: pausado por otra regla (juego, sesión bloqueada, batería o pausa manual).",
            Language::En => "Now: paused by another rule (game, locked session, battery or manual pause).",
            Language::Fr => "Actuellement : en pause via une autre règle (jeu, session verrouillée, batterie ou pause manuelle).",
        }
    }

    pub fn settings_auto_pause_unavailable_hint(&self) -> &'static str {
        match self {
            Language::Es => "La auto-pausa por ventanas no está disponible con el motor actual.",
            Language::En => "Window-based auto-pause is not available with the current engine.",
            Language::Fr => "La pause auto selon les fenêtres n’est pas disponible avec le moteur actuel.",
        }
    }

    pub fn settings_auto_pause_platform_cosmic(&self) -> &'static str {
        match self {
            Language::Es => {
                "COSMIC: detecta ventanas en mosaico y cambios de workspace en tiempo real."
            }
            Language::En => {
                "COSMIC: detects tiled windows and workspace changes in real time."
            }
            Language::Fr => {
                "COSMIC : détecte les fenêtres en mosaïque et les changements d’espace de travail en temps réel."
            }
        }
    }

    pub fn settings_auto_pause_platform_kde(&self) -> &'static str {
        match self {
            Language::Es => {
                "KDE Plasma: Aura controla la pausa del vídeo y el efecto de profundidad con el estado de las ventanas de KWin."
            }
            Language::En => {
                "KDE Plasma: Aura controls video and depth-effect pausing from KWin window state."
            }
            Language::Fr => {
                "KDE Plasma : Aura contrôle la pause des vidéos et de l’effet de profondeur selon l’état des fenêtres KWin."
            }
        }
    }

    pub fn settings_auto_pause_platform_kde_no_dbus(&self) -> &'static str {
        match self {
            Language::Es => {
                "KDE Plasma: no se pudo conectar con plasmashell. Instala las herramientas Qt D-Bus (qdbus6) o revisa que Plasma esté iniciado."
            }
            Language::En => {
                "KDE Plasma: could not reach plasmashell. Install the Qt D-Bus tools (qdbus6) or check that Plasma is running."
            }
            Language::Fr => {
                "KDE Plasma : impossible de joindre plasmashell. Installez les outils Qt D-Bus (qdbus6) ou vérifiez que Plasma est démarré."
            }
        }
    }

    pub fn settings_auto_pause_platform_kde_missing(&self) -> &'static str {
        match self {
            Language::Es => {
                "KDE Plasma: el componente Aura se instalará al aplicar un vídeo."
            }
            Language::En => {
                "KDE Plasma: Aura's component installs when you apply a video."
            }
            Language::Fr => {
                "KDE Plasma : le composant Aura s’installe à la lecture d’une vidéo."
            }
        }
    }

    pub fn settings_auto_pause_platform_gnome(&self) -> &'static str {
        match self {
            Language::Es => {
                "GNOME: Aura pausa los fondos cuando una ventana ocupa toda la pantalla."
            }
            Language::En => {
                "GNOME: Aura pauses wallpapers when a window is fullscreen."
            }
            Language::Fr => {
                "GNOME : Aura met les fonds en pause lorsqu’une fenêtre est en plein écran."
            }
        }
    }

    pub fn settings_auto_pause_platform_niri(&self) -> &'static str {
        match self {
            Language::Es => {
                "Niri: detecta ventanas, maximizados y espacios de trabajo en tiempo real mediante el IPC del compositor."
            }
            Language::En => {
                "Niri: detects windows, maximized columns and workspaces in real time through the compositor IPC."
            }
            Language::Fr => {
                "Niri : détecte les fenêtres, les colonnes maximisées et les espaces de travail en temps réel via l’IPC du compositeur."
            }
        }
    }

    pub fn settings_auto_pause_platform_mpvpaper_wlroots(&self) -> &'static str {
        match self {
            Language::Es => {
                "mpvpaper: pausa con ventanas maximizadas o activas según el modo. Si el compositor no expone esas ventanas, solo pausa al cubrirse toda la pantalla."
            }
            Language::En => {
                "mpvpaper: pauses for maximized or active windows depending on the mode. If the compositor does not expose them, it only pauses on full coverage."
            }
            Language::Fr => {
                "mpvpaper : met en pause selon les fenêtres maximisées ou actives. Si le compositeur ne les expose pas, la pause n’a lieu qu’en couverture totale."
            }
        }
    }

    pub fn settings_auto_pause_platform_mpvpaper(&self) -> &'static str {
        match self {
            Language::Es => {
                "mpvpaper: la pausa depende de los frame callbacks del compositor; en la práctica solo se activa al cubrir toda la pantalla."
            }
            Language::En => {
                "mpvpaper: pausing relies on compositor frame callbacks; in practice it only triggers on full coverage."
            }
            Language::Fr => {
                "mpvpaper : la pause dépend des rappels de frame du compositeur ; en pratique, elle ne se déclenche qu’en couverture totale."
            }
        }
    }

    pub fn settings_auto_pause_platform_static(&self) -> &'static str {
        match self {
            Language::Es => {
                "Fondo estático: no hay vídeo que pausar, así que el consumo ya es mínimo."
            }
            Language::En => {
                "Static wallpaper: there is no video to pause, so resource use is already minimal."
            }
            Language::Fr => {
                "Fond statique : aucune vidéo à mettre en pause, la consommation est déjà minimale."
            }
        }
    }

    pub fn settings_keep_running(&self) -> &'static str {
        match self {
            Language::Es => "Minimizar a la barra superior (bandeja del sistema) al cerrar la ventana",
            Language::En => "Minimize to the top bar (system tray) when closing window",
            Language::Fr => "Réduire dans la barre supérieure (zone de notification) à la fermeture de la fenêtre",
        }
    }

    pub fn settings_auto_theme(&self) -> &'static str {
        match self {
            Language::Es => "Acento dinámico desde el fondo",
            Language::En => "Dynamic accent from wallpaper",
            Language::Fr => "Accent dynamique depuis le fond d’écran",
        }
    }

    pub fn settings_auto_theme_desc_cosmic(&self) -> &'static str {
        match self {
            Language::Es => "Aplica el color predominante a Aura y al acento del sistema COSMIC",
            Language::En => "Applies the dominant color to Aura and the COSMIC system accent",
            Language::Fr => "Applique la couleur dominante à Aura et à l’accent du système COSMIC",
        }
    }

    pub fn settings_auto_theme_desc_shell(&self) -> &'static str {
        match self {
            Language::Es => "Aplica el color del fondo a Aura y al tema dinámico del shell activo",
            Language::En => "Applies wallpaper colors to Aura and the active shell's dynamic theme",
            Language::Fr => {
                "Applique les couleurs du fond à Aura et au thème dynamique du shell actif"
            }
        }
    }

    pub fn settings_auto_theme_desc_app_only(&self) -> &'static str {
        match self {
            Language::Es => "Aplica el color predominante solo dentro de Aura; no modifica el acento de este escritorio",
            Language::En => "Applies the dominant color inside Aura only; it does not change this desktop's accent",
            Language::Fr => "Applique la couleur dominante uniquement dans Aura ; l’accent de ce bureau n’est pas modifié",
        }
    }

    pub fn settings_theme_mode_title(&self) -> &'static str {
        match self {
            Language::Es => "Modo de apariencia del escritorio",
            Language::En => "Desktop appearance mode",
            Language::Fr => "Mode d’apparence du bureau",
        }
    }

    pub fn settings_theme_mode_auto(&self) -> &'static str {
        match self {
            Language::Es => "Automático",
            Language::En => "Dynamic",
            Language::Fr => "Dynamique",
        }
    }

    pub fn settings_theme_mode_auto_desc(&self) -> &'static str {
        match self {
            Language::Es => "Cambia dinámicamente entre Modo Oscuro y Claro según la claridad del fondo activo.",
            Language::En => "Dynamically toggles Dark and Light mode based on active wallpaper luminance.",
            Language::Fr => "Bascule dynamiquement entre les modes sombre et clair selon la luminosité du fond d’écran actif.",
        }
    }

    pub fn settings_theme_mode_dark(&self) -> &'static str {
        match self {
            Language::Es => "Oscuro fijo",
            Language::En => "Fixed Dark",
            Language::Fr => "Sombre fixe",
        }
    }

    pub fn settings_theme_mode_dark_desc(&self) -> &'static str {
        match self {
            Language::Es => "El sistema permanece siempre en Modo Oscuro. Se mantiene fijo sin importar qué fondo apliques o cómo rote la lista.",
            Language::En => "System permanently stays in Dark Mode. Persists regardless of wallpaper changes or playlist rotation.",
            Language::Fr => "Le système reste en permanence en mode sombre, quels que soient les changements de fond d’écran ou la rotation de la liste.",
        }
    }

    pub fn settings_theme_mode_light(&self) -> &'static str {
        match self {
            Language::Es => "Claro fijo",
            Language::En => "Fixed Light",
            Language::Fr => "Clair fixe",
        }
    }

    pub fn settings_theme_mode_light_desc(&self) -> &'static str {
        match self {
            Language::Es => "El sistema permanece siempre en Modo Claro. Se mantiene fijo sin importar qué fondo apliques o cómo rote la lista.",
            Language::En => "System permanently stays in Light Mode. Persists regardless of wallpaper changes or playlist rotation.",
            Language::Fr => "Le système reste en permanence en mode clair, quels que soient les changements de fond d’écran ou la rotation de la liste.",
        }
    }

    pub fn settings_theme_mode_manual(&self) -> &'static str {
        match self {
            Language::Es => "Sin alterar",
            Language::En => "System Default",
            Language::Fr => "Par défaut du système",
        }
    }

    pub fn settings_theme_mode_manual_desc(&self) -> &'static str {
        match self {
            Language::Es => "Aura no modificará el modo oscuro/claro del sistema, respetando tu configuración manual o programada.",
            Language::En => "Aura will not alter the system dark/light mode, respecting your manual or scheduled settings.",
            Language::Fr => "Aura ne modifiera pas le mode clair/sombre du système et respectera vos réglages manuels ou programmés.",
        }
    }

    pub fn status_theme_mode_dark(&self) -> &'static str {
        match self {
            Language::Es => "Modo oscuro fijo aplicado",
            Language::En => "Fixed dark mode applied",
            Language::Fr => "Mode sombre fixe appliqué",
        }
    }

    pub fn status_theme_mode_light(&self) -> &'static str {
        match self {
            Language::Es => "Modo claro fijo aplicado",
            Language::En => "Fixed light mode applied",
            Language::Fr => "Mode clair fixe appliqué",
        }
    }

    pub fn status_theme_mode_auto(&self) -> &'static str {
        match self {
            Language::Es => "Modo automático sincronizado con el fondo",
            Language::En => "Automatic mode synced with the wallpaper",
            Language::Fr => "Mode automatique synchronisé avec le fond d’écran",
        }
    }

    pub fn status_theme_mode_manual(&self) -> &'static str {
        match self {
            Language::Es => "Modo del sistema sin cambios por Aura",
            Language::En => "System theme left unchanged by Aura",
            Language::Fr => "Thème système laissé inchangé par Aura",
        }
    }

    #[allow(dead_code)]
    pub fn settings_auto_dark(&self) -> &'static str {
        match self {
            Language::Es => "Cambiar automáticamente entre Modo Oscuro y Claro según la claridad del video",
            Language::En => "Automatically toggle Dark and Light mode based on video luminance",
            Language::Fr => "Basculer automatiquement entre les modes sombre et clair selon la luminosité de la vidéo",
        }
    }

    pub fn settings_monitored_folders(&self) -> &'static str {
        match self {
            Language::Es => "Carpetas Monitoreadas",
            Language::En => "Monitored Folders",
            Language::Fr => "Dossiers surveillés",
        }
    }

    pub fn settings_btn_add_folder(&self) -> &'static str {
        match self {
            Language::Es => "Añadir Carpeta",
            Language::En => "Add Folder",
            Language::Fr => "Ajouter un dossier",
        }
    }

    pub fn settings_btn_delete(&self) -> &'static str {
        match self {
            Language::Es => "Eliminar",
            Language::En => "Remove",
            Language::Fr => "Retirer",
        }
    }

    #[allow(dead_code)]
    pub fn settings_persistence_title(&self) -> &'static str {
        match self {
            Language::Es => "Persistencia en segundo plano",
            Language::En => "Background Persistence",
            Language::Fr => "Persistance en arrière-plan",
        }
    }

    #[allow(dead_code)]
    pub fn settings_persistence_desc(&self) -> &'static str {
        match self {
            Language::Es => "Aura funciona como centro de control. Al cerrar esta ventana, tu fondo animado continuará reproduciéndose sin problemas en tu compositor Wayland a través de mpvpaper, liberando el 100% de la memoria de la interfaz.",
            Language::En => "Aura serves as a control center. When this window is closed, your live wallpaper keeps playing seamlessly in your Wayland compositor via mpvpaper, freeing 100% of the UI memory.",
            Language::Fr => "Aura sert de centre de contrôle. Lorsque cette fenêtre est fermée, votre fond d’écran animé continue de fonctionner dans votre compositeur Wayland via mpvpaper, tout en libérant 100 % de la mémoire utilisée par l’interface.",
        }
    }

    // --- About View ---
    pub fn about_tagline(&self) -> String {
        let desktop = crate::engine::DesktopEnvironment::detect().label();
        match self {
            Language::Es => format!("Gestor de Fondos Animados para {}", desktop),
            Language::En => format!("Live Wallpaper Manager for {}", desktop),
            Language::Fr => format!("Gestionnaire de fonds d’écran animés pour {}", desktop),
        }
    }

    pub fn about_version_info(&self) -> String {
        let os = crate::engine::mpvpaper::detect_os_pretty_name();
        let desktop = crate::engine::DesktopEnvironment::detect().pretty_name();
        match self {
            Language::Es => format!(
                "Versión {} • {} • {}",
                env!("CARGO_PKG_VERSION"),
                os,
                desktop
            ),
            Language::En => format!(
                "Version {} • {} • {}",
                env!("CARGO_PKG_VERSION"),
                os,
                desktop
            ),
            Language::Fr => format!(
                "Version {} • {} • {}",
                env!("CARGO_PKG_VERSION"),
                os,
                desktop
            ),
        }
    }

    #[allow(dead_code)]
    pub fn about_details_title(&self) -> &'static str {
        match self {
            Language::Es => "Detalles de la Aplicación",
            Language::En => "Application Details",
            Language::Fr => "Détails de l’application",
        }
    }

    pub fn about_contributors_title(&self) -> &'static str {
        match self {
            Language::Es => "Hecho con ♥ por",
            Language::En => "Made with ♥ by",
            Language::Fr => "Fait avec ♥ par",
        }
    }

    pub fn about_contributors_more(&self, count: usize) -> String {
        match self {
            Language::Es if count == 1 => "y 1 colaborador más".to_string(),
            Language::Es => format!("y {count} colaboradores más"),
            Language::En if count == 1 => "and 1 other contributor".to_string(),
            Language::En => format!("and {count} other contributors"),
            Language::Fr if count == 1 => "et 1 autre contributeur".to_string(),
            Language::Fr => format!("et {count} autres contributeurs"),
        }
    }

    pub fn about_contributors_loading(&self) -> &'static str {
        match self {
            Language::Es => "Cargando colaboradores…",
            Language::En => "Loading contributors…",
            Language::Fr => "Chargement des contributeurs…",
        }
    }

    pub fn about_contributors_unavailable(&self) -> &'static str {
        match self {
            Language::Es => "No se pudieron cargar los colaboradores desde GitHub.",
            Language::En => "Couldn't load contributors from GitHub.",
            Language::Fr => "Impossible de charger les contributeurs depuis GitHub.",
        }
    }

    pub fn about_contributors_empty(&self) -> &'static str {
        match self {
            Language::Es => "Todavía no hay colaboradores para mostrar.",
            Language::En => "No contributors to show yet.",
            Language::Fr => "Aucun contributeur à afficher pour le moment.",
        }
    }

    pub fn about_contributors_view_github(&self) -> &'static str {
        match self {
            Language::Es => "Ver en GitHub",
            Language::En => "View on GitHub",
            Language::Fr => "Voir sur GitHub",
        }
    }

    #[allow(dead_code)]
    pub fn about_architecture_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Arquitectura:",
            Language::En => "Architecture:",
            Language::Fr => "Architecture :",
        }
    }

    pub fn about_license_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Licencia:",
            Language::En => "License:",
            Language::Fr => "Licence :",
        }
    }

    #[allow(dead_code)]
    pub fn about_summary_desc(&self) -> &'static str {
        match self {
            Language::Es => "Aura fue concebido para transformar la experiencia de fondos de pantalla animados en Linux. Aprovechando el poder nativo de Rust y libcosmic, ofrece un rendimiento fluido de 60 FPS con huella de memoria ultraligera, decodificación completa por GPU y sincronización automática de color.",
            Language::En => "Aura was engineered to redefine animated live wallpapers on Linux. Harnessing native Rust and libcosmic, it delivers smooth 60 FPS playback with minimal memory footprint, full GPU hardware acceleration, and dynamic cosmic color synchronization.",
            Language::Fr => "Aura a été conçu pour repenser les fonds d’écran animés sous Linux. Grâce à Rust et libcosmic, il offre une lecture fluide à 60 FPS, une faible empreinte mémoire, une accélération matérielle GPU complète et une synchronisation dynamique des couleurs de COSMIC.",
        }
    }

    pub fn about_github_btn(&self) -> &'static str {
        match self {
            Language::Es => "Github",
            Language::En => "Github",
            Language::Fr => "GitHub",
        }
    }

    pub fn about_youtube_btn(&self) -> &'static str {
        match self {
            Language::Es => "YouTube",
            Language::En => "YouTube",
            Language::Fr => "YouTube",
        }
    }

    #[allow(dead_code)]
    pub fn about_donation_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Donaciones:",
            Language::En => "Donations:",
            Language::Fr => "Dons :",
        }
    }

    pub fn about_donate_btn(&self) -> &'static str {
        match self {
            Language::Es => "Donar (PayPal)",
            Language::En => "Donate (PayPal)",
            Language::Fr => "Faire un don (PayPal)",
        }
    }

    pub fn about_updates_title(&self) -> &'static str {
        match self {
            Language::Es => "Actualizaciones de Software",
            Language::En => "Software Updates",
            Language::Fr => "Mises à jour logicielles",
        }
    }

    pub fn about_check_updates_btn(&self) -> &'static str {
        match self {
            Language::Es => "Buscar actualizaciones",
            Language::En => "Check for updates",
            Language::Fr => "Rechercher des mises à jour",
        }
    }

    pub fn about_checking_updates(&self) -> &'static str {
        match self {
            Language::Es => "Buscando actualizaciones en GitHub...",
            Language::En => "Checking for updates on GitHub...",
            Language::Fr => "Recherche de mises à jour sur GitHub...",
        }
    }

    pub fn about_up_to_date(&self) -> &'static str {
        match self {
            Language::Es => "Aura está al día con la última versión.",
            Language::En => "Aura is up to date.",
            Language::Fr => "Aura est à jour.",
        }
    }

    pub fn about_update_available(&self) -> &'static str {
        match self {
            Language::Es => "Nueva versión disponible:",
            Language::En => "New version available:",
            Language::Fr => "Nouvelle version disponible :",
        }
    }

    pub fn about_update_current_version(&self) -> &'static str {
        match self {
            Language::Es => "Versión actual:",
            Language::En => "Current version:",
            Language::Fr => "Version actuelle :",
        }
    }

    pub fn about_update_new_version(&self) -> &'static str {
        match self {
            Language::Es => "Nueva versión:",
            Language::En => "New version:",
            Language::Fr => "Nouvelle version :",
        }
    }

    pub fn about_update_release_notes(&self) -> &'static str {
        match self {
            Language::Es => "Novedades:",
            Language::En => "What's new:",
            Language::Fr => "Nouveautés :",
        }
    }

    pub fn about_update_details_btn(&self) -> &'static str {
        match self {
            Language::Es => "Ver novedades",
            Language::En => "View what's new",
            Language::Fr => "Voir les nouveautés",
        }
    }

    pub fn about_update_no_notes(&self) -> &'static str {
        match self {
            Language::Es => "Esta versión no incluye notas de publicación.",
            Language::En => "No release notes were provided for this version.",
            Language::Fr => "Aucune note de version n’a été fournie.",
        }
    }

    pub fn about_update_later(&self) -> &'static str {
        match self {
            Language::Es => "Más tarde",
            Language::En => "Later",
            Language::Fr => "Plus tard",
        }
    }

    pub fn about_update_now_btn(&self) -> &'static str {
        match self {
            Language::Es => "Actualizar a",
            Language::En => "Update to",
            Language::Fr => "Mettre à jour vers",
        }
    }

    pub fn about_updating(&self) -> &'static str {
        match self {
            Language::Es => "Descargando e instalando actualización...",
            Language::En => "Downloading and installing update...",
            Language::Fr => "Téléchargement et installation de la mise à jour...",
        }
    }

    pub fn about_updated_toast(&self, version: &str) -> String {
        match self {
            Language::Es => format!("Aura actualizada a {version}"),
            Language::En => format!("Aura updated to {version}"),
            Language::Fr => format!("Aura mis à jour vers {version}"),
        }
    }

    pub fn about_restart_btn(&self) -> &'static str {
        match self {
            Language::Es => "Reiniciar Aura",
            Language::En => "Restart Aura",
            Language::Fr => "Redémarrer Aura",
        }
    }

    pub fn about_flatpak_managed(&self) -> &'static str {
        match self {
            Language::Es => "Versión Flatpak: las actualizaciones se gestionan automáticamente a través de COSMIC App Store o Flathub.",
            Language::En => "Flatpak edition: updates are managed via COSMIC App Store or Flathub.",
            Language::Fr => "Édition Flatpak : les mises à jour sont gérées via le COSMIC App Store ou Flathub.",
        }
    }

    pub fn toast_restart_action(&self) -> &'static str {
        match self {
            Language::Es => "Reiniciar",
            Language::En => "Restart",
            Language::Fr => "Redémarrer",
        }
    }

    // --- Explore View (Online Catalog) ---
    pub fn explore_source_motionbgs(&self) -> &'static str {
        "MotionBGS"
    }

    pub fn explore_source_livewallpapers4free(&self) -> &'static str {
        "LW4Free"
    }

    pub fn explore_source_bing(&self) -> &'static str {
        match self {
            Language::Es => "Bing del Día (4K)",
            Language::En => "Bing Daily (4K)",
            Language::Fr => "Bing du jour (4K)",
        }
    }

    pub fn explore_source_wallhaven(&self) -> &'static str {
        match self {
            Language::Es => "Wallhaven (Top 4K)",
            Language::En => "Wallhaven (Top 4K)",
            Language::Fr => "Wallhaven (Top 4K)",
        }
    }

    pub fn explore_source_minimalistic(&self) -> &'static str {
        match self {
            Language::Es => "Minimalista",
            Language::En => "Minimalist",
            Language::Fr => "Minimaliste",
        }
    }

    pub fn explore_source_unified(&self) -> &'static str {
        match self {
            Language::Es => "Buscar en todo",
            Language::En => "Search all",
            Language::Fr => "Tout rechercher",
        }
    }

    pub fn explore_source_lively(&self) -> &'static str {
        "Lively"
    }

    pub fn explore_source_desktophut(&self) -> &'static str {
        "DesktopHut"
    }

    pub fn explore_source_moewalls(&self) -> &'static str {
        "MoeWalls"
    }

    pub fn explore_source_wallpaperwaifu(&self) -> &'static str {
        "Waifu"
    }

    pub fn explore_unified_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "Un solo buscador para todos los catálogos. Los resultados se combinan en tiempo real.",
            Language::En => "One search for every catalogue. Results are combined in real time.",
            Language::Fr => "Une recherche pour tous les catalogues. Les résultats sont combinés en temps réel.",
        }
    }

    pub fn explore_unified_search_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "Buscar en Lively, DesktopHut, MotionBGS, Wallhaven y más…",
            Language::En => "Search Lively, DesktopHut, MotionBGS, Wallhaven and more…",
            Language::Fr => "Rechercher dans Lively, DesktopHut, MotionBGS, Wallhaven et plus…",
        }
    }

    pub fn explore_filter_all(&self) -> &'static str {
        match self {
            Language::Es => "Todas",
            Language::En => "All",
            Language::Fr => "Tous",
        }
    }

    pub fn explore_filter_type(&self) -> &'static str {
        match self {
            Language::Es => "Tipo:",
            Language::En => "Type:",
            Language::Fr => "Type :",
        }
    }

    pub fn explore_filter_category(&self) -> &'static str {
        match self {
            Language::Es => "Categoría:",
            Language::En => "Category:",
            Language::Fr => "Catégorie :",
        }
    }

    pub fn explore_filter_resolution(&self) -> &'static str {
        match self {
            Language::Es => "Resolución:",
            Language::En => "Resolution:",
            Language::Fr => "Résolution :",
        }
    }

    pub fn explore_type_live(&self) -> &'static str {
        match self {
            Language::Es => "Animado",
            Language::En => "Live",
            Language::Fr => "Vidéo",
        }
    }

    pub fn explore_type_static(&self) -> &'static str {
        match self {
            Language::Es => "Estático",
            Language::En => "Static",
            Language::Fr => "Statique",
        }
    }

    pub fn explore_thumb_loading(&self) -> &'static str {
        match self {
            Language::Es => "Cargando miniatura…",
            Language::En => "Loading thumbnail…",
            Language::Fr => "Chargement de la miniature…",
        }
    }

    pub fn explore_thumb_unavailable(&self) -> &'static str {
        match self {
            Language::Es => "Miniatura no disponible",
            Language::En => "Thumbnail unavailable",
            Language::Fr => "Miniature indisponible",
        }
    }

    pub fn explore_filter_skipped(&self) -> &'static str {
        match self {
            Language::Es => "Filtro de categoría omitido en",
            Language::En => "Category filter skipped in",
            Language::Fr => "Filtre de catégorie ignoré dans",
        }
    }

    pub fn explore_category_label(
        &self,
        category: crate::online::filters::CategoryFilter,
    ) -> &'static str {
        use crate::online::filters::CategoryFilter;
        match category {
            CategoryFilter::Anime => self.explore_cat_anime(),
            CategoryFilter::Games => self.explore_cat_games(),
            CategoryFilter::Movies => self.explore_cat_movies(),
            CategoryFilter::Nature => self.explore_cat_nature(),
            CategoryFilter::Abstract => self.explore_cat_abstract(),
            CategoryFilter::SciFi => self.explore_cat_scifi(),
            CategoryFilter::Fantasy => self.explore_cat_fantasy(),
            CategoryFilter::Space => self.explore_cat_space(),
            CategoryFilter::Cars => self.explore_cat_cars(),
            CategoryFilter::Superhero => self.explore_cat_superhero(),
            CategoryFilter::Technology => self.explore_cat_technology(),
            CategoryFilter::General => self.explore_cat_general(),
        }
    }

    pub fn explore_resolution_chip_label(
        &self,
        resolution: crate::online::filters::ResolutionFilter,
    ) -> &'static str {
        use crate::online::filters::ResolutionFilter;
        match resolution {
            ResolutionFilter::Hd1080 => self.explore_res_1080p(),
            ResolutionFilter::Qhd2K => self.explore_res_2k(),
            ResolutionFilter::Uhd4K => self.explore_res_4k(),
            ResolutionFilter::Uhd8K => self.explore_res_8k(),
            ResolutionFilter::Ultrawide => self.explore_res_ultrawide(),
        }
    }

    pub fn explore_lively_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "Catálogo de Lively Wallpaper: bucles MP4 4K con descarga directa.",
            Language::En => "Lively Wallpaper catalogue: 4K MP4 loops with direct download.",
            Language::Fr => "Catalogue Lively Wallpaper : boucles MP4 4K avec téléchargement direct.",
        }
    }

    pub fn explore_desktophut_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "Fondos animados 4K de DesktopHut con descarga directa en MP4.",
            Language::En => "DesktopHut 4K animated wallpapers with direct MP4 download.",
            Language::Fr => "Fonds animés 4K de DesktopHut avec téléchargement MP4 direct.",
        }
    }

    pub fn explore_moewalls_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "MoeWalls: catálogo animado con descarga directa en MP4.",
            Language::En => "MoeWalls: animated catalogue with direct MP4 download.",
            Language::Fr => "MoeWalls : catalogue animé avec téléchargement MP4 direct.",
        }
    }

    pub fn explore_wallpaperwaifu_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "WallpaperWaifu: fondos animados de anime con descarga directa.",
            Language::En => "WallpaperWaifu: anime live wallpapers with direct download.",
            Language::Fr => "WallpaperWaifu : fonds animés anime avec téléchargement direct.",
        }
    }

    pub fn explore_motionbgs_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "Catálogo de 9,400+ fondos animados en bucle 4K y HD de MotionBGS",
            Language::En => "Catalog of 9,400+ 4K and HD looping animated wallpapers from MotionBGS",
            Language::Fr => "Catalogue de plus de 9 400 fonds d’écran animés 4K et HD en boucle provenant de MotionBGS",
        }
    }

    pub fn explore_livewallpapers4free_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "Catálogo LiveWallpapers4Free: fondos HD, 2K, 4K, 8K y ultrawide",
            Language::En => "LiveWallpapers4Free catalog: HD, 2K, 4K, 8K, and ultrawide",
            Language::Fr => "Catalogue LiveWallpapers4Free : fonds HD, 2K, 4K, 8K et ultra-larges",
        }
    }

    pub fn explore_search_livewallpapers4free_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "Buscar fondos animados...",
            Language::En => "Search live wallpapers...",
            Language::Fr => "Rechercher des fonds d’écran animés...",
        }
    }

    pub fn explore_livewallpapers4free_category(&self, slug: &str) -> &'static str {
        match self {
            Language::Es => match slug {
                "3d-live-wallpapers" => "Animación 3D",
                "abstract-live-wallpapers" => "Abstracto",
                "animals-live-wallpapers" => "Animales",
                "anime-live-wallpapers" => "Anime",
                "cars-live-wallpapers" => "Autos",
                "fantasy-live-wallpapers" => "Fantasía",
                "games-live-wallpapers" => "Videojuegos",
                "holidays-live-wallpapers" => "Festividades",
                "movies-tv-live-wallpapers" => "Películas / TV",
                "nature-live-wallpapers" => "Naturaleza",
                "people-live-wallpapers" => "Personas",
                "sci-fi-live-wallpapers" => "Ciencia ficción",
                "technology-live-wallpapers" => "Tecnología",
                "world-live-wallpapers" => "Mundo",
                "dual-screen" => "Pantalla doble",
                _ => "Todos",
            },
            Language::En => match slug {
                "3d-live-wallpapers" => "3D Animation",
                "abstract-live-wallpapers" => "Abstract",
                "animals-live-wallpapers" => "Animals",
                "anime-live-wallpapers" => "Anime",
                "cars-live-wallpapers" => "Cars",
                "fantasy-live-wallpapers" => "Fantasy",
                "games-live-wallpapers" => "Games",
                "holidays-live-wallpapers" => "Holidays",
                "movies-tv-live-wallpapers" => "Movies / TV",
                "nature-live-wallpapers" => "Nature",
                "people-live-wallpapers" => "People",
                "sci-fi-live-wallpapers" => "Sci-Fi",
                "technology-live-wallpapers" => "Technology",
                "world-live-wallpapers" => "World",
                "dual-screen" => "Dual Screen",
                _ => "All",
            },
            Language::Fr => match slug {
                "3d-live-wallpapers" => "Animation 3D",
                "abstract-live-wallpapers" => "Abstrait",
                "animals-live-wallpapers" => "Animaux",
                "anime-live-wallpapers" => "Anime",
                "cars-live-wallpapers" => "Voitures",
                "fantasy-live-wallpapers" => "Fantastique",
                "games-live-wallpapers" => "Jeux vidéo",
                "holidays-live-wallpapers" => "Fêtes",
                "movies-tv-live-wallpapers" => "Films / TV",
                "nature-live-wallpapers" => "Nature",
                "people-live-wallpapers" => "Personnes",
                "sci-fi-live-wallpapers" => "Science-fiction",
                "technology-live-wallpapers" => "Technologie",
                "world-live-wallpapers" => "Monde",
                "dual-screen" => "Double écran",
                _ => "Tous",
            },
        }
    }

    pub fn explore_search_motionbgs_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "Buscar fondos animados (ej: anime, cyberpunk, espacio, rain)...",
            Language::En => "Search live wallpapers (e.g. anime, cyberpunk, space, rain)...",
            Language::Fr => {
                "Rechercher des fonds d’écran animés (ex. : anime, cyberpunk, espace, pluie)..."
            }
        }
    }

    pub fn explore_minimalistic_subtitle(&self) -> &'static str {
        match self {
            Language::Es => "Colección curada de 300+ fondos de naturaleza digital y arte plano",
            Language::En => "Curated collection of 300+ digital nature & flat art wallpapers",
            Language::Fr => "Collection sélectionnée de plus de 300 fonds d’écran de nature numérique et de flat design",
        }
    }

    pub fn explore_search_minimal_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "Buscar por título o artista...",
            Language::En => "Search by title or artist...",
            Language::Fr => "Rechercher par titre ou artiste...",
        }
    }

    pub fn explore_btn_download(&self) -> &'static str {
        match self {
            Language::Es => "Descargar",
            Language::En => "Download",
            Language::Fr => "Télécharger",
        }
    }

    pub fn explore_btn_downloading(&self) -> &'static str {
        match self {
            Language::Es => "Descargando...",
            Language::En => "Downloading...",
            Language::Fr => "Téléchargement...",
        }
    }

    pub fn explore_btn_cancel(&self) -> &'static str {
        match self {
            Language::Es => "Cancelar",
            Language::En => "Cancel",
            Language::Fr => "Annuler",
        }
    }

    pub fn explore_btn_apply(&self) -> &'static str {
        match self {
            Language::Es => "Aplicar",
            Language::En => "Apply",
            Language::Fr => "Appliquer",
        }
    }

    pub fn explore_badge_active(&self) -> &'static str {
        match self {
            Language::Es => "En Uso",
            Language::En => "Active",
            Language::Fr => "Actif",
        }
    }

    pub fn explore_featured_today(&self) -> &'static str {
        match self {
            Language::Es => "Foto destacada de hoy en 4K UHD",
            Language::En => "Daily featured photo in 4K UHD",
            Language::Fr => "Photo du jour en 4K UHD",
        }
    }

    pub fn explore_recent_title(&self) -> &'static str {
        match self {
            Language::Es => "Galería y archivo 4K",
            Language::En => "4K gallery & archive",
            Language::Fr => "Galerie et archives 4K",
        }
    }

    pub fn explore_loading(&self) -> &'static str {
        match self {
            Language::Es => "Cargando catálogo en línea...",
            Language::En => "Loading online catalog...",
            Language::Fr => "Chargement du catalogue en ligne...",
        }
    }

    pub fn explore_error_prefix(&self) -> &'static str {
        match self {
            Language::Es => "No se pudo conectar con el catálogo en línea:",
            Language::En => "Could not connect to online catalog:",
            Language::Fr => "Impossible de se connecter au catalogue en ligne :",
        }
    }

    pub fn explore_error_title(&self) -> &'static str {
        match self {
            Language::Es => "No se pudo cargar el catálogo",
            Language::En => "Could not load the catalogue",
            Language::Fr => "Impossible de charger le catalogue",
        }
    }

    pub fn explore_error_offline(&self) -> &'static str {
        match self {
            Language::Es => "Parece que no hay conexión a Internet. Revisa tu red e inténtalo de nuevo.",
            Language::En => "It looks like there is no Internet connection. Check your network and try again.",
            Language::Fr => "Il semble qu'il n'y ait pas de connexion Internet. Vérifiez votre réseau et réessayez.",
        }
    }

    pub fn explore_error_timeout(&self) -> &'static str {
        match self {
            Language::Es => "Los catálogos tardaron demasiado en responder. Inténtalo de nuevo en unos segundos.",
            Language::En => "The catalogues took too long to respond. Try again in a few seconds.",
            Language::Fr => "Les catalogues ont mis trop de temps à répondre. Réessayez dans quelques secondes.",
        }
    }

    pub fn explore_error_rate_limited(&self) -> &'static str {
        match self {
            Language::Es => "Una fuente limitó las solicitudes temporalmente. Espera un momento y reintenta.",
            Language::En => "A source is rate-limiting requests. Wait a moment and try again.",
            Language::Fr => "Une source limite temporairement les requêtes. Patientez un instant et réessayez.",
        }
    }

    pub fn explore_error_unavailable(&self) -> &'static str {
        match self {
            Language::Es => "Una fuente no está disponible ahora mismo. Inténtalo de nuevo más tarde.",
            Language::En => "A source is currently unavailable. Try again later.",
            Language::Fr => "Une source est indisponible pour le moment. Réessayez plus tard.",
        }
    }

    pub fn explore_error_generic(&self) -> &'static str {
        match self {
            Language::Es => "Algo salió mal al consultar las fuentes en línea. Inténtalo de nuevo.",
            Language::En => "Something went wrong while querying the online sources. Try again.",
            Language::Fr => "Une erreur est survenue lors de la requête aux sources en ligne. Réessayez.",
        }
    }

    pub fn explore_sources_failed(&self, count: usize) -> String {
        match self {
            Language::Es => match count {
                1 => "1 catálogo no respondió".into(),
                _ => format!("{} catálogos no respondieron", count),
            },
            Language::En => match count {
                1 => "1 catalogue did not respond".into(),
                _ => format!("{} catalogues did not respond", count),
            },
            Language::Fr => match count {
                1 => "1 catalogue n'a pas répondu".into(),
                _ => format!("{} catalogues n'ont pas répondu", count),
            },
        }
    }

    pub fn explore_no_results_title(&self) -> &'static str {
        match self {
            Language::Es => "Sin resultados",
            Language::En => "No results",
            Language::Fr => "Aucun résultat",
        }
    }

    pub fn explore_no_results_desc(&self) -> &'static str {
        match self {
            Language::Es => "Prueba a cambiar los filtros o actualiza el catálogo.",
            Language::En => "Try changing the filters or refreshing the catalogue.",
            Language::Fr => "Essayez de modifier les filtres ou d'actualiser le catalogue.",
        }
    }

    pub fn explore_no_results_search(&self, query: &str) -> String {
        match self {
            Language::Es => format!(
                "No encontramos fondos para «{query}». Prueba con otra búsqueda o cambia los filtros."
            ),
            Language::En => format!(
                "We could not find wallpapers for “{query}”. Try another search or change the filters."
            ),
            Language::Fr => format!(
                "Aucun fond trouvé pour « {query} ». Essayez une autre recherche ou modifiez les filtres."
            ),
        }
    }

    pub fn explore_btn_clear_search(&self) -> &'static str {
        match self {
            Language::Es => "Limpiar búsqueda",
            Language::En => "Clear search",
            Language::Fr => "Effacer la recherche",
        }
    }

    pub fn explore_btn_retry(&self) -> &'static str {
        match self {
            Language::Es => "Reintentar conexión",
            Language::En => "Retry connection",
            Language::Fr => "Réessayer",
        }
    }

    pub fn explore_toast_downloaded(&self) -> &'static str {
        match self {
            Language::Es => "Fondo descargado con éxito",
            Language::En => "Wallpaper downloaded successfully",
            Language::Fr => "Fond d’écran téléchargé avec succès",
        }
    }

    pub fn open_in_file_manager(&self) -> &'static str {
        match self {
            Language::Es => "Abrir carpeta",
            Language::En => "Open folder",
            Language::Fr => "Ouvrir le dossier",
        }
    }

    pub fn toast_open_folder(&self) -> &'static str {
        self.open_in_file_manager()
    }

    pub fn toast_folder_open_failed(&self) -> &'static str {
        match self {
            Language::Es => "No se pudo abrir la carpeta en el Gestor de Archivos",
            Language::En => "Could not open folder in File Manager",
            Language::Fr => "Impossible d’ouvrir le dossier dans le gestionnaire de fichiers",
        }
    }

    pub fn explore_btn_load_more(&self) -> &'static str {
        match self {
            Language::Es => "Cargar más fondos",
            Language::En => "Load more wallpapers",
            Language::Fr => "Charger plus de fonds d’écran",
        }
    }

    pub fn library_btn_load_more(&self) -> &'static str {
        match self {
            Language::Es => "Cargar más fondos",
            Language::En => "Load more wallpapers",
            Language::Fr => "Charger plus de fonds d’écran",
        }
    }

    pub fn explore_btn_loading_more(&self) -> &'static str {
        match self {
            Language::Es => "Cargando más fondos...",
            Language::En => "Loading more wallpapers...",
            Language::Fr => "Chargement de fonds d’écran supplémentaires...",
        }
    }

    pub fn explore_search_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "Buscar en Wallhaven (ej: anime, cyberpunk, nature)...",
            Language::En => "Search Wallhaven (e.g. anime, cyberpunk, nature)...",
            Language::Fr => "Rechercher sur Wallhaven (ex. : anime, cyberpunk, nature)...",
        }
    }

    pub fn explore_cat_all(&self) -> &'static str {
        match self {
            Language::Es => "Todos",
            Language::En => "All",
            Language::Fr => "Tous",
        }
    }

    pub fn explore_cat_anime(&self) -> &'static str {
        match self {
            Language::Es => "Anime",
            Language::En => "Anime",
            Language::Fr => "Anime",
        }
    }

    pub fn explore_cat_general(&self) -> &'static str {
        match self {
            Language::Es => "General",
            Language::En => "General",
            Language::Fr => "Général",
        }
    }

    pub fn explore_cat_games(&self) -> &'static str {
        match self {
            Language::Es => "Videojuegos",
            Language::En => "Games",
            Language::Fr => "Jeux",
        }
    }

    pub fn explore_cat_nature(&self) -> &'static str {
        match self {
            Language::Es => "Naturaleza",
            Language::En => "Nature",
            Language::Fr => "Nature",
        }
    }

    pub fn explore_cat_space(&self) -> &'static str {
        match self {
            Language::Es => "Espacio",
            Language::En => "Space",
            Language::Fr => "Espace",
        }
    }

    pub fn explore_cat_movies(&self) -> &'static str {
        match self {
            Language::Es => "Películas / TV",
            Language::En => "Movies / TV",
            Language::Fr => "Films / TV",
        }
    }

    pub fn explore_cat_abstract(&self) -> &'static str {
        match self {
            Language::Es => "Abstracto / 3D",
            Language::En => "Abstract / 3D",
            Language::Fr => "Abstrait / 3D",
        }
    }

    pub fn explore_cat_scifi(&self) -> &'static str {
        match self {
            Language::Es => "Sci-Fi",
            Language::En => "Sci-Fi",
            Language::Fr => "Science-fiction",
        }
    }

    pub fn explore_cat_cars(&self) -> &'static str {
        match self {
            Language::Es => "Autos",
            Language::En => "Cars",
            Language::Fr => "Voitures",
        }
    }

    pub fn explore_cat_superhero(&self) -> &'static str {
        match self {
            Language::Es => "Superhéroes",
            Language::En => "Superheroes",
            Language::Fr => "Super-héros",
        }
    }

    pub fn explore_cat_fantasy(&self) -> &'static str {
        match self {
            Language::Es => "Fantasía",
            Language::En => "Fantasy",
            Language::Fr => "Fantastique",
        }
    }

    pub fn explore_cat_technology(&self) -> &'static str {
        match self {
            Language::Es => "Tecnología",
            Language::En => "Technology",
            Language::Fr => "Technologie",
        }
    }

    pub fn explore_sort_top(&self) -> &'static str {
        match self {
            Language::Es => "Más Votados",
            Language::En => "Top Rated",
            Language::Fr => "Les mieux notés",
        }
    }

    pub fn explore_sort_hot(&self) -> &'static str {
        match self {
            Language::Es => "Tendencias",
            Language::En => "Hot",
            Language::Fr => "Tendances",
        }
    }

    pub fn explore_sort_random(&self) -> &'static str {
        match self {
            Language::Es => "Aleatorio",
            Language::En => "Random",
            Language::Fr => "Aléatoire",
        }
    }

    pub fn explore_res_all(&self) -> &'static str {
        match self {
            Language::Es => "Resolución: Todas",
            Language::En => "Resolution: All",
            Language::Fr => "Résolution : toutes",
        }
    }

    pub fn explore_res_4k(&self) -> &'static str {
        "4K UHD"
    }

    pub fn explore_res_2k(&self) -> &'static str {
        "2K QHD"
    }

    pub fn explore_res_ultrawide(&self) -> &'static str {
        "Ultrawide 21:9"
    }

    pub fn explore_res_1080p(&self) -> &'static str {
        "1080p HD"
    }

    pub fn explore_res_8k(&self) -> &'static str {
        "8K"
    }

    pub fn explore_resolution_label(&self) -> &'static str {
        match self {
            Language::Es => "Resolución:",
            Language::En => "Resolution:",
            Language::Fr => "Résolution :",
        }
    }

    pub fn explore_livewallpapers4free_resolution_chip(&self, key: &str) -> &'static str {
        match key {
            "hd" => "HD",
            "2k" => "2K",
            "4k" => "4K",
            "8k" => "8K",
            "5k" => "5K UW",
            "5k2k" => "5K2K UW",
            "qhd-ultrawide" => "QHD UW",
            "dqhd-ultrawide" => "DQHD UW",
            _ => "4K",
        }
    }

    // --- Tray (StatusNotifierItem) ---
    pub fn tray_switcher(&self) -> &'static str {
        match self {
            Language::Es => "Selector Rápido de Fondos...",
            Language::En => "Quick Wallpaper Switcher...",
            Language::Fr => "Sélecteur rapide de fonds d’écran...",
        }
    }

    pub fn tray_open(&self) -> &'static str {
        match self {
            Language::Es => "Abrir Aura",
            Language::En => "Open Aura",
            Language::Fr => "Ouvrir Aura",
        }
    }

    pub fn tray_pause(&self) -> &'static str {
        match self {
            Language::Es => "Pausar Fondo",
            Language::En => "Pause Wallpaper",
            Language::Fr => "Mettre le fond d’écran en pause",
        }
    }

    pub fn tray_resume(&self) -> &'static str {
        match self {
            Language::Es => "Reanudar Fondo",
            Language::En => "Resume Wallpaper",
            Language::Fr => "Reprendre le fond d’écran",
        }
    }

    pub fn tray_mute(&self) -> &'static str {
        match self {
            Language::Es => "Silenciar fondo",
            Language::En => "Mute wallpaper",
            Language::Fr => "Couper le son du fond",
        }
    }

    pub fn tray_unmute(&self) -> &'static str {
        match self {
            Language::Es => "Activar audio del fondo",
            Language::En => "Unmute wallpaper",
            Language::Fr => "Rétablir le son du fond",
        }
    }

    pub fn settings_mute_on_media(&self) -> &'static str {
        match self {
            Language::Es => "Silenciar fondo al reproducir otros medios",
            Language::En => "Mute wallpaper while other media plays",
            Language::Fr => "Couper le fond pendant la lecture d'autres médias",
        }
    }

    pub fn settings_mute_on_media_desc(&self) -> &'static str {
        match self {
            Language::Es => "Detecta reproductores compatibles con MPRIS. Tu silencio manual se conserva.",
            Language::En => "Detects MPRIS compatible players. Your manual mute choice is preserved.",
            Language::Fr => "Détecte les lecteurs MPRIS. Votre choix manuel est conservé.",
        }
    }

    pub fn bar_muted_by_media(&self) -> &'static str {
        match self {
            Language::Es => "Silenciado mientras otra aplicación reproduce medios",
            Language::En => "Muted while another application plays media",
            Language::Fr => "Son coupé pendant la lecture d'une autre application",
        }
    }

    pub fn explore_catalogues_progress(&self, completed: usize, total: usize) -> String {
        match self {
            Language::Es => format!("Catálogos: {completed}/{total}"),
            Language::En => format!("Catalogues: {completed}/{total}"),
            Language::Fr => format!("Catalogues : {completed}/{total}"),
        }
    }

    pub fn tray_status_paused(&self) -> &'static str {
        match self {
            Language::Es => "En pausa",
            Language::En => "Paused",
            Language::Fr => "En pause",
        }
    }

    pub fn tray_next(&self) -> &'static str {
        match self {
            Language::Es => "Siguiente Fondo",
            Language::En => "Next Wallpaper",
            Language::Fr => "Fond d’écran suivant",
        }
    }

    pub fn tray_stop(&self) -> &'static str {
        match self {
            Language::Es => "Detener Fondo",
            Language::En => "Stop Wallpaper",
            Language::Fr => "Arrêter le fond d’écran",
        }
    }

    pub fn tray_quit(&self) -> &'static str {
        match self {
            Language::Es => "Salir de Aura",
            Language::En => "Quit Aura",
            Language::Fr => "Quitter Aura",
        }
    }

    pub fn tray_tooltip_idle(&self) -> &'static str {
        match self {
            Language::Es => "Sin fondo en reproducción",
            Language::En => "No wallpaper playing",
            Language::Fr => "Aucun fond d’écran en cours",
        }
    }

    pub fn tray_tooltip_playing(&self, name: &str) -> String {
        match self {
            Language::Es => format!("Reproduciendo: {}", name),
            Language::En => format!("Playing: {}", name),
            Language::Fr => format!("Lecture : {}", name),
        }
    }

    // --- Status Messages / Toasts ---
    pub fn status_lang_changed(&self) -> &'static str {
        match self {
            Language::Es => "Idioma cambiado a Español",
            Language::En => "Language switched to English",
            Language::Fr => "Langue changée en français",
        }
    }

    pub fn status_applied(&self, output: &str, name: &str) -> String {
        let display = self.display_label(output);
        match self {
            Language::Es => format!("Fondo aplicado en {}: {}", display, name),
            Language::En => format!("Wallpaper applied on {}: {}", display, name),
            Language::Fr => format!("Fond d’écran appliqué sur {} : {}", display, name),
        }
    }

    pub fn status_paused(&self) -> &'static str {
        match self {
            Language::Es => "Fondo pausado (0% GPU/CPU)",
            Language::En => "Wallpaper paused (0% GPU/CPU)",
            Language::Fr => "Fond d’écran en pause (0 % GPU/CPU)",
        }
    }

    pub fn status_resumed(&self) -> &'static str {
        match self {
            Language::Es => "Fondo reanudado",
            Language::En => "Wallpaper resumed",
            Language::Fr => "Lecture du fond d’écran reprise",
        }
    }

    pub fn status_stopped_output(&self, output: &str) -> String {
        let display = self.display_label(output);
        match self {
            Language::Es => format!("Fondo detenido en {}", display),
            Language::En => format!("Wallpaper stopped on {}", display),
            Language::Fr => format!("Fond d’écran arrêté sur {}", display),
        }
    }

    pub fn status_stopped_all(&self) -> &'static str {
        match self {
            Language::Es => "Todos los fondos han sido detenidos",
            Language::En => "All wallpapers have been stopped",
            Language::Fr => "Tous les fonds d’écran ont été arrêtés",
        }
    }

    pub fn status_muted(&self) -> &'static str {
        match self {
            Language::Es => "Audio silenciado",
            Language::En => "Audio muted",
            Language::Fr => "Son coupé",
        }
    }

    pub fn status_unmuted(&self) -> &'static str {
        match self {
            Language::Es => "Audio activado",
            Language::En => "Audio enabled",
            Language::Fr => "Son activé",
        }
    }

    pub fn status_folder_removed(&self, folder: &str) -> String {
        match self {
            Language::Es => format!("Carpeta eliminada: {}", folder),
            Language::En => format!("Folder removed: {}", folder),
            Language::Fr => format!("Dossier retiré : {}", folder),
        }
    }

    pub fn status_library_refreshed(&self) -> &'static str {
        match self {
            Language::Es => "Biblioteca actualizada",
            Language::En => "Library updated",
            Language::Fr => "Bibliothèque mise à jour",
        }
    }

    pub fn status_folder_added(&self, folder: &str) -> String {
        match self {
            Language::Es => format!("Carpeta añadida: {}", folder),
            Language::En => format!("Folder added: {}", folder),
            Language::Fr => format!("Dossier ajouté : {}", folder),
        }
    }

    pub fn status_topology_updated(&self, count: usize) -> String {
        match self {
            Language::Es => match count {
                1 => "Disposición de pantallas actualizada (1 pantalla)".into(),
                other => format!("Disposición de pantallas actualizada ({other} pantallas)"),
            },
            Language::En => match count {
                1 => "Display layout updated (1 display)".into(),
                other => format!("Display layout updated ({other} displays)"),
            },
            Language::Fr => match count {
                1 => "Disposition des écrans mise à jour (1 écran)".into(),
                other => format!("Disposition des écrans mise à jour ({other} écrans)"),
            },
        }
    }

    pub fn status_game_paused(&self) -> &'static str {
        match self {
            Language::Es => "Modo Juego: Fondo pausado para máximo rendimiento",
            Language::En => "Game Mode: Wallpaper paused for maximum performance",
            Language::Fr => "Mode jeu : fond d’écran mis en pause pour des performances maximales",
        }
    }

    pub fn status_game_resumed(&self) -> &'static str {
        match self {
            Language::Es => "Juego minimizado: Fondo reanudado",
            Language::En => "Game minimized: Wallpaper resumed",
            Language::Fr => "Jeu réduit : lecture du fond d’écran reprise",
        }
    }

    pub fn status_session_locked_paused(&self) -> &'static str {
        match self {
            Language::Es => "Sesión bloqueada: Fondo pausado",
            Language::En => "Session locked: Wallpaper paused",
            Language::Fr => "Session verrouillée : fond d’écran en pause",
        }
    }

    pub fn status_overview_paused(&self) -> &'static str {
        match self {
            Language::Es => "Vista general de Niri: Fondos pausados",
            Language::En => "Niri overview: Wallpapers paused",
            Language::Fr => "Vue d’ensemble de Niri : fonds d’écran en pause",
        }
    }

    pub fn status_overview_resumed(&self) -> &'static str {
        match self {
            Language::Es => "Vista general cerrada: Fondos reanudados",
            Language::En => "Overview closed: Wallpapers resumed",
            Language::Fr => "Vue d’ensemble fermée : fonds d’écran repris",
        }
    }

    pub fn dialog_pick_video(&self) -> &'static str {
        match self {
            Language::Es => "Seleccionar Video de Fondo",
            Language::En => "Select Wallpaper Video",
            Language::Fr => "Sélectionner une vidéo de fond d’écran",
        }
    }

    pub fn dialog_pick_folder(&self) -> &'static str {
        match self {
            Language::Es => "Seleccionar Carpeta con Videos",
            Language::En => "Select Folder with Videos",
            Language::Fr => "Sélectionner un dossier contenant des vidéos",
        }
    }

    pub fn library_btn_remove_custom(&self) -> &'static str {
        match self {
            Language::Es => "Quitar de la biblioteca",
            Language::En => "Remove from library",
            Language::Fr => "Retirer de la bibliothèque",
        }
    }

    pub fn library_btn_delete_download(&self) -> &'static str {
        match self {
            Language::Es => "Eliminar descarga",
            Language::En => "Delete download",
            Language::Fr => "Supprimer le téléchargement",
        }
    }

    pub fn library_btn_refresh(&self) -> &'static str {
        match self {
            Language::Es => "Actualizar biblioteca",
            Language::En => "Refresh library",
            Language::Fr => "Actualiser la bibliothèque",
        }
    }

    pub fn library_removed_toast(&self) -> &'static str {
        match self {
            Language::Es => "Fondo quitado de la biblioteca",
            Language::En => "Wallpaper removed from library",
            Language::Fr => "Fond d’écran supprimé de la bibliothèque",
        }
    }

    pub fn library_hidden_toast(&self) -> &'static str {
        match self {
            Language::Es => "Fondo oculto de la biblioteca (el archivo se conserva)",
            Language::En => "Wallpaper hidden from the library (file kept on disk)",
            Language::Fr => "Fond masqué de la bibliothèque (fichier conservé)",
        }
    }

    pub fn library_delete_failed(&self, name: &str, error: &str) -> String {
        match self {
            Language::Es => format!("No se pudo eliminar {}: {}", name, error),
            Language::En => format!("Could not delete {}: {}", name, error),
            Language::Fr => format!("Impossible de supprimer {} : {}", name, error),
        }
    }

    pub fn library_target_output_label(&self) -> &'static str {
        match self {
            Language::Es => "Establecer fondo en:",
            Language::En => "Set wallpaper on:",
            Language::Fr => "Définir le fond sur :",
        }
    }

    pub fn monitors_layout_title(&self) -> &'static str {
        match self {
            Language::Es => "Distribución real de monitores",
            Language::En => "Real monitor layout",
            Language::Fr => "Disposition réelle des écrans",
        }
    }

    pub fn monitors_drag_hint(&self) -> &'static str {
        match self {
            Language::Es => "Arrastra un monitor sobre otro para cambiar el orden de la lista. Las posiciones y tamaños vienen del compositor.",
            Language::En => "Drag one monitor onto another to reorder the list. Positions and sizes come from the compositor.",
            Language::Fr => "Faites glisser un écran sur un autre pour changer l’ordre de la liste. Les positions et tailles viennent du compositeur.",
        }
    }

    pub fn monitors_default_badge(&self) -> &'static str {
        match self {
            Language::Es => "Predeterminado: todos",
            Language::En => "Default: all monitors",
            Language::Fr => "Par défaut : tous les écrans",
        }
    }

    pub fn monitors_override_badge(&self) -> &'static str {
        match self {
            Language::Es => "Solo este monitor",
            Language::En => "This monitor only",
            Language::Fr => "Cet écran uniquement",
        }
    }

    pub fn monitors_apply_here(&self) -> &'static str {
        match self {
            Language::Es => "Elegir fondo para este monitor",
            Language::En => "Choose wallpaper for this monitor",
            Language::Fr => "Choisir un fond pour cet écran",
        }
    }

    pub fn monitors_apply_all(&self) -> &'static str {
        match self {
            Language::Es => "Elegir fondo para todos",
            Language::En => "Choose wallpaper for all",
            Language::Fr => "Choisir un fond pour tous",
        }
    }

    pub fn monitors_stop_all(&self) -> &'static str {
        match self {
            Language::Es => "Detener todos",
            Language::En => "Stop all",
            Language::Fr => "Tout arrêter",
        }
    }

    pub fn monitors_pause_all(&self) -> &'static str {
        match self {
            Language::Es => "Pausar todos",
            Language::En => "Pause all",
            Language::Fr => "Tout mettre en pause",
        }
    }

    pub fn monitors_identify(&self) -> &'static str {
        match self {
            Language::Es => "Identificar",
            Language::En => "Identify",
            Language::Fr => "Identifier",
        }
    }

    pub fn monitors_view_wallpaper(&self) -> &'static str {
        match self {
            Language::Es => "Ver fondo",
            Language::En => "View wallpaper",
            Language::Fr => "Voir le fond",
        }
    }

    pub fn monitors_no_outputs(&self) -> &'static str {
        match self {
            Language::Es => "No se detectaron monitores. Conecta una salida o revisa el compositor.",
            Language::En => "No monitors detected. Connect an output or check the compositor.",
            Language::Fr => "Aucun écran détecté. Connectez une sortie ou vérifiez le compositeur.",
        }
    }

    pub fn monitors_apply_to_this(&self) -> &'static str {
        match self {
            Language::Es => "Elegir pantalla",
            Language::En => "Select display",
            Language::Fr => "Sélectionner un écran",
        }
    }

    pub fn monitors_all_displays(&self) -> &'static str {
        match self {
            Language::Es => "Todas las pantallas",
            Language::En => "All Displays",
            Language::Fr => "Tous les écrans",
        }
    }

    pub fn monitors_target_active(&self) -> &'static str {
        match self {
            Language::Es => "Destino activo",
            Language::En => "Active Target",
            Language::Fr => "Cible active",
        }
    }

    pub fn scaling_fit(&self) -> &'static str {
        match self {
            Language::Es => "Ajustar",
            Language::En => "Fit",
            Language::Fr => "Ajuster",
        }
    }

    pub fn scaling_fill(&self) -> &'static str {
        match self {
            Language::Es => "Rellenar",
            Language::En => "Fill",
            Language::Fr => "Remplir",
        }
    }

    pub fn scaling_stretch(&self) -> &'static str {
        match self {
            Language::Es => "Estirar",
            Language::En => "Stretch",
            Language::Fr => "Étirer",
        }
    }

    pub fn status_scaling_changed(&self, output: &str, scaling: &str) -> String {
        let display = self.display_label(output);
        let scaling = self.scaling_label(scaling);
        match self {
            Language::Es => format!("Escala de {}: {}", display, scaling),
            Language::En => format!("Scaling for {}: {}", display, scaling),
            Language::Fr => format!("Mise à l’échelle de {} : {}", display, scaling),
        }
    }

    pub fn status_output_selected(&self, output: &str) -> String {
        if output == "*" {
            return match self {
                Language::Es => "Todas las pantallas seleccionadas".into(),
                Language::En => "All displays selected".into(),
                Language::Fr => "Tous les écrans sélectionnés".into(),
            };
        }
        match self {
            Language::Es => format!("Pantalla seleccionada: {}", output),
            Language::En => format!("Selected display: {}", output),
            Language::Fr => format!("Écran sélectionné : {}", output),
        }
    }

    fn display_label(&self, output: &str) -> String {
        if output != "*" {
            return output.to_string();
        }
        match self {
            Language::Es => "todas las pantallas".into(),
            Language::En => "all displays".into(),
            Language::Fr => "tous les écrans".into(),
        }
    }

    fn scaling_label(&self, scaling: &str) -> &'static str {
        match scaling {
            "fill" => self.scaling_fill(),
            "stretch" => self.scaling_stretch(),
            _ => self.scaling_fit(),
        }
    }

    pub fn status_hwdec_selected(&self, hwdec: &str) -> String {
        match self {
            Language::Es => format!("Decodificador GPU: {}", hwdec),
            Language::En => format!("GPU decoder: {}", hwdec),
            Language::Fr => format!("Décodeur GPU : {}", hwdec),
        }
    }

    pub fn status_gpu_selected(&self, gpu: &str) -> String {
        let label = match gpu {
            "discrete" => match self {
                Language::Es => "Dedicada",
                Language::En => "Dedicated",
                Language::Fr => "Dédiée",
            },
            "integrated" => match self {
                Language::Es => "Integrada",
                Language::En => "Integrated",
                Language::Fr => "Intégrée",
            },
            _ => match self {
                Language::Es => "Automático",
                Language::En => "Auto",
                Language::Fr => "Auto",
            },
        };
        match self {
            Language::Es => format!("Tarjeta GPU: {}", label),
            Language::En => format!("GPU Card: {}", label),
            Language::Fr => format!("Carte graphique : {}", label),
        }
    }

    pub fn status_backend_selected(&self, backend: &str) -> String {
        match self {
            Language::Es => format!("Motor de fondo: {}", backend),
            Language::En => format!("Wallpaper backend: {}", backend),
            Language::Fr => format!("Moteur de fond d’écran : {}", backend),
        }
    }

    pub fn status_rotation_media_filter(&self, filter: &str) -> &'static str {
        match filter {
            "live" => match self {
                Language::Es => "Rotación limitada a fondos animados",
                Language::En => "Rotation limited to live wallpapers",
                Language::Fr => "Rotation limitée aux fonds animés",
            },
            "static" => match self {
                Language::Es => "Rotación limitada a fondos estáticos",
                Language::En => "Rotation limited to static wallpapers",
                Language::Fr => "Rotation limitée aux fonds statiques",
            },
            _ => match self {
                Language::Es => "Rotación incluye fondos animados y estáticos",
                Language::En => "Rotation includes live and static wallpapers",
                Language::Fr => "La rotation inclut les fonds animés et statiques",
            },
        }
    }

    pub fn status_pause_desktop_managed(&self) -> &'static str {
        match self {
            Language::Es => "La pausa la controla el escritorio con este motor",
            Language::En => "Playback pause is controlled by the desktop with this backend",
            Language::Fr => "La pause est contrôlée par le bureau avec ce moteur",
        }
    }

    pub fn kde_plugin_fallback_toast(&self) -> &'static str {
        match self {
            Language::Es => "Instala el componente Plasma de Aura para reproducir vídeos.",
            Language::En => "Install Aura's Plasma component to play videos.",
            Language::Fr => "Installez le composant Plasma d’Aura pour lire les vidéos.",
        }
    }

    pub fn kde_plugin_install_action(&self) -> &'static str {
        match self {
            Language::Es => "Instalar componente",
            Language::En => "Install component",
            Language::Fr => "Installer le composant",
        }
    }

    pub fn status_interval_selected(&self, interval: u64) -> String {
        match self {
            Language::Es => format!("Intervalo de rotación: {} min", interval),
            Language::En => format!("Rotation interval: {} min", interval),
            Language::Fr => format!("Intervalle de rotation : {} min", interval),
        }
    }

    pub fn status_rotation_order_selected(&self, order: &str) -> String {
        match self {
            Language::Es => format!(
                "Orden de rotación: {}",
                if order == "random" {
                    "Aleatorio"
                } else {
                    "Secuencial"
                }
            ),
            Language::En => format!(
                "Rotation order: {}",
                if order == "random" {
                    "Random"
                } else {
                    "Sequential"
                }
            ),
            Language::Fr => format!(
                "Ordre de rotation : {}",
                if order == "random" {
                    "Aléatoire"
                } else {
                    "Séquentiel"
                }
            ),
        }
    }

    pub fn status_pause_battery_enabled(&self) -> &'static str {
        match self {
            Language::Es => "Ahorro de batería activado",
            Language::En => "Battery saver enabled",
            Language::Fr => "Économie d’énergie activée",
        }
    }

    pub fn status_pause_battery_disabled(&self) -> &'static str {
        match self {
            Language::Es => "Ahorro de batería desactivado",
            Language::En => "Battery saver disabled",
            Language::Fr => "Économie d’énergie désactivée",
        }
    }

    pub fn settings_rotation_title(&self) -> &'static str {
        match self {
            Language::Es => "Rotación Automática de Fondos",
            Language::En => "Playlist Auto-Rotation",
            Language::Fr => "Rotation automatique des fonds d’écran",
        }
    }

    pub fn settings_rotation_desc(&self) -> &'static str {
        match self {
            Language::Es => "Cambia periódicamente de fondo entre los elementos de la biblioteca",
            Language::En => "Periodically switch wallpapers from your library collection",
            Language::Fr => {
                "Changer périodiquement de fond d’écran parmi ceux de votre bibliothèque"
            }
        }
    }

    pub fn settings_rotation_per_monitor_toggle(&self) -> &'static str {
        match self {
            Language::Es => "Una imagen distinta en cada pantalla",
            Language::En => "A different image on each screen",
            Language::Fr => "Une image différente sur chaque écran",
        }
    }

    pub fn settings_rotation_per_monitor_hint(&self, on: bool) -> &'static str {
        match (self, on) {
            (Language::Es, true) => "Cada cambio (automático o con «Siguiente») pone una imagen distinta en cada pantalla.",
            (Language::Es, false) => "Cada cambio pone la misma imagen en la pantalla elegida en la biblioteca («Establecer fondo en»).",
            (Language::En, true) => "Every change (automatic or the Next button) puts a different image on each screen.",
            (Language::En, false) => "Every change puts the same image on the screen chosen in the Library (\"Set wallpaper on\").",
            (Language::Fr, true) => "Chaque changement (automatique ou bouton Suivant) met une image différente sur chaque écran.",
            (Language::Fr, false) => "Chaque changement met la même image sur l'écran choisi dans la bibliothèque (« Définir le fond sur »).",
        }
    }

    pub fn status_rotation_per_monitor(&self, on: bool) -> &'static str {
        match (self, on) {
            (Language::Es, true) => "Cada pantalla tendrá su propia imagen.",
            (Language::Es, false) => "Cada cambio usa una sola imagen.",
            (Language::En, true) => "Each screen will get its own image.",
            (Language::En, false) => "Each change uses one image.",
            (Language::Fr, true) => "Chaque écran aura sa propre image.",
            (Language::Fr, false) => "Chaque changement utilise une seule image.",
        }
    }

    pub fn settings_rotation_toggle(&self) -> &'static str {
        match self {
            Language::Es => "Activar rotación automática",
            Language::En => "Enable automatic rotation",
            Language::Fr => "Activer la rotation automatique",
        }
    }

    pub fn status_rotation_enabled(&self) -> &'static str {
        match self {
            Language::Es => "Rotación automática activada",
            Language::En => "Automatic rotation enabled",
            Language::Fr => "Rotation automatique activée",
        }
    }

    pub fn status_rotation_disabled(&self) -> &'static str {
        match self {
            Language::Es => "Rotación automática desactivada",
            Language::En => "Automatic rotation disabled",
            Language::Fr => "Rotation automatique désactivée",
        }
    }

    pub fn settings_interval_label(&self) -> &'static str {
        match self {
            Language::Es => "Intervalo de cambio:",
            Language::En => "Switch Interval:",
            Language::Fr => "Intervalle de changement :",
        }
    }

    pub fn settings_interval_custom_label(&self) -> &'static str {
        match self {
            Language::Es => "Personalizado:",
            Language::En => "Custom:",
            Language::Fr => "Personnalisé :",
        }
    }

    pub fn settings_interval_custom_placeholder(&self) -> &'static str {
        match self {
            Language::Es => "ej. 45",
            Language::En => "e.g. 45",
            Language::Fr => "ex. : 45",
        }
    }

    pub fn settings_interval_mins_unit(&self) -> &'static str {
        match self {
            Language::Es => "min",
            Language::En => "min",
            Language::Fr => "min",
        }
    }

    pub fn settings_interval_apply(&self) -> &'static str {
        match self {
            Language::Es => "Aplicar",
            Language::En => "Apply",
            Language::Fr => "Appliquer",
        }
    }

    pub fn status_interval_invalid(&self) -> &'static str {
        match self {
            Language::Es => "El intervalo debe ser un número entre 1 y 1440 minutos",
            Language::En => "Interval must be a number between 1 and 1440 minutes",
            Language::Fr => "L’intervalle doit être un nombre compris entre 1 et 1 440 minutes",
        }
    }

    pub fn settings_order_label(&self) -> &'static str {
        match self {
            Language::Es => "Orden de reproducción:",
            Language::En => "Playback Order:",
            Language::Fr => "Ordre de lecture :",
        }
    }

    pub fn settings_order_random(&self) -> &'static str {
        match self {
            Language::Es => "Aleatorio",
            Language::En => "Random",
            Language::Fr => "Aléatoire",
        }
    }

    pub fn settings_order_seq(&self) -> &'static str {
        match self {
            Language::Es => "Secuencial",
            Language::En => "Sequential",
            Language::Fr => "Séquentiel",
        }
    }

    pub fn settings_rotation_source_label(&self) -> &'static str {
        match self {
            Language::Es => "Fondos a rotar:",
            Language::En => "Wallpapers to rotate:",
            Language::Fr => "Fonds d’écran à faire tourner :",
        }
    }

    pub fn settings_rotation_source_all(&self) -> &'static str {
        match self {
            Language::Es => "Toda la biblioteca",
            Language::En => "All wallpapers",
            Language::Fr => "Tous les fonds d’écran",
        }
    }

    pub fn settings_rotation_source_favs(&self) -> &'static str {
        match self {
            Language::Es => "Solo favoritos",
            Language::En => "Only favorites",
            Language::Fr => "Favoris uniquement",
        }
    }

    pub fn settings_rotation_favs_empty_hint(&self) -> &'static str {
        match self {
            Language::Es => "⚠️ No tienes favoritos guardados. Se rotará toda la biblioteca que coincida con los filtros hasta que marques fondos con el corazón.",
            Language::En => "⚠️ No favorites saved yet. All wallpapers matching the filters will cycle until you mark favorites with the heart.",
            Language::Fr => "⚠️ Aucun favori enregistré pour le moment. Tous les fonds correspondant aux filtres défileront jusqu’à ce que vous en marquiez comme favoris avec le cœur.",
        }
    }

    pub fn settings_rotation_favs_active_hint(&self, count: usize) -> String {
        match self {
            Language::Es => format!("✓ Rotando únicamente entre tus {} fondos favoritos.", count),
            Language::En => format!("✓ Cycling only between your {} favorite wallpapers.", count),
            Language::Fr => format!(
                "✓ Rotation uniquement entre vos {} fonds d’écran favoris.",
                count
            ),
        }
    }

    pub fn settings_rotation_media_lbl(&self) -> &'static str {
        match self {
            Language::Es => "Tipo de fondo:",
            Language::En => "Wallpaper type:",
            Language::Fr => "Type de fond :",
        }
    }

    pub fn settings_rotation_media_all(&self) -> &'static str {
        match self {
            Language::Es => "Todos",
            Language::En => "All",
            Language::Fr => "Tous",
        }
    }

    pub fn settings_rotation_media_live(&self) -> &'static str {
        match self {
            Language::Es => "Animados",
            Language::En => "Live",
            Language::Fr => "Animés",
        }
    }

    pub fn settings_rotation_media_static(&self) -> &'static str {
        match self {
            Language::Es => "Estáticos",
            Language::En => "Static",
            Language::Fr => "Statiques",
        }
    }

    pub fn settings_rotation_pool_count(&self, count: usize) -> String {
        match self {
            Language::Es => format!("Se rotará entre {} fondos que coinciden con los filtros.", count),
            Language::En => format!("Rotation will cycle through {} matching wallpapers.", count),
            Language::Fr => format!("La rotation utilisera {} fonds correspondant aux filtres.", count),
        }
    }

    pub fn settings_rotation_pool_empty(&self) -> &'static str {
        match self {
            Language::Es => "⚠️ Ningún fondo coincide con esta combinación. La rotación permanecerá en pausa hasta que añadas fondos o cambies el filtro.",
            Language::En => "⚠️ No wallpapers match this combination. Rotation stays idle until you add wallpapers or change the filter.",
            Language::Fr => "⚠️ Aucun fond ne correspond à cette combinaison. La rotation reste inactive jusqu’à l’ajout de fonds ou un changement de filtre.",
        }
    }

    pub fn status_rotation_source_all(&self) -> &'static str {
        match self {
            Language::Es => "Rotación configurada: toda la biblioteca",
            Language::En => "Rotation set: all wallpapers",
            Language::Fr => "Rotation configurée : tous les fonds d’écran",
        }
    }

    pub fn status_rotation_source_favs(&self) -> &'static str {
        match self {
            Language::Es => "Rotación configurada: solo favoritos",
            Language::En => "Rotation set: only favorites",
            Language::Fr => "Rotation configurée : favoris uniquement",
        }
    }

    pub fn status_favs_rotation_started(&self, mins: u64) -> String {
        match self {
            Language::Es => format!("Rotación de favoritos activada (cada {} min)", mins),
            Language::En => format!("Favorites rotation enabled (every {} min)", mins),
            Language::Fr => format!("Rotation des favoris activée (toutes les {} min)", mins),
        }
    }

    pub fn library_favs_rotation_title(&self) -> &'static str {
        match self {
            Language::Es => "Rotación de Favoritos",
            Language::En => "Favorites Rotation",
            Language::Fr => "Rotation des favoris",
        }
    }

    pub fn library_favs_banner_desc_idle(&self, count: usize) -> String {
        match self {
            Language::Es => format!(
                "Reproduce automáticamente solo tus {} fondos favoritos en bucle",
                count
            ),
            Language::En => format!(
                "Automatically cycle only through your {} favorite wallpapers",
                count
            ),
            Language::Fr => format!(
                "Faire défiler automatiquement uniquement vos {} fonds d’écran favoris",
                count
            ),
        }
    }

    pub fn library_favs_banner_desc_active(
        &self,
        count: usize,
        interval: u64,
        is_random: bool,
    ) -> String {
        let order_str = if is_random {
            match self {
                Language::Es => "Aleatorio",
                Language::En => "Random",
                Language::Fr => "Aléatoire",
            }
        } else {
            match self {
                Language::Es => "Secuencial",
                Language::En => "Sequential",
                Language::Fr => "Séquentiel",
            }
        };
        match self {
            Language::Es => format!(
                "Rotando {} favoritos: cada {} min • {}",
                count, interval, order_str
            ),
            Language::En => format!(
                "Rotating {} favorites: every {} min • {}",
                count, interval, order_str
            ),
            Language::Fr => format!(
                "Rotation de {} favoris : toutes les {} min • {}",
                count, interval, order_str
            ),
        }
    }

    pub fn library_favs_start_rotation(&self) -> &'static str {
        match self {
            Language::Es => "Rotar favoritos",
            Language::En => "Rotate favorites",
            Language::Fr => "Faire tourner les favoris",
        }
    }

    pub fn library_favs_stop_rotation(&self) -> &'static str {
        match self {
            Language::Es => "Detener rotación",
            Language::En => "Stop rotation",
            Language::Fr => "Arrêter la rotation",
        }
    }

    pub fn library_favs_rotation_settings(&self) -> &'static str {
        match self {
            Language::Es => "Ajustes de rotación",
            Language::En => "Rotation settings",
            Language::Fr => "Paramètres de rotation",
        }
    }

    pub fn settings_scaling_label(&self) -> &'static str {
        match self {
            Language::Es => "Ajuste de imagen",
            Language::En => "Image scaling",
            Language::Fr => "Mise à l’échelle",
        }
    }

    pub fn settings_hwdec_title(&self) -> &'static str {
        match self {
            Language::Es => "Aceleración de Hardware (GPU)",
            Language::En => "Hardware Acceleration (GPU)",
            Language::Fr => "Accélération matérielle (GPU)",
        }
    }

    pub fn settings_hwdec_desc(&self) -> &'static str {
        match self {
            Language::Es => "Configura el decodificador de video para mpv (VA-API / NVDEC)",
            Language::En => "Configure the video hardware decoder for mpv (VA-API / NVDEC)",
            Language::Fr => "Configurer le décodeur matériel vidéo de mpv (VA-API / NVDEC)",
        }
    }

    pub fn settings_gpu_card_title(&self) -> &'static str {
        match self {
            Language::Es => "Adaptador Gráfico (GPU)",
            Language::En => "Graphics Adapter (GPU)",
            Language::Fr => "Adaptateur graphique (GPU)",
        }
    }

    pub fn settings_gpu_card_desc(&self) -> &'static str {
        match self {
            Language::Es => "Selecciona qué tarjeta gráfica ejecuta el renderizado en portátiles con gráficos híbridos (Intel / AMD / NVIDIA)",
            Language::En => "Select which graphics card renders video on notebooks with hybrid graphics (Intel / AMD / NVIDIA)",
            Language::Fr => "Sélectionnez la carte graphique utilisée pour le rendu vidéo sur les ordinateurs portables à graphiques hybrides (Intel / AMD / NVIDIA)",
        }
    }

    pub fn settings_gpu_auto(&self) -> &'static str {
        match self {
            Language::Es => "Automático",
            Language::En => "Auto",
            Language::Fr => "Auto",
        }
    }

    pub fn settings_gpu_integrated(&self) -> &'static str {
        match self {
            Language::Es => "Integrada (Ahorro)",
            Language::En => "Integrated (Power Saver)",
            Language::Fr => "Intégrée (économie d’énergie)",
        }
    }

    pub fn settings_gpu_discrete(&self) -> &'static str {
        match self {
            Language::Es => "Dedicada (Rendimiento)",
            Language::En => "Dedicated (Performance)",
            Language::Fr => "Dédiée (performances)",
        }
    }

    pub fn settings_battery_title(&self) -> &'static str {
        match self {
            Language::Es => "Ahorro de Batería en Portátiles",
            Language::En => "Laptop Battery Saver",
            Language::Fr => "Économie d’énergie sur batterie",
        }
    }

    pub fn settings_battery_desc(&self) -> &'static str {
        match self {
            Language::Es => "Suspende automáticamente la reproducción al usar la batería del portátil",
            Language::En => "Automatically suspend playback when running on laptop battery",
            Language::Fr => "Suspendre automatiquement la lecture lorsque l’ordinateur portable fonctionne sur batterie",
        }
    }

    pub fn status_battery_paused(&self) -> &'static str {
        match self {
            Language::Es => "Ahorro de batería: Fondo pausado (0% GPU)",
            Language::En => "Battery saver: Wallpaper paused (0% GPU)",
            Language::Fr => "Économie d’énergie : fond d’écran en pause (0 % GPU)",
        }
    }

    pub fn status_battery_resumed(&self) -> &'static str {
        match self {
            Language::Es => "Alimentación por CA conectada: Fondo reanudado",
            Language::En => "AC power connected: Wallpaper resumed",
            Language::Fr => "Alimentation secteur connectée : lecture du fond d’écran reprise",
        }
    }

    #[allow(dead_code)]
    pub fn bar_volume(&self) -> &'static str {
        match self {
            Language::Es => "Volumen",
            Language::En => "Volume",
            Language::Fr => "Volume",
        }
    }

    // --- Quick Switcher HUD Settings ---
    pub fn settings_switcher_title(&self) -> &'static str {
        match self {
            Language::Es => "Selector Rápido HUD",
            Language::En => "Quick Switcher HUD",
            Language::Fr => "HUD de sélection rapide",
        }
    }

    pub fn settings_switcher_desc(&self) -> &'static str {
        match self {
            Language::Es => "Ventana emergente minimalista centrada para cambiar fondos al instante",
            Language::En => "Minimalist centered popup window to switch wallpapers instantly",
            Language::Fr => "Fenêtre contextuelle minimaliste centrée pour changer instantanément de fond d’écran",
        }
    }

    pub fn settings_switcher_tray_click_label(&self) -> &'static str {
        match self {
            Language::Es => "Clic en el icono de la barra:",
            Language::En => "Panel icon click action:",
            Language::Fr => "Action au clic sur l’icône du panneau :",
        }
    }

    pub fn settings_switcher_tray_opt_switcher(&self) -> &'static str {
        match self {
            Language::Es => "Selector Rápido HUD",
            Language::En => "Quick Switcher HUD",
            Language::Fr => "HUD de sélection rapide",
        }
    }

    pub fn settings_switcher_tray_opt_main(&self) -> &'static str {
        match self {
            Language::Es => "Ventana Principal",
            Language::En => "Main Window",
            Language::Fr => "Fenêtre principale",
        }
    }

    pub fn settings_switcher_filter_label(&self) -> &'static str {
        match self {
            Language::Es => "Fondos en el carrusel:",
            Language::En => "Wallpapers in carousel:",
            Language::Fr => "Fonds d’écran dans le carrousel :",
        }
    }

    pub fn settings_switcher_filter_all(&self) -> &'static str {
        match self {
            Language::Es => "Toda la biblioteca",
            Language::En => "All wallpapers",
            Language::Fr => "Tous les fonds d’écran",
        }
    }

    pub fn settings_switcher_filter_favs(&self) -> &'static str {
        match self {
            Language::Es => "Solo favoritos",
            Language::En => "Only favorites",
            Language::Fr => "Favoris uniquement",
        }
    }

    pub fn settings_switcher_shortcut_title(&self) -> &'static str {
        match self {
            Language::Es => "Atajo global de teclado",
            Language::En => "Global keyboard shortcut",
            Language::Fr => "Raccourci clavier global",
        }
    }

    pub fn settings_switcher_shortcut_desc(&self) -> &'static str {
        match self {
            Language::Es => "Crea un atajo en los ajustes de teclado, asigna una combinación y pega este comando. En AppImage se muestra la ruta de la imagen.",
            Language::En => "Create a keyboard shortcut, assign a key combination, and paste this command. AppImage shows the image path.",
            Language::Fr => "Créez un raccourci clavier, choisissez une combinaison et collez cette commande. AppImage affiche le chemin de l’image.",
        }
    }

    pub fn settings_section_integration(&self) -> &'static str {
        match self {
            Language::Es => "Integración Niri / DMS",
            Language::En => "Niri / DMS integration",
            Language::Fr => "Intégration Niri / DMS",
        }
    }

    pub fn settings_integration_desc(&self) -> &'static str {
        match self {
            Language::Es => "Aura detecta Niri y DMS sin depender de ellos. Niri conserva el control de la posición de la ventana.",
            Language::En => "Aura detects Niri and DMS without depending on them. Niri keeps ownership of window placement.",
            Language::Fr => "Aura détecte Niri et DMS sans en dépendre. Niri conserve le placement des fenêtres.",
        }
    }

    pub fn settings_integration_niri_ok(&self) -> &'static str {
        match self {
            Language::Es => "Niri detectado: layout, escala y rotación reales",
            Language::En => "Niri detected: real layout, scale and rotation",
            Language::Fr => "Niri détecté : disposition, échelle et rotation réelles",
        }
    }

    pub fn settings_integration_niri_missing(&self) -> &'static str {
        match self {
            Language::Es => "Niri no detectado (se usa la detección genérica de salidas)",
            Language::En => "Niri not detected (generic output detection is used)",
            Language::Fr => "Niri non détecté (détection générique des sorties)",
        }
    }

    pub fn settings_integration_dms_ok(&self) -> &'static str {
        match self {
            Language::Es => "DMS / Quickshell detectado",
            Language::En => "DMS / Quickshell detected",
            Language::Fr => "DMS / Quickshell détecté",
        }
    }

    pub fn settings_integration_dms_missing(&self) -> &'static str {
        match self {
            Language::Es => "DMS no detectado",
            Language::En => "DMS not detected",
            Language::Fr => "DMS non détecté",
        }
    }

    pub fn settings_integration_underlay(&self) -> &'static str {
        match self {
            Language::Es => "Sincronizar póster en la capa DMS (best-effort)",
            Language::En => "Sync poster in the DMS layer (best-effort)",
            Language::Fr => "Synchroniser l’affiche dans la couche DMS (best-effort)",
        }
    }

    pub fn settings_integration_underlay_desc(&self) -> &'static str {
        match self {
            Language::Es => "En Niri, Aura comparte la imagen o un fotograma del vídeo con DMS para el fondo de sus superficies translúcidas.",
            Language::En => "On Niri, Aura shares the image or a video still with DMS for the background of its translucent surfaces.",
            Language::Fr => "Sous Niri, Aura transmet à DMS l’image ou une image extraite du fond vidéo pour l’arrière-plan de ses surfaces translucides.",
        }
    }

    pub fn settings_integration_copy_rule(&self) -> &'static str {
        match self {
            Language::Es => "Copiar layer-rule",
            Language::En => "Copy layer-rule",
            Language::Fr => "Copier la layer-rule",
        }
    }

    pub fn settings_integration_copy_window_rule(&self) -> &'static str {
        match self {
            Language::Es => "Copiar window-rule",
            Language::En => "Copy window-rule",
            Language::Fr => "Copier la window-rule",
        }
    }

    pub fn settings_integration_copy_shortcuts(&self) -> &'static str {
        match self {
            Language::Es => "Copiar atajos",
            Language::En => "Copy shortcuts",
            Language::Fr => "Copier les raccourcis",
        }
    }

    pub fn settings_integration_copy_autostart(&self) -> &'static str {
        match self {
            Language::Es => "Copiar autostart",
            Language::En => "Copy autostart",
            Language::Fr => "Copier l’autostart",
        }
    }

    pub fn settings_switcher_copy_cmd(&self) -> &'static str {
        match self {
            Language::Es => "Copiar comando",
            Language::En => "Copy command",
            Language::Fr => "Copier la commande",
        }
    }

    pub fn settings_switcher_copied(&self) -> &'static str {
        match self {
            Language::Es => "Comando copiado al portapapeles: aura switcher",
            Language::En => "Command copied to clipboard: aura switcher",
            Language::Fr => "Commande copiée dans le presse-papiers : aura switcher",
        }
    }

    pub fn settings_switcher_position_label(&self) -> &'static str {
        match self {
            Language::Es => "Posición en pantalla:",
            Language::En => "Screen position:",
            Language::Fr => "Position à l’écran :",
        }
    }

    pub fn settings_switcher_pos_top(&self) -> &'static str {
        match self {
            Language::Es => "Arriba",
            Language::En => "Top",
            Language::Fr => "Haut",
        }
    }

    pub fn settings_switcher_pos_bottom(&self) -> &'static str {
        match self {
            Language::Es => "Abajo",
            Language::En => "Bottom",
            Language::Fr => "Bas",
        }
    }

    pub fn settings_switcher_pos_left(&self) -> &'static str {
        match self {
            Language::Es => "Izquierda",
            Language::En => "Left",
            Language::Fr => "Gauche",
        }
    }

    pub fn settings_switcher_pos_right(&self) -> &'static str {
        match self {
            Language::Es => "Derecha",
            Language::En => "Right",
            Language::Fr => "Droite",
        }
    }

    pub fn settings_switcher_style_label(&self) -> &'static str {
        match self {
            Language::Es => "Estilo del HUD:",
            Language::En => "HUD Style:",
            Language::Fr => "Style du HUD :",
        }
    }

    pub fn settings_switcher_style_classic(&self) -> &'static str {
        match self {
            Language::Es => "Clásico",
            Language::En => "Classic",
            Language::Fr => "Classique",
        }
    }

    pub fn settings_switcher_style_cinematic(&self) -> &'static str {
        match self {
            Language::Es => "Cinemático",
            Language::En => "Cinematic",
            Language::Fr => "Cinématique",
        }
    }

    pub fn settings_switcher_style_cinematic_desc(&self) -> &'static str {
        match self {
            Language::Es => {
                "Carrusel inmersivo a pantalla completa con tarjetas inclinadas y efecto coverflow"
            }
            Language::En => "Fullscreen immersive carousel with skewed cards and coverflow effect",
            Language::Fr => {
                "Carrousel immersif en plein écran avec cartes inclinées et effet coverflow"
            }
        }
    }

    pub fn settings_switcher_style_honeycomb(&self) -> &'static str {
        match self {
            Language::Es => "Panal de Abeja",
            Language::En => "Honeycomb",
            Language::Fr => "Nid d’abeilles",
        }
    }

    pub fn settings_switcher_style_honeycomb_desc(&self) -> &'static str {
        match self {
            Language::Es => {
                "Malla hexagonal panorámica con miniaturas optimizadas y desplazamiento fluido"
            }
            Language::En => {
                "Panoramic hexagonal mesh with optimized thumbnails and fluid scrolling"
            }
            Language::Fr => {
                "Grille hexagonale panoramique avec miniatures optimisées et défilement fluide"
            }
        }
    }

    #[allow(dead_code)]
    pub fn switcher_cinematic_nav_hint(&self) -> &'static str {
        match self {
            Language::Es => {
                "← → Navegar  ·  Enter Aplicar  ·  Espacio Pausa  ·  F Favorito  ·  Esc Salir"
            }
            Language::En => {
                "← → Navigate  ·  Enter Apply  ·  Space Pause  ·  F Favorite  ·  Esc Exit"
            }
            Language::Fr => {
                "← → Naviguer  ·  Entrée Appliquer  ·  Espace Pause  ·  F Favori  ·  Échap Quitter"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_from_code() {
        assert_eq!(Language::from_code("es"), Language::Es);
        assert_eq!(Language::from_code("ES"), Language::Es);
        assert_eq!(Language::from_code("spanish"), Language::Es);
        assert_eq!(Language::from_code("español"), Language::Es);
        assert_eq!(Language::from_code("en"), Language::En);
        assert_eq!(Language::from_code("EN"), Language::En);
        assert_eq!(Language::from_code("english"), Language::En);
        assert_eq!(Language::from_code("fr"), Language::Fr);
        assert_eq!(Language::from_code("FR"), Language::Fr);
        assert_eq!(Language::from_code("french"), Language::Fr);
        assert_eq!(Language::from_code("français"), Language::Fr);
        assert_eq!(Language::from_code(""), Language::En);
    }

    #[test]
    fn test_language_code() {
        assert_eq!(Language::Es.code(), "es");
        assert_eq!(Language::En.code(), "en");
        assert_eq!(Language::Fr.code(), "fr");
    }

    #[test]
    fn test_translations_non_empty() {
        for lang in &[Language::Es, Language::En, Language::Fr] {
            assert!(!lang.nav_library().is_empty());
            assert!(!lang.nav_explore().is_empty());
            assert!(!lang.nav_monitors().is_empty());
            assert!(!lang.nav_effects().is_empty());
            assert!(!lang.nav_lyrics().is_empty());
            assert!(!lang.nav_settings().is_empty());
            assert!(!lang.nav_about().is_empty());
            assert!(!lang.header_add_video().is_empty());
            assert!(!lang.header_add_folder().is_empty());
            assert!(!lang.library_search_placeholder().is_empty());
            assert!(!lang.library_empty_title().is_empty());
            assert!(!lang.settings_title().is_empty());
            assert!(!lang.about_tagline().is_empty());
            assert!(!lang.about_contributors_title().is_empty());
            assert!(!lang.about_contributors_loading().is_empty());
            assert!(!lang.about_contributors_unavailable().is_empty());
            assert!(!lang.about_contributors_empty().is_empty());
            assert!(!lang.about_contributors_view_github().is_empty());
            assert!(!lang.about_contributors_more(1).is_empty());
            assert!(!lang.about_contributors_more(3).is_empty());
            assert!(!lang.tray_switcher().is_empty());
            assert!(!lang.tray_open().is_empty());
            assert!(!lang.tray_status_paused().is_empty());
            assert!(!lang.tray_quit().is_empty());
            assert!(!lang.status_paused().is_empty());
            assert!(!lang.status_resumed().is_empty());
            assert!(!lang.explore_btn_load_more().is_empty());
            assert!(!lang.explore_btn_loading_more().is_empty());
            assert!(!lang.explore_search_placeholder().is_empty());
            assert!(!lang.explore_cat_all().is_empty());
            assert!(!lang.explore_cat_anime().is_empty());
            assert!(!lang.explore_cat_general().is_empty());
            assert!(!lang.explore_sort_top().is_empty());
            assert!(!lang.explore_sort_hot().is_empty());
            assert!(!lang.explore_sort_random().is_empty());
            assert!(!lang.explore_source_minimalistic().is_empty());
            assert!(!lang.explore_source_motionbgs().is_empty());
            assert!(!lang.explore_source_livewallpapers4free().is_empty());
            assert!(!lang.explore_livewallpapers4free_subtitle().is_empty());
            assert!(!lang.explore_search_livewallpapers4free_placeholder().is_empty());
            for (slug, _) in crate::online::livewallpapers4free::CATEGORIES {
                assert!(!lang.explore_livewallpapers4free_category(slug).is_empty());
            }
            for (key, _) in crate::online::livewallpapers4free::RESOLUTIONS {
                assert!(!lang.explore_livewallpapers4free_resolution_chip(key).is_empty());
            }
            assert!(!lang.explore_btn_cancel().is_empty());
            assert!(!lang.explore_motionbgs_subtitle().is_empty());
            assert!(!lang.explore_search_motionbgs_placeholder().is_empty());
            assert!(!lang.explore_cat_games().is_empty());
            assert!(!lang.explore_cat_nature().is_empty());
            assert!(!lang.explore_cat_space().is_empty());
            assert!(!lang.explore_cat_cars().is_empty());
            assert!(!lang.explore_cat_superhero().is_empty());
            assert!(!lang.explore_cat_fantasy().is_empty());
            assert!(!lang.explore_cat_technology().is_empty());
            assert!(!lang.explore_minimalistic_subtitle().is_empty());
            assert!(!lang.explore_search_minimal_placeholder().is_empty());
            assert!(!lang.library_filter_all().is_empty());
            assert!(!lang.library_filter_live().is_empty());
            assert!(!lang.library_filter_static().is_empty());
            assert!(!lang.library_filter_downloaded().is_empty());
            assert!(!lang.library_filter_empty().is_empty());
            assert!(!lang.library_btn_delete().is_empty());
            assert!(!lang.library_deleted_toast().is_empty());
            assert!(!lang.explore_res_all().is_empty());
            assert!(!lang.explore_res_4k().is_empty());
            assert!(!lang.explore_res_2k().is_empty());
            assert!(!lang.explore_res_ultrawide().is_empty());
            assert!(!lang.library_btn_remove_custom().is_empty());
            assert!(!lang.library_btn_delete_download().is_empty());
            assert!(!lang.library_btn_refresh().is_empty());
            assert!(!lang.library_removed_toast().is_empty());
            assert!(!lang.library_hidden_toast().is_empty());
            assert!(!lang.library_delete_failed("x.mp4", "denied").is_empty());
            assert!(!lang.library_target_output_label().is_empty());
            assert!(!lang.monitors_apply_to_this().is_empty());
            assert!(!lang.monitors_all_displays().is_empty());
            assert!(!lang.monitors_target_active().is_empty());
            assert!(!lang.scaling_fit().is_empty());
            assert!(!lang.scaling_fill().is_empty());
            assert!(!lang.scaling_stretch().is_empty());
            assert!(!lang.status_pause_battery_enabled().is_empty());
            assert!(!lang.status_pause_battery_disabled().is_empty());
            assert!(!lang.settings_rotation_title().is_empty());
            assert!(!lang.settings_rotation_desc().is_empty());
            assert!(!lang.settings_rotation_toggle().is_empty());
            assert!(!lang.settings_interval_label().is_empty());
            assert!(!lang.settings_interval_custom_label().is_empty());
            assert!(!lang.settings_interval_custom_placeholder().is_empty());
            assert!(!lang.settings_interval_mins_unit().is_empty());
            assert!(!lang.settings_interval_apply().is_empty());
            assert!(!lang.status_interval_invalid().is_empty());
            assert!(!lang.settings_order_label().is_empty());
            assert!(!lang.settings_order_random().is_empty());
            assert!(!lang.settings_order_seq().is_empty());
            assert!(!lang.settings_rotation_source_label().is_empty());
            assert!(!lang.settings_rotation_source_all().is_empty());
            assert!(!lang.settings_rotation_source_favs().is_empty());
            assert!(!lang.settings_rotation_favs_empty_hint().is_empty());
            assert!(!lang.status_rotation_source_all().is_empty());
            assert!(!lang.status_rotation_source_favs().is_empty());
            assert!(!lang.library_favs_rotation_title().is_empty());
            assert!(!lang.library_favs_banner_desc_idle(1).is_empty());
            assert!(!lang.library_favs_start_rotation().is_empty());
            assert!(!lang.library_favs_stop_rotation().is_empty());
            assert!(!lang.library_favs_rotation_settings().is_empty());
            assert!(!lang.settings_hwdec_title().is_empty());
            assert!(!lang.settings_hwdec_desc().is_empty());
            assert!(!lang.settings_gpu_card_title().is_empty());
            assert!(!lang.settings_gpu_card_desc().is_empty());
            assert!(!lang.settings_gpu_auto().is_empty());
            assert!(!lang.settings_gpu_integrated().is_empty());
            assert!(!lang.settings_gpu_discrete().is_empty());
            assert!(!lang.status_gpu_selected("discrete").is_empty());
            assert!(!lang.settings_battery_title().is_empty());
            assert!(!lang.settings_battery_desc().is_empty());
            assert!(!lang.status_battery_paused().is_empty());
            assert!(!lang.status_battery_resumed().is_empty());
            assert!(!lang.settings_auto_pause().is_empty());
            assert!(!lang.settings_auto_pause_desc().is_empty());
            assert!(!lang.settings_performance_desc().is_empty());
            assert!(!lang.settings_smart_pause_desc().is_empty());
            assert!(!lang.settings_auto_pause_disabled_hint().is_empty());
            assert!(!lang.settings_auto_pause_unavailable_hint().is_empty());
            assert!(!lang.settings_auto_pause_status_paused().is_empty());
            assert!(!lang.settings_auto_pause_status_playing().is_empty());
            assert!(!lang.settings_auto_pause_status_overridden().is_empty());
            assert!(!lang.settings_auto_pause_status_paused_other().is_empty());
            assert!(!lang.settings_auto_pause_platform_cosmic().is_empty());
            assert!(!lang.settings_auto_pause_platform_niri().is_empty());
            assert!(!lang.settings_auto_pause_platform_kde().is_empty());
            assert!(!lang.settings_auto_pause_platform_kde_no_dbus().is_empty());
            assert!(!lang.settings_auto_pause_platform_kde_missing().is_empty());
            assert!(!lang.settings_auto_pause_platform_gnome().is_empty());
            assert!(!lang.settings_auto_pause_platform_mpvpaper_wlroots().is_empty());
            assert!(!lang.settings_auto_pause_platform_mpvpaper().is_empty());
            assert!(!lang.settings_auto_pause_platform_static().is_empty());
            for mode in [
                crate::config::AutoPauseMode::Full,
                crate::config::AutoPauseMode::Maximized,
                crate::config::AutoPauseMode::Partial,
                crate::config::AutoPauseMode::AnyWindow,
            ] {
                assert!(!lang.auto_pause_mode_hint(mode).is_empty());
            }
            assert!(!lang.bar_volume().is_empty());
            assert!(!lang.bar_prev().is_empty());
            assert!(!lang.bar_next().is_empty());
            assert!(!lang.settings_switcher_title().is_empty());
            assert!(!lang.settings_switcher_desc().is_empty());
            assert!(!lang.settings_switcher_tray_click_label().is_empty());
            assert!(!lang.settings_switcher_tray_opt_switcher().is_empty());
            assert!(!lang.settings_switcher_tray_opt_main().is_empty());
            assert!(!lang.settings_switcher_filter_label().is_empty());
            assert!(!lang.settings_switcher_filter_all().is_empty());
            assert!(!lang.settings_switcher_filter_favs().is_empty());
            assert!(!lang.settings_switcher_shortcut_title().is_empty());
            assert!(!lang.settings_switcher_shortcut_desc().is_empty());
            assert!(!lang.settings_switcher_copy_cmd().is_empty());
            assert!(!lang.settings_switcher_copied().is_empty());
            assert!(!lang.settings_switcher_position_label().is_empty());
            assert!(!lang.settings_switcher_pos_top().is_empty());
            assert!(!lang.settings_switcher_pos_bottom().is_empty());
            assert!(!lang.settings_switcher_pos_left().is_empty());
            assert!(!lang.settings_switcher_pos_right().is_empty());
            assert!(!lang.settings_switcher_style_label().is_empty());
            assert!(!lang.settings_switcher_style_classic().is_empty());
            assert!(!lang.settings_switcher_style_cinematic().is_empty());
            assert!(!lang.settings_switcher_style_cinematic_desc().is_empty());
            assert!(!lang.settings_switcher_style_honeycomb().is_empty());
            assert!(!lang.settings_switcher_style_honeycomb_desc().is_empty());
            assert!(!lang.switcher_cinematic_nav_hint().is_empty());
            assert!(!lang.settings_effects_lyrics().is_empty());
            assert!(!lang.settings_effects_lyrics_desc().is_empty());
            assert!(!lang.settings_effects_lyrics_hint().is_empty());
            assert!(!lang.settings_effects_lyrics_gnome_ready().is_empty());
            assert!(!lang.settings_effects_lyrics_layer_ready().is_empty());
            assert!(!lang.settings_effects_lyrics_unavailable_saved().is_empty());
            assert!(!lang.settings_effects_lyrics_gnome_restart().is_empty());
            assert!(!lang.settings_effects_lyrics_unsupported().is_empty());
            assert!(!lang.settings_effects_lyrics_auto_pause().is_empty());
            assert!(!lang.settings_effects_lyrics_auto_pause_desc().is_empty());
            assert!(!lang.settings_effects_lyrics_parallax_notice().is_empty());
            assert!(!lang.settings_effects_lyrics_disable_parallax().is_empty());
            assert!(!lang.settings_effects_lyrics_switch_notice().is_empty());
            assert!(!lang.settings_effects_lyrics_switch_action().is_empty());
            assert!(!lang.settings_effects_parallax_switch_notice().is_empty());
            assert!(!lang.settings_effects_parallax_switch_action().is_empty());
            assert!(!lang.settings_effects_lyrics_preview_hint().is_empty());
            assert!(!lang.settings_effects_lyrics_reset().is_empty());
            for index in 0..9 {
                assert!(!lang.settings_effects_lyrics_preset(index).is_empty());
            }
            assert!(!lang.settings_effects_lyrics_size().is_empty());
            assert!(!lang.settings_effects_lyrics_width().is_empty());
            assert!(!lang.settings_effects_lyrics_position().is_empty());
            assert!(!lang.settings_effects_lyrics_offset().is_empty());
        }
    }

    #[test]
    fn test_contributors_strings() {
        assert_eq!(Language::Es.about_contributors_title(), "Hecho con ♥ por");
        assert_eq!(Language::En.about_contributors_title(), "Made with ♥ by");
        assert_eq!(Language::Fr.about_contributors_title(), "Fait avec ♥ par");
        assert_eq!(Language::Es.about_contributors_more(1), "y 1 colaborador más");
        assert_eq!(Language::Es.about_contributors_more(12), "y 12 colaboradores más");
        assert_eq!(Language::En.about_contributors_more(1), "and 1 other contributor");
        assert_eq!(Language::En.about_contributors_more(12), "and 12 other contributors");
        assert_eq!(Language::Fr.about_contributors_more(1), "et 1 autre contributeur");
        assert_eq!(Language::Fr.about_contributors_more(12), "et 12 autres contributeurs");
    }

    #[test]
    fn test_effects_spectrum_label() {
        assert_eq!(Language::Es.settings_effects_spectrum(), "Visualizador de audio");
        assert_eq!(Language::En.settings_effects_spectrum(), "Audio visualizer");
        assert_eq!(Language::Fr.settings_effects_spectrum(), "Visualiseur audio");
    }

    #[test]
    fn test_nav_lyrics_strings() {
        assert_eq!(Language::Es.nav_lyrics(), "Letras");
        assert_eq!(Language::En.nav_lyrics(), "Lyrics");
        assert_eq!(Language::Fr.nav_lyrics(), "Paroles");
    }

    #[test]
    fn test_effects_lyrics_strings() {
        assert_eq!(Language::Es.settings_effects_lyrics(), "Letras sincronizadas");
        assert_eq!(Language::En.settings_effects_lyrics(), "Synced lyrics");
        assert_eq!(Language::Fr.settings_effects_lyrics(), "Paroles synchronisées");
        assert_eq!(
            Language::En.settings_effects_lyrics_hint(),
            "Enable this option to show lyrics over the wallpaper."
        );
        assert_eq!(
            Language::Es.settings_effects_lyrics_hint(),
            "Activa esta opción para mostrar la letra sobre el fondo."
        );
        assert_eq!(
            Language::Fr.settings_effects_lyrics_hint(),
            "Activez cette option pour afficher les paroles sur le fond d’écran."
        );
        assert_eq!(
            Language::Es.settings_effects_lyrics_offset(),
            "Desfase de sincronización"
        );
        assert_eq!(Language::En.settings_effects_lyrics_reset(), "Reset");
        assert_eq!(Language::En.settings_effects_lyrics_preset(4), "Center");
        assert_eq!(Language::Es.settings_effects_lyrics_preset(0), "Arriba izq.");
        assert_eq!(Language::Fr.settings_effects_lyrics_preset(8), "Bas droite");
        assert_eq!(
            Language::En.settings_effects_lyrics_auto_pause(),
            "Pause when desktop is covered"
        );
        assert_eq!(
            Language::Es.settings_effects_lyrics_auto_pause(),
            "Pausar cuando el escritorio está cubierto"
        );
        assert!(Language::En
            .settings_effects_lyrics_unsupported()
            .contains("zwlr_layer_shell_v1"));
        assert!(Language::En
            .settings_effects_lyrics_layer_ready()
            .contains("layer-shell"));
    }

    #[test]
    fn test_dynamic_formatting() {
        assert_eq!(Language::Es.header_wallpapers_count(5), "(5 fondos)");
        assert_eq!(Language::En.header_wallpapers_count(5), "(5 wallpapers)");
        assert_eq!(Language::Fr.header_wallpapers_count(5), "(5 fonds d’écran)");
        assert!(Language::Es
            .status_applied("DP-1", "ocean.mp4")
            .contains("DP-1"));
        assert!(Language::En
            .status_applied("DP-1", "ocean.mp4")
            .contains("ocean.mp4"));
        assert_eq!(
            Language::Es.status_applied("*", "ocean.mp4"),
            "Fondo aplicado en todas las pantallas: ocean.mp4"
        );
        assert_eq!(
            Language::Es.status_output_selected("*"),
            "Todas las pantallas seleccionadas"
        );
        assert!(Language::Es.status_topology_updated(1).contains("1 pantalla"));
        assert!(Language::Es.status_topology_updated(2).contains("2 pantallas"));
        assert!(Language::Es
            .status_scaling_changed("DP-1", "fill")
            .contains("Rellenar"));
        assert!(Language::Es
            .about_version_info()
            .contains(crate::engine::DesktopEnvironment::detect().label()));
        assert!(Language::En
            .about_version_info()
            .contains(crate::engine::DesktopEnvironment::detect().label()));
        assert!(Language::Es.settings_autostart().contains("iniciar sesión"));
        assert!(Language::En.settings_autostart().contains("login"));
    }

    #[test]
    fn test_parse_language_locale_variants() {
        assert_eq!(parse_language("es_ES.UTF-8"), Some(Language::Es));
        assert_eq!(parse_language("en-US"), Some(Language::En));
        assert_eq!(parse_language("fr_FR@euro"), Some(Language::Fr));
        assert_eq!(parse_language("C"), None);
        assert_eq!(parse_language("POSIX"), None);
        assert_eq!(parse_language(""), None);
    }

    #[test]
    fn test_clean_language_titles() {
        assert_eq!(Language::Es.settings_lang_title(), "Idioma");
        assert_eq!(Language::En.settings_lang_title(), "Language");
        assert_eq!(Language::Fr.settings_lang_title(), "Langue");
        assert!(!Language::Es.settings_lang_title().contains('/'));
        assert!(!Language::En.settings_lang_title().contains('/'));
        assert!(!Language::Fr.settings_lang_title().contains('/'));
        assert_eq!(Language::Es.library_btn_load_more(), "Cargar más fondos");
        assert_eq!(Language::En.library_btn_load_more(), "Load more wallpapers");
        assert_eq!(
            Language::Fr.library_btn_load_more(),
            "Charger plus de fonds d’écran"
        );
    }
}
