use crate::app::{AuraApp, Message};
use crate::online::contributors::{
    Contributor, CONTRIBUTORS_GRAPH_URL, EXTRA_FACES, FACE_OVERLAP, TOP_CONTRIBUTORS,
};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::core::text::EllipsizeHeightLimit;
use cosmic::iced::widget::text::{Ellipsize, Wrapping};
use cosmic::iced::{Alignment, Background, Border, Color, ContentFit, Length};
use cosmic::widget;
use cosmic::Element;

fn contributor_tile_class() -> cosmic::theme::Button {
    cosmic::theme::Button::Custom {
        active: Box::new(|_, _| widget::button::Style::new()),
        disabled: Box::new(|_| widget::button::Style::new()),
        hovered: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let color = theme.cosmic().icon_button.hover;
            style.background = Some(Background::Color(Color::from_rgba(
                color.red,
                color.green,
                color.blue,
                color.alpha,
            )));
            style.border_radius =
                cosmic::iced::border::Radius::from(theme.cosmic().corner_radii.radius_m);
            style
        }),
        pressed: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let color = theme.cosmic().icon_button.pressed;
            style.background = Some(Background::Color(Color::from_rgba(
                color.red,
                color.green,
                color.blue,
                color.alpha,
            )));
            style.border_radius =
                cosmic::iced::border::Radius::from(theme.cosmic().corner_radii.radius_m);
            style
        }),
    }
}

fn contributors_pill_class() -> cosmic::theme::Button {
    cosmic::theme::Button::Custom {
        active: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let cosmic = theme.cosmic();
            style.background = Some(Background::Color(
                cosmic.background(theme.transparent).component.base.into(),
            ));
            style.border_width = 1.0;
            style.border_color = cosmic.background(theme.transparent).divider.into();
            style.border_radius = cosmic::iced::border::Radius::from(999.0);
            style
        }),
        disabled: Box::new(|_| {
            let mut style = widget::button::Style::new();
            style.border_radius = cosmic::iced::border::Radius::from(999.0);
            style
        }),
        hovered: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let color = theme.cosmic().icon_button.hover;
            style.background = Some(Background::Color(Color::from_rgba(
                color.red,
                color.green,
                color.blue,
                color.alpha,
            )));
            style.border_width = 1.0;
            style.border_color = theme.cosmic().background(theme.transparent).divider.into();
            style.border_radius = cosmic::iced::border::Radius::from(999.0);
            style
        }),
        pressed: Box::new(|_, theme| {
            let mut style = widget::button::Style::new();
            let color = theme.cosmic().icon_button.pressed;
            style.background = Some(Background::Color(Color::from_rgba(
                color.red,
                color.green,
                color.blue,
                color.alpha,
            )));
            style.border_width = 1.0;
            style.border_color = theme.cosmic().background(theme.transparent).divider.into();
            style.border_radius = cosmic::iced::border::Radius::from(999.0);
            style
        }),
    }
}

fn contributor_avatar<'a>(contributor: &'a Contributor, size: f32) -> Element<'a, Message> {
    if let Some(handle) = &contributor.avatar {
        return widget::image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius([size / 2.0; 4])
            .into();
    }

    let theme = cosmic::theme::active();
    let on_bg = theme.cosmic().on_bg_color();
    let accent = theme.cosmic().accent.base;
    let background = Color::from_rgba(accent.red, accent.green, accent.blue, 0.22);
    let foreground = Color::from_rgb(on_bg.red, on_bg.green, on_bg.blue);
    let initial = contributor
        .login
        .chars()
        .next()
        .map(|character| character.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string());
    let radius = size / 2.0;

    widget::container(
        widget::text::body(initial)
            .size(size * 0.4)
            .class(cosmic::theme::Text::Color(foreground)),
    )
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .align_x(Horizontal::Center)
    .align_y(Vertical::Center)
    .class(cosmic::theme::Container::custom(move |_| {
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(background)),
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }))
    .into()
}

fn extra_contributor_face<'a>(contributor: &'a Contributor, size: f32) -> Element<'a, Message> {
    let border_color: Color = cosmic::theme::active().cosmic().bg_color().into();
    let radius = (size + 4.0) / 2.0;
    widget::container(contributor_avatar(contributor, size))
        .padding(2)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(border_color)),
                border: Border {
                    color: border_color,
                    width: 2.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}

fn contributor_tile<'a>(
    contributor: &'a Contributor,
    compact: bool,
    avatar_size: f32,
    tile_width: f32,
    foreground: Color,
) -> Element<'a, Message> {
    let label = widget::text::body(contributor.login.clone())
        .size(if compact { 10.5 } else { 12.0 })
        .width(Length::Fill)
        .align_x(Horizontal::Center)
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .class(cosmic::theme::Text::Color(foreground));
    let content = widget::column::with_capacity(2)
        .spacing(if compact { 4 } else { 6 })
        .align_x(Horizontal::Center)
        .width(Length::Fill)
        .push(contributor_avatar(contributor, avatar_size))
        .push(label);
    let button = widget::button::custom(content)
        .class(contributor_tile_class())
        .padding([6, 2])
        .width(Length::Fixed(tile_width))
        .on_press(Message::OpenUrl(contributor.profile_url.clone()));
    widget::tooltip(
        button,
        widget::text::caption(contributor.login.clone()),
        widget::tooltip::Position::Top,
    )
    .into()
}

impl AuraApp {
    fn view_contributors(&self) -> Element<'_, Message> {
        let narrow = self.window_width < 440.0;
        let compact = self.window_width < 700.0;
        let (avatar_size, tile_width, tile_spacing) = if narrow {
            (38.0, 46.0, 4.0)
        } else if compact {
            (46.0, 56.0, 4.0)
        } else {
            (60.0, 80.0, 8.0)
        };
        let theme = cosmic::theme::active();
        let on_bg = theme.cosmic().on_bg_color();
        let foreground = Color::from_rgb(on_bg.red, on_bg.green, on_bg.blue);
        let muted = Color::from_rgba(on_bg.red, on_bg.green, on_bg.blue, 0.72);
        let heading = widget::text::caption_heading(self.language.about_contributors_title())
            .class(cosmic::theme::Text::Color(muted));
        let mut section = widget::column::with_capacity(3)
            .spacing(if narrow { 6 } else if compact { 8 } else { 10 })
            .align_x(Horizontal::Center)
            .width(Length::Fill)
            .push(heading);

        match &self.contributors {
            crate::online::contributors::ContributorsState::Idle
            | crate::online::contributors::ContributorsState::Loading => {
                section = section.push(
                    widget::text::caption(self.language.about_contributors_loading())
                        .class(cosmic::theme::Text::Color(muted)),
                );
            }
            crate::online::contributors::ContributorsState::Empty => {
                section = section.push(
                    widget::text::caption(self.language.about_contributors_empty())
                        .class(cosmic::theme::Text::Color(muted)),
                );
            }
            crate::online::contributors::ContributorsState::Failed => {
                section = section
                    .push(
                        widget::text::caption(self.language.about_contributors_unavailable())
                            .class(cosmic::theme::Text::Color(muted)),
                    )
                    .push(
                        widget::button::link(self.language.about_contributors_view_github())
                            .trailing_icon(true)
                            .on_press(Message::OpenUrl(CONTRIBUTORS_GRAPH_URL.to_string())),
                    );
            }
            crate::online::contributors::ContributorsState::Loaded(people) => {
                let top_count = people.len().min(TOP_CONTRIBUTORS);
                let mut members = widget::row::with_capacity(top_count)
                    .spacing(tile_spacing)
                    .align_y(Alignment::Center);
                for person in people.iter().take(TOP_CONTRIBUTORS) {
                    members = members.push(contributor_tile(
                        person,
                        compact,
                        avatar_size,
                        tile_width,
                        foreground,
                    ));
                }
                section = section.push(
                    widget::container(members)
                        .width(Length::Fill)
                        .align_x(Horizontal::Center),
                );

                let others_count = people.len().saturating_sub(TOP_CONTRIBUTORS);
                if others_count > 0 {
                    let (face_size, caption_size, caption_gap, pill_padding) = if narrow {
                        (20.0, 11.0, 8, [5, 10])
                    } else if compact {
                        (26.0, 12.0, 10, [6, 12])
                    } else {
                        (32.0, 12.5, 10, [6, 12])
                    };
                    let faces: Vec<Element<'_, Message>> = people
                        .iter()
                        .skip(TOP_CONTRIBUTORS)
                        .take(EXTRA_FACES)
                        .map(|person| extra_contributor_face(person, face_size))
                        .collect();
                    let faces = widget::row::with_children(faces)
                        .spacing(-(face_size + 4.0) * FACE_OVERLAP)
                        .align_y(Alignment::Center);
                    let caption = self.language.about_contributors_more(others_count);
                    let pill_content = widget::row::with_capacity(2)
                        .spacing(caption_gap)
                        .align_y(Alignment::Center)
                        .push(faces)
                        .push(
                            widget::text::body(caption.clone())
                                .size(caption_size)
                                .class(cosmic::theme::Text::Color(muted)),
                        );
                    let pill = widget::button::custom(pill_content)
                        .class(contributors_pill_class())
                        .padding(pill_padding)
                        .on_press(Message::OpenUrl(CONTRIBUTORS_GRAPH_URL.to_string()));
                    section = section.push(
                        widget::container(widget::tooltip(
                            pill,
                            widget::text::caption(caption),
                            widget::tooltip::Position::Top,
                        ))
                        .width(Length::Fill)
                        .align_x(Horizontal::Center),
                    );
                }
            }
        }

        section.into()
    }
    fn about_info_row<'a>(
        &'a self,
        label: &'a str,
        value: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let value = value.into();
        if self.window_width < 560.0 {
            widget::column::with_capacity(2)
                .spacing(3)
                .width(Length::Fill)
                .push(widget::text::body(label))
                .push(value)
                .into()
        } else {
            widget::row::with_capacity(2)
                .spacing(20)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .push(widget::text::body(label).width(Length::Fixed(140.0)))
                .push(widget::container(value).width(Length::Fill))
                .into()
        }
    }

    pub(crate) fn view_about(&self) -> Element<'_, Message> {
        let compact = self.window_width < 620.0;
        let mut col = widget::column::with_capacity(6)
            .spacing(if compact { 12 } else { 18 })
            .padding(if compact { 12 } else { 24 })
            .align_x(Horizontal::Center)
            .width(Length::Fill);

        // Official high-resolution Kinetic A vector logo
        let logo_widget = widget::icon::from_svg_bytes(
            include_bytes!("../../resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg")
        )
        .icon()
        .size(if compact { 72 } else { 96 });

        let title_box = widget::column::with_capacity(3)
            .spacing(6)
            .align_x(Horizontal::Center)
            .push(widget::text::title1("Aura"))
            .push(widget::text::body(self.language.about_tagline()))
            .push(widget::text::caption(self.language.about_version_info()));

        let info_card = widget::column::with_capacity(3)
            .spacing(12)
            .padding(if compact { 12 } else { 18 })
            .width(Length::Fill)
            .max_width(560.0)
            .align_x(Horizontal::Center)
            .push(self.view_contributors())
            .push(self.about_info_row(
                self.language.about_license_lbl(),
                widget::text::body("GNU General Public License v3.0 (GPL-3.0)"),
            ));

        // Software Updates Card
        let update_card = {
            let mut u_col = widget::column::with_capacity(4)
                .spacing(10)
                .padding(if compact { 12 } else { 18 })
                .width(Length::Fill)
                .max_width(560.0);
            u_col = u_col.push(widget::text::title3(self.language.about_updates_title()));

            if crate::online::updater::is_flatpak() {
                u_col = u_col.push(widget::text::caption(self.language.about_flatpak_managed()));
            } else {
                match &self.update_status {
                    crate::app::UpdateStatus::Idle => {
                        let row = widget::flex_row(vec![
                            widget::text::body(format!("v{} • {}", env!("CARGO_PKG_VERSION"), self.language.about_up_to_date())).into(),
                            widget::button::standard(self.language.about_check_updates_btn())
                                .leading_icon(widget::icon::from_name("view-refresh-symbolic"))
                                .on_press(Message::CheckForUpdates { user_initiated: true })
                                .into(),
                        ])
                            .spacing(16)
                            .align_items(Alignment::Center)
                            .width(Length::Fill);
                        u_col = u_col.push(row);
                    }
                    crate::app::UpdateStatus::Checking => {
                        let row = widget::row::with_capacity(2)
                            .spacing(12)
                            .align_y(Alignment::Center)
                            .push(widget::icon::from_name("process-working-symbolic"))
                            .push(widget::text::body(self.language.about_checking_updates()));
                        u_col = u_col.push(row);
                    }
                    crate::app::UpdateStatus::UpToDate => {
                        let row = widget::flex_row(vec![
                            widget::text::body(format!("v{} • {}", env!("CARGO_PKG_VERSION"), self.language.about_up_to_date())).into(),
                            widget::button::standard(self.language.about_check_updates_btn())
                                .leading_icon(widget::icon::from_name("view-refresh-symbolic"))
                                .on_press(Message::CheckForUpdates { user_initiated: true })
                                .into(),
                        ])
                            .spacing(16)
                            .align_items(Alignment::Center)
                            .width(Length::Fill);
                        u_col = u_col.push(row);
                    }
                    crate::app::UpdateStatus::Available { latest_tag, notes, download_url, checksum_url } => {
                        let badge_text = format!("🚀 {} {} (actual: v{})", self.language.about_update_available(), latest_tag, env!("CARGO_PKG_VERSION"));
                        let update_btn = if let (Some(url), Some(checksum_url)) = (download_url, checksum_url) {
                            widget::button::suggested(format!("{} {}", self.language.about_update_now_btn(), latest_tag))
                                .leading_icon(widget::icon::from_name("software-update-available-symbolic"))
                                .on_press(Message::PerformGuiUpdate {
                                    download_url: url.clone(),
                                    checksum_url: checksum_url.clone(),
                                    version: latest_tag.clone(),
                                })
                        } else {
                            widget::button::standard(self.language.about_github_btn())
                                .on_press(Message::OpenGitHub)
                        };

                        let content_row = widget::flex_row(vec![
                            widget::text::body(badge_text).width(Length::Fill).into(),
                            widget::button::standard(self.language.about_update_details_btn())
                                .on_press(Message::ShowUpdateDialog)
                                .into(),
                            update_btn.into(),
                        ])
                        .spacing(16)
                        .align_items(Alignment::Center)
                        .width(Length::Fill);

                        u_col = u_col.push(content_row);
                        if !notes.trim().is_empty() {
                            let clean_notes = if notes.chars().count() > 180 {
                                format!("{}...", notes.chars().take(180).collect::<String>())
                            } else {
                                notes.clone()
                            };
                            u_col = u_col.push(widget::text::caption(clean_notes));
                        }
                    }
                    crate::app::UpdateStatus::Downloading { downloaded, total } => {
                        let progress = total.filter(|size| *size > 0)
                            .map(|size| format!("{}%", (downloaded.saturating_mul(100) / size).min(100)))
                            .unwrap_or_else(|| format!("{} MiB", downloaded / (1024 * 1024)));
                        let row = widget::row::with_capacity(2)
                            .spacing(12)
                            .align_y(Alignment::Center)
                            .push(widget::icon::from_name("process-working-symbolic"))
                            .push(widget::text::body(format!("{} — {}", self.language.about_updating(), progress)));
                        u_col = u_col.push(row);
                    }
                    crate::app::UpdateStatus::UpdatedSuccess { new_version } => {
                        let row = widget::flex_row(vec![
                            widget::text::body(format!("🎉 ¡Aura actualizada a {}!", new_version)).into(),
                            widget::button::suggested(self.language.about_restart_btn())
                                .leading_icon(widget::icon::from_name("system-restart-symbolic"))
                                .on_press(Message::RestartApp)
                                .into(),
                        ])
                            .spacing(16)
                            .align_items(Alignment::Center)
                            .width(Length::Fill);
                        u_col = u_col.push(row);
                    }
                    crate::app::UpdateStatus::Error(err) => {
                        let row = widget::flex_row(vec![
                            widget::text::caption(format!("Error: {}", err)).width(Length::Fill).into(),
                            widget::button::standard(self.language.about_check_updates_btn())
                                .leading_icon(widget::icon::from_name("view-refresh-symbolic"))
                                .on_press(Message::CheckForUpdates { user_initiated: true })
                                .into(),
                        ])
                            .spacing(16)
                            .align_items(Alignment::Center)
                            .width(Length::Fill);
                        u_col = u_col.push(row);
                    }
                }
            }

            widget::container(u_col)
                .width(Length::Fill)
                .max_width(560.0)
        };

        let action_buttons = widget::flex_row(vec![
                widget::button::standard(self.language.about_github_btn())
                    .leading_icon(widget::icon::from_name("web-browser-symbolic"))
                    .on_press(Message::OpenGitHub)
                    .into(),
                widget::button::standard(self.language.about_youtube_btn())
                    .leading_icon(widget::icon::from_name("media-playback-start-symbolic"))
                    .on_press(Message::OpenYouTube)
                    .into(),
                widget::button::suggested(self.language.about_donate_btn())
                    .leading_icon(widget::icon::from_name("emblem-favorite-symbolic"))
                    .on_press(Message::OpenPayPal)
                    .into(),
            ])
            .spacing(14)
            .align_items(Alignment::Center)
            .justify_content(widget::JustifyContent::Center)
            .width(Length::Fill);

        col = col.push(logo_widget)
            .push(title_box)
            .push(
                widget::container(info_card)
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .push(update_card)
            .push(
                widget::container(action_buttons)
                    .width(Length::Fill)
                    .max_width(560.0),
            );

        Element::from(widget::scrollable(col).height(Length::Fill))
    }
}
