use windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

use crate::state::{
    ClipKind, HitAction, IslandAppState, RectF, Rgba, SkinPalette, CLIP_VISIBLE_ROWS,
    MIXER_VISIBLE_ROWS,
};

use super::super::glyphs::draw_speaker_glyph;
use super::super::{draw_text, fill_round, is_hovered, set_col, stroke_round, GpuPipeline};
use super::{
    accent_bar, amber_col, draw_scrollbar, draw_slider_knob, emerald_col, indigo_col, rose_col,
    sky_col,
};

pub(super) fn draw_clip_tab(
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
    let half_gap = 10.0;
    let left_w = (body.w - half_gap) * 0.52;
    let left = RectF::new(body.x, body.y, left_w, body.h);
    let right = RectF::new(
        left.right() + half_gap,
        body.y,
        body.w - left_w - half_gap,
        body.h,
    );

    let rs_c = rose_col(pal.is_light, alpha);
    let am_c = amber_col(pal.is_light, alpha);
    let em_c = emerald_col(pal.is_light, alpha);
    let sk_c = sky_col(pal.is_light, alpha);
    let in_c = indigo_col(pal.is_light, alpha);
    let bar_col = accent_bar(accent, pal.is_light, alpha);

    // Left Card: RAM-only Scrollable + Pinnable Clipboard History (up to 10 items)
    fill_round(ctx, brush, left, 14.0, pal.card_fill.mul_alpha(alpha));
    stroke_round(ctx, brush, left, 14.0, pal.card_border.mul_alpha(alpha), 1.0);
    unsafe {
        set_col(brush, pal.rim_sheen.mul_alpha(0.32 * alpha));
        ctx.DrawLine(
            D2D_POINT_2F {
                x: left.x + 14.0,
                y: left.y + 0.8,
            },
            D2D_POINT_2F {
                x: left.right() - 14.0,
                y: left.y + 0.8,
            },
            brush,
            0.9,
            None,
        );
    }

    draw_text(
        pipe,
        &pipe.formats.body_semi,
        "Clipboard",
        RectF::new(left.x + 10.0, left.y + 5.0, 66.0, 20.0),
        pal.primary_text.mul_alpha(alpha),
    );
    let total_clips = state.clip_history.items.len();
    if total_clips > 0 {
        let count_r = RectF::new(left.x + 74.0, left.y + 7.0, 32.0, 16.0);
        fill_round(
            ctx,
            brush,
            count_r,
            5.0,
            pal.track_well
                .mul_alpha(if pal.is_light { 0.55 } else { 0.70 } * alpha),
        );
        let cnt_buf = sfmt!(12, "{}/10", total_clips);
        draw_text(
            pipe,
            &pipe.formats.small_bold,
            cnt_buf.as_str(),
            count_r,
            pal.secondary_text.mul_alpha(alpha),
        );
    }

    let clr_btn = RectF::new(left.right() - 46.0, left.y + 6.0, 38.0, 18.0);
    let clr_hover = is_hovered(state, clr_btn);
    fill_round(
        ctx,
        brush,
        clr_btn,
        7.0,
        if clr_hover {
            rs_c.with_alpha(0.18 * alpha)
        } else {
            pal.card_fill.mul_alpha(alpha)
        },
    );
    stroke_round(
        ctx,
        brush,
        clr_btn,
        7.0,
        if clr_hover {
            rs_c.mul_alpha(0.65)
        } else {
            pal.card_border.mul_alpha(alpha)
        },
        1.0,
    );
    draw_text(pipe, &pipe.formats.center_small, "Xóa", clr_btn, rs_c);
    hits.push((clr_btn, HitAction::ClearClipHistory));

    let pause_btn = RectF::new(clr_btn.x - 44.0, left.y + 6.0, 40.0, 18.0);
    let pause_hover = is_hovered(state, pause_btn);
    let paused = state.clip_history.paused;
    fill_round(
        ctx,
        brush,
        pause_btn,
        7.0,
        if paused {
            am_c.with_alpha(if pal.is_light { 0.16 } else { 0.24 } * alpha)
        } else if pause_hover {
            pal.tab_active_fill.mul_alpha(alpha)
        } else {
            pal.card_fill.mul_alpha(alpha)
        },
    );
    stroke_round(
        ctx,
        brush,
        pause_btn,
        7.0,
        if paused {
            am_c.mul_alpha(0.68)
        } else if pause_hover {
            pal.tab_active_border.mul_alpha(alpha)
        } else {
            pal.card_border.mul_alpha(alpha)
        },
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        if paused { "Bật" } else { "Dừng" },
        pause_btn,
        if paused {
            am_c
        } else {
            pal.secondary_text.mul_alpha(alpha)
        },
    );
    hits.push((pause_btn, HitAction::ToggleClipPause));

    if state.clip_history.items.is_empty() {
        draw_text(
            pipe,
            &pipe.formats.center_small,
            if paused {
                "Đã tạm dừng ghi nhớ"
            } else {
                "Copy chữ để lưu tạm RAM (10 mục)"
            },
            RectF::new(left.x + 10.0, left.y + 52.0, left.w - 20.0, 20.0),
            pal.muted_text.mul_alpha(alpha),
        );
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "★ Ghim mục • Shift+Bấm: chép sạch khoảng trắng",
            RectF::new(left.x + 10.0, left.y + 74.0, left.w - 20.0, 18.0),
            pal.muted_text.mul_alpha(0.82 * alpha),
        );
    } else {
        let row_h = 24.0;
        let row_gap = 4.0;
        let max_off = total_clips.saturating_sub(CLIP_VISIBLE_ROWS);
        let start_idx = state.clip_history.scroll_offset.min(max_off);
        let row_w = if total_clips > CLIP_VISIBLE_ROWS {
            left.w - 19.0
        } else {
            left.w - 16.0
        };
        let mut ry = left.y + 30.0;

        for (slot, item) in state
            .clip_history
            .items
            .iter()
            .enumerate()
            .skip(start_idx)
            .take(CLIP_VISIBLE_ROWS)
        {
            let rr = RectF::new(left.x + 8.0, ry, row_w, row_h);
            let pin_r = RectF::new(rr.x + 1.0, rr.y + 2.0, 17.0, 20.0);
            let del_r = RectF::new(rr.right() - 17.0, rr.y + 2.0, 16.0, 20.0);
            let pin_hover = is_hovered(state, pin_r);
            let del_hover = is_hovered(state, del_r);
            let row_hover = is_hovered(state, rr) && !del_hover && !pin_hover;

            fill_round(
                ctx,
                brush,
                rr,
                7.5,
                if row_hover {
                    pal.tab_active_fill.mul_alpha(alpha)
                } else if item.pinned {
                    am_c.with_alpha(if pal.is_light { 0.08 } else { 0.11 } * alpha)
                } else {
                    pal.card_fill.mul_alpha(0.85 * alpha)
                },
            );
            stroke_round(
                ctx,
                brush,
                rr,
                7.5,
                if row_hover {
                    pal.tab_active_border.mul_alpha(alpha)
                } else if item.pinned {
                    am_c.mul_alpha(0.45)
                } else {
                    pal.card_border.mul_alpha(0.70 * alpha)
                },
                1.0,
            );

            // Pin button (`★` when pinned or hovered, `•` otherwise)
            draw_text(
                pipe,
                &pipe.formats.small_bold,
                if item.pinned || pin_hover { "★" } else { "•" },
                pin_r,
                if item.pinned || pin_hover {
                    am_c
                } else {
                    pal.muted_text.mul_alpha(0.70 * alpha)
                },
            );

            let mut text_x = rr.x + 18.5;
            if let Some(tag) = item.kind.short_tag() {
                let tag_col = match item.kind {
                    ClipKind::Link => sk_c,
                    ClipKind::Code => in_c,
                    ClipKind::Number => em_c,
                    ClipKind::Text => pal.muted_text,
                };
                let tw = if tag == "MÃ" { 22.0 } else { 28.0 };
                let tr = RectF::new(text_x, rr.y + 5.0, tw, 14.0);
                fill_round(
                    ctx,
                    brush,
                    tr,
                    4.0,
                    tag_col.with_alpha(if pal.is_light { 0.14 } else { 0.20 } * alpha),
                );
                draw_text(pipe, &pipe.formats.small_bold, tag, tr, tag_col);
                text_x += tw + 4.0;
            }

            let preview_w = (rr.right() - 48.0 - text_x).max(24.0);
            draw_text(
                pipe,
                &pipe.formats.small_semi,
                &item.preview,
                RectF::new(text_x, rr.y, preview_w, rr.h),
                pal.primary_text.mul_alpha(alpha),
            );
            draw_text(
                pipe,
                &pipe.formats.micro_right,
                &item.time_label,
                RectF::new(rr.right() - 47.0, rr.y, 29.0, rr.h),
                pal.muted_text.mul_alpha(0.88 * alpha),
            );
            draw_text(
                pipe,
                &pipe.formats.center_small,
                "×",
                del_r,
                if del_hover {
                    rs_c
                } else {
                    pal.muted_text.mul_alpha(alpha)
                },
            );

            // Push CopyClipItem first, then ToggleClipPin & RemoveClipItem so sub-buttons win!
            hits.push((
                RectF::new(rr.x + 18.0, rr.y, (rr.w - 36.0).max(24.0), rr.h),
                HitAction::CopyClipItem(slot),
            ));
            hits.push((pin_r, HitAction::ToggleClipPin(slot)));
            hits.push((del_r, HitAction::RemoveClipItem(slot)));
            ry += row_h + row_gap;
        }

        draw_scrollbar(
            ctx,
            brush,
            left.right() - 5.2,
            left.y + 31.0,
            106.0,
            start_idx,
            CLIP_VISIBLE_ROWS,
            total_clips,
            pal,
            alpha,
        );
    }

    // Right Card: Scrollable WASAPI Per-App Audio Mixer (up to 8 apps, 3 visible rows)
    fill_round(ctx, brush, right, 14.0, pal.card_fill.mul_alpha(alpha));
    stroke_round(ctx, brush, right, 14.0, pal.card_border.mul_alpha(alpha), 1.0);
    unsafe {
        set_col(brush, pal.rim_sheen.mul_alpha(0.32 * alpha));
        ctx.DrawLine(
            D2D_POINT_2F {
                x: right.x + 14.0,
                y: right.y + 0.8,
            },
            D2D_POINT_2F {
                x: right.right() - 14.0,
                y: right.y + 0.8,
            },
            brush,
            0.9,
            None,
        );
    }
    draw_text(
        pipe,
        &pipe.formats.body_semi,
        "Mixer từng app",
        RectF::new(right.x + 10.0, right.y + 5.0, right.w - 48.0, 20.0),
        pal.primary_text.mul_alpha(alpha),
    );
    let total_sess = state.app_sessions.len();
    if total_sess > MIXER_VISIBLE_ROWS {
        let more_r = RectF::new(right.right() - 34.0, right.y + 7.0, 24.0, 16.0);
        fill_round(
            ctx,
            brush,
            more_r,
            5.0,
            pal.track_well
                .mul_alpha(if pal.is_light { 0.55 } else { 0.70 } * alpha),
        );
        let more_buf = sfmt!(8, "+{}", total_sess - MIXER_VISIBLE_ROWS);
        draw_text(
            pipe,
            &pipe.formats.small_bold,
            more_buf.as_str(),
            more_r,
            pal.secondary_text.mul_alpha(alpha),
        );
    }

    if state.app_sessions.is_empty() {
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "Chưa có app nào phát âm thanh",
            RectF::new(right.x + 10.0, right.y + 52.0, right.w - 20.0, 20.0),
            pal.muted_text.mul_alpha(alpha),
        );
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "Mở Chrome, Spotify hoặc game để chỉnh",
            RectF::new(right.x + 10.0, right.y + 74.0, right.w - 20.0, 18.0),
            pal.muted_text.mul_alpha(0.80 * alpha),
        );
    } else {
        let row_h = 33.0;
        let max_off = total_sess.saturating_sub(MIXER_VISIBLE_ROWS);
        let start_idx = state.mixer_scroll.min(max_off);
        let row_w = if total_sess > MIXER_VISIBLE_ROWS {
            right.w - 19.0
        } else {
            right.w - 16.0
        };
        let mut ay = right.y + 30.0;

        for (idx, sess) in state
            .app_sessions
            .iter()
            .enumerate()
            .skip(start_idx)
            .take(MIXER_VISIBLE_ROWS)
        {
            let rr = RectF::new(right.x + 8.0, ay, row_w, row_h);
            fill_round(ctx, brush, rr, 8.0, pal.card_fill.mul_alpha(0.78 * alpha));
            stroke_round(
                ctx,
                brush,
                rr,
                8.0,
                pal.card_border.mul_alpha(0.68 * alpha),
                1.0,
            );

            let dot_col = if sess.is_active && !sess.is_muted {
                em_c
            } else {
                pal.muted_text.mul_alpha(0.55 * alpha)
            };
            unsafe {
                set_col(brush, dot_col);
                ctx.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F {
                            x: rr.x + 10.0,
                            y: rr.y + 9.5,
                        },
                        radiusX: 2.8,
                        radiusY: 2.8,
                    },
                    brush,
                );
            }
            // 16.5 DIP height preserves Vietnamese diacritics on app names ("Trình duyệt")
            draw_text(
                pipe,
                &pipe.formats.small_semi,
                &sess.name,
                RectF::new(rr.x + 17.0, rr.y + 1.2, rr.w - 58.0, 16.5),
                pal.primary_text.mul_alpha(alpha),
            );
            let p_buf = if sess.is_muted {
                sfmt!(8, "Tắt")
            } else {
                sfmt!(8, "{}%", sess.volume_percent)
            };
            draw_text(
                pipe,
                &pipe.formats.micro_right,
                p_buf.as_str(),
                RectF::new(rr.right() - 40.0, rr.y + 1.5, 32.0, 16.0),
                if sess.is_muted {
                    rs_c
                } else {
                    pal.secondary_text.mul_alpha(alpha)
                },
            );

            let mute_r = RectF::new(rr.x + 6.0, rr.y + 16.5, 20.0, 15.5);
            let mute_h = is_hovered(state, mute_r);
            set_col(
                brush,
                if sess.is_muted {
                    rs_c
                } else if mute_h {
                    pal.primary_text.mul_alpha(alpha)
                } else {
                    pal.secondary_text.mul_alpha(alpha)
                },
            );
            draw_speaker_glyph(
                ctx,
                brush,
                &pipe.round_stroke,
                mute_r.x + 4.0,
                mute_r.y + 2.0,
                11.0,
                sess.is_muted,
            );
            hits.push((mute_r, HitAction::AppMuteToggle(idx)));

            let slider_hit = RectF::new(rr.x + 28.0, rr.y + 16.5, rr.w - 36.0, 15.5);
            let sl_hover = is_hovered(state, slider_hit);
            let th = if sl_hover { 4.4 } else { 3.6 };
            let track = RectF::new(slider_hit.x, rr.y + 23.5 - th * 0.5, slider_hit.w, th);
            fill_round(ctx, brush, track, th * 0.5, pal.track_well.mul_alpha(alpha));
            let ratio = if sess.is_muted {
                0.0
            } else {
                (sess.volume_percent as f32 / 100.0).clamp(0.0, 1.0)
            };
            let fw = track.w * ratio;
            if fw > 1.0 {
                fill_round(
                    ctx,
                    brush,
                    RectF::new(track.x, track.y, fw, th),
                    th * 0.5,
                    bar_col,
                );
            }
            draw_slider_knob(
                ctx,
                brush,
                track.x + fw,
                rr.y + 23.5,
                if sl_hover { 5.0 } else { 4.4 },
                pal.is_light,
                alpha,
            );
            hits.push((slider_hit, HitAction::AppVolSlider(idx)));

            ay += row_h + 5.0;
        }

        draw_scrollbar(
            ctx,
            brush,
            right.right() - 5.2,
            right.y + 31.0,
            106.0,
            start_idx,
            MIXER_VISIBLE_ROWS,
            total_sess,
            pal,
            alpha,
        );
    }
}
