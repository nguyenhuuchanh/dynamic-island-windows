use std::f32::consts::{PI, TAU};

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D_POINT_2F,
};
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

use crate::state::{
    HitAction, IslandAppState, RectF, Rgba, SkinPalette, WirelessKind, SPARKLINE_LEN,
};

use super::super::glyphs::{
    battery_text_color, draw_wireless_icon, wireless_battery_color,
};
use super::super::{draw_text, fill_round, is_hovered, set_col, stroke_round, GpuPipeline};
use super::{accent_ink, amber_col, emerald_col, indigo_col, rose_col, sky_col};

pub(super) fn draw_focus_tab(
    pipe: &mut GpuPipeline,
    state: &IslandAppState,
    body: RectF,
    pal: SkinPalette,
    accent: Rgba,
    alpha: f32,
    hits: &mut Vec<(RectF, HitAction)>,
) {
    let gap = 10.0;
    let left_w = 194.0;
    let left = RectF::new(body.x, body.y, left_w, body.h);
    let right = RectF::new(
        left.right() + gap,
        body.y,
        (body.w - left_w - gap).max(160.0),
        body.h,
    );

    let am_c = amber_col(pal.is_light, alpha);
    let em_c = emerald_col(pal.is_light, alpha);
    let sk_c = sky_col(pal.is_light, alpha);
    let ram_c = indigo_col(pal.is_light, alpha);
    let cpu_c = accent_ink(accent, pal.is_light, alpha);
    // Emerald green during break sessions, warm amber during study sessions!
    let pomo_c = if state.pomodoro.is_break { em_c } else { am_c };

    // Left: Pomodoro Card (194.0 x 142.0; mouse wheel over card adjusts +-5 minutes!)
    fill_round(&pipe.ctx, &pipe.brush, left, 14.0, pal.card_fill.mul_alpha(alpha));
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        left,
        14.0,
        pal.card_border.mul_alpha(alpha),
        1.0,
    );
    let presets = [
        (25u32, "25p", 12.0f32, 46.0f32),
        (45, "45p", 63.0, 46.0),
        (5, "Nghỉ 5p", 114.0, 68.0),
    ];
    for (mins, lbl, ox, bw) in presets {
        let br = RectF::new(left.x + ox, left.y + 8.0, bw, 21.0);
        let active = state.pomodoro.preset_minutes == mins;
        let hovered = is_hovered(state, br);
        let chip_c = if mins <= 10 { em_c } else { am_c };
        fill_round(
            &pipe.ctx,
            &pipe.brush,
            br,
            8.0,
            if active {
                chip_c.with_alpha(if pal.is_light { 0.16 } else { 0.25 } * alpha)
            } else if hovered {
                pal.tab_active_fill.mul_alpha(alpha)
            } else {
                pal.card_fill.mul_alpha(alpha)
            },
        );
        stroke_round(
            &pipe.ctx,
            &pipe.brush,
            br,
            8.0,
            if active {
                chip_c.mul_alpha(0.68)
            } else if hovered {
                pal.tab_active_border.mul_alpha(alpha)
            } else {
                pal.card_border.mul_alpha(alpha)
            },
            1.0,
        );
        draw_text(
            pipe,
            &pipe.formats.center_small,
            lbl,
            br,
            if active {
                chip_c
            } else if hovered {
                pal.primary_text.mul_alpha(alpha)
            } else {
                pal.secondary_text.mul_alpha(alpha)
            },
        );
        hits.push((br, HitAction::PomoPreset(mins)));
    }

    // Ring gauge centered at (left.x + 97.0, body.y + 70.0), r = 28.0
    let rcx = left.x + 97.0;
    let rcy = left.y + 70.0;
    let ring_r = 28.0;
    set_col(&pipe.brush, pal.track_well.mul_alpha(alpha));
    unsafe {
        pipe.ctx.DrawEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: rcx, y: rcy },
                radiusX: ring_r,
                radiusY: ring_r,
            },
            &pipe.brush,
            4.2,
            None,
        );
    }
    if state.pomodoro.progress() > 0.005 {
        draw_cached_pomo_arc(
            pipe,
            rcx,
            rcy,
            ring_r,
            state.pomodoro.remaining_secs,
            state.pomodoro.total_secs,
            pomo_c,
            4.2,
        );
    }

    let p_time = state.pomodoro.formatted_time();
    if state.pomodoro.completed_sessions > 0 {
        draw_text(
            pipe,
            &pipe.formats.pomo_big,
            &p_time,
            RectF::new(rcx - 36.0, rcy - 16.5, 72.0, 22.0),
            pomo_c,
        );
        let sess_buf = sfmt!(20, "Phiên {}", state.pomodoro.completed_sessions);
        draw_text(
            pipe,
            &pipe.formats.small_bold,
            sess_buf.as_str(),
            RectF::new(rcx - 28.0, rcy + 5.5, 56.0, 12.5),
            pal.muted_text.mul_alpha(0.90 * alpha),
        );
    } else {
        draw_text(
            pipe,
            &pipe.formats.pomo_big,
            &p_time,
            RectF::new(rcx - 36.0, rcy - 12.0, 72.0, 24.0),
            pomo_c,
        );
    }

    // Bottom buttons (y = body.y + 113.0, h = 21.0)
    let pomo_by = left.y + 113.0;
    let start_btn = RectF::new(left.x + 16.0, pomo_by, 88.0, 21.0);
    let start_hover = is_hovered(state, start_btn);
    let start_fill = if state.pomodoro.is_break {
        if pal.is_light {
            Rgba::new(5, 150, 105, alpha)
        } else {
            Rgba::new(16, 185, 129, alpha)
        }
    } else if pal.is_light {
        Rgba::new(if start_hover { 180 } else { 217 }, 119, 6, alpha)
    } else {
        Rgba::new(245, if start_hover { 172 } else { 158 }, 11, alpha)
    };
    fill_round(&pipe.ctx, &pipe.brush, start_btn, 9.0, start_fill);
    draw_text(
        pipe,
        &pipe.formats.center_small,
        if state.pomodoro.is_running {
            "Tạm dừng"
        } else {
            "Bắt đầu"
        },
        start_btn,
        if pal.is_light || state.pomodoro.is_break {
            Rgba::new(255, 255, 255, alpha)
        } else {
            Rgba::new(9, 13, 22, alpha)
        },
    );
    hits.push((start_btn, HitAction::PomoToggle));

    let reset_btn = RectF::new(left.x + 110.0, pomo_by, 68.0, 21.0);
    let reset_hover = is_hovered(state, reset_btn);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        reset_btn,
        9.0,
        if reset_hover {
            pal.tab_active_fill.mul_alpha(alpha)
        } else {
            pal.card_fill.mul_alpha(alpha)
        },
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        reset_btn,
        9.0,
        if reset_hover {
            pal.tab_active_border.mul_alpha(alpha)
        } else {
            pal.card_border.mul_alpha(alpha)
        },
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        "Đặt lại",
        reset_btn,
        if reset_hover {
            pal.primary_text.mul_alpha(alpha)
        } else {
            pal.secondary_text.mul_alpha(alpha)
        },
    );
    hits.push((reset_btn, HitAction::PomoReset));

    // Right: Telemetry Card (276.0 x 97.0)
    let stats_card = RectF::new(right.x, right.y, right.w, 97.0);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        stats_card,
        14.0,
        pal.card_fill.mul_alpha(alpha),
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        stats_card,
        14.0,
        pal.card_border.mul_alpha(alpha),
        1.0,
    );

    // Non-redundant header (hy = 3.5..19.0, h = 15.5)
    let sx = stats_card.x;
    let hy = stats_card.y + 3.5;
    let cpu_buf = sfmt!(16, "CPU {}%", state.cpu_percent);
    draw_text(
        pipe,
        &pipe.formats.micro_lead,
        cpu_buf.as_str(),
        RectF::new(sx + 9.0, hy, 62.0, 15.5),
        cpu_c,
    );
    let ram_buf = sfmt!(16, "RAM {}%", state.ram_percent);
    draw_text(
        pipe,
        &pipe.formats.micro_lead,
        ram_buf.as_str(),
        RectF::new(sx + 73.0, hy, 64.0, 15.5),
        ram_c,
    );
    let self_buf = sfmt!(20, "App {:.1}MB", state.self_ws_mb);
    draw_text(
        pipe,
        &pipe.formats.micro_right,
        self_buf.as_str(),
        RectF::new(stats_card.right() - 102.0, hy, 60.0, 15.5),
        pal.muted_text.mul_alpha(alpha),
    );
    let bat_buf = if state.battery.has_battery {
        sfmt!(8, "{}%", state.battery.percent)
    } else {
        sfmt!(8, "AC")
    };
    draw_text(
        pipe,
        &pipe.formats.micro_right,
        bat_buf.as_str(),
        RectF::new(stats_card.right() - 39.0, hy, 31.0, 15.5),
        battery_text_color(state.battery, pal, alpha),
    );

    // Middle row (sy = 21..70, h = 49): Cached 60-pt Sparkline (128x49) + Aggregated Top-3 Processes (126x49)
    let my = stats_card.y + 21.0;
    let spark_rect = RectF::new(sx + 8.0, my, 128.0, 49.0);
    draw_cached_sparkline(pipe, state, spark_rect, pal, cpu_c, ram_c, alpha);

    let proc_rect = RectF::new(sx + 142.0, my, (stats_card.w - 150.0).max(96.0), 49.0);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        proc_rect,
        7.0,
        pal.card_fill.mul_alpha(0.72 * alpha),
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        proc_rect,
        7.0,
        pal.card_border.mul_alpha(0.75 * alpha),
        0.9,
    );
    if state.top_processes.is_empty() {
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "Đang lấy mẫu…",
            RectF::new(
                proc_rect.x + 4.0,
                proc_rect.y,
                (proc_rect.w - 8.0).max(40.0),
                proc_rect.h,
            ),
            pal.muted_text.mul_alpha(0.90 * alpha),
        );
    } else {
        let mut ry = proc_rect.y + 0.5;
        let row_h = 15.0;
        let row_gap = 1.5;
        for proc_entry in state.top_processes.iter().take(3) {
            let rr = RectF::new(proc_rect.x + 1.5, ry, proc_rect.w - 3.0, row_h);
            let row_hover = is_hovered(state, rr);
            fill_round(
                &pipe.ctx,
                &pipe.brush,
                rr,
                4.5,
                if row_hover {
                    pal.tab_active_fill.mul_alpha(alpha)
                } else {
                    pal.track_well
                        .mul_alpha(if pal.is_light { 0.28 } else { 0.34 } * alpha)
                },
            );
            draw_text(
                pipe,
                &pipe.formats.micro_lead,
                &proc_entry.name,
                RectF::new(proc_rect.x + 4.0, ry, (proc_rect.w - 46.0).max(40.0), row_h),
                pal.primary_text.mul_alpha(alpha),
            );
            let cpu_pct = proc_entry.cpu_pct.clamp(0.0, 100.0);
            // Hovering a process row reveals its exact RAM footprint in MB!
            let p_buf = if row_hover && proc_entry.mem_mb > 0.1 {
                if proc_entry.mem_mb >= 1000.0 {
                    sfmt!(16, "{:.1}G", proc_entry.mem_mb / 1024.0)
                } else {
                    sfmt!(16, "{:.0}M", proc_entry.mem_mb)
                }
            } else if cpu_pct >= 10.0 {
                sfmt!(16, "{:.0}%", cpu_pct)
            } else {
                sfmt!(16, "{:.1}%", cpu_pct)
            };
            let pct_col = if row_hover {
                ram_c
            } else if cpu_pct >= 35.0 {
                rose_col(pal.is_light, alpha)
            } else if cpu_pct >= 15.0 {
                am_c
            } else {
                cpu_c
            };
            draw_text(
                pipe,
                &pipe.formats.micro_right,
                p_buf.as_str(),
                RectF::new(proc_rect.right() - 40.0, ry, 36.0, row_h),
                pct_col,
            );
            ry += row_h + row_gap;
        }
    }

    // Wireless mouse/keyboard/BT battery strip (sy + 73, h = 19)
    let strip = RectF::new(sx + 8.0, stats_card.y + 73.0, stats_card.w - 16.0, 19.0);
    if state.wireless_devices.is_empty() {
        fill_round(
            &pipe.ctx,
            &pipe.brush,
            strip,
            7.0,
            pal.card_fill.mul_alpha(alpha),
        );
        stroke_round(
            &pipe.ctx,
            &pipe.brush,
            strip,
            7.0,
            pal.card_border.mul_alpha(alpha),
            1.0,
        );
        let ic_col = pal.muted_text.mul_alpha(0.85 * alpha);
        draw_wireless_icon(
            &pipe.ctx,
            &pipe.brush,
            &pipe.round_stroke,
            WirelessKind::Mouse,
            strip.x + 11.0,
            strip.y + 9.5,
            ic_col,
        );
        draw_wireless_icon(
            &pipe.ctx,
            &pipe.brush,
            &pipe.round_stroke,
            WirelessKind::Keyboard,
            strip.x + 27.0,
            strip.y + 9.5,
            ic_col,
        );
        draw_text(
            pipe,
            &pipe.formats.micro_lead,
            "Pin chuột/phím: Chờ BT/HID",
            RectF::new(strip.x + 39.0, strip.y, strip.w - 45.0, strip.h),
            pal.muted_text.mul_alpha(alpha),
        );
    } else {
        let count = state.wireless_devices.len().min(3);
        let pgap = 4.0;
        let pw = (strip.w - pgap * (count - 1) as f32) / count as f32;
        for (i, dev) in state.wireless_devices.iter().take(count).enumerate() {
            let pr = RectF::new(strip.x + i as f32 * (pw + pgap), strip.y, pw, strip.h);
            let dcol = wireless_battery_color(dev.percent, pal.is_light, alpha);
            fill_round(&pipe.ctx, &pipe.brush, pr, 7.0, pal.card_fill.mul_alpha(alpha));
            stroke_round(&pipe.ctx, &pipe.brush, pr, 7.0, dcol.mul_alpha(0.42), 1.0);
            draw_wireless_icon(
                &pipe.ctx,
                &pipe.brush,
                &pipe.round_stroke,
                dev.kind,
                pr.x + 10.0,
                pr.y + 9.5,
                dcol,
            );
            let p_buf = sfmt!(8, "{}%", dev.percent);
            if count == 1 {
                draw_text(
                    pipe,
                    &pipe.formats.micro_lead,
                    &dev.name,
                    RectF::new(pr.x + 19.0, pr.y, (pr.w - 53.0).max(20.0), pr.h),
                    pal.primary_text.mul_alpha(alpha),
                );
            } else {
                draw_text(
                    pipe,
                    &pipe.formats.micro_lead,
                    dev.kind.short_label(),
                    RectF::new(pr.x + 18.0, pr.y, (pr.w - 49.0).max(16.0), pr.h),
                    pal.secondary_text.mul_alpha(alpha),
                );
            }
            draw_text(
                pipe,
                &pipe.formats.micro_right,
                p_buf.as_str(),
                RectF::new(pr.right() - 30.0, pr.y, 26.0, pr.h),
                dcol,
            );
        }
    }

    // Bottom Action Chips: Row 1 = 3 chips (Tự mở | Nút màn | Giữ sáng), Row 2 = 2 chips (Eco 0% | Chụp màn)
    let row1_y = body.y + 101.0;
    let row2_y = body.y + 123.0;
    let cgap = 5.0;
    let third_w = (right.w - cgap * 2.0) / 3.0;
    let half_w = (right.w - 6.0) * 0.5;

    let draw_chip = |pipe: &GpuPipeline,
                     r: RectF,
                     label: &str,
                     active: bool,
                     tint: Rgba,
                     hovered: bool| {
        fill_round(
            &pipe.ctx,
            &pipe.brush,
            r,
            7.5,
            if active {
                tint.with_alpha(if pal.is_light { 0.15 } else { 0.22 } * alpha)
            } else if hovered {
                pal.tab_active_fill.mul_alpha(alpha)
            } else {
                pal.card_fill.mul_alpha(alpha)
            },
        );
        stroke_round(
            &pipe.ctx,
            &pipe.brush,
            r,
            7.5,
            if active {
                tint.mul_alpha(0.65)
            } else if hovered {
                pal.tab_active_border.mul_alpha(alpha)
            } else {
                pal.card_border.mul_alpha(alpha)
            },
            1.0,
        );
        draw_text(
            pipe,
            &pipe.formats.center_small,
            label,
            r,
            if active {
                tint
            } else if hovered {
                pal.primary_text.mul_alpha(alpha)
            } else {
                pal.secondary_text.mul_alpha(alpha)
            },
        );
    };

    let startup_btn = RectF::new(right.x, row1_y, third_w, 19.0);
    draw_chip(
        pipe,
        startup_btn,
        if state.startup_enabled {
            "Tự mở ✓"
        } else {
            "Tự mở"
        },
        state.startup_enabled,
        em_c,
        is_hovered(state, startup_btn),
    );
    hits.push((startup_btn, HitAction::ToggleStartup));

    let lnk_btn = RectF::new(startup_btn.right() + cgap, row1_y, third_w, 19.0);
    draw_chip(
        pipe,
        lnk_btn,
        if state.desktop_shortcut_exists {
            "Ra màn ✓"
        } else {
            "Nút màn"
        },
        state.desktop_shortcut_exists,
        sk_c,
        is_hovered(state, lnk_btn),
    );
    hits.push((lnk_btn, HitAction::ToggleDesktopShortcut));

    let awake_btn = RectF::new(lnk_btn.right() + cgap, row1_y, third_w, 19.0);
    draw_chip(
        pipe,
        awake_btn,
        if state.keep_awake {
            "Giữ sáng ✓"
        } else {
            "Giữ sáng"
        },
        state.keep_awake,
        am_c,
        is_hovered(state, awake_btn),
    );
    hits.push((awake_btn, HitAction::ToggleKeepAwake));

    let eco_btn = RectF::new(right.x, row2_y, half_w, 19.0);
    draw_chip(
        pipe,
        eco_btn,
        if state.eco_idle {
            "Eco 0%: BẬT"
        } else {
            "Eco 0%: TẮT"
        },
        state.eco_idle,
        em_c,
        is_hovered(state, eco_btn),
    );
    hits.push((eco_btn, HitAction::ToggleEcoIdle));

    let snip_btn = RectF::new(right.x + half_w + 6.0, row2_y, half_w, 19.0);
    draw_chip(
        pipe,
        snip_btn,
        "Chụp màn",
        false,
        sk_c,
        is_hovered(state, snip_btn),
    );
    hits.push((snip_btn, HitAction::ScreenSnip));
}

fn draw_cached_sparkline(
    pipe: &mut GpuPipeline,
    state: &IslandAppState,
    box_r: RectF,
    pal: SkinPalette,
    cpu_col: Rgba,
    ram_col: Rgba,
    alpha: f32,
) {
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        box_r,
        7.0,
        pal.card_fill.mul_alpha(0.72 * alpha),
    );
    stroke_round(
        &pipe.ctx,
        &pipe.brush,
        box_r,
        7.0,
        pal.card_border.mul_alpha(0.75 * alpha),
        0.9,
    );

    let plot = RectF::new(box_r.x + 3.0, box_r.y + 3.0, box_r.w - 6.0, box_r.h - 6.0);

    set_col(&pipe.brush, pal.track_well.mul_alpha(0.50 * alpha));
    unsafe {
        for frac in [0.25f32, 0.50, 0.75] {
            let gy = plot.bottom() - plot.h * frac;
            pipe.ctx.DrawLine(
                D2D_POINT_2F { x: plot.x, y: gy },
                D2D_POINT_2F {
                    x: plot.right(),
                    y: gy,
                },
                &pipe.brush,
                0.7,
                None,
            );
        }
    }

    let len = state.sparkline.len;
    if len == 0 {
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "Chờ mẫu…",
            RectF::new(plot.x + 4.0, plot.y, (plot.w - 8.0).max(40.0), plot.h),
            pal.muted_text.mul_alpha(0.85 * alpha),
        );
        return;
    }

    let ram_vals = state.sparkline.ram_ordered();
    let cpu_vals = state.sparkline.cpu_ordered();
    let dx = plot.w / (SPARKLINE_LEN - 1) as f32;
    let base_y = plot.bottom();

    let pt_at = |idx: usize, val: u8| -> D2D_POINT_2F {
        let back = (len - 1 - idx) as f32;
        let x = (plot.right() - back * dx).clamp(plot.x, plot.right());
        let y = base_y - (val.min(100) as f32 / 100.0) * plot.h;
        D2D_POINT_2F { x, y }
    };

    if len == 1 {
        let rp = pt_at(0, ram_vals[0]);
        let cp = pt_at(0, cpu_vals[0]);
        unsafe {
            set_col(&pipe.brush, ram_col.mul_alpha(0.75));
            pipe.ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: rp,
                    radiusX: 2.0,
                    radiusY: 2.0,
                },
                &pipe.brush,
            );
            set_col(&pipe.brush, cpu_col);
            pipe.ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: cp,
                    radiusX: 2.3,
                    radiusY: 2.3,
                },
                &pipe.brush,
            );
        }
        return;
    }

    // Cache all 4 sparkline PathGeometries keyed on (generation, box_x, box_y) -> 0 CreatePathGeometry on 59/60 frames!
    let key = (
        state.sparkline.generation,
        box_r.x.to_bits(),
        box_r.y.to_bits(),
    );
    if pipe.cached_spark_key != key || pipe.cached_spark_geos.iter().any(|g| g.is_none()) {
        let build_pair = |vals: &[u8; SPARKLINE_LEN]| {
            let area = unsafe {
                pipe.d2d_factory.CreatePathGeometry().ok().and_then(|g| {
                    let sink = g.Open().ok()?;
                    let first = pt_at(0, vals[0]);
                    sink.BeginFigure(
                        D2D_POINT_2F {
                            x: first.x,
                            y: base_y,
                        },
                        D2D1_FIGURE_BEGIN_FILLED,
                    );
                    sink.AddLine(first);
                    for (i, &v) in vals.iter().enumerate().take(len).skip(1) {
                        sink.AddLine(pt_at(i, v));
                    }
                    let last = pt_at(len - 1, vals[len - 1]);
                    sink.AddLine(D2D_POINT_2F {
                        x: last.x,
                        y: base_y,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close().ok()?;
                    Some(g.into())
                })
            };
            let line = unsafe {
                pipe.d2d_factory.CreatePathGeometry().ok().and_then(|g| {
                    let sink = g.Open().ok()?;
                    sink.BeginFigure(pt_at(0, vals[0]), D2D1_FIGURE_BEGIN_HOLLOW);
                    for (i, &v) in vals.iter().enumerate().take(len).skip(1) {
                        sink.AddLine(pt_at(i, v));
                    }
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close().ok()?;
                    Some(g.into())
                })
            };
            (area, line)
        };
        let (ram_area, ram_line) = build_pair(&ram_vals);
        let (cpu_area, cpu_line) = build_pair(&cpu_vals);
        pipe.cached_spark_geos = [ram_area, ram_line, cpu_area, cpu_line];
        pipe.cached_spark_key = key;
    }

    let ram_fill_a = if pal.is_light { 0.14 } else { 0.16 };
    let cpu_fill_a = if pal.is_light { 0.16 } else { 0.18 };
    unsafe {
        if let Some(ref g) = pipe.cached_spark_geos[0] {
            set_col(&pipe.brush, ram_col.mul_alpha(0.82 * ram_fill_a));
            pipe.ctx.FillGeometry(g, &pipe.brush, None);
        }
        if let Some(ref g) = pipe.cached_spark_geos[1] {
            set_col(&pipe.brush, ram_col.mul_alpha(0.82));
            pipe.ctx
                .DrawGeometry(g, &pipe.brush, 1.0, Some(&pipe.round_stroke));
        }
        if let Some(ref g) = pipe.cached_spark_geos[2] {
            set_col(&pipe.brush, cpu_col.mul_alpha(cpu_fill_a));
            pipe.ctx.FillGeometry(g, &pipe.brush, None);
        }
        if let Some(ref g) = pipe.cached_spark_geos[3] {
            set_col(&pipe.brush, cpu_col);
            pipe.ctx
                .DrawGeometry(g, &pipe.brush, 1.3, Some(&pipe.round_stroke));
        }

        let last_cpu = pt_at(len - 1, cpu_vals[len - 1]);
        set_col(&pipe.brush, cpu_col);
        pipe.ctx.FillEllipse(
            &D2D1_ELLIPSE {
                point: last_cpu,
                radiusX: 1.9,
                radiusY: 1.9,
            },
            &pipe.brush,
        );
    }

    // Interactive hover scrubber on Sparkline OR translucent 60s peak badge
    let badge_buf;
    if is_hovered(state, box_r) {
        let hx = state.hover_point.map(|(x, _)| x).unwrap_or(plot.right());
        let back_f = ((plot.right() - hx) / dx.max(0.1)).round().max(0.0) as usize;
        let idx = (len - 1).saturating_sub(back_f.min(len - 1));
        let hp = pt_at(idx, cpu_vals[idx]);
        unsafe {
            set_col(&pipe.brush, cpu_col.mul_alpha(0.55));
            pipe.ctx.DrawLine(
                D2D_POINT_2F { x: hp.x, y: plot.y },
                D2D_POINT_2F {
                    x: hp.x,
                    y: plot.bottom(),
                },
                &pipe.brush,
                0.8,
                None,
            );
        }
        let age_s = len - 1 - idx;
        badge_buf = sfmt!(24, "-{}s {}%/{}%", age_s, cpu_vals[idx], ram_vals[idx]);
    } else {
        badge_buf = sfmt!(
            24,
            "↑{}/{}%",
            state.sparkline.peak_cpu(),
            state.sparkline.peak_ram()
        );
    }

    let pill_r = RectF::new(plot.x + 1.0, plot.y + 0.5, 76.0, 13.5);
    fill_round(
        &pipe.ctx,
        &pipe.brush,
        pill_r,
        4.0,
        pal.pill_top.mul_alpha(0.68 * alpha),
    );
    draw_text(
        pipe,
        &pipe.formats.micro_lead,
        badge_buf.as_str(),
        RectF::new(pill_r.x + 3.0, pill_r.y, pill_r.w - 4.0, pill_r.h),
        pal.secondary_text.mul_alpha(0.92 * alpha),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_cached_pomo_arc(
    pipe: &mut GpuPipeline,
    cx: f32,
    cy: f32,
    r: f32,
    remaining_secs: u32,
    total_secs: u32,
    color: Rgba,
    thickness: f32,
) {
    let key = (remaining_secs, total_secs.max(1), cx.to_bits(), cy.to_bits());
    if pipe.cached_pomo_arc_key != key || pipe.cached_pomo_arc_geo.is_none() {
        let progress =
            ((total_secs.saturating_sub(remaining_secs)) as f32 / total_secs.max(1) as f32)
                .clamp(0.0, 1.0);
        let segs = ((progress * 48.0).ceil() as usize).max(2);
        pipe.cached_pomo_arc_geo = unsafe {
            pipe.d2d_factory.CreatePathGeometry().ok().and_then(|geo| {
                let sink = geo.Open().ok()?;
                let start = -PI * 0.5;
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: cx + start.cos() * r,
                        y: cy + start.sin() * r,
                    },
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                for i in 1..=segs {
                    let a = start + (TAU * progress) * (i as f32 / segs as f32);
                    sink.AddLine(D2D_POINT_2F {
                        x: cx + a.cos() * r,
                        y: cy + a.sin() * r,
                    });
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close().ok()?;
                Some(geo.into())
            })
        };
        pipe.cached_pomo_arc_key = key;
    }
    if let Some(ref geo) = pipe.cached_pomo_arc_geo {
        unsafe {
            set_col(&pipe.brush, color);
            pipe.ctx
                .DrawGeometry(geo, &pipe.brush, thickness, Some(&pipe.round_stroke));
        }
    }
}
