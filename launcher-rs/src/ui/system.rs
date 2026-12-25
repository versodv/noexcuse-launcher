use crate::app::{LauncherApp, Message};
use crate::core::diagnostics::{format_bytes, CacheTarget};
use crate::i18n::Strings;
use crate::icons;
use crate::theme::ResolvedTheme;
use crate::widgets::ripple;
use crate::config::TrayBehavior;
use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, toggler,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

pub fn view_system<'a>(
    app: &'a LauncherApp,
    rt: ResolvedTheme,
    s: &'static Strings,
) -> Element<'a, Message> {
    let tray_btn = |label: &'static str, tb: TrayBehavior| {
        let active = app.settings.tray_behavior == tb;
        ripple(
            button(text(label).size(13))
                .padding([9, 14])
                .style(move |_, st| rt.nav_button(active, st))
                .on_press(Message::TrayBehaviorChanged(tb)),
            12.0,
            rt.preset.is_light,
        )
    };

    let tray_card = container(
        column![
            text(s.tray_title).size(16).color(rt.text_primary),
            row![
                tray_btn(s.tray_close, TrayBehavior::CloseToTray),
                tray_btn(s.tray_minimize, TrayBehavior::MinimizeToTray),
                tray_btn(s.tray_disabled, TrayBehavior::Disabled),
            ]
            .spacing(10),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_| rt.card_style());

    let toggle_row = |title: &'static str,
                      desc: &'static str,
                      val: bool,
                      on_toggle: fn(bool) -> Message| {
        row![
            column![
                text(title).size(13).color(rt.text_primary),
                text(desc).size(11).color(rt.text_muted),
            ]
            .spacing(2),
            horizontal_space(),
            toggler(val).on_toggle(on_toggle),
        ]
        .align_y(Alignment::Center)
    };

    let startup_card = container(
        column![
            text(s.sys_startup_title).size(16).color(rt.text_primary),
            toggle_row(
                s.sys_start_with_windows,
                s.sys_start_with_windows_desc,
                app.settings.start_with_windows,
                Message::StartWithWindowsToggled,
            ),
            toggle_row(
                s.sys_auto_check,
                s.sys_auto_check_desc,
                app.settings.auto_check_updates,
                Message::AutoCheckUpdatesToggled,
            ),
            toggle_row(
                s.sys_include_prereleases,
                s.sys_include_prereleases_desc,
                app.settings.include_prereleases,
                Message::IncludePrereleasesToggled,
            ),
            toggle_row(
                s.sys_reduce_motion,
                s.sys_reduce_motion_desc,
                app.settings.reduce_motion,
                Message::ReduceMotionToggled,
            ),
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_| rt.card_style());

    // Support Bundle (.zip) Card
    let mut diag_btn = button(
        row![
            icons::archive(Color::WHITE),
            text(s.sys_diag_create).size(13),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([9, 16])
    .style(move |_, st| rt.primary_button(st));
    if !app.system_busy {
        diag_btn = diag_btn.on_press(Message::CreateSupportBundle(None));
    }

    let open_data_btn = ripple(
        button(
            row![
                icons::folder_open(rt.text_primary),
                text(s.sys_diag_open_data).size(12).color(rt.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 14])
        .style(move |_, st| rt.secondary_button(st))
        .on_press(Message::OpenDataFolder),
        10.0,
        rt.preset.is_light,
    );

    let diag_card = container(
        column![
            text(s.sys_diag_title).size(16).color(rt.text_primary),
            text(s.sys_diag_desc).size(12).color(rt.text_muted),
            row![
                ripple(diag_btn, 10.0, false),
                open_data_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_| rt.card_style());

    // Cache & Disk Cleaner Card
    let ci = &app.cache_info;
    let stat_badge = |bytes: u64, files: u64| {
        let lbl = format!("{}  •  {} {}", format_bytes(bytes), files, s.sys_files_word);
        container(text(lbl).size(11).color(rt.text_muted))
            .padding([3, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.10, ..rt.text_primary })),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
    };

    let clean_btn = |label: &'static str, target: CacheTarget, danger: bool| {
        let col = if danger { rt.danger } else { rt.text_primary };
        let mut b = button(
            row![icons::trash(col), text(label).size(12).color(col)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(move |_, st| rt.secondary_button(st));
        let blocked_by_job = matches!(target, CacheTarget::PackagesAll) && app.activity.running;
        if !app.system_busy && !blocked_by_job {
            b = b.on_press(Message::ClearCache(target));
        }
        ripple(b, 8.0, rt.preset.is_light)
    };

    let cache_row_box = |content: Element<'a, Message>| {
        container(content)
            .padding([11, 14])
            .width(Length::Fill)
            .style(move |_| rt.elevated_card_style())
    };

    let pkg_row = cache_row_box(
        row![
            column![
                text(s.sys_cache_packages).size(13).color(rt.text_primary),
                stat_badge(ci.packages.bytes, ci.packages.files),
            ]
            .spacing(5),
            horizontal_space(),
            clean_btn(s.sys_cache_prune_old, CacheTarget::PackagesOld, false),
            clean_btn(s.sys_cache_clear_all, CacheTarget::PackagesAll, true),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    );

    let fg_row = cache_row_box(
        row![
            column![
                text(s.sys_cache_fg).size(13).color(rt.text_primary),
                stat_badge(ci.fg_cache.bytes, ci.fg_cache.files),
            ]
            .spacing(5),
            horizontal_space(),
            clean_btn(s.sys_cache_clear, CacheTarget::FgCache, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    );

    let sr_row = cache_row_box(
        row![
            column![
                text(s.sys_cache_sr).size(13).color(rt.text_primary),
                stat_badge(ci.sr_cache.bytes, ci.sr_cache.files),
            ]
            .spacing(5),
            horizontal_space(),
            clean_btn(s.sys_cache_clear, CacheTarget::SrCache, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    );

    let covers_row = cache_row_box(
        row![
            column![
                text(s.sys_cache_covers).size(13).color(rt.text_primary),
                row![
                    stat_badge(ci.covers.bytes, ci.covers.files),
                    text(s.sys_cache_covers_note).size(11).color(rt.text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(5),
            horizontal_space(),
            clean_btn(s.sys_cache_clear, CacheTarget::Covers, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    );

    let log_row = cache_row_box(
        row![
            column![
                text(s.sys_cache_log).size(13).color(rt.text_primary),
                stat_badge(ci.launcher_log.bytes, ci.launcher_log.files),
            ]
            .spacing(5),
            horizontal_space(),
            clean_btn(s.sys_cache_clear, CacheTarget::LauncherLog, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    );

    let total_cache_bytes = ci.packages.bytes
        + ci.fg_cache.bytes
        + ci.sr_cache.bytes
        + ci.covers.bytes
        + ci.launcher_log.bytes;

    let cache_card = container(
        column![
            row![
                column![
                    text(s.sys_cache_title).size(16).color(rt.text_primary),
                    text(format!("{}  •  {}", s.sys_cache_desc, format_bytes(total_cache_bytes)))
                        .size(12)
                        .color(rt.text_muted),
                ]
                .spacing(3),
                horizontal_space(),
                ripple(
                    button(
                        row![icons::scan(rt.text_primary), text(s.sys_cache_refresh).size(12)]
                            .spacing(6)
                            .align_y(Alignment::Center),
                    )
                    .padding([7, 12])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::RefreshCacheInfo),
                    8.0,
                    rt.preset.is_light,
                ),
            ]
            .align_y(Alignment::Center),
            pkg_row,
            fg_row,
            sr_row,
            covers_row,
            log_row,
        ]
        .spacing(10),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_| rt.card_style());

    // Profile Export / Import Card
    let profile_card = container(
        column![
            text(s.sys_profile_title).size(16).color(rt.text_primary),
            text(s.sys_profile_desc).size(12).color(rt.text_muted),
            row![
                ripple(
                    button(
                        row![icons::upload(rt.text_primary), text(s.sys_profile_export).size(12)]
                            .spacing(7)
                            .align_y(Alignment::Center),
                    )
                    .padding([9, 15])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::ExportProfile),
                    10.0,
                    rt.preset.is_light,
                ),
                ripple(
                    button(
                        row![icons::download(rt.text_primary), text(s.sys_profile_import).size(12)]
                            .spacing(7)
                            .align_y(Alignment::Center),
                    )
                    .padding([9, 15])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::ImportProfile),
                    10.0,
                    rt.preset.is_light,
                ),
            ]
            .spacing(10),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_| rt.card_style());

    let mut content = column![text(s.system_title).size(22).color(rt.text_primary)].spacing(16);

    if let Some((ok, ref msg)) = app.system_status_msg {
        let tint = if ok { rt.success } else { rt.danger };
        content = content.push(
            container(
                row![
                    if ok {
                        icons::check(tint)
                    } else {
                        icons::shield(tint)
                    },
                    text(msg.as_str()).size(12).color(rt.text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.15, ..tint })),
                border: Border {
                    color: Color { a: 0.45, ..tint },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    content = content
        .push(tray_card)
        .push(startup_card)
        .push(diag_card)
        .push(cache_card)
        .push(profile_card);

    scrollable(
        content
            .padding(iced::Padding {
                top: 6.0,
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
