use std::f32::consts::{PI, TAU};

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_POINT_2F,
};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_ELLIPSE};

use crate::state::{AmbientTheme, IslandAppState, RectF, Rgba};

use super::{get_transform, make_xform, set_col, to_d2d_rect, GpuPipeline};

pub(super) fn draw_ambient_effects(pipe: &GpuPipeline, state: &IslandAppState, pill: RectF) {
    let ctx = &pipe.ctx;
    let brush = &pipe.brush;
    let t = state.ambient.time_sec;
    let is_compact = pill.h < 50.0;
    let is_light = state.skin.is_light();
    let wash_rect = RectF::new(pill.x - 12.0, pill.y, pill.w + 24.0, pill.h);

    match state.theme {
        AmbientTheme::CloudWaves => {
            let sky_grad = if is_light {
                &pipe.cloud_sky_light_grad
            } else {
                &pipe.cloud_sky_dark_grad
            };
            unsafe {
                sky_grad.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                sky_grad.SetEndPoint(D2D_POINT_2F {
                    x: 0.0,
                    y: pill.bottom(),
                });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), sky_grad);
            }

            if !is_compact {
                draw_twinkle_stars(ctx, brush, pill, t, is_light);
                let mx = pill.x + pill.w * 0.68;
                let my = pill.y + pill.h * 0.27;
                let moon_pulse = 0.82 + 0.18 * (t * 0.9).sin();
                unsafe {
                    for &(rad, a) in &[
                        (34.0f32, 0.022f32),
                        (24.0, 0.042),
                        (16.0, 0.065),
                        (10.0, 0.09),
                    ] {
                        let halo = if is_light {
                            Rgba::new(14, 165, 233, a * 1.15 * moon_pulse)
                        } else {
                            Rgba::new(200, 232, 255, a * moon_pulse)
                        };
                        set_col(brush, halo);
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: mx, y: my },
                                radiusX: rad,
                                radiusY: rad,
                            },
                            brush,
                        );
                    }
                    let prev = get_transform(ctx);
                    ctx.SetTransform(&make_xform(mx, my, 1.0, 1.0, 0.0));
                    set_col(
                        brush,
                        if is_light {
                            Rgba::new(2, 132, 199, 0.34)
                        } else {
                            Rgba::new(240, 249, 255, 0.55)
                        },
                    );
                    ctx.FillGeometry(&pipe.geos.crescent_moon, brush, None);
                    ctx.SetTransform(&prev);
                }
            }

            let clouds: &[(f32, f32, f32, f32, bool, Rgba, Rgba)] = if is_compact {
                &[
                    (
                        0.18,
                        0.62,
                        18.0,
                        0.018,
                        false,
                        Rgba::new(147, 197, 253, 0.22),
                        Rgba::new(186, 230, 253, 0.0),
                    ),
                    (
                        0.55,
                        0.54,
                        21.0,
                        0.026,
                        true,
                        Rgba::new(224, 242, 254, 0.26),
                        Rgba::new(224, 242, 254, 0.0),
                    ),
                    (
                        0.88,
                        0.66,
                        17.0,
                        0.034,
                        false,
                        Rgba::new(241, 245, 249, 0.22),
                        Rgba::new(241, 245, 249, 0.0),
                    ),
                ]
            } else {
                &[
                    (
                        0.14,
                        0.54,
                        34.0,
                        0.010,
                        false,
                        Rgba::new(99, 102, 241, 0.16),
                        Rgba::new(56, 189, 248, 0.0),
                    ),
                    (
                        0.60,
                        0.48,
                        42.0,
                        0.013,
                        true,
                        Rgba::new(125, 211, 252, 0.17),
                        Rgba::new(125, 211, 252, 0.0),
                    ),
                    (
                        0.32,
                        0.64,
                        46.0,
                        0.019,
                        true,
                        Rgba::new(186, 230, 253, 0.20),
                        Rgba::new(186, 230, 253, 0.0),
                    ),
                    (
                        0.82,
                        0.62,
                        38.0,
                        0.023,
                        false,
                        Rgba::new(224, 242, 254, 0.21),
                        Rgba::new(224, 242, 254, 0.0),
                    ),
                    (
                        0.08,
                        0.78,
                        52.0,
                        0.031,
                        false,
                        Rgba::new(241, 245, 249, 0.18),
                        Rgba::new(241, 245, 249, 0.0),
                    ),
                    (
                        0.54,
                        0.80,
                        56.0,
                        0.028,
                        true,
                        Rgba::new(248, 250, 252, 0.19),
                        Rgba::new(248, 250, 252, 0.0),
                    ),
                ]
            };

            let fast_clouds = is_compact || !state.geometry_settled();
            for (idx, &(u0, v0, scale, spd, use_a, top_c, _bot_c)) in clouds.iter().enumerate() {
                let u = (u0 + t * spd).rem_euclid(1.36) - 0.18;
                let cx = pill.x + u * pill.w;
                let cy = pill.y
                    + v0 * pill.h
                    + (t * 0.6 + u0 * 9.0).sin() * if is_compact { 1.0 } else { 2.5 };
                let geo = if use_a {
                    &pipe.geos.cloud_a
                } else {
                    &pipe.geos.cloud_b
                };
                let crest = if use_a {
                    &pipe.geos.cloud_crest_a
                } else {
                    &pipe.geos.cloud_crest_b
                };
                let light_alpha = (top_c.a * 0.92).min(0.24);
                unsafe {
                    let prev = get_transform(ctx);
                    ctx.SetTransform(&make_xform(cx, cy, scale, scale * 0.88, 0.0));
                    if fast_clouds {
                        let fill_c = if is_light {
                            Rgba::new(14, 165, 233, light_alpha * 0.82)
                        } else {
                            top_c.with_alpha(top_c.a * 0.82)
                        };
                        set_col(brush, fill_c);
                        ctx.FillGeometry(geo, brush, None);
                    } else if is_light {
                        pipe.cloud_light_grad.SetOpacity(light_alpha);
                        ctx.FillGeometry(geo, &pipe.cloud_light_grad, None);
                    } else {
                        ctx.FillGeometry(geo, &pipe.cloud_dark_grads[idx], None);
                    }
                    set_col(
                        brush,
                        if is_light {
                            Rgba::new(2, 132, 199, 0.26)
                        } else {
                            Rgba::new(224, 242, 254, 0.22)
                        },
                    );
                    ctx.DrawGeometry(crest, brush, 0.032, Some(&pipe.round_stroke));
                    ctx.SetTransform(&prev);
                }
            }

            let amp_scale = if is_compact { 0.42 } else { 1.0 };
            let specs = [
                (
                    0.72f32,
                    8.0 * amp_scale,
                    1.55,
                    0.48,
                    0.4,
                    Rgba::new(56, 189, 248, if is_light { 0.16 } else { 0.12 }),
                    true,
                ),
                (
                    0.84,
                    6.0 * amp_scale,
                    2.15,
                    -0.38,
                    2.1,
                    if is_light {
                        Rgba::new(14, 165, 233, 0.11)
                    } else {
                        Rgba::new(224, 242, 254, 0.09)
                    },
                    false,
                ),
            ];
            let segs = if fast_clouds { 10usize } else { 14usize };
            let mut wave_pts = [D2D_POINT_2F { x: 0.0, y: 0.0 }; 16];
            for (ratio, amp, freq, speed, phase, col, draw_crest) in specs {
                let base_y = pill.y + pill.h * ratio;
                for i in 0..=segs {
                    let u = i as f32 / segs as f32;
                    let x = pill.x + u * pill.w;
                    let wave = (u * TAU * freq + t * speed + phase).sin() * amp
                        + (u * PI * 1.4 - t * speed * 0.6 + phase).cos() * (amp * 0.35);
                    wave_pts[i] = D2D_POINT_2F { x, y: base_y + wave };
                }
                if let Ok(geo) = unsafe { pipe.d2d_factory.CreatePathGeometry() } {
                    if let Ok(sink) = unsafe { geo.Open() } {
                        unsafe {
                            sink.BeginFigure(
                                D2D_POINT_2F {
                                    x: pill.x,
                                    y: pill.bottom(),
                                },
                                D2D1_FIGURE_BEGIN_FILLED,
                            );
                            for pt in &wave_pts[..=segs] {
                                sink.AddLine(*pt);
                            }
                            sink.AddLine(D2D_POINT_2F {
                                x: pill.right(),
                                y: pill.bottom(),
                            });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            set_col(brush, col);
                            ctx.FillGeometry(&geo, brush, None);
                        }
                    }
                }
                if draw_crest {
                    set_col(
                        brush,
                        if is_light {
                            Rgba::new(2, 132, 199, 0.24)
                        } else {
                            Rgba::new(186, 230, 253, 0.24)
                        },
                    );
                    unsafe {
                        for i in 0..segs {
                            ctx.DrawLine(
                                wave_pts[i],
                                wave_pts[i + 1],
                                brush,
                                0.9,
                                Some(&pipe.round_stroke),
                            );
                        }
                    }
                }
            }
        }
        AmbientTheme::AuroraBorealis => {
            if !is_compact {
                draw_twinkle_stars(ctx, brush, pill, t, is_light);
            }
            // Liquid-glass atmospheric aurora mesh orbs (0 per-frame geometry allocs!)
            let (c_em, c_sky, c_vio, c_teal) = if is_light {
                (
                    Rgba::new(16, 185, 129, 0.16),
                    Rgba::new(56, 189, 248, 0.15),
                    Rgba::new(139, 92, 246, 0.13),
                    Rgba::new(45, 212, 191, 0.12),
                )
            } else {
                (
                    Rgba::new(16, 185, 129, 0.22),
                    Rgba::new(56, 189, 248, 0.20),
                    Rgba::new(139, 92, 246, 0.18),
                    Rgba::new(45, 212, 191, 0.16),
                )
            };
            let plumes: [(f32, f32, f32, f32, f32, f32, Rgba); 4] = [
                (0.20, 0.42, 0.34, 0.56, 0.26, 0.0, c_em),
                (0.46, 0.34, 0.36, 0.58, 0.21, 1.8, c_sky),
                (0.74, 0.44, 0.34, 0.54, 0.24, 3.4, c_vio),
                (0.60, 0.62, 0.30, 0.46, 0.19, 4.9, c_teal),
            ];
            for (u0, v0, rx_r, ry_r, spd, ph, col) in plumes {
                let dx = (t * spd + ph).sin() * pill.w * 0.07;
                let dy = (t * spd * 0.7 + ph).cos() * pill.h * 0.08;
                let pulse = 0.78 + 0.22 * (t * 0.48 + ph).sin();
                draw_soft_orb(
                    ctx,
                    brush,
                    pill.x + pill.w * u0 + dx,
                    pill.y + pill.h * v0 + dy,
                    pill.w * rx_r,
                    pill.h * ry_r,
                    col.mul_alpha(pulse),
                );
            }

            // 3 silky flowing aurora ribbons (softened opacity, subtle lower crest fold)
            let amp_scale = if is_compact { 0.45 } else { 1.0 };
            let curtains = [
                (0.26f32, 10.0 * amp_scale, 1.05, 0.42, 0.0, 0.11f32, 0.36f32),
                (0.38, 8.5 * amp_scale, 1.35, -0.34, 2.1, 0.10, 0.34),
                (0.48, 7.5 * amp_scale, 1.65, 0.46, 4.0, 0.09, 0.30),
            ];
            let segs = if is_compact { 8 } else { 12 };
            for (idx, (y_ratio, amp, freq, speed, phase, a_mul, thickness_ratio)) in
                curtains.into_iter().enumerate()
            {
                let top_y = pill.y + pill.h * y_ratio;
                let band_h = pill.h * thickness_ratio;
                if let Ok(geo) = unsafe { pipe.d2d_factory.CreatePathGeometry() } {
                    if let Ok(sink) = unsafe { geo.Open() } {
                        unsafe {
                            for i in 0..=segs {
                                let u = i as f32 / segs as f32;
                                let x = pill.x + u * pill.w;
                                let y = top_y + (u * TAU * freq + t * speed + phase).sin() * amp;
                                let pt = D2D_POINT_2F { x, y };
                                if i == 0 {
                                    sink.BeginFigure(pt, D2D1_FIGURE_BEGIN_FILLED);
                                } else {
                                    sink.AddLine(pt);
                                }
                            }
                            for i in (0..=segs).rev() {
                                let u = i as f32 / segs as f32;
                                let x = pill.x + u * pill.w;
                                let y = top_y
                                    + band_h
                                    + (u * TAU * freq * 0.85 - t * speed * 0.72 + phase).cos()
                                        * (amp * 0.72);
                                sink.AddLine(D2D_POINT_2F { x, y });
                            }
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            let grad = &pipe.aurora_grads[idx];
                            grad.SetStartPoint(D2D_POINT_2F { x: 0.0, y: top_y - amp });
                            grad.SetEndPoint(D2D_POINT_2F { x: 0.0, y: top_y + band_h + amp });
                            grad.SetOpacity(if is_light { a_mul * 1.1 } else { a_mul });
                            ctx.FillGeometry(&geo, grad, None);
                            grad.SetOpacity(1.0);
                        }
                    }
                }
            }
        }
        AmbientTheme::Snow => {
            let mist = if is_light {
                &pipe.snow_mist_light_grad
            } else {
                &pipe.snow_mist_dark_grad
            };
            unsafe {
                mist.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                mist.SetEndPoint(D2D_POINT_2F {
                    x: 0.0,
                    y: pill.y + pill.h * 0.65,
                });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), mist);
            }
            // Soft winter frost mesh orbs
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.24 + (t * 0.16).sin() * pill.w * 0.04,
                pill.y + pill.h * 0.30,
                pill.w * 0.36,
                pill.h * 0.48,
                if is_light {
                    Rgba::new(125, 211, 252, 0.18)
                } else {
                    Rgba::new(125, 211, 252, 0.13)
                },
            );
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.78 - (t * 0.14).cos() * pill.w * 0.04,
                pill.y + pill.h * 0.44,
                pill.w * 0.34,
                pill.h * 0.46,
                if is_light {
                    Rgba::new(199, 210, 254, 0.16)
                } else {
                    Rgba::new(199, 210, 254, 0.11)
                },
            );

            // Subtle velvety snow drift horizon (lower & calmer)
            if let Ok(drift) = unsafe { pipe.d2d_factory.CreatePathGeometry() } {
                if let Ok(sink) = unsafe { drift.Open() } {
                    let base_y = pill.y + pill.h * 0.89;
                    unsafe {
                        sink.BeginFigure(
                            D2D_POINT_2F { x: pill.x, y: pill.bottom() },
                            D2D1_FIGURE_BEGIN_FILLED,
                        );
                        for i in 0..=14 {
                            let u = i as f32 / 14.0;
                            let x = pill.x + u * pill.w;
                            let h_off = (u * TAU * 1.1 + t * 0.18).sin()
                                * if is_compact { 1.2 } else { 3.2 }
                                + (u * PI * 2.0).cos() * if is_compact { 0.8 } else { 1.6 };
                            sink.AddLine(D2D_POINT_2F { x, y: base_y + h_off });
                        }
                        sink.AddLine(D2D_POINT_2F { x: pill.right(), y: pill.bottom() });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        let drift_grad = if is_light {
                            &pipe.snow_drift_light_grad
                        } else {
                            &pipe.snow_drift_dark_grad
                        };
                        drift_grad.SetStartPoint(D2D_POINT_2F { x: 0.0, y: base_y - 4.0 });
                        drift_grad.SetEndPoint(D2D_POINT_2F { x: 0.0, y: pill.bottom() });
                        ctx.FillGeometry(&drift, drift_grad, None);
                    }
                }
            }

            let gust = (t * 0.56).sin() * 0.028;
            let count = if is_compact { 12 } else { 20 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let u = (p.u + gust * (0.4 + p.v)).rem_euclid(1.0);
                let cx = pill.x + u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let shimmer = 0.72 + 0.28 * (t * 2.0 + p.phase).sin();
                unsafe {
                    if i % 3 == 0 {
                        let r = p.size * if is_compact { 0.45 } else { 0.90 };
                        let col = if is_light {
                            Rgba::new(14, 165, 233, p.opacity * 0.40 * shimmer)
                        } else {
                            Rgba::new(224, 242, 254, p.opacity * 0.48 * shimmer)
                        };
                        draw_soft_orb(ctx, brush, cx, cy, r * 2.1, r * 2.1, col);
                    } else if !is_compact && i % 5 == 1 {
                        let s = p.size * 1.42;
                        let prev = get_transform(ctx);
                        ctx.SetTransform(&make_xform(cx, cy, s, s, p.rot_deg));
                        set_col(brush, Rgba::new(125, 211, 252, p.opacity * 0.24 * shimmer));
                        ctx.DrawGeometry(&pipe.geos.snowflake, brush, 0.27, Some(&pipe.round_stroke));
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(2, 132, 199, p.opacity * 0.68)
                            } else {
                                Rgba::new(248, 250, 252, p.opacity * 0.86 * shimmer)
                            },
                        );
                        ctx.DrawGeometry(&pipe.geos.snowflake, brush, 0.12, Some(&pipe.round_stroke));
                        ctx.SetTransform(&prev);
                    } else {
                        let r = p.size * if is_compact { 0.30 } else { 0.40 };
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(14, 165, 233, p.opacity * 0.52)
                            } else {
                                Rgba::new(255, 255, 255, p.opacity * 0.86 * shimmer)
                            },
                        );
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: cx, y: cy },
                                radiusX: r,
                                radiusY: r,
                            },
                            brush,
                        );
                    }
                }
            }
        }
        AmbientTheme::Sakura => {
            unsafe {
                pipe.sakura_wash_grad.SetStartPoint(D2D_POINT_2F { x: wash_rect.right(), y: 0.0 });
                pipe.sakura_wash_grad.SetEndPoint(D2D_POINT_2F { x: wash_rect.x + wash_rect.w * 0.18, y: 0.0 });
                pipe.sakura_wash_grad.SetOpacity(if is_light { 0.14 } else { 0.12 });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), &pipe.sakura_wash_grad);
                pipe.sakura_wash_grad.SetOpacity(1.0);
            }
            // Dreamy blush-pink + lavender liquid-glass mesh orbs
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.22 + (t * 0.18).sin() * pill.w * 0.05,
                pill.y + pill.h * 0.32,
                pill.w * 0.38,
                pill.h * 0.52,
                if is_light { Rgba::new(249, 168, 212, 0.24) } else { Rgba::new(244, 114, 182, 0.18) },
            );
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.78 - (t * 0.15).cos() * pill.w * 0.05,
                pill.y + pill.h * 0.62,
                pill.w * 0.36,
                pill.h * 0.50,
                if is_light { Rgba::new(196, 181, 253, 0.22) } else { Rgba::new(196, 181, 253, 0.15) },
            );
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.52,
                pill.y + pill.h * 0.18 + (t * 0.22).sin() * pill.h * 0.06,
                pill.w * 0.28,
                pill.h * 0.38,
                if is_light { Rgba::new(255, 228, 230, 0.26) } else { Rgba::new(251, 207, 232, 0.11) },
            );

            let count = if is_compact { 9 } else { 16 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                if i % 4 == 3 {
                    // Calm soft pink/ivory bokeh dust
                    let pulse = 0.55 + 0.45 * (t * 1.4 + p.phase).sin();
                    let r = p.size * if is_compact { 0.85 } else { 1.45 };
                    draw_soft_orb(
                        ctx,
                        brush,
                        cx,
                        cy,
                        r * 2.0,
                        r * 2.0,
                        Rgba::new(251, 207, 232, p.opacity * 0.32 * pulse),
                    );
                    continue;
                }
                let flutter = 0.54 + 0.46 * (t * 1.9 + p.phase).cos().abs();
                let is_blossom = !is_compact && i % 6 == 0;
                let s = p.size * if is_compact { 0.72 } else { 1.12 } * if is_blossom { 1.22 } else { 1.0 };
                let col = match p.variant {
                    0 => Rgba::new(244, 114, 182, p.opacity * if is_light { 0.70 } else { 0.80 }),
                    1 => Rgba::new(251, 207, 232, p.opacity * 0.82),
                    _ => Rgba::new(236, 72, 153, p.opacity * if is_light { 0.64 } else { 0.72 }),
                };
                unsafe {
                    let prev = get_transform(ctx);
                    let sy = s * if is_blossom { 0.85 + 0.15 * flutter } else { flutter };
                    ctx.SetTransform(&make_xform(cx, cy, s, sy, p.rot_deg));
                    if is_blossom {
                        set_col(brush, col);
                        ctx.FillGeometry(&pipe.geos.sakura_blossom, brush, None);
                        set_col(brush, Rgba::new(253, 224, 71, p.opacity * 0.90));
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: 0.0, y: 0.0 },
                                radiusX: 0.21,
                                radiusY: 0.21,
                            },
                            brush,
                        );
                    } else {
                        set_col(brush, col);
                        ctx.FillGeometry(&pipe.geos.sakura_petal, brush, None);
                        set_col(brush, Rgba::new(255, 255, 255, p.opacity * 0.34));
                        ctx.FillGeometry(&pipe.geos.sakura_inner, brush, None);
                    }
                    ctx.SetTransform(&prev);
                }
            }
        }
        AmbientTheme::AutumnLeaves => {
            unsafe {
                pipe.autumn_wash_grad.SetStartPoint(D2D_POINT_2F { x: wash_rect.x, y: 0.0 });
                pipe.autumn_wash_grad.SetEndPoint(D2D_POINT_2F { x: wash_rect.x + wash_rect.w * 0.85, y: 0.0 });
                pipe.autumn_wash_grad.SetOpacity(0.75);
                ctx.FillRectangle(&to_d2d_rect(wash_rect), &pipe.autumn_wash_grad);
                pipe.autumn_wash_grad.SetOpacity(1.0);
            }
            // Warm sunset amber + terracotta + soft rose mesh orbs (no clunky wind curves!)
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.22 + (t * 0.16).sin() * pill.w * 0.05,
                pill.y + pill.h * 0.34,
                pill.w * 0.38,
                pill.h * 0.52,
                if is_light { Rgba::new(253, 186, 116, 0.24) } else { Rgba::new(245, 158, 11, 0.18) },
            );
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.78 - (t * 0.14).cos() * pill.w * 0.05,
                pill.y + pill.h * 0.62,
                pill.w * 0.36,
                pill.h * 0.48,
                if is_light { Rgba::new(251, 146, 60, 0.18) } else { Rgba::new(234, 88, 12, 0.15) },
            );
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.56,
                pill.y + pill.h * 0.24,
                pill.w * 0.30,
                pill.h * 0.42,
                if is_light { Rgba::new(253, 230, 138, 0.22) } else { Rgba::new(244, 114, 182, 0.10) },
            );

            let count = if is_compact { 9 } else { 15 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                if i % 4 == 3 {
                    let pulse = 0.48 + 0.52 * (t * 1.5 + p.phase).sin();
                    let r = p.size * if is_compact { 0.85 } else { 1.4 };
                    draw_soft_orb(
                        ctx,
                        brush,
                        cx,
                        cy,
                        r * 2.0,
                        r * 2.0,
                        if is_light {
                            Rgba::new(245, 158, 11, p.opacity * 0.26 * pulse)
                        } else {
                            Rgba::new(254, 240, 138, p.opacity * 0.28 * pulse)
                        },
                    );
                    continue;
                }
                let sx_f = 0.68 + 0.32 * (t * 1.35 + p.phase).cos();
                let sy_f = 0.48 + 0.52 * (t * 1.9 + p.phase + 0.8).sin().abs();
                let s = p.size * if is_compact { 0.88 } else { 1.50 };
                unsafe {
                    let prev = get_transform(ctx);
                    ctx.SetTransform(&make_xform(cx, cy, s * sx_f, s * sy_f, p.rot_deg));
                    if i % 2 == 0 {
                        let col = match p.variant {
                            0 => Rgba::new(245, 158, 11, p.opacity * 0.82),
                            1 => Rgba::new(234, 88, 12, p.opacity * 0.78),
                            _ => Rgba::new(217, 119, 6, p.opacity * 0.80),
                        };
                        set_col(brush, col);
                        ctx.FillGeometry(&pipe.geos.maple_leaf, brush, None);
                        set_col(brush, Rgba::new(254, 243, 199, p.opacity * 0.24));
                        ctx.DrawGeometry(&pipe.geos.maple_leaf, brush, 0.05, Some(&pipe.round_stroke));
                    } else {
                        let leaf_col = if p.variant == 0 {
                            if is_light { Rgba::new(245, 158, 11, p.opacity * 0.80) } else { Rgba::new(253, 224, 71, p.opacity * 0.84) }
                        } else {
                            Rgba::new(250, 204, 21, p.opacity * 0.80)
                        };
                        set_col(brush, leaf_col);
                        ctx.FillGeometry(&pipe.geos.ginkgo_leaf, brush, None);
                        set_col(brush, Rgba::new(255, 251, 235, p.opacity * 0.28));
                        ctx.DrawGeometry(&pipe.geos.ginkgo_leaf, brush, 0.05, Some(&pipe.round_stroke));
                    }
                    ctx.SetTransform(&prev);
                }
            }
        }
        AmbientTheme::Sunbeams => {
            // Clean Golden-Hour Sunrise glow (pure ivory/peach/coral/rose — zero olive mud!)
            unsafe {
                pipe.sunbeam_v_grad.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                pipe.sunbeam_v_grad.SetEndPoint(D2D_POINT_2F { x: 0.0, y: pill.bottom() });
                pipe.sunbeam_v_grad.SetOpacity(if is_light { 0.06 } else { 0.04 });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), &pipe.sunbeam_v_grad);
                pipe.sunbeam_v_grad.SetOpacity(1.0);
            }

            let breathe = 0.90 + 0.10 * (t * 0.55).sin();
            let sun_x = pill.x + pill.w * 0.78 + (t * 0.14).sin() * pill.w * 0.04;
            let sun_y = pill.y + pill.h * 0.24 + (t * 0.12).cos() * pill.h * 0.05;
            if is_light {
                draw_soft_orb(ctx, brush, sun_x, sun_y, pill.w * 0.46 * breathe, pill.h * 0.68 * breathe, Rgba::new(253, 186, 116, 0.34));
                draw_soft_orb(ctx, brush, pill.x + pill.w * 0.20, pill.y + pill.h * 0.80, pill.w * 0.38, pill.h * 0.56, Rgba::new(251, 207, 232, 0.26));
                draw_soft_orb(ctx, brush, sun_x, sun_y, pill.w * 0.24 * breathe, pill.h * 0.36 * breathe, Rgba::new(254, 215, 170, 0.42));
                draw_soft_orb(ctx, brush, sun_x, sun_y, pill.w * 0.10, pill.h * 0.16, Rgba::new(255, 255, 255, 0.80));
            } else {
                draw_soft_orb(ctx, brush, sun_x, sun_y, pill.w * 0.48 * breathe, pill.h * 0.70 * breathe, Rgba::new(251, 113, 133, 0.20));
                draw_soft_orb(ctx, brush, pill.x + pill.w * 0.18, pill.y + pill.h * 0.82, pill.w * 0.40, pill.h * 0.58, Rgba::new(244, 114, 182, 0.15));
                draw_soft_orb(ctx, brush, sun_x, sun_y, pill.w * 0.26 * breathe, pill.h * 0.38 * breathe, Rgba::new(251, 146, 60, 0.26));
                draw_soft_orb(ctx, brush, sun_x, sun_y, pill.w * 0.11, pill.h * 0.17, Rgba::new(255, 247, 237, 0.52));
            }

            // Crisp soft ivory/peach luminous dust motes
            let count = if is_compact { 6 } else { 11 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let pulse = 0.45 + 0.55 * (t * 0.9 + p.phase).sin();
                let r = p.size * if is_compact { 0.8 } else { 1.4 };
                let col = if i % 2 == 0 {
                    Rgba::new(255, 247, 237, p.opacity * 0.42 * pulse)
                } else {
                    Rgba::new(253, 186, 116, p.opacity * 0.34 * pulse)
                };
                draw_soft_orb(ctx, brush, cx, cy, r * 2.1, r * 2.1, col);
            }
        }
        AmbientTheme::Starfield => {
            let sky = if is_light {
                &pipe.starfield_sky_light_grad
            } else {
                &pipe.starfield_sky_dark_grad
            };
            unsafe {
                sky.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                sky.SetEndPoint(D2D_POINT_2F { x: 0.0, y: pill.bottom() });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), sky);
            }
            if !is_compact {
                // Drifting velvety indigo / cyan / lavender nebula mesh orbs
                draw_soft_orb(
                    ctx,
                    brush,
                    pill.x + pill.w * 0.26 + (t * 0.16).sin() * pill.w * 0.05,
                    pill.y + pill.h * 0.42,
                    pill.w * 0.38,
                    pill.h * 0.50,
                    if is_light { Rgba::new(99, 102, 241, 0.14) } else { Rgba::new(139, 92, 246, 0.18) },
                );
                draw_soft_orb(
                    ctx,
                    brush,
                    pill.x + pill.w * 0.74 - (t * 0.14).cos() * pill.w * 0.05,
                    pill.y + pill.h * 0.60,
                    pill.w * 0.36,
                    pill.h * 0.48,
                    if is_light { Rgba::new(14, 165, 233, 0.13) } else { Rgba::new(56, 189, 248, 0.16) },
                );
                draw_soft_orb(
                    ctx,
                    brush,
                    pill.x + pill.w * 0.52,
                    pill.y + pill.h * 0.22,
                    pill.w * 0.30,
                    pill.h * 0.36,
                    if is_light { Rgba::new(196, 181, 253, 0.12) } else { Rgba::new(199, 210, 254, 0.11) },
                );
            }
            let count = if is_compact { 12 } else { 22 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let tw = 0.26 + 0.74 * (0.5 + 0.5 * (t * (1.5 + p.variant as f32 * 0.6) + p.phase).sin());
                let sc = match p.variant {
                    0 => if is_light { Rgba::new(79, 70, 229, p.opacity * 0.65 * tw) } else { Rgba::new(224, 242, 254, p.opacity * tw) },
                    1 => if is_light { Rgba::new(2, 132, 199, p.opacity * 0.55 * tw) } else { Rgba::new(199, 210, 254, p.opacity * 0.92 * tw) },
                    _ => if is_light { Rgba::new(124, 58, 237, p.opacity * 0.52 * tw) } else { Rgba::new(254, 243, 199, p.opacity * 0.88 * tw) },
                };
                unsafe {
                    if !is_compact && i % 6 == 0 {
                        let s = (2.6 + p.size * 0.55) * (0.72 + 0.28 * tw);
                        let prev = get_transform(ctx);
                        ctx.SetTransform(&make_xform(cx, cy, s, s, t * 8.0 + p.phase * 25.0));
                        set_col(brush, sc);
                        ctx.FillGeometry(&pipe.geos.starburst, brush, None);
                        ctx.SetTransform(&prev);
                    } else {
                        let r = (0.75 + p.variant as f32 * 0.40) * if is_compact { 0.85 } else { 1.0 };
                        draw_soft_orb(ctx, brush, cx, cy, r * 2.5, r * 2.5, sc.mul_alpha(0.32));
                        set_col(brush, sc);
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: cx, y: cy },
                                radiusX: r,
                                radiusY: r,
                            },
                            brush,
                        );
                    }
                }
            }
            // Sleek multi-segment tapered shooting star with glowing round head
            let cycle = (t * 0.24).rem_euclid(1.0);
            if cycle < 0.32 {
                let u = cycle / 0.32;
                let fade = (u * PI).sin();
                let sx = pill.x + pill.w * (0.14 + u * 0.74);
                let sy = pill.y + pill.h * (0.15 + u * 0.58);
                let tail_x = if is_compact { 22.0 } else { 58.0 };
                let tail_y = tail_x * (pill.h / pill.w.max(1.0)) * 0.72;
                let head_rgb = if is_light { (2, 132, 199) } else { (255, 255, 255) };
                let tail_rgb = if is_light { (99, 102, 241) } else { (125, 211, 252) };
                unsafe {
                    for seg in 0..5 {
                        let f0 = seg as f32 / 5.0;
                        let f1 = (seg + 1) as f32 / 5.0;
                        let sa = (1.0 - f0) * 0.48 * fade;
                        set_col(brush, Rgba::new(tail_rgb.0, tail_rgb.1, tail_rgb.2, sa));
                        ctx.DrawLine(
                            D2D_POINT_2F { x: sx - tail_x * f0, y: sy - tail_y * f0 },
                            D2D_POINT_2F { x: sx - tail_x * f1, y: sy - tail_y * f1 },
                            brush,
                            (if is_compact { 1.5 } else { 2.4 }) * (1.0 - f0 * 0.75),
                            Some(&pipe.round_stroke),
                        );
                    }
                    let hr = if is_compact { 1.6 } else { 2.2 };
                    draw_soft_orb(ctx, brush, sx, sy, hr * 3.4, hr * 3.4, Rgba::new(head_rgb.0, head_rgb.1, head_rgb.2, 0.55 * fade));
                    set_col(brush, Rgba::new(head_rgb.0, head_rgb.1, head_rgb.2, 0.96 * fade));
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: sx, y: sy },
                            radiusX: hr,
                            radiusY: hr,
                        },
                        brush,
                    );
                }
            }
        }
        AmbientTheme::Fireflies => {
            let glow = if is_light {
                &pipe.firefly_glow_light_grad
            } else {
                &pipe.firefly_glow_dark_grad
            };
            unsafe {
                glow.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                glow.SetEndPoint(D2D_POINT_2F { x: 0.0, y: pill.bottom() });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), glow);
            }
            // Subtle drifting emerald + twilight indigo mesh backdrop
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.28 + (t * 0.16).sin() * pill.w * 0.06,
                pill.y + pill.h * 0.68,
                pill.w * 0.36,
                pill.h * 0.48,
                if is_light { Rgba::new(163, 230, 53, 0.12) } else { Rgba::new(16, 185, 129, 0.14) },
            );
            draw_soft_orb(
                ctx,
                brush,
                pill.x + pill.w * 0.74 - (t * 0.14).cos() * pill.w * 0.06,
                pill.y + pill.h * 0.34,
                pill.w * 0.34,
                pill.h * 0.44,
                if is_light { Rgba::new(94, 234, 212, 0.11) } else { Rgba::new(56, 189, 248, 0.10) },
            );

            let count = if is_compact { 9 } else { 15 };
            for p in state.ambient.particles.iter().take(count) {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let blink = ((t * (1.0 + p.variant as f32 * 0.38) + p.phase).sin() * 0.5 + 0.5).powi(2);
                if blink < 0.06 {
                    continue;
                }
                let r = (if is_compact { 1.5 } else { 2.5 } + p.variant as f32 * 0.5) * (0.76 + 0.36 * blink);
                let (halo_c, core_c) = if is_light {
                    (
                        Rgba::new(202, 138, 4, 0.36 * blink * p.opacity),
                        Rgba::new(180, 83, 9, 0.88 * blink * p.opacity),
                    )
                } else {
                    (
                        Rgba::new(190, 242, 100, 0.34 * blink * p.opacity),
                        Rgba::new(254, 249, 195, 0.98 * blink * p.opacity),
                    )
                };
                draw_soft_orb(ctx, brush, cx, cy, r * 4.2, r * 4.2, halo_c);
                unsafe {
                    set_col(brush, core_c);
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: cy },
                            radiusX: r * 0.60,
                            radiusY: r * 0.60,
                        },
                        brush,
                    );
                }
            }
        }
        AmbientTheme::None => {}
    }
}

/// Renders a silky feathered radial orb using 4 concentric solid ellipses (0 COM/brush allocations).
fn draw_soft_orb(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: Rgba,
) {
    if color.a <= 0.004 || rx <= 0.5 || ry <= 0.5 {
        return;
    }
    let pt = D2D_POINT_2F { x: cx, y: cy };
    unsafe {
        for &(scale, weight) in &[(1.0f32, 0.16f32), (0.74, 0.24), (0.50, 0.34), (0.28, 0.46)] {
            set_col(brush, color.mul_alpha(weight));
            ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: pt,
                    radiusX: rx * scale,
                    radiusY: ry * scale,
                },
                brush,
            );
        }
    }
}

fn draw_twinkle_stars(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    pill: RectF,
    t: f32,
    is_light: bool,
) {
    const STARS: [(f32, f32, f32, f32); 7] = [
        (0.11, 0.22, 0.95, 0.4),
        (0.24, 0.14, 0.80, 1.9),
        (0.41, 0.24, 1.05, 3.1),
        (0.56, 0.15, 0.85, 0.9),
        (0.71, 0.25, 0.95, 2.5),
        (0.84, 0.16, 0.80, 4.2),
        (0.92, 0.29, 0.75, 5.1),
    ];
    for (su, sv, sr, sp) in STARS {
        let tw = 0.22 + 0.58 * (0.5 + 0.5 * (t * 2.1 + sp).sin());
        let sc = if is_light {
            Rgba::new(14, 165, 233, tw * 0.58)
        } else {
            Rgba::new(224, 242, 254, tw)
        };
        set_col(brush, sc);
        unsafe {
            ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: pill.x + su * pill.w,
                        y: pill.y + sv * pill.h,
                    },
                    radiusX: sr,
                    radiusY: sr,
                },
                brush,
            );
        }
    }
}

pub(super) fn draw_ripples(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    state: &IslandAppState,
    crop_left_dip: f32,
) {
    let is_light = state.skin.is_light();
    for r in &state.ripples {
        if !r.active {
            continue;
        }
        let u = (r.elapsed / r.duration.max(0.01)).clamp(0.0, 1.0);
        let inv = 1.0 - u;
        let ease = 1.0 - inv * inv * inv;
        let rad = 5.0 + (r.max_radius - 5.0) * ease;
        let fill_a = 0.18 * inv * inv;
        let ring_a = 0.55 * inv;
        let col = r.color.adaptive_bar(is_light);
        let ell = D2D1_ELLIPSE {
            point: D2D_POINT_2F {
                x: r.x - crop_left_dip,
                y: r.y,
            },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            set_col(brush, col.with_alpha(fill_a));
            ctx.FillEllipse(&ell, brush);
            set_col(brush, col.with_alpha(ring_a));
            ctx.DrawEllipse(&ell, brush, 1.35 * (0.4 + 0.6 * inv), None);
        }
    }
}
