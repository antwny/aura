use crate::app::{AuraApp, Message, SettingsCategory};
use crate::config::SwitcherStyle;
use crate::engine::DesktopEnvironment;
use cosmic::iced::{Alignment, Length};
use cosmic::widget;
use cosmic::Element;

fn nested_settings_container_class() -> cosmic::theme::Container<'static> {
    cosmic::theme::Container::custom(|theme| {
        let component = &theme.current_container().component;
        cosmic::iced::widget::container::Style {
            icon_color: Some(component.on.into()),
            text_color: Some(component.on.into()),
            background: None,
            border: cosmic::iced::Border {
                radius: theme.cosmic().corner_radii.radius_s.into(),
                ..Default::default()
            },
            shadow: Default::default(),
            snap: true,
        }
    })
}

fn switcher_style_preview(style: SwitcherStyle, selected: bool) -> String {
    let theme = cosmic::theme::active();
    let accent: cosmic::iced::Color = theme.cosmic().accent.base.into();
    let foreground = theme.cosmic().on_bg_color();
    let rgb = |red: f32, green: f32, blue: f32| {
        format!(
            "#{:02x}{:02x}{:02x}",
            (red.clamp(0.0, 1.0) * 255.0).round() as u8,
            (green.clamp(0.0, 1.0) * 255.0).round() as u8,
            (blue.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    };
    let accent_color = rgb(accent.r, accent.g, accent.b);
    let guide_color = rgb(foreground.red, foreground.green, foreground.blue);
    let cards = match style {
        SwitcherStyle::Classic => format!(
            "<rect x='7' y='25' width='146' height='50' rx='10' fill='{guide_color}' fill-opacity='.09'/>\
             <rect x='17' y='40' width='24' height='20' rx='3' fill='{accent_color}' fill-opacity='.28'/>\
             <rect x='44' y='36' width='32' height='28' rx='3' fill='{accent_color}' fill-opacity='.42'/>\
             <rect x='79' y='31' width='42' height='38' rx='4' fill='{accent_color}' fill-opacity='.62' stroke='{accent_color}' stroke-width='2'/>\
             <rect x='124' y='40' width='25' height='20' rx='3' fill='{accent_color}' fill-opacity='.28'/>"
        ),
        SwitcherStyle::Cinematic => format!(
            "<path d='M0 76 Q80 60 160 76' fill='none' stroke='{guide_color}' stroke-opacity='.18'/>\
             <path d='M8 40 L43 35 L43 66 L8 60Z' fill='{accent_color}' fill-opacity='.25'/>\
             <path d='M34 29 L69 34 L69 67 L34 61Z' fill='{accent_color}' fill-opacity='.42'/>\
             <rect x='57' y='17' width='52' height='51' rx='4' fill='{accent_color}' fill-opacity='.62' stroke='{accent_color}' stroke-width='2'/>\
             <path d='M97 34 L127 29 L127 61 L97 67Z' fill='{accent_color}' fill-opacity='.42'/>\
             <path d='M120 35 L151 40 L151 60 L120 66Z' fill='{accent_color}' fill-opacity='.25'/>"
        ),
        SwitcherStyle::Honeycomb => format!(
            "<g stroke='{guide_color}' stroke-opacity='.14' stroke-width='1'>\
             <path d='M29 9 L47 19 V39 L29 49 L11 39 V19Z' fill='{accent_color}' fill-opacity='.26'/>\
             <path d='M68 9 L86 19 V39 L68 49 L50 39 V19Z' fill='{accent_color}' fill-opacity='.38'/>\
             <path d='M107 9 L125 19 V39 L107 49 L89 39 V19Z' fill='{accent_color}' fill-opacity='.26'/>\
             <path d='M48 44 L66 54 V74 L48 84 L30 74 V54Z' fill='{accent_color}' fill-opacity='.38'/>\
             <path d='M87 44 L105 54 V74 L87 84 L69 74 V54Z' fill='{accent_color}' fill-opacity='.62' stroke='{accent_color}' stroke-opacity='1' stroke-width='2'/>\
             <path d='M126 44 L144 54 V74 L126 84 L108 74 V54Z' fill='{accent_color}' fill-opacity='.38'/>\
             </g>"
        ),
    };
    let outline = if selected {
        format!("<rect x='1' y='1' width='158' height='86' rx='8' fill='none' stroke='{accent_color}' stroke-opacity='.85' stroke-width='2'/>")
    } else {
        String::new()
    };
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 160 88'>\
         {cards}{outline}</svg>"
    )
}

fn switcher_style_card<'a>(label: &'a str, style: SwitcherStyle, selected: bool) -> Element<'a, Message> {
    let image = widget::svg(widget::svg::Handle::from_memory(
        switcher_style_preview(style, selected).into_bytes(),
    ))
    .width(Length::Fill)
    .height(Length::Fixed(84.0));
    let mut caption = widget::row::with_capacity(2)
        .spacing(6)
        .align_y(Alignment::Center)
        .push(widget::text::body(label).width(Length::Fill));
    if selected {
        caption = caption.push(widget::icon::from_name("emblem-ok-symbolic").size(16));
    }
    let content = widget::column::with_capacity(2)
        .spacing(8)
        .width(Length::Fill)
        .push(image)
        .push(caption);
    widget::button::custom(
        widget::container(content)
            .padding(10)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card),
    )
    .class(cosmic::theme::Button::Transparent)
    .padding(0)
    .width(Length::Fixed(158.0))
    .on_press(Message::SelectSwitcherStyle(style))
    .into()
}

fn status_chip<'a>(icon: &'static str, text: String) -> Element<'a, Message> {
    widget::container(
        widget::row::with_capacity(2)
            .spacing(6)
            .align_y(Alignment::Center)
            .push(widget::icon::from_name(icon).size(14))
            .push(widget::text::body(text).size(13)),
    )
    .padding([4, 10])
    .class(cosmic::theme::Container::Card)
    .into()
}

pub(super) fn inactive_category_button_class() -> cosmic::theme::Button {
    cosmic::theme::Button::Custom {
        active: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let c = theme.cosmic().on_bg_color();
            let color = cosmic::iced::Color::from_rgb(c.red, c.green, c.blue);
            style.text_color = Some(color);
            style.icon_color = Some(color);
            style
        }),
        disabled: Box::new(|theme| {
            let mut style = widget::button::Style::new();
            let c = theme.cosmic().on_bg_color();
            let color = cosmic::iced::Color::from_rgba(c.red, c.green, c.blue, 0.4);
            style.text_color = Some(color);
            style.icon_color = Some(color);
            style
        }),
        hovered: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let c = theme.cosmic().on_bg_color();
            let color = cosmic::iced::Color::from_rgb(c.red, c.green, c.blue);
            style.text_color = Some(color);
            style.icon_color = Some(color);
            let h = theme.cosmic().icon_button.hover;
            style.background = Some(cosmic::iced::Background::Color(
                cosmic::iced::Color::from_rgba(h.red, h.green, h.blue, h.alpha),
            ));
            style.border_radius = cosmic::iced::border::Radius::from(
                theme.cosmic().corner_radii.radius_xl,
            );
            style
        }),
        pressed: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let c = theme.cosmic().on_bg_color();
            let color = cosmic::iced::Color::from_rgb(c.red, c.green, c.blue);
            style.text_color = Some(color);
            style.icon_color = Some(color);
            let p = theme.cosmic().icon_button.pressed;
            style.background = Some(cosmic::iced::Background::Color(
                cosmic::iced::Color::from_rgba(p.red, p.green, p.blue, p.alpha),
            ));
            style.border_radius = cosmic::iced::border::Radius::from(
                theme.cosmic().corner_radii.radius_xl,
            );
            style
        }),
    }
}

impl AuraApp {
    fn settings_flex_row<'a>(
        &self,
        children: Vec<Element<'a, Message>>,
        spacing: u16,
    ) -> Element<'a, Message> {
        widget::flex_row(children)
            .spacing(spacing)
            .align_items(Alignment::Center)
            .width(Length::Fill)
            .into()
    }

    pub(crate) fn view_settings(&self) -> Element<'_, Message> {
        let spacing = if self.window_width < 620.0 { 12 } else { 18 };
        let col = widget::column::with_capacity(3)
            .spacing(spacing)
            .width(Length::Fill)
            .height(Length::Fill)
            .push(widget::text::title2(self.language.settings_title()))
            .push(self.view_settings_category_chips())
            .push(self.view_selected_settings_category());

        col.into()
    }

    fn settings_category_label(&self, category: SettingsCategory) -> &'static str {
        match category {
            SettingsCategory::General => self.language.settings_section_general(),
            SettingsCategory::Engine => self.language.settings_section_engine(),
            SettingsCategory::Energy => self.language.settings_tab_energy(),
            SettingsCategory::Hud => self.language.settings_switcher_title(),
            SettingsCategory::Rotation => self.language.settings_rotation_title(),
            SettingsCategory::Appearance => self.language.settings_section_appearance(),
        }
    }

    fn settings_category_icon(category: SettingsCategory) -> &'static str {
        match category {
            SettingsCategory::General => "preferences-system-symbolic",
            SettingsCategory::Engine => "applications-graphics-symbolic",
            SettingsCategory::Energy => "battery-symbolic",
            SettingsCategory::Hud => "view-grid-symbolic",
            SettingsCategory::Rotation => "media-playlist-repeat-symbolic",
            SettingsCategory::Appearance => "weather-clear-symbolic",
        }
    }

    fn view_settings_category_chips(&self) -> Element<'_, Message> {
        let mut categories = Vec::with_capacity(SettingsCategory::ALL.len());
        for category in SettingsCategory::ALL {
            let label = self.settings_category_label(category);
            let icon = widget::icon::from_name(Self::settings_category_icon(category));
            let button = if category == self.selected_settings_category {
                widget::button::suggested(label)
            } else {
                widget::button::text(label).class(inactive_category_button_class())
            }
            .leading_icon(icon)
            .on_press(Message::SelectSettingsCategory(category));
            categories.push(button.into());
        }

        widget::container(
            widget::flex_row(categories)
                .spacing(8)
                .align_items(Alignment::Center),
        )
            .class(cosmic::theme::Container::Card)
            .padding(8)
            .width(Length::Fill)
            .into()
    }

    fn view_selected_settings_category(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = match self.selected_settings_category {
            SettingsCategory::General => widget::column::with_capacity(2)
                .spacing(18)
                .push(self.view_general_section())
                .push(self.view_folders_section())
                .into(),
            SettingsCategory::Engine => self.view_engine_section(),
            SettingsCategory::Energy => self.view_performance_section(),
            SettingsCategory::Hud => self.view_switcher_section().into(),
            SettingsCategory::Rotation => self.view_rotation_section().into(),
            SettingsCategory::Appearance => self.view_appearance_section().into(),
        };

        widget::scrollable(content)
            .id(self.settings_scroll_id.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Section 1: Language, Autostart, and System Tray behavior.
    fn view_general_section(&self) -> Element<'_, Message> {
        let section = widget::column::with_capacity(5)
            .spacing(14)
            .padding(if self.window_width < 620.0 { 12 } else { 18 })
            .push(
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("preferences-system-symbolic"))
                    .push(widget::text::title3(self.language.settings_section_general()))
            )
            .push(
                widget::column::with_capacity(3)
                    .spacing(8)
                    .push(widget::text::body(self.language.settings_lang_title()))
                    .push(widget::text::caption(self.language.settings_lang_desc()))
                    .push(
                        self.settings_flex_row(vec![
                                if self.language == crate::i18n::Language::Es {
                                    widget::button::suggested("Español")
                                } else {
                                    widget::button::standard("Español")
                                }
                                .on_press(Message::SetLanguage(crate::i18n::Language::Es))
                                .into(),
                                if self.language == crate::i18n::Language::En {
                                    widget::button::suggested("English")
                                } else {
                                    widget::button::standard("English")
                                }
                                .on_press(Message::SetLanguage(crate::i18n::Language::En))
                                .into(),
                                if self.language == crate::i18n::Language::Fr {
                                    widget::button::suggested("Français")
                                } else {
                                    widget::button::standard("Français")
                                }
                                .on_press(Message::SetLanguage(crate::i18n::Language::Fr))
                                .into(),
                            ], 10)
                    )
            )
            .push(
                widget::row::with_capacity(2)
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .push(widget::toggler(self.autostart_active).on_toggle(Message::ToggleAutostart))
                    .push(widget::text::body(self.language.settings_autostart_desktop()))
            )
            .push(
                widget::row::with_capacity(2)
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .push(widget::toggler(self.config.keep_running_on_close).on_toggle(Message::ToggleKeepRunningOnClose))
                    .push(widget::text::body(self.language.settings_keep_running()))
            );

        widget::container(section)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    fn view_engine_section(&self) -> Element<'_, Message> {
        let backend = self.backend();
        let is_gnome = backend == crate::engine::Backend::Gnome;
        let mut section = widget::column::with_capacity(12)
            .spacing(14)
            .padding(if self.window_width < 620.0 { 12 } else { 18 })
            .push(
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("applications-graphics-symbolic"))
                    .push(widget::text::title3(self.language.settings_section_engine()))
            );

        let env_name = self.desktop_environment().pretty_name();
        let engine_name = backend.label().to_string();

        let desktop_status: Element<'_, Message> = if self.window_width < 620.0 {
            widget::column::with_capacity(2)
                .spacing(4)
                .push(widget::text::caption(self.language.settings_engine_desktop_lbl()))
                .push(status_chip("computer-symbolic", env_name.to_string()))
                .into()
        } else {
            widget::row::with_capacity(2)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .push(widget::text::caption(self.language.settings_engine_desktop_lbl()))
                    .push(status_chip("computer-symbolic", env_name.to_string()))
                    .into()
        };
        let backend_status: Element<'_, Message> = if self.window_width < 620.0 {
            widget::column::with_capacity(2)
                .spacing(4)
                .push(widget::text::caption(self.language.settings_engine_backend_lbl()))
                .push(status_chip(
                    "applications-graphics-symbolic",
                    engine_name.clone(),
                ))
                .into()
        } else {
            widget::row::with_capacity(2)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .push(widget::text::caption(self.language.settings_engine_backend_lbl()))
                    .push(status_chip("applications-graphics-symbolic", engine_name))
                    .into()
        };
        let status_box = self.settings_flex_row(vec![desktop_status, backend_status], 16);

        section = section.push(status_box);
        if let Some(diagnostic) = crate::engine::backend::backend_diagnostic(self.config.backend) {
            section = section.push(widget::text::caption(diagnostic));
        }

        let mut backend_buttons = vec![
            widget::text::body(self.language.settings_backend_choice_lbl()).into(),
        ];
        for preference in [
            crate::config::BackendPreference::Auto,
            crate::config::BackendPreference::Mpvpaper,
            crate::config::BackendPreference::Gnome,
            crate::config::BackendPreference::Kde,
            crate::config::BackendPreference::Static,
        ] {
            let label = match preference {
                crate::config::BackendPreference::Auto => self.language.settings_backend_auto(),
                crate::config::BackendPreference::Mpvpaper => "mpvpaper",
                crate::config::BackendPreference::Gnome => "GNOME",
                crate::config::BackendPreference::Kde => "KDE",
                crate::config::BackendPreference::Static => self.language.settings_backend_static(),
            };
            let button = if self.config.backend == preference {
                widget::button::suggested(label)
            } else {
                widget::button::standard(label)
            };
            backend_buttons.push(
                button
                    .on_press(Message::SelectBackendPreference(preference))
                    .into(),
            );
        }
        section = section.push(self.settings_flex_row(backend_buttons, 8));

        if backend == crate::engine::Backend::Kde {
            let dbus_ok = crate::engine::kde::dbus_available();
            let plugin_ok = crate::engine::kde::plugin_installed();
            let diagnostic_row: Element<'_, Message> = if !dbus_ok {
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("dialog-warning-symbolic"))
                    .push(
                        widget::text::body(self.language.settings_kde_dbus_missing())
                            .width(Length::Fill),
                    )
                    .into()
            } else if plugin_ok {
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("emblem-ok-symbolic"))
                    .push(widget::text::body(self.language.settings_kde_plugin_ok()))
                    .into()
            } else {
                self.settings_flex_row(vec![
                    widget::icon::from_name("dialog-warning-symbolic").into(),
                    widget::text::body(self.language.settings_kde_plugin_missing())
                        .width(Length::Fill)
                        .into(),
                    widget::button::suggested(if self.kde_plugin_installing {
                        self.language.settings_kde_plugin_installing()
                    } else {
                        self.language.settings_kde_plugin_install_btn()
                    })
                        .leading_icon(widget::icon::from_name("software-update-available-symbolic"))
                        .on_press(Message::OpenKdePluginPage)
                        .into(),
                ], 12)
            };
            section = section.push(
                widget::container(diagnostic_row)
                    .padding(if self.window_width < 620.0 { 8 } else { 12 })
                    .width(Length::Fill)
                    .class(cosmic::theme::Container::Card),
            );
        }

        if is_gnome {
            let plugin_ok = crate::engine::gnome::plugin_installed();
            let diagnostic_row: Element<'_, Message> = if plugin_ok && crate::engine::gnome::plugin_enabled() {
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("emblem-ok-symbolic"))
                    .push(widget::text::body(self.language.settings_engine_gnome_status_ok()))
                    .into()
            } else if plugin_ok {
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("dialog-information-symbolic"))
                    .push(widget::text::body(self.language.settings_engine_gnome_status_wait()))
                    .into()
            } else {
                self.settings_flex_row(vec![
                    widget::icon::from_name("dialog-warning-symbolic").into(),
                    widget::text::body(self.language.settings_engine_gnome_status_missing()).width(Length::Fill).into(),
                    widget::button::suggested(self.language.settings_engine_gnome_install_btn())
                        .leading_icon(widget::icon::from_name("software-update-available-symbolic"))
                        .on_press(Message::InstallGnomePlugin)
                        .into(),
                ], 12)
            };

            section = section.push(
                widget::container(diagnostic_row)
                    .padding(if self.window_width < 620.0 { 8 } else { 12 })
                    .width(Length::Fill)
                    .class(cosmic::theme::Container::Card)
            );
        }

        section = section
            .push(widget::text::body(self.language.settings_hwdec_title()))
            .push(widget::text::caption(self.language.settings_hwdec_desc()))
            .push(
                self.settings_flex_row(vec![
                        if self.config.hwdec == "auto-safe" {
                            widget::button::suggested("Auto (auto-safe)")
                        } else {
                            widget::button::standard("Auto (auto-safe)")
                        }
                        .on_press(Message::SelectHwdec("auto-safe".into()))
                        .into(),
                        if self.config.hwdec == "vaapi" {
                            widget::button::suggested("Intel/AMD (VA-API)")
                        } else {
                            widget::button::standard("Intel/AMD (VA-API)")
                        }
                        .on_press(Message::SelectHwdec("vaapi".into()))
                        .into(),
                        if self.config.hwdec == "nvdec" {
                            widget::button::suggested("NVIDIA (NVDEC)")
                        } else {
                            widget::button::standard("NVIDIA (NVDEC)")
                        }
                        .on_press(Message::SelectHwdec("nvdec".into()))
                        .into(),
                        if self.config.hwdec == "no" {
                            widget::button::suggested("CPU (Software)")
                        } else {
                            widget::button::standard("CPU (Software)")
                        }
                        .on_press(Message::SelectHwdec("no".into()))
                        .into(),
                    ], 8)
            )
            .push(widget::text::body(self.language.settings_gpu_card_title()))
            .push(widget::text::caption(self.language.settings_gpu_card_desc()))
            .push(
                self.settings_flex_row(vec![
                        if self.config.gpu_preference == "auto" {
                            widget::button::suggested(self.language.settings_gpu_auto())
                        } else {
                            widget::button::standard(self.language.settings_gpu_auto())
                        }
                        .on_press(Message::SelectGpuPreference("auto".into()))
                        .into(),
                        if self.config.gpu_preference == "integrated" {
                            widget::button::suggested(self.language.settings_gpu_integrated())
                        } else {
                            widget::button::standard(self.language.settings_gpu_integrated())
                        }
                        .on_press(Message::SelectGpuPreference("integrated".into()))
                        .into(),
                        if self.config.gpu_preference == "discrete" {
                            widget::button::suggested(self.language.settings_gpu_discrete())
                        } else {
                            widget::button::standard(self.language.settings_gpu_discrete())
                        }
                        .on_press(Message::SelectGpuPreference("discrete".into()))
                        .into(),
                    ], 8)
            );

        widget::container(section)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    /// Section 3: auto-pause, smart pause and battery saving. The controls
    /// adapt to the active engine because COSMIC, KDE and GNOME handle window
    /// occlusion very differently.
    fn view_performance_section(&self) -> Element<'_, Message> {
        let backend = self.backend();
        let desktop = self.desktop_environment();
        let kde_ready = backend != crate::engine::Backend::Kde
            || (crate::engine::kde::plugin_installed()
                && crate::engine::kde::dbus_available());
        let engine_supports_pause = match backend {
            crate::engine::Backend::Mpvpaper => true,
            crate::engine::Backend::Kde => kde_ready,
            crate::engine::Backend::Gnome => true,
            crate::engine::Backend::Static => false,
        };

        let (platform_icon, platform_text, platform_warning) = match backend {
            crate::engine::Backend::Gnome => (
                "emblem-ok-symbolic",
                self.language.settings_auto_pause_platform_gnome(),
                false,
            ),
            crate::engine::Backend::Static => (
                "dialog-information-symbolic",
                self.language.settings_auto_pause_platform_static(),
                false,
            ),
            crate::engine::Backend::Kde => {
                if kde_ready {
                    (
                        "emblem-ok-symbolic",
                        self.language.settings_auto_pause_platform_kde(),
                        false,
                    )
                } else if !crate::engine::kde::dbus_available() {
                    (
                        "dialog-warning-symbolic",
                        self.language.settings_auto_pause_platform_kde_no_dbus(),
                        true,
                    )
                } else {
                    (
                        "dialog-warning-symbolic",
                        self.language.settings_auto_pause_platform_kde_missing(),
                        true,
                    )
                }
            }
            crate::engine::Backend::Mpvpaper => match desktop {
                crate::engine::DesktopEnvironment::Cosmic => (
                    "emblem-ok-symbolic",
                    self.language.settings_auto_pause_platform_cosmic(),
                    false,
                ),
                crate::engine::DesktopEnvironment::Niri => (
                    "emblem-ok-symbolic",
                    self.language.settings_auto_pause_platform_niri(),
                    false,
                ),
                crate::engine::DesktopEnvironment::Hyprland
                | crate::engine::DesktopEnvironment::Sway => (
                    "emblem-ok-symbolic",
                    self.language
                        .settings_auto_pause_platform_mpvpaper_wlroots(),
                    false,
                ),
                _ => (
                    "dialog-information-symbolic",
                    self.language.settings_auto_pause_platform_mpvpaper(),
                    false,
                ),
            },
        };

        let platform_note = widget::container(
            widget::row::with_capacity(2)
                .spacing(10)
                .align_y(Alignment::Start)
                .push(widget::icon::from_name(platform_icon))
                .push(
                    widget::text::caption(platform_text)
                        .width(Length::Fill),
                ),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .class(nested_settings_container_class());

        let auto_pause_header = widget::row::with_capacity(2)
            .spacing(16)
            .align_y(Alignment::Start)
            .push(widget::toggler(self.config.auto_pause).on_toggle(Message::ToggleAutoPause))
            .push(
                widget::column::with_capacity(2)
                    .spacing(2)
                    .push(widget::text::body(self.language.settings_auto_pause()))
                    .push(
                        widget::text::caption(self.language.settings_auto_pause_desc())
                            .width(Length::Fill),
                    ),
            );

        let mut auto_pause_block = widget::column::with_capacity(5)
            .spacing(10)
            .push(auto_pause_header)
            .push(platform_note);

        if self.config.auto_pause
            && engine_supports_pause
            && backend == crate::engine::Backend::Mpvpaper
            && matches!(
                desktop,
                crate::engine::DesktopEnvironment::Cosmic
                    | crate::engine::DesktopEnvironment::Niri
            )
        {
            let (status_icon, status_text) = if !self.effective_occluded_outputs().is_empty() {
                (
                    "media-playback-pause-symbolic",
                    self.language.settings_auto_pause_status_paused(),
                )
            } else if !self.is_paused_by_occlusion.is_empty() {
                (
                    "media-playback-start-symbolic",
                    self.language.settings_auto_pause_status_overridden(),
                )
            } else if self.is_paused {
                (
                    "media-playback-pause-symbolic",
                    self.language.settings_auto_pause_status_paused_other(),
                )
            } else {
                (
                    "media-playback-start-symbolic",
                    self.language.settings_auto_pause_status_playing(),
                )
            };
            auto_pause_block = auto_pause_block.push(
                widget::container(
                    widget::row::with_capacity(2)
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .push(widget::icon::from_name(status_icon))
                        .push(
                            widget::text::caption(status_text)
                                .width(Length::Fill),
                        ),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .class(nested_settings_container_class()),
            );
        }

        if !self.config.auto_pause {
            auto_pause_block = auto_pause_block.push(
                widget::text::caption(self.language.settings_auto_pause_disabled_hint())
                    .width(Length::Fill),
            );
        } else if engine_supports_pause {
            let mode_buttons: Vec<Element<'_, Message>> = self
                .language
                .auto_pause_mode_choices()
                .into_iter()
                .map(|(mode, label)| {
                    if self.config.auto_pause_mode == mode {
                        widget::button::suggested(label)
                    } else {
                        widget::button::standard(label)
                    }
                    .on_press(Message::SelectAutoPauseMode(mode))
                    .into()
                })
                .collect();
            auto_pause_block = auto_pause_block
                .push(widget::text::body(self.language.settings_auto_pause_mode()))
                .push(self.settings_flex_row(mode_buttons, 8))
                .push(
                    widget::text::caption(
                        self.language
                            .auto_pause_mode_hint(self.config.auto_pause_mode),
                    )
                    .width(Length::Fill),
                );
        } else if platform_warning {
            // The platform note above already explains why this engine
            // cannot pause by itself; keep the selector out of the way.
            auto_pause_block = auto_pause_block.push(
                widget::text::caption(
                    self.language.settings_auto_pause_unavailable_hint(),
                )
                .width(Length::Fill),
            );
        }

        let section = widget::column::with_capacity(9)
            .spacing(14)
            .padding(if self.window_width < 620.0 { 12 } else { 18 })
            .push(
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("process-working-symbolic"))
                    .push(widget::text::title3(self.language.settings_section_performance())),
            )
            .push(
                widget::text::caption(self.language.settings_performance_desc())
                    .width(Length::Fill),
            )
            .push(
                widget::container(auto_pause_block)
                    .padding(if self.window_width < 620.0 { 10 } else { 14 })
                    .width(Length::Fill)
                    .class(nested_settings_container_class()),
            )
            .push(
                widget::row::with_capacity(2)
                    .spacing(16)
                    .align_y(Alignment::Start)
                    .push(widget::toggler(self.config.mute_when_media_playing)
                        .on_toggle(Message::ToggleMuteOnMedia))
                    .push(widget::column::with_capacity(2)
                        .spacing(2)
                        .push(widget::text::body(self.language.settings_mute_on_media()))
                        .push(widget::text::caption(self.language.settings_mute_on_media_desc())
                            .width(Length::Fill))),
            )
            .push(
                widget::row::with_capacity(2)
                    .spacing(16)
                    .align_y(Alignment::Start)
                    .push(
                        widget::toggler(self.config.smart_pause)
                            .on_toggle(Message::ToggleSmartPause),
                    )
                    .push(
                        widget::column::with_capacity(2)
                            .spacing(2)
                            .push(widget::text::body(self.language.settings_smart_pause()))
                            .push(
                                widget::text::caption(
                                    self.language.settings_smart_pause_desc(),
                                )
                                .width(Length::Fill),
                            ),
                    ),
            )
            .push(
                widget::row::with_capacity(2)
                    .spacing(16)
                    .align_y(Alignment::Start)
                    .push(
                        widget::toggler(self.config.pause_on_battery)
                            .on_toggle(Message::TogglePauseOnBattery),
                    )
                    .push(
                        widget::column::with_capacity(2)
                            .spacing(2)
                            .push(widget::text::body(self.language.settings_battery_title()))
                            .push(
                                widget::text::caption(self.language.settings_battery_desc())
                                    .width(Length::Fill),
                            ),
                    ),
            );

        widget::container(section)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    /// Section 4: Quick Switcher HUD styles, docking, filter, and shortcuts.
    fn view_switcher_section(&self) -> Element<'_, Message> {
        let count_favs = self.config.favorites.len();
        let switcher_section = widget::column::with_capacity(7)
            .spacing(14)
            .padding(if self.window_width < 620.0 { 12 } else { 18 })
            .push(
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("view-grid-symbolic"))
                    .push(widget::text::title3(self.language.settings_switcher_title()))
            )
            .push(widget::text::caption(self.language.settings_switcher_desc()))
            .push(
                self.settings_flex_row(vec![
                    widget::text::body(self.language.settings_switcher_tray_click_label()).into(),
                        if self.config.tray_click_action != "main_window" {
                            widget::button::suggested(self.language.settings_switcher_tray_opt_switcher())
                        } else {
                            widget::button::standard(self.language.settings_switcher_tray_opt_switcher())
                        }
                        .leading_icon(widget::icon::from_name("view-grid-symbolic"))
                        .on_press(Message::SelectTrayClickAction("switcher".into()))
                        .into(),
                        if self.config.tray_click_action == "main_window" {
                            widget::button::suggested(self.language.settings_switcher_tray_opt_main())
                        } else {
                            widget::button::standard(self.language.settings_switcher_tray_opt_main())
                        }
                        .leading_icon(widget::icon::from_name("window-symbolic"))
                        .on_press(Message::SelectTrayClickAction("main_window".into()))
                        .into(),
                ], 12)
            )
            .push(
                self.settings_flex_row(vec![
                    widget::text::body(self.language.settings_switcher_filter_label()).into(),
                        if !self.config.switcher_only_favorites {
                            widget::button::suggested(self.language.settings_switcher_filter_all())
                        } else {
                            widget::button::standard(self.language.settings_switcher_filter_all())
                        }
                        .leading_icon(widget::icon::from_name("view-grid-symbolic"))
                        .on_press(Message::ToggleSwitcherOnlyFavorites(false))
                        .into(),
                        if self.config.switcher_only_favorites {
                            widget::button::suggested(format!("{} ({})", self.language.settings_switcher_filter_favs(), count_favs))
                        } else {
                            widget::button::standard(format!("{} ({})", self.language.settings_switcher_filter_favs(), count_favs))
                        }
                        .leading_icon(widget::icon::from_name("emblem-favorite-symbolic"))
                        .on_press(Message::ToggleSwitcherOnlyFavorites(true))
                        .into(),
                ], 12)
            )
            .push(
                widget::column::with_capacity(2)
                    .spacing(8)
                    .push(widget::text::body(self.language.settings_switcher_style_label()))
                    .push(self.settings_flex_row(vec![
                        switcher_style_card(
                            self.language.settings_switcher_style_classic(),
                            SwitcherStyle::Classic,
                            self.config.switcher_style == SwitcherStyle::Classic,
                        ),
                        switcher_style_card(
                            self.language.settings_switcher_style_cinematic(),
                            SwitcherStyle::Cinematic,
                            self.config.switcher_style == SwitcherStyle::Cinematic,
                        ),
                        switcher_style_card(
                            self.language.settings_switcher_style_honeycomb(),
                            SwitcherStyle::Honeycomb,
                            self.config.switcher_style == SwitcherStyle::Honeycomb,
                        ),
                    ], 8))
            )
            .push(
                if self.config.switcher_style == crate::config::SwitcherStyle::Classic {
                    self.settings_flex_row(vec![
                        widget::text::body(self.language.settings_switcher_position_label()).into(),
                            if self.config.switcher_position == "top" || (self.config.switcher_position != "bottom" && self.config.switcher_position != "left" && self.config.switcher_position != "right") {
                                widget::button::suggested(self.language.settings_switcher_pos_top())
                            } else {
                                widget::button::standard(self.language.settings_switcher_pos_top())
                            }
                            .leading_icon(widget::icon::from_name("go-up-symbolic"))
                            .on_press(Message::SelectSwitcherPosition("top".into()))
                            .into(),
                            if self.config.switcher_position == "bottom" {
                                widget::button::suggested(self.language.settings_switcher_pos_bottom())
                            } else {
                                widget::button::standard(self.language.settings_switcher_pos_bottom())
                            }
                            .leading_icon(widget::icon::from_name("go-down-symbolic"))
                            .on_press(Message::SelectSwitcherPosition("bottom".into()))
                            .into(),
                            if self.config.switcher_position == "left" {
                                widget::button::suggested(self.language.settings_switcher_pos_left())
                            } else {
                                widget::button::standard(self.language.settings_switcher_pos_left())
                            }
                            .leading_icon(widget::icon::from_name("go-previous-symbolic"))
                            .on_press(Message::SelectSwitcherPosition("left".into()))
                            .into(),
                            if self.config.switcher_position == "right" {
                                widget::button::suggested(self.language.settings_switcher_pos_right())
                            } else {
                                widget::button::standard(self.language.settings_switcher_pos_right())
                            }
                            .leading_icon(widget::icon::from_name("go-next-symbolic"))
                            .on_press(Message::SelectSwitcherPosition("right".into()))
                            .into(),
                    ], 8)
                } else if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb {
                    Element::from(widget::text::caption(self.language.settings_switcher_style_honeycomb_desc()))
                } else {
                    Element::from(widget::text::caption(self.language.settings_switcher_style_cinematic_desc()))
                }
            )
            .push(
                widget::column::with_capacity(3)
                    .spacing(6)
                    .push(widget::text::body(self.language.settings_switcher_shortcut_title()))
                    .push(widget::text::caption(self.language.settings_switcher_shortcut_desc()))
                    .push(
                        self.settings_flex_row(vec![
                                widget::container(widget::text::body(crate::appimage::switcher_command()).size(13))
                                    .padding([6, 12])
                                    .class(cosmic::theme::Container::Card)
                                    .into(),
                                widget::button::standard(self.language.settings_switcher_copy_cmd())
                                    .leading_icon(widget::icon::from_name("edit-copy-symbolic"))
                                    .on_press(Message::CopySwitcherCommand)
                                    .into(),
                            ], 12)
                    )
            );

        widget::container(switcher_section)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    /// Section 5: Wallpaper Auto-Rotation timing, source, and sequencing.
    fn view_rotation_section(&self) -> Element<'_, Message> {
        let mut rotation_section = widget::column::with_capacity(5)
            .spacing(14)
            .padding(if self.window_width < 620.0 { 12 } else { 18 })
            .push(
                widget::row::with_capacity(2)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(widget::icon::from_name("media-playlist-repeat-symbolic"))
                    .push(widget::text::title3(self.language.settings_rotation_title()))
            )
            .push(widget::text::caption(self.language.settings_rotation_desc()))
            .push(
                widget::row::with_capacity(2)
                    .spacing(20)
                    .align_y(Alignment::Center)
                    .push(widget::toggler(self.config.rotation).on_toggle(Message::ToggleRotation))
                    .push(widget::text::body(self.language.settings_rotation_toggle()))
            );

        if self.real_output_names().len() > 1 {
            rotation_section = rotation_section
                .push(
                    widget::row::with_capacity(2)
                        .spacing(20)
                        .align_y(Alignment::Center)
                        .push(
                            widget::toggler(self.config.rotation_per_monitor)
                                .on_toggle(Message::SetRotationPerMonitor),
                        )
                        .push(widget::text::body(
                            self.language.settings_rotation_per_monitor_toggle(),
                        )),
                )
                .push(widget::text::caption(
                    self.language
                        .settings_rotation_per_monitor_hint(self.config.rotation_per_monitor),
                ));
        }

        if self.config.rotation {
            let count_favs = self.config.favorites.len();
            let source_row = self.settings_flex_row(vec![
                    widget::text::body(self.language.settings_rotation_source_label()).into(),
                    if !self.config.rotation_only_favorites {
                        widget::button::suggested(self.language.settings_rotation_source_all())
                    } else {
                        widget::button::standard(self.language.settings_rotation_source_all())
                    }
                    .leading_icon(widget::icon::from_name("view-grid-symbolic"))
                    .on_press(Message::ToggleRotationOnlyFavorites(false))
                    .into(),
                    if self.config.rotation_only_favorites {
                        widget::button::suggested(format!("{} ({})", self.language.settings_rotation_source_favs(), count_favs))
                    } else {
                        widget::button::standard(format!("{} ({})", self.language.settings_rotation_source_favs(), count_favs))
                    }
                    .leading_icon(widget::icon::from_name("emblem-favorite-symbolic"))
                    .on_press(Message::ToggleRotationOnlyFavorites(true))
                    .into(),
                ], 8);

            let live_count = self.videos.iter().filter(|video| video.is_video).count();
            let static_count = self.videos.len().saturating_sub(live_count);
            let media_row = self.settings_flex_row(vec![
                widget::text::body(self.language.settings_rotation_media_lbl()).into(),
                if self.config.rotation_media_filter == crate::config::RotationMediaFilter::All {
                    widget::button::suggested(format!("{} ({})", self.language.settings_rotation_media_all(), self.videos.len()))
                } else {
                    widget::button::standard(format!("{} ({})", self.language.settings_rotation_media_all(), self.videos.len()))
                }
                .leading_icon(widget::icon::from_name("view-grid-symbolic"))
                .on_press(Message::SelectRotationMediaFilter(crate::config::RotationMediaFilter::All))
                .into(),
                if self.config.rotation_media_filter == crate::config::RotationMediaFilter::Live {
                    widget::button::suggested(format!("{} ({})", self.language.settings_rotation_media_live(), live_count))
                } else {
                    widget::button::standard(format!("{} ({})", self.language.settings_rotation_media_live(), live_count))
                }
                .leading_icon(widget::icon::from_name("video-x-generic-symbolic"))
                .on_press(Message::SelectRotationMediaFilter(crate::config::RotationMediaFilter::Live))
                .into(),
                if self.config.rotation_media_filter == crate::config::RotationMediaFilter::Static {
                    widget::button::suggested(format!("{} ({})", self.language.settings_rotation_media_static(), static_count))
                } else {
                    widget::button::standard(format!("{} ({})", self.language.settings_rotation_media_static(), static_count))
                }
                .leading_icon(widget::icon::from_name("image-x-generic-symbolic"))
                .on_press(Message::SelectRotationMediaFilter(crate::config::RotationMediaFilter::Static))
                .into(),
            ], 8);

            let pool_count = self.rotation_pool().len();
            let hint_caption = if pool_count == 0 {
                widget::text::caption(self.language.settings_rotation_pool_empty())
            } else if self.config.rotation_only_favorites {
                if count_favs == 0 {
                    widget::text::caption(self.language.settings_rotation_favs_empty_hint())
                } else {
                    widget::text::caption(self.language.settings_rotation_favs_active_hint(count_favs))
                }
            } else {
                widget::text::caption(self.language.settings_rotation_pool_count(pool_count))
            };

            let mut interval_buttons = vec![
                widget::text::body(self.language.settings_interval_label()).into(),
            ];

            for (mins, label) in [(5, "5 min"), (10, "10 min"), (15, "15 min"), (30, "30 min"), (60, "1 h"), (120, "2 h")] {
                let is_sel = self.config.interval == mins;
                let btn = if is_sel {
                    widget::button::suggested(label)
                } else {
                    widget::button::standard(label)
                }
                .on_press(Message::SelectInterval(mins));
                interval_buttons.push(btn.into());
            }
            let interval_row = self.settings_flex_row(interval_buttons, 8);

            let is_custom = ![5, 10, 15, 30, 60, 120].contains(&self.config.interval);
            let custom_interval_row = self.settings_flex_row(vec![
                    widget::text::body(self.language.settings_interval_custom_label()).into(),
                    widget::text_input(
                        self.language.settings_interval_custom_placeholder(),
                        &self.custom_interval_input,
                    )
                    .on_input(Message::CustomIntervalChanged)
                    .on_submit(|_| Message::ApplyCustomInterval)
                    .width(Length::Fixed(85.0))
                    .into(),
                    widget::text::caption(self.language.settings_interval_mins_unit()).into(),
                    if is_custom {
                        widget::button::suggested(self.language.settings_interval_apply())
                    } else {
                        widget::button::standard(self.language.settings_interval_apply())
                    }
                    .on_press(Message::ApplyCustomInterval)
                    .into(),
                ], 8);

            let order_row = self.settings_flex_row(vec![
                    widget::text::body(self.language.settings_order_label()).into(),
                    if self.config.order == "random" {
                        widget::button::suggested(self.language.settings_order_random())
                    } else {
                        widget::button::standard(self.language.settings_order_random())
                    }
                    .leading_icon(widget::icon::from_name("media-playlist-shuffle-symbolic"))
                    .on_press(Message::SelectRotationOrder("random".into()))
                    .into(),
                    if self.config.order == "sequential" {
                        widget::button::suggested(self.language.settings_order_seq())
                    } else {
                        widget::button::standard(self.language.settings_order_seq())
                    }
                    .leading_icon(widget::icon::from_name("media-playlist-repeat-symbolic"))
                    .on_press(Message::SelectRotationOrder("sequential".into()))
                    .into(),
                ], 8);

            rotation_section = rotation_section
                .push(source_row)
                .push(media_row)
                .push(hint_caption)
                .push(interval_row)
                .push(custom_interval_row)
                .push(order_row);
        }

        widget::container(rotation_section)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    /// Section 6: Dynamic accent theme and system appearance mode.
    fn view_appearance_section(&self) -> Element<'_, Message> {
        let auto_theme_desc = match self.desktop_environment() {
            DesktopEnvironment::Cosmic => self.language.settings_auto_theme_desc_cosmic(),
            DesktopEnvironment::Niri if self.integration.dms => {
                self.language.settings_auto_theme_desc_shell()
            }
            _ => self.language.settings_auto_theme_desc_app_only(),
        };
        let mut section = widget::column::with_capacity(3)
            .spacing(14)
            .padding(if self.window_width < 620.0 { 12 } else { 18 })
            .push(
                self.settings_flex_row(
                    vec![
                        widget::icon::from_name("preferences-system-symbolic").into(),
                        widget::text::title3(self.language.settings_section_appearance()).into(),
                        widget::container(
                            widget::text::caption(self.desktop_environment().label()).size(11),
                        )
                        .padding([2, 8])
                        .class(cosmic::theme::Container::Card)
                        .into(),
                    ],
                    10,
                ),
            )
            .push(
                widget::container(
                    widget::row::with_capacity(2)
                        .spacing(16)
                        .align_y(Alignment::Center)
                        .push(
                            widget::toggler(self.config.auto_theme)
                                .on_toggle(Message::ToggleAutoTheme),
                        )
                        .push(
                            widget::column::with_capacity(2)
                                .spacing(2)
                                .push(widget::text::body(self.language.settings_auto_theme()))
                                .push(widget::text::caption(auto_theme_desc)),
                        ),
                )
                .padding(16)
                .width(Length::Fill)
                .class(cosmic::theme::Container::Card),
            );
        let choices = [
            (crate::config::ThemeMode::Auto, self.language.settings_theme_mode_auto(), self.language.settings_theme_mode_auto_desc(), "view-refresh-symbolic"),
            (crate::config::ThemeMode::Dark, self.language.settings_theme_mode_dark(), self.language.settings_theme_mode_dark_desc(), "weather-clear-night-symbolic"),
            (crate::config::ThemeMode::Light, self.language.settings_theme_mode_light(), self.language.settings_theme_mode_light_desc(), "weather-clear-symbolic"),
            (crate::config::ThemeMode::Manual, self.language.settings_theme_mode_manual(), self.language.settings_theme_mode_manual_desc(), "preferences-system-symbolic"),
        ];
        let mut mode_choices = widget::column::with_capacity(choices.len()).spacing(8);
        for (mode, label, description, icon) in choices {
            let button = if self.config.theme_mode == mode {
                widget::button::suggested(label)
            } else {
                widget::button::standard(label)
            };
            mode_choices = mode_choices.push(
                widget::container(self.settings_flex_row(vec![
                    button.leading_icon(widget::icon::from_name(icon))
                        .on_press(Message::SelectThemeMode(mode)).into(),
                    widget::text::caption(description).into(),
                ], 12))
                .padding([8, 10])
                .width(Length::Fill)
                .class(nested_settings_container_class()),
            );
        }
        if matches!(self.desktop_environment(), DesktopEnvironment::Cosmic | DesktopEnvironment::Gnome)
            || (self.desktop_environment() == DesktopEnvironment::Niri && self.integration.dms)
        {
            section = section.push(
                widget::container(
                    widget::column::with_capacity(3)
                        .spacing(12)
                        .push(widget::text::body(
                            self.language.settings_theme_mode_title(),
                        ))
                        .push(mode_choices),
                )
                .padding(16)
                .width(Length::Fill)
                .class(cosmic::theme::Container::Card),
            );
        }

        widget::container(section).width(Length::Fill).into()
    }

    /// Section 7: Management of monitored filesystem directories.
    fn view_folders_section(&self) -> Element<'_, Message> {
        let mut folders_box = widget::column::with_capacity(self.config.dirs.len() + 2)
            .spacing(12)
            .padding(if self.window_width < 620.0 { 12 } else { 18 });

        let folder_heading = widget::row::with_capacity(2)
            .spacing(10)
            .align_y(Alignment::Center)
            .push(widget::icon::from_name("folder-symbolic"))
            .push(widget::text::title3(self.language.settings_monitored_folders()));

        if self.window_width < 620.0 {
            folders_box = folders_box
                .push(folder_heading)
                .push(
                    widget::button::suggested(self.language.settings_btn_add_folder())
                        .leading_icon(widget::icon::from_name("list-add-symbolic"))
                        .on_press(Message::PickFolder),
                );
        } else {
            folders_box = folders_box.push(
                widget::row::with_capacity(2)
                .spacing(16)
                .align_y(Alignment::Center)
                .push(folder_heading.width(Length::Fill))
                .push(
                    widget::button::suggested(self.language.settings_btn_add_folder())
                        .leading_icon(widget::icon::from_name("list-add-symbolic"))
                        .on_press(Message::PickFolder)
                )
            );
        }

        for dir in &self.config.dirs {
            let dir_clone = dir.clone();
            let dir_row = self.settings_flex_row(vec![
                    widget::text::body(dir).width(Length::Fill).into(),
                    widget::button::destructive(self.language.settings_btn_delete())
                        .leading_icon(widget::icon::from_name("user-trash-symbolic"))
                        .on_press(Message::RemoveFolder(dir_clone))
                        .into(),
                ], 12);
            folders_box = folders_box.push(dir_row);
        }

        widget::container(folders_box)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::widget::button::Catalog;

    #[test]
    fn inactive_category_buttons_use_theme_text_color() {
        let light = cosmic::Theme::light();
        let dark = cosmic::Theme::dark();
        let class = inactive_category_button_class();

        let style_light = <cosmic::Theme as Catalog>::active(&light, false, false, &class);
        let color_light = style_light.text_color.expect("inactive button text color light");
        // In light theme, text must be dark (not white, not accent)
        assert!(color_light.r < 0.5 && color_light.g < 0.5 && color_light.b < 0.5);

        let style_dark = <cosmic::Theme as Catalog>::active(&dark, false, false, &class);
        let color_dark = style_dark.text_color.expect("inactive button text color dark");
        // In dark theme, text must be light/white (not accent)
        assert!(color_dark.r > 0.8 && color_dark.g > 0.8 && color_dark.b > 0.8);
    }
}
