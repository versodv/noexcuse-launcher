use crate::app::{LauncherApp, LibraryFilter, Message};
use crate::config::{CardSize, ViewMode};
use crate::core::scanner::GameEntry;
use crate::i18n::Strings;
use crate::icons;
use crate::theme::ResolvedTheme;
use crate::widgets::ripple;
use iced::widget::{
    button, column, container, horizontal_space, image as iced_image, row, scrollable, stack, text,
    vertical_space, Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};

pub fn view_library_body<'a>(
    app: &'a LauncherApp,
    rt: ResolvedTheme,
    s: &'static Strings,
) -> Element<'a, Message> {
    let filtered = app.filtered_games();

    if filtered.is_empty() {
        let empty_card = container(
            column![
                text(if app.scanning {
                    s.btn_scanning
                } else {
                    s.empty_library_title
                })
                .size(18)
                .color(rt.text_primary),
                text(s.empty_library_sub).size(13).color(rt.text_muted),
            ]
            .spacing(8)
            .max_width(580),
        )
        .padding(24)
        .style(move |_| rt.card_style());

        return container(empty_card)
            .padding(iced::Padding {
                top: 10.0,
                right: 22.0,
                bottom: 20.0,
                left: 22.0,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let content: Element<'a, Message> = match app.settings.view_mode {
        ViewMode::Grid => view_grid(app, &filtered, rt),
        ViewMode::List => view_list(app, &filtered, rt, s),
    };

    scrollable(
        container(content)
            .padding(iced::Padding {
                top: 12.0,
                right: 22.0,
                bottom: 24.0,
                left: 22.0,
            })
            .width(Length::Fill),
    )
    .style(move |_, st| rt.scrollable_style(st))
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_grid<'a>(
    app: &'a LauncherApp,
    games: &[&'a GameEntry],
    rt: ResolvedTheme,
) -> Element<'a, Message> {
    // Responsive column count & 2:3 poster aspect ratio based on actual window width
    // (sidebar = 232px, horizontal padding = 22px * 2 = 44px, scrollbar margin ~ 8px)
    let gap = 14.0_f32;
    let avail_w = (app.window_width - 232.0 - 52.0).max(320.0);
    let target_w = match app.settings.card_size {
        CardSize::Compact => 162.0_f32,
        CardSize::Normal => 194.0_f32,
        CardSize::Large => 242.0_f32,
    };
    let cols = (((avail_w + gap) / (target_w + gap)).round() as usize).clamp(2, 14);
    let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(120.0);
    // Cover textures are pre-cropped to 340x510 (2:3); keep poster height proportional
    // so maximizing on 1440p/4K displays never stretches cover artwork horizontally.
    let poster_h = (card_w * 1.46).round().clamp(180.0, 380.0);

    let mut rows_col = Column::new().spacing(gap).width(Length::Fill);

    for chunk in games.chunks(cols) {
        let mut r = Row::new().spacing(gap).width(Length::Fill);
        for game in chunk {
            let card = build_poster_card(app, game, rt, poster_h);
            r = r.push(container(card).width(Length::FillPortion(1)));
        }
        // Pad incomplete final row so cards keep exact column width
        for _ in chunk.len()..cols {
            r = r.push(container(text("")).width(Length::FillPortion(1)));
        }
        rows_col = rows_col.push(r);
    }

    rows_col.into()
}

fn build_poster_card<'a>(
    app: &'a LauncherApp,
    game: &'a GameEntry,
    rt: ResolvedTheme,
    poster_h: f32,
) -> Element<'a, Message> {
    let display_name = app.display_name_for(game);
    let is_selected = app.selected_game_id.as_deref() == Some(game.id.as_str());
    let needs_update = app.game_has_update(game);
    let is_fav = app.settings.game_override_bool(&game.id, "favorite");
    let cover_handle = app.cover_handles.get(&game.id).cloned();

    // Poster visual (pre-rounded 2:3 cover image or sleek rounded monogram fallback)
    let top_only_radius = iced::border::Radius {
        top_left: rt.radius,
        top_right: rt.radius,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };

    let poster_visual: Element<'a, Message> = if let Some(handle) = cover_handle {
        iced_image(handle)
            .width(Length::Fill)
            .height(Length::Fixed(poster_h))
            .content_fit(ContentFit::Fill)
            .into()
    } else {
        let initials: String = display_name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .collect::<String>()
            .to_uppercase();
        let initials = if initials.is_empty() {
            "?".to_string()
        } else {
            initials
        };
        container(
            column![
                text(initials).size(36).color(Color { a: 0.72, ..rt.text_primary }),
                text(display_name.clone())
                    .size(11)
                    .color(rt.text_muted)
                    .wrapping(text::Wrapping::Word),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(poster_h))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(12)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.55, ..rt.bg_elevated })),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: top_only_radius,
            },
            ..Default::default()
        })
        .into()
    };

    // Minimal corner badges overlaid cleanly on top of poster
    let source_pill = container(
        text(game.source.as_str())
            .size(10)
            .color(Color::WHITE),
    )
    .padding([3, 8])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.05, 0.05, 0.09, 0.78))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    });

    let mut right_badges = Row::new().spacing(4).align_y(Alignment::Center);
    if is_fav {
        right_badges = right_badges.push(
            container(icons::star(rt.warning))
                .padding([3, 5])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.05, 0.05, 0.09, 0.76))),
                    border: Border { radius: 6.0.into(), ..Default::default() },
                    ..Default::default()
                }),
        );
    }
    if game.anti_cheat_detected {
        right_badges = right_badges.push(
            container(icons::shield(rt.warning))
                .padding([3, 5])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.18, 0.10, 0.02, 0.86))),
                    border: Border {
                        color: Color { a: 0.7, ..rt.warning },
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }
    if game.fg_installed || game.opti_fg_installed {
        right_badges = right_badges.push(badge_chip("FG", rt.accent));
    }
    if game.sr_installed || game.opti_sr_installed {
        right_badges = right_badges.push(badge_chip("SR", rt.accent_secondary));
    }
    if needs_update {
        right_badges = right_badges.push(
            container(icons::arrow_up(Color::from_rgb8(14, 16, 22)))
                .padding([3, 5])
                .style(move |_| container::Style {
                    background: Some(Background::Color(rt.warning)),
                    border: Border {
                        radius: 6.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }

    let badge_overlay = container(
        row![source_pill, horizontal_space(), right_badges]
            .width(Length::Fill)
            .align_y(Alignment::Center),
    )
    .padding(8)
    .width(Length::Fill);

    let poster_stack = container(stack![poster_visual, badge_overlay])
        .width(Length::Fill)
        .height(Length::Fixed(poster_h))
        .clip(true);

    let sub_layout = if !game.fg_proxy_dll.is_empty() {
        format!("ZT:{}", game.fg_proxy_dll)
    } else {
        game.layout.clone()
    };

    let status_dot: Element<'a, Message> = if needs_update {
        icons::arrow_up(rt.warning).into()
    } else if game.fg_installed || game.sr_installed || game.opti_fg_installed || game.opti_sr_installed {
        icons::check(rt.success).into()
    } else {
        text("").size(11).into()
    };

    let card_footer = container(
        column![
            text(display_name)
                .size(13)
                .color(rt.text_primary)
                .wrapping(text::Wrapping::None),
            row![
                text(sub_layout).size(11).color(rt.text_muted),
                horizontal_space(),
                status_dot,
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(4),
    )
    .padding([10, 11])
    .width(Length::Fill)
    .clip(true);

    let card_body = column![poster_stack, card_footer].width(Length::Fill);
    let radius = rt.radius;
    let game_id = game.id.clone();

    let card_btn = button(card_body)
        .width(Length::Fill)
        .padding(0)
        .style(move |_, st| {
            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hovered || is_selected {
                    Color { a: 0.88, ..rt.bg_elevated }
                } else {
                    Color { a: 0.68, ..rt.bg_surface }
                })),
                text_color: rt.text_primary,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if hovered { 0.44 } else { 0.26 }),
                    offset: Vector::new(0.0, if hovered { 8.0 } else { 4.0 }),
                    blur_radius: if hovered { 22.0 } else { 12.0 },
                },
            }
        })
        .on_press(Message::OpenGameDrawer(game_id));

    container(ripple(card_btn, radius, rt.preset.is_light))
        .clip(true)
        .into()
}

fn view_list<'a>(
    app: &'a LauncherApp,
    games: &[&'a GameEntry],
    rt: ResolvedTheme,
    s: &'static Strings,
) -> Element<'a, Message> {
    let mut col = Column::new().spacing(8).width(Length::Fill);

    for game in games {
        let display_name = app.display_name_for(game);
        let is_selected = app.selected_game_id.as_deref() == Some(game.id.as_str());
        let needs_update = app.game_has_update(game);
        let is_fav = app.settings.game_override_bool(&game.id, "favorite");
        let custom_exe = app
            .settings
            .game_override_str(&game.id, "customExe")
            .unwrap_or_default();
        let can_play = !custom_exe.is_empty()
            || !game.exe_path.is_empty()
            || (game.source.eq_ignore_ascii_case("Steam") && !game.steam_app_id.is_empty());
        let game_id = game.id.clone();

        let mut badges = Row::new().spacing(6).align_y(Alignment::Center);
        if is_fav {
            badges = badges.push(icons::star(rt.warning));
        }
        if game.anti_cheat_detected {
            badges = badges.push(badge_chip("Anti-Cheat", rt.warning));
        }
        if game.fg_installed || game.opti_fg_installed {
            badges = badges.push(badge_chip("FG", rt.accent));
        }
        if game.sr_installed || game.opti_sr_installed {
            badges = badges.push(badge_chip("SR", rt.accent_secondary));
        }
        if needs_update {
            badges = badges.push(badge_chip(s.badge_update, rt.warning));
        } else if game.fg_installed || game.sr_installed || game.opti_fg_installed || game.opti_sr_installed {
            badges = badges.push(icons::check(rt.success));
        }

        let thumb: Element<'a, Message> = if let Some(handle) = app.thumb_handles.get(&game.id) {
            iced_image(handle.clone())
                .width(36)
                .height(48)
                .content_fit(ContentFit::Fill)
                .into()
        } else {
            container(
                text(display_name.chars().next().unwrap_or('?').to_string())
                    .size(14)
                    .color(rt.text_muted),
            )
            .width(36)
            .height(48)
            .center_x(36)
            .center_y(48)
            .style(move |_| rt.elevated_card_style())
            .into()
        };

        let sub_layout = if !game.fg_proxy_dll.is_empty() {
            format!("{}  •  ZT:{}", game.source, game.fg_proxy_dll)
        } else {
            format!("{}  •  {}", game.source, game.layout)
        };

        let row_btn = ripple(
            button(
                row![
                    thumb,
                    column![
                        text(display_name).size(14).color(rt.text_primary),
                        text(sub_layout).size(11).color(rt.text_muted),
                    ]
                    .spacing(3),
                    horizontal_space(),
                    badges,
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(move |_, st| {
                let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
                let bg = if rt.preset.is_light {
                    if is_selected {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.94)
                    } else if hovered {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.84)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.62)
                    }
                } else if is_selected {
                    Color { a: 0.88, ..rt.bg_elevated }
                } else if hovered {
                    Color { a: 0.78, ..rt.bg_elevated }
                } else {
                    Color { a: 0.56, ..rt.bg_surface }
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: rt.text_primary,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 14.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OpenGameDrawer(game_id.clone())),
            14.0,
            rt.preset.is_light,
        );

        let mut play_btn_raw = button(
            row![icons::play(Color::WHITE), text(s.drawer_play).size(12)]
                .spacing(5)
                .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .style(move |_, st| rt.primary_button(st));
        if can_play {
            play_btn_raw = play_btn_raw.on_press(Message::LaunchGame(game_id));
        }

        let item_row = row![
            container(row_btn).width(Length::Fill),
            ripple(play_btn_raw, 10.0, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        col = col.push(item_row);
    }

    col.push(vertical_space().height(8)).into()
}

fn badge_chip<'a>(label: &'a str, color: Color) -> Element<'a, Message> {
    let txt_color = if (0.299 * color.r + 0.587 * color.g + 0.114 * color.b) > 0.62 {
        Color::from_rgb8(12, 14, 20)
    } else {
        Color::WHITE
    };
    container(text(label).size(10).color(txt_color))
        .padding([3, 7])
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

pub fn matches_filter(
    app: &LauncherApp,
    g: &GameEntry,
    filter: LibraryFilter,
    query: &str,
) -> bool {
    let is_hidden = app.settings.game_override_bool(&g.id, "hidden");
    let is_fav = app.settings.game_override_bool(&g.id, "favorite");
    let pass_filter = match filter {
        LibraryFilter::All => !is_hidden,
        LibraryFilter::Installed => {
            !is_hidden && (g.fg_installed || g.sr_installed || g.opti_fg_installed || g.opti_sr_installed)
        }
        LibraryFilter::Updates => !is_hidden && app.game_has_update(g),
        LibraryFilter::Favorites => !is_hidden && is_fav,
        LibraryFilter::Hidden => is_hidden,
    };
    if !pass_filter {
        return false;
    }
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let name = app.display_name_for(g).to_lowercase();
    name.contains(&q) || g.source.to_lowercase().contains(&q)
}
