use crate::app::{LauncherApp, Message};
use crate::core::scanner::compare_semver;
use crate::core::updater::ReleaseInfo;
use crate::i18n::Strings;
use crate::icons;
use crate::theme::ResolvedTheme;
use crate::widgets::ripple;
use iced::widget::{button, column, container, horizontal_space, row, scrollable, text, Column};
use iced::{Alignment, Background, Border, Color, Element, Length};

/// Modern Updates view with:
/// 1) Clean, spacious Markdown-formatted component release notes (NOT a cramped CMD box!)
/// 2) Clear Games Pending Update list
/// 3) Unified "Update All (N)" action matching Library's Update All button.
pub fn view_updates<'a>(
    app: &'a LauncherApp,
    rt: ResolvedTheme,
    s: &'static Strings,
) -> Element<'a, Message> {
    let pending = app.pending_update_games();
    let pending_count = pending.len();
    let busy = app.activity.active && app.activity.running;

    let mut update_all_btn = button(
        row![
            icons::download(if pending_count > 0 { rt.accent } else { rt.text_primary }),
            text(if pending_count > 0 {
                format!("{} ({pending_count})", s.btn_update_all)
            } else {
                s.btn_update_all.to_string()
            })
            .size(13)
            .wrapping(text::Wrapping::None)
            .color(if pending_count > 0 { rt.accent } else { rt.text_primary }),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([9, 16])
    .style(move |_, st| rt.secondary_button(st));
    if !busy {
        update_all_btn = update_all_btn.on_press(Message::RunUpdateAll);
    }

    let check_btn = ripple(
        button(
            row![
                icons::scan(rt.text_primary),
                text(s.btn_check_updates).size(12).wrapping(text::Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([9, 14])
        .style(move |_, st| rt.secondary_button(st))
        .on_press(Message::CheckUpdates),
        10.0,
        rt.preset.is_light,
    );

    let is_pre_channel = app.settings.include_prereleases;
    let channel_btn = |label: &'static str, enable_pre: bool| {
        let active = is_pre_channel == enable_pre;
        ripple(
            button(text(label).size(12).wrapping(text::Wrapping::None))
                .padding([8, 12])
                .style(move |_, st| rt.nav_button(active, st))
                .on_press(Message::IncludePrereleasesToggled(enable_pre)),
            10.0,
            rt.preset.is_light,
        )
    };
    let channel_switcher = row![
        channel_btn(s.updates_channel_stable, false),
        channel_btn(s.updates_channel_prerelease, true),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let section_header: Element<'a, Message> = if app.window_width < 1140.0 {
        column![
            text(s.updates_title).size(22).color(rt.text_primary),
            row![
                channel_switcher,
                horizontal_space(),
                check_btn,
                ripple(update_all_btn, 10.0, rt.preset.is_light),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(10)
        .width(Length::Fill)
        .into()
    } else {
        row![
            text(s.updates_title).size(22).color(rt.text_primary),
            horizontal_space(),
            channel_switcher,
            check_btn,
            ripple(update_all_btn, 10.0, rt.preset.is_light),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    };

    // Section 1: Component Releases with spacious Markdown-formatted release notes
    let comp_section = column![
        text(s.updates_components).size(15).color(rt.text_primary),
        release_card(
            "NoExcuse-FG",
            "2×–6× / Auto ML Frame Generation",
            &app.rel_fg,
            rt,
            s,
            rt.accent,
            !busy,
            app.checking_updates,
            Some("fg"),
        ),
        release_card(
            "NoExcuse-SR",
            "FSR4+ / FSR4− / FSR4− Lite Super Resolution",
            &app.rel_sr,
            rt,
            s,
            rt.accent_secondary,
            !busy,
            app.checking_updates,
            Some("sr"),
        ),
        release_card(
            "NoExcuse Launcher",
            "Native Rust Desktop App",
            &app.rel_launcher,
            rt,
            s,
            rt.success,
            !busy,
            app.checking_updates,
            Some("launcher"),
        ),
    ]
    .spacing(12);

    // Section 2: Games Pending Update
    let mut pending_col = Column::new().spacing(8);
    if pending.is_empty() {
        pending_col = pending_col.push(
            container(
                row![
                    icons::check(rt.success),
                    text(s.updates_all_current).size(13).color(rt.text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(16)
            .width(Length::Fill)
            .style(move |_| rt.card_style()),
        );
    } else {
        for g in pending {
            let fg_diff = if app.game_fg_needs_update(g) {
                let (tag, cur_ver) = if g.fg_installed && !g.fg_version.is_empty() {
                    ("FG", g.fg_version.as_str())
                } else {
                    ("FG Opti", g.opti_fg_version.as_str())
                };
                format!("{tag} {cur_ver} → {}", app.rel_fg.latest_tag)
            } else {
                String::new()
            };
            let sr_diff = if app.game_sr_needs_update(g) {
                let (tag, cur_ver) = if g.sr_installed && !g.sr_version.is_empty() {
                    ("SR", g.sr_version.as_str())
                } else {
                    ("SR Opti", g.opti_sr_version.as_str())
                };
                format!("{tag} {cur_ver} → {}", app.rel_sr.latest_tag)
            } else {
                String::new()
            };
            let diff_txt = [fg_diff, sr_diff]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join("   •   ");

            let open_id = g.id.clone();
            pending_col = pending_col.push(
                container(
                    row![
                        column![
                            text(app.display_name_for(g)).size(14).color(rt.text_primary),
                            text(diff_txt).size(12).color(rt.warning),
                        ]
                        .spacing(3),
                        horizontal_space(),
                        ripple(
                            button(text(s.btn_details).size(12))
                                .padding([6, 12])
                                .style(move |_, st| rt.secondary_button(st))
                                .on_press(Message::OpenGameDrawer(open_id)),
                            8.0,
                            rt.preset.is_light,
                        ),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([12, 16])
                .width(Length::Fill)
                .style(move |_| rt.card_style()),
            );
        }
    }

    let games_section = column![
        text(format!("{} ({pending_count})", s.updates_pending_games))
            .size(15)
            .color(rt.text_primary),
        pending_col,
    ]
    .spacing(10);

    scrollable(
        column![section_header, games_section, comp_section]
            .spacing(18)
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

fn release_card<'a>(
    name: &'static str,
    subtitle: &'static str,
    ri: &'a ReleaseInfo,
    rt: ResolvedTheme,
    s: &'static Strings,
    tint: Color,
    can_download: bool,
    checking_updates: bool,
    comp_key: Option<&'static str>,
) -> Element<'a, Message> {
    let ver_label = if ri.latest_tag.is_empty() {
        if checking_updates {
            s.updates_checking.to_string()
        } else {
            s.updates_not_checked.to_string()
        }
    } else {
        ri.latest_tag.clone()
    };

    let is_launcher = comp_key == Some("launcher");
    let current_launcher_ver = env!("CARGO_PKG_VERSION");
    let launcher_has_update = is_launcher
        && !ri.latest_tag.is_empty()
        && compare_semver(&ri.latest_tag, current_launcher_ver) > 0;

    let status_pill = if is_launcher {
        if ri.latest_tag.is_empty() {
            let lbl = if checking_updates {
                s.updates_checking
            } else {
                s.updates_not_checked
            };
            container(text(format!("{lbl} (v{current_launcher_ver})")).size(11).color(rt.text_muted))
                .padding([3, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.12, ..rt.text_muted })),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                })
        } else if launcher_has_update {
            container(text(format!("v{current_launcher_ver} → {}", ri.latest_tag)).size(11).color(rt.warning))
                .padding([3, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.16, ..rt.warning })),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                })
        } else {
            container(text(format!("{} (v{current_launcher_ver})", s.updates_up_to_date)).size(11).color(rt.success))
                .padding([3, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.16, ..rt.success })),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                })
        }
    } else if ri.is_cached {
        container(text(s.updates_cached).size(11).color(rt.success))
            .padding([3, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.16, ..rt.success })),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            })
    } else {
        container(text(s.updates_not_cached).size(11).color(rt.text_muted))
            .padding([3, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.12, ..rt.text_muted })),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            })
    };

    let mut title_row = row![
        text(name).size(16).color(rt.text_primary),
        container(text(ver_label).size(11).color(tint))
            .padding([2, 9])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.16, ..tint })),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            }),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if ri.is_prerelease {
        title_row = title_row.push(
            container(text(s.updates_prerelease_badge).size(10).color(rt.warning))
                .padding([2, 8])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.16, ..rt.warning })),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    let mut header = row![
        column![
            title_row,
            text(subtitle).size(12).color(rt.text_muted),
        ]
        .spacing(3),
        horizontal_space(),
        status_pill,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if let Some(comp) = comp_key {
        if comp == "launcher" {
            if launcher_has_update && !ri.setup_url.is_empty() && can_download {
                header = header.push(ripple(
                    button(
                        row![icons::download(Color::WHITE), text(s.updates_self_update).size(12)]
                            .spacing(6)
                            .align_y(Alignment::Center),
                    )
                    .padding([6, 12])
                    .style(move |_, st| rt.primary_button(st))
                    .on_press(Message::RunSelfUpdate),
                    8.0,
                    false,
                ));
            }
        } else if !ri.is_cached && !ri.zip_url.is_empty() && can_download {
            header = header.push(ripple(
                button(text(s.updates_download_pkg).size(12))
                    .padding([6, 12])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::DownloadComponentPackage(comp.to_string())),
                8.0,
                rt.preset.is_light,
            ));
        }
    }

    let mut card_col = column![header].spacing(12);

    if let Some(ref err) = ri.error {
        card_col = card_col.push(text(err.as_str()).size(12).color(rt.warning));
    } else if !ri.body.trim().is_empty() {
        card_col = card_col.push(render_markdown_notes(&ri.body, rt));
    }

    container(card_col)
        .padding(18)
        .width(Length::Fill)
        .style(move |_| rt.card_style())
        .into()
}

/// Clean, spacious Markdown renderer for GitHub release notes (headings, bullets, paragraphs).
/// Completely replaces the old cramped CMD-style box!
fn render_markdown_notes<'a>(body: &'a str, rt: ResolvedTheme) -> Element<'a, Message> {
    let mut col = Column::new().spacing(6).width(Length::Fill);
    let mut lines_shown = 0usize;
    let mut in_code_fence = false;

    for raw in body.lines() {
        if lines_shown >= 28 {
            col = col.push(text("…").size(12).color(rt.text_muted));
            break;
        }
        let line = raw.trim();
        if line.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if line.is_empty() || line == "---" || line == "***" {
            continue;
        }
        if in_code_fence {
            lines_shown += 1;
            col = col.push(
                text(raw.trim_end())
                    .size(12)
                    .color(rt.text_muted)
                    .wrapping(text::Wrapping::Word),
            );
            continue;
        }
        // Skip raw Markdown table alignment lines (| :--- | :--- |) and bare alert tags
        if line.starts_with('|') && line.contains("---") {
            continue;
        }
        if matches!(line, "> [!NOTE]" | "> [!IMPORTANT]" | "> [!CAUTION]" | "> [!WARNING]" | "> [!TIP]") {
            continue;
        }
        lines_shown += 1;

        if let Some(q) = line.strip_prefix("> ") {
            col = col.push(
                container(
                    text(strip_inline_md(q))
                        .size(12)
                        .color(rt.text_primary)
                        .wrapping(text::Wrapping::Word),
                )
                .padding([6, 12])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.10, ..rt.accent })),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
            );
            continue;
        }
        if line.starts_with('|') && line.ends_with('|') {
            let cells: Vec<String> = line
                .trim_matches('|')
                .split('|')
                .map(|c| strip_inline_md(c.trim()))
                .filter(|c| !c.is_empty())
                .collect();
            if !cells.is_empty() {
                col = col.push(
                    text(cells.join("  •  "))
                        .size(12)
                        .color(rt.text_muted)
                        .wrapping(text::Wrapping::Word),
                );
            }
            continue;
        }

        let clean = strip_inline_md(line);
        if let Some(h) = line.strip_prefix("### ") {
            col = col.push(text(strip_inline_md(h)).size(13).color(rt.accent_secondary));
        } else if let Some(h) = line.strip_prefix("## ") {
            col = col.push(text(strip_inline_md(h)).size(14).color(rt.text_primary));
        } else if let Some(h) = line.strip_prefix("# ") {
            col = col.push(text(strip_inline_md(h)).size(15).color(rt.text_primary));
        } else if let Some(b) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "))
        {
            col = col.push(
                row![
                    text("•").size(13).color(rt.accent),
                    text(strip_inline_md(b))
                        .size(13)
                        .color(rt.text_muted)
                        .wrapping(text::Wrapping::Word),
                ]
                .spacing(8),
            );
        } else {
            col = col.push(
                text(clean)
                    .size(13)
                    .color(rt.text_muted)
                    .wrapping(text::Wrapping::Word),
            );
        }
    }

    col.into()
}

fn strip_inline_md(s: &str) -> String {
    // 1. Replace markdown links [label](url) -> label (and image ![alt](url) -> alt)
    let mut linked = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open_b) = rest.find('[') {
        let prefix = &rest[..open_b];
        let is_img = prefix.ends_with('!');
        let after_b = &rest[open_b + 1..];
        if let Some(close_b) = after_b.find("](") {
            let label = &after_b[..close_b];
            let after_paren = &after_b[close_b + 2..];
            if let Some(close_p) = after_paren.find(')') {
                if is_img {
                    linked.push_str(&prefix[..prefix.len() - 1]);
                } else {
                    linked.push_str(prefix);
                }
                linked.push_str(label);
                rest = &after_paren[close_p + 1..];
                continue;
            }
        }
        linked.push_str(&rest[..open_b + 1]);
        rest = after_b;
    }
    linked.push_str(rest);

    // 2. Remove bold/strike/code markers (** , __ , ~~ , `)
    let cleaned = linked
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('`', "");

    // 3. Remove paired *italic* markers without eating standalone multiplication asterisks
    let mut out = String::with_capacity(cleaned.len());
    let chars: Vec<char> = cleaned.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '*' {
            let prev_space = i == 0 || chars[i - 1].is_whitespace() || matches!(chars[i - 1], '(' | '[' | '"' | '\'');
            let next_non_space = i + 1 < chars.len() && !chars[i + 1].is_whitespace();
            if prev_space && next_non_space {
                if let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '*') {
                    let end = i + 1 + end_rel;
                    if end > i + 1 && !chars[end - 1].is_whitespace() {
                        for &c in &chars[i + 1..end] {
                            out.push(c);
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
