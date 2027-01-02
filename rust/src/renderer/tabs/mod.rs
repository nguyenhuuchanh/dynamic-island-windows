mod clip;
mod focus;
mod music;
mod shelf;

use std::f32::consts::{PI, TAU};

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_ELLIPSE,
};

use crate::state::{ExpandedTab, HitAction, HudKind, IslandAppState, RectF, Rgba, SkinPalette};

use super::borders::border_chip_color;
use super::glyphs::{
    battery_text_color, draw_battery_icon, draw_bolt_glyph, draw_capslock_glyph,
    draw_diamond_glyph, draw_orb, draw_power_glyph, draw_spark_glyph, draw_speaker_glyph,
    draw_sun_glyph,
};
use super::{
    draw_text, fill_round, get_transform, is_hovered, set_col, stroke_round, to_d2d_rect,
    GpuPipeline,
};

pub(super) fn emerald_col(is_light: bool, alpha: f32) -> Rgba {
    if is_light {
        Rgba::new(4, 120, 87, alpha)
    } else {
        Rgba::new(52, 211, 153, alpha)
    }
}

pub(super) fn rose_col(is_light: bool, alpha: f32) -> Rgba {
    if is_light {
        Rgba::new(190, 18, 60, alpha)
    } else {
        Rgba::new(251, 113, 133, alpha)
    }
}

pub(super) fn amber_col(is_light: bool, alpha: f32) -> Rgba {
    if is_light {
        Rgba::new(180, 83, 9, alpha)
    } else {
        Rgba::new(251, 191, 36, alpha)
    }
}

pub(super) fn sky_col(is_light: bool, alpha: f32) -> Rgba {
    if is_light {
        Rgba::new(3, 105, 161, alpha)
    } else {
        Rgba::new(125, 211, 252, alpha)
    }
}

pub(super) fn indigo_col(is_light: bool, alpha: f32) -> Rgba {
    if is_light {
        Rgba::new(79, 70, 229, alpha)
    } else {
        Rgba::new(129, 140, 248, alpha)
    }
}

pub(super) fn accent_ink(accent: Rgba, is_light: bool, alpha: f32) -> Rgba {
    accent.adaptive_ink(is_light).with_alpha(alpha)
}

pub(super) fn accent_bar(accent: Rgba, is_light: bool, alpha: f32) -> Rgba {
    accent.adaptive_bar(is_light).with_alpha(alpha)
}

/// High-contrast slider knob that remains crisp on both `CrystalDaylight` and dark glass skins.
pub(super) fn draw_slider_knob(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    x: f32,
    y: f32,
    radius: f32,
    is_light: bool,
    alpha: f32,
) {
    let ell = D2D1_ELLIPSE {
        point: D2D_POINT_2F { x, y },
        radiusX: radius,
        radiusY: radius,
    };
    unsafe {
        set_col(brush, Rgba::new(255, 255, 255, alpha));
        ctx.FillEllipse(&ell, brush);
        if is_light {
            set_col(brush, Rgba::new(15, 23, 42, 0.36 * alpha));
            ctx.DrawEllipse(&ell, brush, 1.0, None);
        }
    }
}

/// Minimalist 2.2 DIP glass scrollbar for overflow lists (`Clipboard` and `Mixer`).
pub(super) fn draw_scrollbar(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    x: f32,
    top_y: f32,
    track_h: f32,
    offset: usize,
    visible: usize,
    total: usize,
    pal: SkinPalette,
    alpha: f32,
) {
    if total <= visible || track_h <= 12.0 {
        return;
    }
    let track = RectF::new(x, top_y, 2.2, track_h);
    fill_round(ctx, brush, track, 1.1, pal.track_well.mul_alpha(0.55 * alpha));
    let thumb_h = (track_h * (visible as f32 / total as f32)).clamp(14.0, track_h);
    let max_off = (total - visible).max(1) as f32;
    let travel = (track_h - thumb_h).max(0.0);
    let ty = top_y + travel * (offset as f32 / max_off).clamp(0.0, 1.0);
    fill_round(
        ctx,
        brush,
        RectF::new(x, ty, 2.2, thumb_h),
        1.1,
        pal.secondary_text.mul_alpha(0.55 * alpha),
    );
}

pub(super) fn draw_compact(
    pipe: &GpuPipeline,
    state: &IslandAppState,
    pill: RectF,
    pal: SkinPalette,
    accent: Rgba,
    alpha: f32,
) {
    let ctx = &pipe.ctx;
    let brush = &pipe.brush;
    let cy = pill.y + pill.h * 0.5;
    let music_playing = state.media.has_media && state.media.is_playing;
    let bar_col = accent_bar(accent, pal.is_light, alpha);

    // Left status orb or spinning album art + micro track progress ring (0 COM allocs)
    let orb_r = 9.5;
    let orb_cx = pill.x + 15.5;
    if music_playing {
        if let Some(ref circle_bmp) = pipe.cached_art_circle_bmp {
            let art_rect = RectF::new(orb_cx - orb_r, cy - orb_r, orb_r * 2.0, orb_r * 2.0);
            unsafe {
                let prev = get_transform(ctx);
                ctx.SetTransform(&Matrix3x2::rotation(state.art_rot_deg, orb_cx, cy));
                ID2D1RenderTarget::DrawBitmap(
                    ctx,
                    circle_bmp,
                    Some(&to_d2d_rect(art_rect)),
                    alpha,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
                ctx.SetTransform(&prev);
                set_col(brush, Rgba::new(10, 14, 22, 0.9 * alpha));
                ctx.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: orb_cx, y: cy },
                        radiusX: 2.1,
                        radiusY: 2.1,
                    },
                    brush,
                );
            }
        } else {
            draw_orb(ctx, brush, orb_cx, cy, orb_r, accent, pal.is_light, alpha);
        }

        let prog = state.media.progress.clamp(0.0, 1.0);
        if prog > 0.02 {
            let rr = orb_r + 1.6;
            let segs = ((prog * 14.0).ceil() as usize).max(1);
            let start = -PI * 0.5;
            set_col(brush, bar_col.mul_alpha(0.85));
            let mut p0 = D2D_POINT_2F {
                x: orb_cx + start.cos() * rr,
                y: cy + start.sin() * rr,
            };
            unsafe {
                for i in 1..=segs {
                    let a = start + TAU * prog * (i as f32 / segs as f32);
                    let p1 = D2D_POINT_2F {
                        x: orb_cx + a.cos() * rr,
                        y: cy + a.sin() * rr,
                    };
                    ctx.DrawLine(p0, p1, brush, 1.25, Some(&pipe.round_stroke));
                    p0 = p1;
                }
            }
        }
    } else {
        draw_orb(ctx, brush, orb_cx, cy, orb_r, accent, pal.is_light, alpha);
    }

    // Center & Right: supports simultaneous Music + Pomodoro badge without hiding Pomodoro!
    if music_playing && state.pomodoro.is_running {
        let pomo_c = if state.pomodoro.is_break {
            emerald_col(pal.is_light, alpha)
        } else {
            amber_col(pal.is_light, alpha)
        };
        let badge_r = RectF::new(pill.right() - 69.0, cy - 8.5, 42.0, 17.0);
        fill_round(
            ctx,
            brush,
            badge_r,
            6.5,
            pomo_c.with_alpha(if pal.is_light { 0.16 } else { 0.24 } * alpha),
        );
        let p_time = state.pomodoro.formatted_time();
        draw_text(pipe, &pipe.formats.small_bold, &p_time, badge_r, pomo_c);

        let bx = pill.right() - 22.0;
        for i in 0..3 {
            let amp = 0.28 + 0.72 * ((state.eq_phase + i as f32 * 1.2).sin() * 0.5 + 0.5);
            let bh = 11.5 * amp;
            let bar = RectF::new(bx + i as f32 * 4.2, cy + 5.8 - bh, 2.3, bh);
            fill_round(ctx, brush, bar, 1.15, bar_col);
        }

        let text_rect = RectF::new(
            pill.x + 31.0,
            pill.y,
            (pill.w - 31.0 - 74.0).max(40.0),
            pill.h,
        );
        draw_text(
            pipe,
            &pipe.formats.body_semi,
            &state.media.title,
            text_rect,
            pal.primary_text.mul_alpha(alpha),
        );
    } else if music_playing {
        let text_rect = RectF::new(
            pill.x + 31.0,
            pill.y,
            (pill.w - 31.0 - 30.0).max(40.0),
            pill.h,
        );
        draw_text(
            pipe,
            &pipe.formats.body_semi,
            &state.media.title,
            text_rect,
            pal.primary_text.mul_alpha(alpha),
        );

        let bx = pill.right() - 25.0;
        for i in 0..4 {
            let amp = 0.28 + 0.72 * ((state.eq_phase + i as f32 * 1.15).sin() * 0.5 + 0.5);
            let bh = 12.0 * amp;
            let bar = RectF::new(bx + i as f32 * 4.2, cy + 6.0 - bh, 2.4, bh);
            fill_round(ctx, brush, bar, 1.2, bar_col);
        }
    } else {
        let text_rect = RectF::new(
            pill.x + 31.0,
            pill.y,
            (pill.w - 31.0 - 70.0).max(40.0),
            pill.h,
        );
        if state.pomodoro.is_running {
            let tag = if state.pomodoro.is_break { "Nghỉ" } else { "Học" };
            let p_str = state.pomodoro.formatted_time();
            let lbl = sfmt!(32, "{} · {}", p_str, tag);
            draw_text(
                pipe,
                &pipe.formats.body_semi,
                lbl.as_str(),
                text_rect,
                pal.primary_text.mul_alpha(alpha),
            );
        } else {
            draw_text(
                pipe,
                &pipe.formats.body_semi,
                &state.clock_text,
                text_rect,
                pal.primary_text.mul_alpha(alpha),
            );
        }

        let bat_rect = RectF::new(pill.right() - 65.0, cy - 5.0, 20.0, 10.0);
        draw_battery_icon(ctx, brush, bat_rect, state.battery, pal.is_light, alpha);
        let pct_buf = if state.battery.has_battery {
            sfmt!(8, "{}%", state.battery.percent)
        } else {
            sfmt!(8, "AC")
        };
        let bat_txt_col = battery_text_color(state.battery, pal, alpha);
        draw_text(
            pipe,
            &pipe.formats.right_small,
            pct_buf.as_str(),
            RectF::new(pill.right() - 43.0, pill.y, 34.0, pill.h),
            bat_txt_col,
        );
    }
}

pub(super) fn draw_hud(
    pipe: &GpuPipeline,
    state: &IslandAppState,
    pill: RectF,
    pal: SkinPalette,
    accent: Rgba,
    alpha: f32,
) {
    let ctx = &pipe.ctx;
    let brush = &pipe.brush;
    let cy = pill.y + pill.h * 0.5;

    let icon_bg = RectF::new(pill.x + 13.0, cy - 15.0, 30.0, 30.0);
    fill_round(ctx, brush, icon_bg, 15.0, pal.card_fill.mul_alpha(alpha));
    stroke_round(
        ctx,
        brush,
        icon_bg,
        15.0,
        pal.card_border.mul_alpha(alpha),
        1.0,
    );
    let ink = accent_ink(accent, pal.is_light, alpha);
    set_col(brush, ink);
    match state.hud_kind {
        HudKind::Volume => draw_speaker_glyph(
            ctx,
            brush,
            &pipe.round_stroke,
            icon_bg.x + 8.0,
            icon_bg.y + 8.0,
            14.0,
            state.is_muted,
        ),
        HudKind::Brightness => draw_sun_glyph(
            ctx,
            brush,
            &pipe.round_stroke,
            icon_bg.x + 15.0,
            icon_bg.y + 15.0,
            6.8,
            ink,
        ),
        HudKind::KeyLock => draw_capslock_glyph(
            ctx,
            brush,
            &pipe.round_stroke,
            icon_bg.x + 15.0,
            icon_bg.y + 15.0,
            6.5,
            ink,
            state.hud_progress > 0.5,
        ),
        HudKind::Power => {
            draw_bolt_glyph(ctx, brush, icon_bg.x + 9.0, icon_bg.y + 7.5, 12.0, 15.0)
        }
        HudKind::Tool => draw_spark_glyph(ctx, brush, icon_bg.x + 15.0, icon_bg.y + 15.0, 6.5),
    }

    let use_bar = matches!(
        state.hud_kind,
        HudKind::Volume | HudKind::Brightness | HudKind::Power
    ) && (state.hud_value.ends_with('%')
        || state.hud_value == "AC"
        || state.hud_value == "Tắt");

    if use_bar {
        draw_text(
            pipe,
            &pipe.formats.body_semi,
            &state.hud_title,
            RectF::new(pill.x + 50.0, pill.y, 114.0, pill.h),
            pal.primary_text.mul_alpha(alpha),
        );

        let bar_w = 88.0;
        let bar = RectF::new(pill.x + 168.0, cy - 2.5, bar_w, 5.0);
        fill_round(ctx, brush, bar, 2.5, pal.track_well.mul_alpha(alpha));
        let fill_w = (bar_w * state.hud_progress.clamp(0.0, 1.0)).max(0.0);
        if fill_w > 1.0 {
            fill_round(
                ctx,
                brush,
                RectF::new(bar.x, bar.y, fill_w, bar.h),
                2.5,
                accent_bar(accent, pal.is_light, alpha),
            );
        }

        draw_text(
            pipe,
            &pipe.formats.right_small,
            &state.hud_value,
            RectF::new(pill.right() - 56.0, pill.y, 44.0, pill.h),
            pal.secondary_text.mul_alpha(alpha),
        );
    } else {
        // Banner 2-line layout: full 254 DIP width so Vietnamese notification titles & hotkeys NEVER clip!
        let text_w = (pill.w - 64.0).max(80.0);
        if state.hud_value.is_empty() {
            draw_text(
                pipe,
                &pipe.formats.body_semi,
                &state.hud_title,
                RectF::new(pill.x + 50.0, pill.y, text_w, pill.h),
                pal.primary_text.mul_alpha(alpha),
            );
        } else {
            draw_text(
                pipe,
                &pipe.formats.body_semi,
                &state.hud_title,
                RectF::new(pill.x + 50.0, cy - 17.5, text_w, 18.5),
                pal.primary_text.mul_alpha(alpha),
            );
            draw_text(
                pipe,
                &pipe.formats.small_semi,
                &state.hud_value,
                RectF::new(pill.x + 50.0, cy + 1.0, text_w, 16.5),
                ink,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_expanded(
    pipe: &mut GpuPipeline,
    state: &IslandAppState,
    pill: RectF,
    pal: SkinPalette,
    accent: Rgba,
    panel_alpha: f32,
    body_alpha: f32,
    hits: &mut Vec<(RectF, HitAction)>,
) {
    let pad_x = 14.0;
    let top_y = pill.y + 11.0;
    let pa = panel_alpha.clamp(0.0, 1.0);

    // Header segmented tab bar (Nhạc | Khay | Clip | Tập trung)
    let tab_bar = RectF::new(pill.x + pad_x, top_y, 224.0, 26.0);
    fill_round(&pipe.ctx, &pipe.brush, tab_bar, 13.0, pal.card_fill.mul_alpha(pa));
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        tab_bar,
        13.0,
        pal.card_border.mul_alpha(pa),
        1.0,
    );

    let cap = RectF::new(
        tab_bar.x + 2.5 + state.tab_capsule_x.pos,
        tab_bar.y + 2.5,
        state.tab_capsule_w.pos,
        21.0,
    );
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        cap,
        10.5,
        pal.tab_active_fill.mul_alpha(pa),
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        cap,
        10.5,
        pal.tab_active_border.mul_alpha(pa),
        1.0,
    );

    let tab_defs = [
        (ExpandedTab::Music, "Nhạc", 0.0f32, 48.0f32),
        (ExpandedTab::Shelf, "Khay", 51.0, 48.0),
        (ExpandedTab::Clip, "Clip", 102.0, 46.0),
        (ExpandedTab::Focus, "Tập trung", 151.0, 68.0),
    ];
    for (tab, label, ox, ow) in tab_defs {
        let label_r = RectF::new(tab_bar.x + 2.5 + ox, tab_bar.y + 2.5, ow, 21.0);
        // Full 26 DIP height hit-box eliminates top/bottom 2.5 DIP dead zones inside tab_bar!
        let hit_r = RectF::new(tab_bar.x + 1.5 + ox, tab_bar.y, ow + 2.0, tab_bar.h);
        let tab_hover = is_hovered(state, hit_r);
        if state.active_tab != tab && tab_hover {
            fill_round(
                &pipe.ctx,
                &pipe.brush,
                label_r,
                10.5,
                pal.card_fill.mul_alpha(0.65 * pa),
            );
        }
        let col = if state.active_tab == tab {
            pal.primary_text.mul_alpha(pa)
        } else if tab_hover {
            pal.secondary_text.mul_alpha(pa)
        } else {
            pal.muted_text.mul_alpha(pa)
        };
        draw_text(pipe, &pipe.formats.center_tab, label, label_r, col);
        hits.push((hit_r, HitAction::Tab(tab)));
    }

    // Header right controls: Skin | Border | Theme | Clock | Collapse | Power Standby
    let rx_start = pill.right() - pad_x;
    let power_btn = RectF::new(rx_start - 23.0, top_y + 1.5, 23.0, 23.0);
    let pw_hover = is_hovered(state, power_btn);
    let pw_col = sky_col(pal.is_light, pa);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        power_btn,
        11.5,
        Rgba::new(56, 189, 248, (if pw_hover { 0.30 } else { 0.16 }) * pa),
    );
    if pw_hover {
        stroke_round(
            &pipe.ctx,
            &pipe.brush,
            power_btn,
            11.5,
            pw_col.mul_alpha(0.68),
            1.0,
        );
    }
    draw_power_glyph(
        &pipe.ctx,
        &pipe.brush,
        &pipe.round_stroke,
        power_btn.x + 11.5,
        power_btn.y + 11.5,
        5.2,
        pw_col,
    );
    hits.push((power_btn, HitAction::PowerStandby));

    let collapse_btn = RectF::new(power_btn.x - 27.0, top_y + 1.5, 23.0, 23.0);
    let col_hover = is_hovered(state, collapse_btn);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        collapse_btn,
        11.5,
        if col_hover {
            pal.tab_active_fill.mul_alpha(pa)
        } else {
            pal.card_fill.mul_alpha(pa)
        },
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        collapse_btn,
        11.5,
        if col_hover {
            pal.tab_active_border.mul_alpha(pa)
        } else {
            pal.card_border.mul_alpha(pa)
        },
        1.0,
    );
    set_col(
        &pipe.brush,
        if col_hover {
            pal.primary_text.mul_alpha(pa)
        } else {
            pal.secondary_text.mul_alpha(pa)
        },
    );
    unsafe {
        let cx = collapse_btn.x + 11.5;
        let cy = collapse_btn.y + 11.5;
        pipe.ctx.DrawLine(
            D2D_POINT_2F {
                x: cx - 4.0,
                y: cy + 1.5,
            },
            D2D_POINT_2F { x: cx, y: cy - 2.2 },
            &pipe.brush,
            1.7,
            Some(&pipe.round_stroke),
        );
        pipe.ctx.DrawLine(
            D2D_POINT_2F { x: cx, y: cy - 2.2 },
            D2D_POINT_2F {
                x: cx + 4.0,
                y: cy + 1.5,
            },
            &pipe.brush,
            1.7,
            Some(&pipe.round_stroke),
        );
    }
    hits.push((collapse_btn, HitAction::Collapse));

    let clock_rect = RectF::new(collapse_btn.x - 42.0, top_y, 38.0, 26.0);
    draw_text(
        pipe,
        &pipe.formats.right_small,
        &state.clock_text,
        clock_rect,
        pal.muted_text.mul_alpha(pa),
    );

    let theme_btn = RectF::new(clock_rect.x - 51.0, top_y + 2.0, 46.0, 22.0);
    let th_hover = is_hovered(state, theme_btn);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        theme_btn,
        9.0,
        if th_hover {
            pal.tab_active_fill.mul_alpha(pa)
        } else {
            pal.card_fill.mul_alpha(pa)
        },
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        theme_btn,
        9.0,
        if th_hover {
            pal.tab_active_border.mul_alpha(pa)
        } else {
            pal.card_border.mul_alpha(pa)
        },
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        state.theme.short_label(),
        theme_btn,
        if th_hover {
            pal.primary_text.mul_alpha(pa)
        } else {
            pal.secondary_text.mul_alpha(pa)
        },
    );
    hits.push((theme_btn, HitAction::CycleTheme));

    let border_btn = RectF::new(theme_btn.x - 48.0, top_y + 2.0, 44.0, 22.0);
    let bd_hover = is_hovered(state, border_btn);
    let bd_tint =
        border_chip_color(state.border_style, state.border_phase, accent, pal.is_light).mul_alpha(pa);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        border_btn,
        9.0,
        if bd_hover {
            pal.tab_active_fill.mul_alpha(pa)
        } else {
            pal.card_fill.mul_alpha(pa)
        },
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        border_btn,
        9.0,
        bd_tint.mul_alpha(if bd_hover { 0.85 } else { 0.55 }),
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        state.border_style.short_label(),
        border_btn,
        bd_tint,
    );
    hits.push((border_btn, HitAction::CycleBorder));

    let skin_btn = RectF::new(border_btn.x - 27.0, top_y + 2.0, 23.0, 22.0);
    let sk_hover = is_hovered(state, skin_btn);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        skin_btn,
        9.0,
        if sk_hover {
            pal.tab_active_fill.mul_alpha(pa)
        } else {
            pal.card_fill.mul_alpha(pa)
        },
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        skin_btn,
        9.0,
        if sk_hover {
            pal.tab_active_border.mul_alpha(pa)
        } else {
            pal.card_border.mul_alpha(pa)
        },
        1.0,
    );
    draw_diamond_glyph(
        &pipe.ctx,
        &pipe.brush,
        &pipe.round_stroke,
        skin_btn.x + 11.5,
        skin_btn.y + 11.0,
        4.8,
        accent_ink(accent, pal.is_light, pa),
    );
    hits.push((skin_btn, HitAction::CycleSkin));

    // Active tab body (480.0 x 142.0 when settled)
    let body = RectF::new(
        pill.x + pad_x,
        top_y + 34.0,
        (pill.w - pad_x * 2.0).max(160.0),
        (pill.h - 62.0).max(60.0),
    );
    let ba = body_alpha.clamp(0.0, 1.0);
    let slide_x = state.tab_slide_x.pos;
    let do_slide = slide_x.abs() > 0.15;
    if do_slide {
        unsafe {
            pipe.ctx
                .PushAxisAlignedClip(&to_d2d_rect(body), D2D1_ANTIALIAS_MODE_ALIASED);
        }
    }
    let slid_body = if do_slide {
        RectF::new(body.x + slide_x, body.y, body.w, body.h)
    } else {
        body
    };
    match state.active_tab {
        ExpandedTab::Music => music::draw_music_tab(pipe, state, slid_body, pal, accent, ba, hits),
        ExpandedTab::Shelf => shelf::draw_shelf_tab(pipe, state, slid_body, pal, ba, hits),
        ExpandedTab::Clip => clip::draw_clip_tab(pipe, state, slid_body, pal, accent, ba, hits),
        ExpandedTab::Focus => focus::draw_focus_tab(pipe, state, slid_body, pal, accent, ba, hits),
    }
    if do_slide {
        unsafe {
            pipe.ctx.PopAxisAlignedClip();
        }
    }

    // Bottom tactile handle bar (click to collapse)
    let handle_hit = RectF::new(pill.x + (pill.w - 84.0) * 0.5, pill.bottom() - 14.0, 84.0, 14.0);
    let handle_bar = RectF::new(pill.x + (pill.w - 42.0) * 0.5, pill.bottom() - 8.5, 42.0, 3.5);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        handle_bar,
        1.75,
        pal.gesture_bar.mul_alpha(pa),
    );
    hits.push((handle_hit, HitAction::Collapse));
}
