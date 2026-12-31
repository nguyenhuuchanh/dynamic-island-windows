use windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};

use crate::state::{HitAction, IslandAppState, RectF, Rgba, SkinPalette};

use super::super::glyphs::{
    battery_text_color, draw_battery_icon, draw_cached_next_glyph, draw_cached_prev_glyph,
    draw_note_glyph, draw_speaker_glyph, draw_wireless_icon, wireless_battery_color,
};
use super::super::{
    create_v_gradient, ctx_fill_rect, draw_text, fill_round, get_transform, is_hovered, make_xform,
    set_col, stroke_round, to_d2d_rect, GpuPipeline,
};
use super::{accent_bar, accent_ink, draw_slider_knob, rose_col, sky_col};

pub(super) fn draw_music_tab(
    pipe: &GpuPipeline,
    state: &IslandAppState,
    body: RectF,
    pal: SkinPalette,
    accent: Rgba,
    alpha: f32,
    hits: &mut Vec<(RectF, HitAction)>,
) {
    let ctx = &pipe.ctx;
    let brush = &pipe.brush;
    let bar_col = accent_bar(accent, pal.is_light, alpha);
    let ink_col = accent_ink(accent, pal.is_light, alpha);

    // 62x62 pre-masked squircle album cover (0 per-frame PushLayer / geometry alloc!)
    let art_rect = RectF::new(body.x, body.y + 2.0, 62.0, 62.0);
    let art_hover = state.media.has_media && is_hovered(state, art_rect);
    if state.media.has_media && state.media.is_playing {
        let glow_a = (0.20 + 0.10 * (state.eq_phase * 0.45).sin()) * alpha;
        let aura = RectF::new(
            art_rect.x - 4.0,
            art_rect.y - 4.0,
            art_rect.w + 8.0,
            art_rect.h + 8.0,
        );
        fill_round(ctx, brush, aura, 17.0, bar_col.with_alpha(glow_a));
    }
    if let Some(ref sq_bmp) = pipe.cached_art_squircle_bmp {
        unsafe {
            ID2D1RenderTarget::DrawBitmap(
                ctx,
                sq_bmp,
                Some(&to_d2d_rect(art_rect)),
                alpha,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    } else {
        let (fb_top, fb_bot) = if pal.is_light {
            (Rgba::new(226, 232, 240, alpha), Rgba::new(203, 213, 225, alpha))
        } else {
            (Rgba::new(22, 30, 56, alpha), Rgba::new(15, 23, 42, alpha))
        };
        if let Ok(fb) = create_v_gradient(ctx, art_rect.y, art_rect.bottom(), fb_top, fb_bot) {
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: to_d2d_rect(art_rect),
                        radiusX: 14.0,
                        radiusY: 14.0,
                    },
                    &fb,
                );
            }
        }
        set_col(brush, bar_col.with_alpha(0.28 * alpha));
        unsafe {
            ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: art_rect.x + 31.0,
                        y: art_rect.y + 31.0,
                    },
                    radiusX: 16.0,
                    radiusY: 16.0,
                },
                brush,
            );
        }
        set_col(
            brush,
            if pal.is_light {
                Rgba::new(15, 23, 42, 0.86 * alpha)
            } else {
                Rgba::new(248, 250, 252, 0.92 * alpha)
            },
        );
        draw_note_glyph(
            ctx,
            brush,
            &pipe.round_stroke,
            art_rect.x + 22.0,
            art_rect.y + 22.0,
        );
    }
    stroke_round(
        ctx,
        brush,
        art_rect,
        14.0,
        if art_hover {
            ink_col.mul_alpha(0.82)
        } else if pal.is_light {
            Rgba::new(15, 23, 42, 0.16 * alpha)
        } else {
            Rgba::new(255, 255, 255, 0.24 * alpha)
        },
        if art_hover { 1.4 } else { 1.0 },
    );
    if state.media.has_media {
        hits.push((art_rect, HitAction::FocusMediaApp));
    }

    // Track title & subtitle + mini visualizer + clickable source app / audio device badges
    let info_x = art_rect.right() + 13.0;
    let ctrl_w = 118.0;
    let info_w = (body.right() - info_x - ctrl_w - 8.0).max(80.0);
    let title = if state.media.has_media {
        state.media.title.as_str()
    } else {
        "Chưa có nhạc đang phát"
    };
    draw_text(
        pipe,
        &pipe.formats.title,
        title,
        RectF::new(info_x, art_rect.y + 7.0, info_w, 22.0),
        pal.primary_text.mul_alpha(alpha),
    );

    let viz_w = if state.media.has_media && state.media.is_playing {
        for i in 0..10 {
            let fi = i as f32;
            let wave_a = (state.eq_phase * 1.15 + fi * 0.72).sin();
            let wave_b = (state.eq_phase * 0.65 - fi * 1.18).cos();
            let amp =
                (0.22 + 0.78 * ((wave_a * 0.6 + wave_b * 0.4) * 0.5 + 0.5)).clamp(0.18, 1.0);
            let bh = 12.5 * amp;
            fill_round(
                ctx,
                brush,
                RectF::new(info_x + fi * 3.8, art_rect.y + 47.0 - bh, 2.2, bh),
                1.1,
                bar_col.mul_alpha(0.55 + 0.45 * amp),
            );
        }
        43.0
    } else {
        0.0
    };

    if state.media.has_media {
        let mut sub_x = info_x + viz_w;
        if !state.media.source_app.is_empty() {
            let app_chars = state.media.source_app.chars().count().clamp(3, 12) as f32;
            let chip_w = (app_chars * 5.8 + 13.0).clamp(40.0, 82.0);
            let app_chip = RectF::new(sub_x, art_rect.y + 32.0, chip_w, 17.5);
            let chip_hover = is_hovered(state, app_chip);
            fill_round(
                ctx,
                brush,
                app_chip,
                6.5,
                if chip_hover {
                    pal.tab_active_fill.mul_alpha(alpha)
                } else {
                    pal.card_fill.mul_alpha(alpha)
                },
            );
            stroke_round(
                ctx,
                brush,
                app_chip,
                6.5,
                if chip_hover {
                    ink_col.mul_alpha(0.75)
                } else {
                    pal.card_border.mul_alpha(alpha)
                },
                1.0,
            );
            draw_text(
                pipe,
                &pipe.formats.center_small,
                &state.media.source_app,
                app_chip,
                if chip_hover {
                    ink_col
                } else {
                    pal.secondary_text.mul_alpha(alpha)
                },
            );
            hits.push((app_chip, HitAction::FocusMediaApp));
            sub_x = app_chip.right() + 6.0;
        }
        let rem_w = (info_x + info_w - sub_x).max(0.0);
        if rem_w >= 28.0 {
            let sub_txt = if !state.media.artist.is_empty() {
                state.media.artist.as_str()
            } else if !state.audio_device_name.is_empty() {
                state.audio_device_name.as_str()
            } else {
                ""
            };
            if !sub_txt.is_empty() {
                draw_text(
                    pipe,
                    &pipe.formats.body_med,
                    sub_txt,
                    RectF::new(sub_x, art_rect.y + 31.0, rem_w, 19.0),
                    pal.muted_text.mul_alpha(alpha),
                );
            }
        }
    } else {
        let sub_buf = if !state.audio_device_name.is_empty() {
            sfmt!(64, "Mở nhạc • Đầu ra: {}", state.audio_device_name)
        } else {
            sfmt!(64, "Mở YouTube, Chrome hoặc Spotify")
        };
        draw_text(
            pipe,
            &pipe.formats.body_med,
            sub_buf.as_str(),
            RectF::new(info_x, art_rect.y + 31.0, info_w, 19.0),
            pal.muted_text.mul_alpha(alpha),
        );
    }

    // Transport buttons: Prev | Hero Play/Pause (with spring bounce!) | Next
    let cy = art_rect.y + 31.0;
    let next_btn = RectF::new(body.right() - 32.0, cy - 16.0, 32.0, 32.0);
    let play_btn = RectF::new(next_btn.x - 45.0, cy - 20.0, 40.0, 40.0);
    let prev_btn = RectF::new(play_btn.x - 37.0, cy - 16.0, 32.0, 32.0);

    let prev_hover = is_hovered(state, prev_btn);
    fill_round(
        ctx,
        brush,
        prev_btn,
        16.0,
        if prev_hover {
            pal.tab_active_fill.mul_alpha(alpha)
        } else {
            pal.card_fill.mul_alpha(alpha)
        },
    );
    stroke_round(
        ctx,
        brush,
        prev_btn,
        16.0,
        if prev_hover {
            pal.tab_active_border.mul_alpha(alpha)
        } else {
            pal.card_border.mul_alpha(0.75 * alpha)
        },
        1.0,
    );
    set_col(
        brush,
        if prev_hover {
            pal.primary_text.mul_alpha(alpha)
        } else {
            pal.secondary_text.mul_alpha(alpha)
        },
    );
    draw_cached_prev_glyph(ctx, brush, &pipe.geos, prev_btn.x + 16.0, cy);
    hits.push((prev_btn, HitAction::PrevTrack));

    let play_hover = is_hovered(state, play_btn);
    let ps = state.play_scale.pos.clamp(0.75, 1.15) * if play_hover { 1.04 } else { 1.0 };
    let pcx = play_btn.x + 20.0;
    unsafe {
        let prev_xf = get_transform(ctx);
        ctx.SetTransform(&make_xform(pcx, cy, ps, ps, 0.0));
        fill_round(
            ctx,
            brush,
            RectF::new(-20.0, -20.0, 40.0, 40.0),
            20.0,
            pal.hero_fill.mul_alpha(alpha),
        );
        set_col(brush, pal.hero_glyph.mul_alpha(alpha));
        if state.media.has_media && state.media.is_playing {
            ctx_fill_rect(ctx, brush, RectF::new(-5.5, -6.5, 4.0, 13.0));
            ctx_fill_rect(ctx, brush, RectF::new(1.5, -6.5, 4.0, 13.0));
        } else {
            ctx.FillGeometry(&pipe.geos.tri_play, brush, None);
        }
        ctx.SetTransform(&prev_xf);
    }
    hits.push((play_btn, HitAction::PlayPause));

    let next_hover = is_hovered(state, next_btn);
    fill_round(
        ctx,
        brush,
        next_btn,
        16.0,
        if next_hover {
            pal.tab_active_fill.mul_alpha(alpha)
        } else {
            pal.card_fill.mul_alpha(alpha)
        },
    );
    stroke_round(
        ctx,
        brush,
        next_btn,
        16.0,
        if next_hover {
            pal.tab_active_border.mul_alpha(alpha)
        } else {
            pal.card_border.mul_alpha(0.75 * alpha)
        },
        1.0,
    );
    set_col(
        brush,
        if next_hover {
            pal.primary_text.mul_alpha(alpha)
        } else {
            pal.secondary_text.mul_alpha(alpha)
        },
    );
    draw_cached_next_glyph(ctx, brush, &pipe.geos, next_btn.x + 16.0, cy);
    hits.push((next_btn, HitAction::NextTrack));

    // Seek progress bar (46 DIP time rects fit 1:05:42; hover previews target seek timestamp!)
    let seek_y = body.y + 79.0;
    let seek_hit = RectF::new(body.x + 50.0, seek_y - 8.0, (body.w - 100.0).max(60.0), 16.0);
    let seek_hover = is_hovered(state, seek_hit) && state.media.can_seek;

    let hover_time_buf;
    let (left_time, left_col) = if seek_hover && state.media.dur_secs > 0 {
        let hx = state.hover_point.map(|(x, _)| x).unwrap_or(seek_hit.x);
        let hr = ((hx - seek_hit.x) / seek_hit.w.max(1.0)).clamp(0.0, 1.0);
        let target_s = (hr * state.media.dur_secs as f32).round() as u32;
        hover_time_buf = if target_s >= 3600 {
            sfmt!(
                16,
                "{}:{:02}:{:02}",
                target_s / 3600,
                (target_s % 3600) / 60,
                target_s % 60
            )
        } else {
            sfmt!(16, "{:02}:{:02}", target_s / 60, target_s % 60)
        };
        (hover_time_buf.as_str(), ink_col)
    } else {
        (state.media.pos_text.as_str(), pal.muted_text.mul_alpha(alpha))
    };

    draw_text(
        pipe,
        &pipe.formats.small_semi,
        left_time,
        RectF::new(body.x, seek_y - 8.0, 46.0, 16.0),
        left_col,
    );
    draw_text(
        pipe,
        &pipe.formats.right_small,
        &state.media.dur_text,
        RectF::new(body.right() - 46.0, seek_y - 8.0, 46.0, 16.0),
        pal.muted_text.mul_alpha(alpha),
    );

    let track_h = if seek_hover { 5.8 } else { 4.5 };
    let seek_track = RectF::new(seek_hit.x, seek_y - track_h * 0.5, seek_hit.w, track_h);
    fill_round(
        ctx,
        brush,
        seek_track,
        track_h * 0.5,
        pal.track_well.mul_alpha(alpha),
    );
    let prog_w = (seek_track.w * state.media.progress.clamp(0.0, 1.0)).max(0.0);
    if prog_w > 1.0 {
        fill_round(
            ctx,
            brush,
            RectF::new(seek_track.x, seek_track.y, prog_w, track_h),
            track_h * 0.5,
            bar_col,
        );
    }
    if seek_hover {
        let kx = seek_track.x + prog_w;
        unsafe {
            set_col(brush, bar_col.mul_alpha(0.30));
            ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: kx, y: seek_y },
                    radiusX: 7.5,
                    radiusY: 7.5,
                },
                brush,
            );
        }
        draw_slider_knob(ctx, brush, kx, seek_y, 4.6, pal.is_light, alpha);
    }
    if state.media.can_seek {
        hits.push((seek_hit, HitAction::SeekBar));
    }

    // Bottom row: Mute | Volume slider | [Device badge] | % | Wireless chips | Battery chip
    let row_y = body.bottom() - 26.0;
    let mute_btn = RectF::new(body.x, row_y, 26.0, 26.0);
    let mute_hover = is_hovered(state, mute_btn);
    if mute_hover {
        fill_round(
            ctx,
            brush,
            RectF::new(mute_btn.x + 1.0, mute_btn.y + 1.0, 24.0, 24.0),
            8.0,
            pal.card_fill.mul_alpha(alpha),
        );
    }
    set_col(
        brush,
        if state.is_muted {
            rose_col(pal.is_light, alpha)
        } else if mute_hover {
            pal.primary_text.mul_alpha(alpha)
        } else {
            pal.secondary_text.mul_alpha(alpha)
        },
    );
    draw_speaker_glyph(
        ctx,
        brush,
        &pipe.round_stroke,
        mute_btn.x + 6.0,
        mute_btn.y + 6.0,
        14.0,
        state.is_muted,
    );
    hits.push((mute_btn, HitAction::MuteToggle));

    let bat_chip = RectF::new(body.right() - 73.0, row_y + 1.0, 73.0, 24.0);
    let bat_hover = is_hovered(state, bat_chip);
    fill_round(
        ctx,
        brush,
        bat_chip,
        9.0,
        if bat_hover {
            pal.tab_active_fill.mul_alpha(alpha)
        } else {
            pal.card_fill.mul_alpha(alpha)
        },
    );
    stroke_round(
        ctx,
        brush,
        bat_chip,
        9.0,
        if bat_hover {
            pal.tab_active_border.mul_alpha(alpha)
        } else {
            pal.card_border.mul_alpha(alpha)
        },
        1.0,
    );
    draw_battery_icon(
        ctx,
        brush,
        RectF::new(bat_chip.x + 8.0, bat_chip.y + 7.0, 20.0, 10.0),
        state.battery,
        pal.is_light,
        alpha,
    );
    let bat_buf = if state.battery.has_battery {
        sfmt!(8, "{}%", state.battery.percent)
    } else {
        sfmt!(8, "AC")
    };
    draw_text(
        pipe,
        &pipe.formats.right_small,
        bat_buf.as_str(),
        RectF::new(bat_chip.x + 30.0, bat_chip.y, 35.0, bat_chip.h),
        battery_text_color(state.battery, pal, alpha),
    );
    hits.push((bat_chip, HitAction::BatteryChip));

    let mut left_edge = bat_chip.x;
    for dev in state.wireless_devices.iter().take(2) {
        let chip_w = 52.0;
        let chip_r = RectF::new(left_edge - 5.0 - chip_w, row_y + 1.0, chip_w, 24.0);
        let chip_h = is_hovered(state, chip_r);
        let dcol = wireless_battery_color(dev.percent, pal.is_light, alpha);
        fill_round(
            ctx,
            brush,
            chip_r,
            9.0,
            if chip_h {
                pal.tab_active_fill.mul_alpha(alpha)
            } else {
                pal.card_fill.mul_alpha(alpha)
            },
        );
        stroke_round(
            ctx,
            brush,
            chip_r,
            9.0,
            dcol.mul_alpha(if chip_h { 0.65 } else { 0.38 }),
            1.0,
        );
        draw_wireless_icon(
            ctx,
            brush,
            &pipe.round_stroke,
            dev.kind,
            chip_r.x + 11.0,
            chip_r.y + 12.0,
            dcol,
        );
        let p_buf = sfmt!(8, "{}%", dev.percent);
        draw_text(
            pipe,
            &pipe.formats.right_small,
            p_buf.as_str(),
            RectF::new(chip_r.x + 18.0, chip_r.y, chip_r.w - 23.0, chip_r.h),
            dcol,
        );
        hits.push((chip_r, HitAction::BatteryChip));
        left_edge = chip_r.x;
    }

    // Compact audio output endpoint badge (e.g. "Loa" / "AirPods") when horizontal space allows
    if !state.audio_device_name.is_empty() && state.wireless_devices.is_empty() {
        let dev_chars = state.audio_device_name.chars().count().clamp(3, 10) as f32;
        let dev_w = (dev_chars * 5.6 + 12.0).clamp(38.0, 68.0);
        let dev_r = RectF::new(left_edge - 5.0 - dev_w, row_y + 2.0, dev_w, 22.0);
        let sk_c = sky_col(pal.is_light, alpha);
        fill_round(ctx, brush, dev_r, 8.0, pal.card_fill.mul_alpha(alpha));
        stroke_round(ctx, brush, dev_r, 8.0, sk_c.mul_alpha(0.32), 1.0);
        draw_text(pipe, &pipe.formats.center_small, &state.audio_device_name, dev_r, sk_c);
        left_edge = dev_r.x;
    }

    let vol_pct_rect = RectF::new(left_edge - 41.0, row_y, 36.0, 26.0);
    let vol_buf = if state.is_muted {
        sfmt!(8, "Tắt")
    } else {
        sfmt!(8, "{}%", state.volume_percent)
    };
    draw_text(
        pipe,
        &pipe.formats.right_small,
        vol_buf.as_str(),
        vol_pct_rect,
        if state.is_muted {
            rose_col(pal.is_light, alpha)
        } else {
            pal.secondary_text.mul_alpha(alpha)
        },
    );

    let slider_hit = RectF::new(
        mute_btn.right() + 6.0,
        row_y + 3.0,
        (vol_pct_rect.x - mute_btn.right() - 10.0).max(64.0),
        20.0,
    );
    let vol_hover = is_hovered(state, slider_hit);
    let th = if vol_hover { 5.0 } else { 4.0 };
    let slider_track = RectF::new(slider_hit.x, row_y + 13.0 - th * 0.5, slider_hit.w, th);
    fill_round(
        ctx,
        brush,
        slider_track,
        th * 0.5,
        pal.track_well.mul_alpha(alpha),
    );
    let ratio = if state.is_muted {
        0.0
    } else {
        (state.volume_percent as f32 / 100.0).clamp(0.0, 1.0)
    };
    let fill_w = slider_track.w * ratio;
    if fill_w > 1.0 {
        fill_round(
            ctx,
            brush,
            RectF::new(slider_track.x, slider_track.y, fill_w, th),
            th * 0.5,
            bar_col,
        );
    }
    draw_slider_knob(
        ctx,
        brush,
        slider_track.x + fill_w,
        row_y + 13.0,
        if vol_hover { 6.3 } else { 5.6 },
        pal.is_light,
        alpha,
    );
    hits.push((slider_hit, HitAction::VolumeSlider));
}
