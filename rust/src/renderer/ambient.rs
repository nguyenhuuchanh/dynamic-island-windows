use std::f32::consts::{PI, TAU};

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_POINT_2F,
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
            let amp_scale = if is_compact { 0.45 } else { 1.0 };
            let curtains = [
                (
                    0.28f32,
                    13.0 * amp_scale,
                    1.15,
                    0.58,
                    0.0,
                    Rgba::new(16, 185, 129, if is_light { 0.20 } else { 0.17 }),
                    0.34,
                ),
                (
                    0.38,
                    11.0 * amp_scale,
                    1.55,
                    -0.46,
                    2.1,
                    Rgba::new(56, 189, 248, if is_light { 0.20 } else { 0.16 }),
                    0.32,
                ),
                (
                    0.46,
                    9.5 * amp_scale,
                    1.95,
                    0.64,
                    4.0,
                    Rgba::new(129, 140, 248, if is_light { 0.18 } else { 0.14 }),
                    0.28,
                ),
            ];
            let segs = if is_compact { 10 } else { 14 };
            for (idx, (y_ratio, amp, freq, speed, phase, col, thickness_ratio)) in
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
                                    + (u * TAU * freq * 0.9 - t * speed * 0.8 + phase).cos()
                                        * (amp * 0.75);
                                sink.AddLine(D2D_POINT_2F { x, y });
                            }
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            let grad = &pipe.aurora_grads[idx];
                            grad.SetStartPoint(D2D_POINT_2F {
                                x: 0.0,
                                y: top_y - amp,
                            });
                            grad.SetEndPoint(D2D_POINT_2F {
                                x: 0.0,
                                y: top_y + band_h + amp,
                            });
                            grad.SetOpacity(col.a);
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
            if let Ok(drift) = unsafe { pipe.d2d_factory.CreatePathGeometry() } {
                if let Ok(sink) = unsafe { drift.Open() } {
                    let base_y = pill.y + pill.h * 0.85;
                    unsafe {
                        sink.BeginFigure(
                            D2D_POINT_2F {
                                x: pill.x,
                                y: pill.bottom(),
                            },
                            D2D1_FIGURE_BEGIN_FILLED,
                        );
                        for i in 0..=18 {
                            let u = i as f32 / 18.0;
                            let x = pill.x + u * pill.w;
                            let h_off = (u * TAU * 1.3 + t * 0.22).sin()
                                * if is_compact { 1.8 } else { 4.5 }
                                + (u * PI * 2.4).cos() * if is_compact { 1.0 } else { 2.4 };
                            sink.AddLine(D2D_POINT_2F {
                                x,
                                y: base_y + h_off,
                            });
                        }
                        sink.AddLine(D2D_POINT_2F {
                            x: pill.right(),
                            y: pill.bottom(),
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        let drift_grad = if is_light {
                            &pipe.snow_drift_light_grad
                        } else {
                            &pipe.snow_drift_dark_grad
                        };
                        drift_grad.SetStartPoint(D2D_POINT_2F {
                            x: 0.0,
                            y: base_y - 6.0,
                        });
                        drift_grad.SetEndPoint(D2D_POINT_2F {
                            x: 0.0,
                            y: pill.bottom(),
                        });
                        ctx.FillGeometry(&drift, drift_grad, None);
                    }
                }
            }

            let gust = (t * 0.72).sin() * 0.038;
            let count = if is_compact { 14 } else { 22 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let u = (p.u + gust * (0.4 + p.v)).rem_euclid(1.0);
                let cx = pill.x + u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let shimmer = 0.74 + 0.26 * (t * 2.5 + p.phase).sin();

                unsafe {
                    if i % 3 == 0 {
                        let r = p.size * if is_compact { 0.42 } else { 0.78 };
                        let base_rgb = if is_light {
                            (14, 165, 233)
                        } else {
                            (224, 242, 254)
                        };
                        let pt = D2D_POINT_2F { x: cx, y: cy };
                        set_col(
                            brush,
                            Rgba::new(
                                base_rgb.0,
                                base_rgb.1,
                                base_rgb.2,
                                p.opacity * 0.12 * shimmer,
                            ),
                        );
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: pt,
                                radiusX: r * 2.2,
                                radiusY: r * 2.2,
                            },
                            brush,
                        );
                        set_col(
                            brush,
                            Rgba::new(
                                base_rgb.0,
                                base_rgb.1,
                                base_rgb.2,
                                p.opacity * 0.30 * shimmer,
                            ),
                        );
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: pt,
                                radiusX: r * 1.25,
                                radiusY: r * 1.25,
                            },
                            brush,
                        );
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(2, 132, 199, p.opacity * 0.55 * shimmer)
                            } else {
                                Rgba::new(255, 255, 255, p.opacity * 0.65 * shimmer)
                            },
                        );
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: pt,
                                radiusX: r * 0.55,
                                radiusY: r * 0.55,
                            },
                            brush,
                        );
                    } else if !is_compact && i % 3 == 1 {
                        let s = p.size * 1.48;
                        let prev = get_transform(ctx);
                        ctx.SetTransform(&make_xform(cx, cy, s, s, p.rot_deg));
                        set_col(brush, Rgba::new(125, 211, 252, p.opacity * 0.28 * shimmer));
                        ctx.DrawGeometry(&pipe.geos.snowflake, brush, 0.29, Some(&pipe.round_stroke));
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(2, 132, 199, p.opacity * 0.72)
                            } else {
                                Rgba::new(248, 250, 252, p.opacity * 0.88 * shimmer)
                            },
                        );
                        ctx.DrawGeometry(
                            &pipe.geos.snowflake,
                            brush,
                            0.125,
                            Some(&pipe.round_stroke),
                        );
                        set_col(brush, Rgba::new(255, 255, 255, p.opacity * 0.96));
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: 0.0, y: 0.0 },
                                radiusX: 0.15,
                                radiusY: 0.15,
                            },
                            brush,
                        );
                        ctx.SetTransform(&prev);
                    } else {
                        let r = p.size * if is_compact { 0.34 } else { 0.44 };
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(14, 165, 233, p.opacity * 0.62)
                            } else {
                                Rgba::new(255, 255, 255, p.opacity * 0.92 * shimmer)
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
                pipe.sakura_wash_grad.SetStartPoint(D2D_POINT_2F {
                    x: wash_rect.right(),
                    y: 0.0,
                });
                pipe.sakura_wash_grad.SetEndPoint(D2D_POINT_2F {
                    x: wash_rect.x + wash_rect.w * 0.20,
                    y: 0.0,
                });
                pipe.sakura_wash_grad
                    .SetOpacity(if is_light { 0.18 } else { 0.16 });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), &pipe.sakura_wash_grad);
                pipe.sakura_wash_grad.SetOpacity(1.0);
            }
            let count = if is_compact { 10 } else { 19 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let flutter = 0.62 + 0.38 * (t * 2.2 + p.phase).cos().abs();
                let is_blossom = !is_compact && i % 5 == 0;
                let s = p.size
                    * if is_compact { 0.72 } else { 1.15 }
                    * if is_blossom { 1.25 } else { 1.0 };
                let col = match p.variant {
                    0 => Rgba::new(244, 114, 182, p.opacity * if is_light { 0.74 } else { 0.84 }),
                    1 => Rgba::new(249, 168, 212, p.opacity * 0.80),
                    _ => Rgba::new(236, 72, 153, p.opacity * if is_light { 0.70 } else { 0.78 }),
                };
                unsafe {
                    let prev = get_transform(ctx);
                    let sy = s * if is_blossom {
                        0.85 + 0.15 * flutter
                    } else {
                        flutter
                    };
                    ctx.SetTransform(&make_xform(cx, cy, s, sy, p.rot_deg));
                    if is_blossom {
                        set_col(brush, col);
                        ctx.FillGeometry(&pipe.geos.sakura_blossom, brush, None);
                        set_col(brush, Rgba::new(245, 158, 11, p.opacity * 0.92));
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: 0.0, y: 0.0 },
                                radiusX: 0.22,
                                radiusY: 0.22,
                            },
                            brush,
                        );
                    } else {
                        set_col(brush, col);
                        ctx.FillGeometry(&pipe.geos.sakura_petal, brush, None);
                        set_col(brush, Rgba::new(225, 29, 72, p.opacity * 0.42));
                        ctx.FillGeometry(&pipe.geos.sakura_inner, brush, None);
                    }
                    ctx.SetTransform(&prev);
                }
            }
        }
        AmbientTheme::AutumnLeaves => {
            unsafe {
                pipe.autumn_wash_grad.SetStartPoint(D2D_POINT_2F {
                    x: wash_rect.x,
                    y: 0.0,
                });
                pipe.autumn_wash_grad.SetEndPoint(D2D_POINT_2F {
                    x: wash_rect.x + wash_rect.w * 0.82,
                    y: 0.0,
                });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), &pipe.autumn_wash_grad);
            }
            if !is_compact {
                for (wy_r, phase, alpha) in [(0.34f32, 0.0f32, 0.14f32), (0.68, 2.2, 0.11)] {
                    if let Ok(wind) = unsafe { pipe.d2d_factory.CreatePathGeometry() } {
                        if let Ok(sink) = unsafe { wind.Open() } {
                            let wy = pill.y + pill.h * wy_r;
                            let shift = (t * 0.35 + phase).sin() * 14.0;
                            unsafe {
                                sink.BeginFigure(
                                    D2D_POINT_2F {
                                        x: pill.x - 8.0,
                                        y: wy + shift * 0.3,
                                    },
                                    D2D1_FIGURE_BEGIN_HOLLOW,
                                );
                                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                    point1: D2D_POINT_2F {
                                        x: pill.x + pill.w * 0.28,
                                        y: wy - 20.0 + shift,
                                    },
                                    point2: D2D_POINT_2F {
                                        x: pill.x + pill.w * 0.65,
                                        y: wy + 22.0 - shift,
                                    },
                                    point3: D2D_POINT_2F {
                                        x: pill.right() + 8.0,
                                        y: wy - 6.0 + shift * 0.4,
                                    },
                                });
                                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                                let _ = sink.Close();
                                set_col(
                                    brush,
                                    if is_light {
                                        Rgba::new(217, 119, 6, alpha * 1.45)
                                    } else {
                                        Rgba::new(253, 224, 71, alpha)
                                    },
                                );
                                ctx.DrawGeometry(&wind, brush, 0.85, Some(&pipe.round_stroke));
                            }
                        }
                    }
                }
            }

            let count = if is_compact { 10 } else { 18 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let sx_f = 0.72 + 0.28 * (t * 1.45 + p.phase).cos();
                let sy_f = 0.50 + 0.50 * (t * 2.05 + p.phase + 0.8).sin().abs();
                let s = p.size * if is_compact { 0.92 } else { 1.65 };

                unsafe {
                    if i >= count - 3 {
                        let r = if is_compact { 1.0 } else { 1.5 };
                        let pulse = 0.45 + 0.55 * (t * 2.3 + p.phase).sin().abs();
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(217, 119, 6, p.opacity * 0.55 * pulse)
                            } else {
                                Rgba::new(254, 240, 138, p.opacity * 0.65 * pulse)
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
                        continue;
                    }
                    let prev = get_transform(ctx);
                    ctx.SetTransform(&make_xform(cx, cy, s * sx_f, s * sy_f, p.rot_deg));
                    if i % 2 == 0 {
                        let col = match p.variant {
                            0 => Rgba::new(245, 158, 11, p.opacity * 0.86),
                            1 => Rgba::new(234, 88, 12, p.opacity * 0.82),
                            _ => Rgba::new(217, 119, 6, p.opacity * 0.84),
                        };
                        set_col(brush, col);
                        ctx.FillGeometry(&pipe.geos.maple_leaf, brush, None);
                        set_col(brush, Rgba::new(254, 243, 199, p.opacity * 0.30));
                        ctx.DrawGeometry(
                            &pipe.geos.maple_leaf,
                            brush,
                            0.055,
                            Some(&pipe.round_stroke),
                        );
                        set_col(brush, Rgba::new(120, 53, 15, p.opacity * 0.58));
                        ctx.DrawLine(
                            D2D_POINT_2F { x: 0.0, y: 1.05 },
                            D2D_POINT_2F { x: 0.0, y: -0.78 },
                            brush,
                            0.09,
                            Some(&pipe.round_stroke),
                        );
                        ctx.DrawLine(
                            D2D_POINT_2F { x: 0.0, y: 0.14 },
                            D2D_POINT_2F { x: -0.66, y: -0.08 },
                            brush,
                            0.07,
                            Some(&pipe.round_stroke),
                        );
                        ctx.DrawLine(
                            D2D_POINT_2F { x: 0.0, y: 0.14 },
                            D2D_POINT_2F { x: 0.66, y: -0.08 },
                            brush,
                            0.07,
                            Some(&pipe.round_stroke),
                        );
                    } else {
                        let col = if p.variant == 0 {
                            Rgba::new(245, 158, 11, p.opacity * if is_light { 0.82 } else { 0.0 })
                        } else {
                            Rgba::new(250, 204, 21, p.opacity * 0.84)
                        };
                        let leaf_col = if p.variant == 0 && !is_light {
                            Rgba::new(253, 224, 71, p.opacity * 0.88)
                        } else {
                            col
                        };
                        set_col(brush, leaf_col);
                        ctx.FillGeometry(&pipe.geos.ginkgo_leaf, brush, None);
                        set_col(brush, Rgba::new(255, 251, 235, p.opacity * 0.34));
                        ctx.DrawGeometry(
                            &pipe.geos.ginkgo_leaf,
                            brush,
                            0.05,
                            Some(&pipe.round_stroke),
                        );
                        set_col(brush, Rgba::new(161, 98, 7, p.opacity * 0.52));
                        ctx.DrawLine(
                            D2D_POINT_2F { x: 0.0, y: 1.00 },
                            D2D_POINT_2F { x: 0.0, y: -0.15 },
                            brush,
                            0.085,
                            Some(&pipe.round_stroke),
                        );
                        ctx.DrawLine(
                            D2D_POINT_2F { x: 0.0, y: 0.35 },
                            D2D_POINT_2F { x: -0.48, y: -0.42 },
                            brush,
                            0.06,
                            Some(&pipe.round_stroke),
                        );
                        ctx.DrawLine(
                            D2D_POINT_2F { x: 0.0, y: 0.35 },
                            D2D_POINT_2F { x: 0.48, y: -0.42 },
                            brush,
                            0.06,
                            Some(&pipe.round_stroke),
                        );
                    }
                    ctx.SetTransform(&prev);
                }
            }
        }
        AmbientTheme::Sunbeams => {
            let sun_x = pill.x + 12.0;
            let sun_y = pill.y + 8.0;
            let b_scale = if is_compact { 0.44 } else { 1.0 };
            let breathe = 0.86 + 0.14 * (t * 0.95).sin();
            let blooms: [(f32, Rgba); 5] = [
                (190.0, Rgba::new(251, 146, 60, 0.050 * breathe)),
                (122.0, Rgba::new(245, 158, 11, 0.095 * breathe)),
                (70.0, Rgba::new(251, 191, 36, 0.16 * breathe)),
                (36.0, Rgba::new(253, 224, 71, 0.24 * breathe)),
                (15.0, Rgba::new(255, 251, 235, 0.42 * breathe)),
            ];
            let sun_pt = D2D_POINT_2F { x: sun_x, y: sun_y };
            unsafe {
                for (rad, col) in blooms {
                    set_col(brush, col);
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: sun_pt,
                            radiusX: rad * b_scale,
                            radiusY: rad * b_scale,
                        },
                        brush,
                    );
                }
            }

            // Reuse cached `pipe.sunbeam_v_grad` across all 10 volumetric shafts via SetOpacity (0 brush allocs!)
            let shafts: [(f32, f32, f32, f32, f32, f32); 5] = [
                (-0.04, 0.13, 0.22, 0.22, 0.0, 0.20),
                (0.08, 0.10, 0.38, 0.19, 1.3, 0.17),
                (0.20, 0.09, 0.54, 0.18, 2.5, 0.14),
                (0.32, 0.07, 0.69, 0.16, 3.8, 0.11),
                (0.43, 0.06, 0.84, 0.14, 5.0, 0.09),
            ];
            unsafe {
                pipe.sunbeam_v_grad
                    .SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                pipe.sunbeam_v_grad.SetEndPoint(D2D_POINT_2F {
                    x: 0.0,
                    y: pill.bottom(),
                });
            }
            for (tx_r, tw_r, bx_r, bw_r, ph, a_base) in shafts {
                let sway = (t * 0.46 + ph).sin() * pill.w * 0.022;
                let a = a_base * (0.76 + 0.24 * (t * 0.82 + ph).sin());
                for (expand, mul) in [(0.045f32, 0.42f32), (-0.015, 0.85)] {
                    let x0 = pill.x + pill.w * (tx_r - expand * 0.5);
                    let x1 = x0 + pill.w * (tw_r + expand).max(0.02);
                    let b0 = pill.x + pill.w * (bx_r - expand * 0.5) + sway;
                    let b1 = b0 + pill.w * (bw_r + expand).max(0.03);
                    if let Ok(geo) = unsafe { pipe.d2d_factory.CreatePathGeometry() } {
                        if let Ok(sink) = unsafe { geo.Open() } {
                            unsafe {
                                sink.BeginFigure(
                                    D2D_POINT_2F {
                                        x: x0,
                                        y: pill.y - 2.0,
                                    },
                                    D2D1_FIGURE_BEGIN_FILLED,
                                );
                                sink.AddLine(D2D_POINT_2F {
                                    x: x1,
                                    y: pill.y - 2.0,
                                });
                                sink.AddLine(D2D_POINT_2F {
                                    x: b1,
                                    y: pill.bottom() + 2.0,
                                });
                                sink.AddLine(D2D_POINT_2F {
                                    x: b0,
                                    y: pill.bottom() + 2.0,
                                });
                                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                                let _ = sink.Close();
                                let op = (a * mul * if is_light { 1.18 } else { 1.0 }).clamp(0.0, 1.0);
                                pipe.sunbeam_v_grad.SetOpacity(op);
                                ctx.FillGeometry(&geo, &pipe.sunbeam_v_grad, None);
                            }
                        }
                    }
                }
            }
            unsafe {
                pipe.sunbeam_v_grad.SetOpacity(1.0);
            }

            if !is_compact {
                let fp = 0.72 + 0.28 * (t * 1.15).sin();
                let fx = |u: f32| pill.x + 12.0 + (pill.w - 30.0) * u;
                let fy = |u: f32| pill.y + 8.0 + (pill.h - 20.0) * u;
                unsafe {
                    let prev = get_transform(ctx);
                    ctx.SetTransform(&make_xform(fx(0.25), fy(0.27), 15.0, 15.0, t * 4.0));
                    set_col(brush, Rgba::new(245, 158, 11, 0.075 * fp));
                    ctx.FillGeometry(&pipe.geos.hex_flare, brush, None);
                    set_col(brush, Rgba::new(254, 243, 199, 0.14 * fp));
                    ctx.DrawGeometry(&pipe.geos.hex_flare, brush, 0.06, None);
                    ctx.SetTransform(&prev);

                    let p2 = D2D_POINT_2F {
                        x: fx(0.43),
                        y: fy(0.46),
                    };
                    set_col(brush, Rgba::new(56, 189, 248, 0.13 * fp));
                    ctx.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: p2,
                            radiusX: 11.2,
                            radiusY: 11.2,
                        },
                        brush,
                        1.1,
                        None,
                    );
                    set_col(brush, Rgba::new(245, 158, 11, 0.16 * fp));
                    ctx.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: p2,
                            radiusX: 9.6,
                            radiusY: 9.6,
                        },
                        brush,
                        0.9,
                        None,
                    );

                    let p3 = D2D_POINT_2F {
                        x: fx(0.61),
                        y: fy(0.64),
                    };
                    set_col(brush, Rgba::new(251, 146, 60, 0.07 * fp));
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: p3,
                            radiusX: 19.0,
                            radiusY: 19.0,
                        },
                        brush,
                    );
                    set_col(brush, Rgba::new(254, 215, 170, 0.12 * fp));
                    ctx.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: p3,
                            radiusX: 19.0,
                            radiusY: 19.0,
                        },
                        brush,
                        0.8,
                        None,
                    );

                    ctx.SetTransform(&make_xform(fx(0.78), fy(0.80), 12.0, 12.0, -t * 5.0));
                    set_col(brush, Rgba::new(251, 191, 36, 0.09 * fp));
                    ctx.FillGeometry(&pipe.geos.hex_flare, brush, None);
                    ctx.SetTransform(&prev);
                }
            }

            let count = if is_compact { 8 } else { 15 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let pulse = 0.42 + 0.58 * (t * 2.1 + p.phase).sin().abs();
                unsafe {
                    if !is_compact && i % 2 == 0 {
                        let s = p.size * 1.45 * (0.72 + 0.28 * pulse);
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(245, 158, 11, p.opacity * 0.24 * pulse)
                            } else {
                                Rgba::new(254, 240, 138, p.opacity * 0.20 * pulse)
                            },
                        );
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: cx, y: cy },
                                radiusX: s * 0.85,
                                radiusY: s * 0.85,
                            },
                            brush,
                        );
                        let prev = get_transform(ctx);
                        ctx.SetTransform(&make_xform(
                            cx,
                            cy,
                            s,
                            s,
                            t * 18.0 + p.phase * 40.0,
                        ));
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(217, 119, 6, p.opacity * 0.72 * pulse)
                            } else {
                                Rgba::new(255, 251, 235, p.opacity * 0.90 * pulse)
                            },
                        );
                        ctx.FillGeometry(&pipe.geos.starburst, brush, None);
                        ctx.SetTransform(&prev);
                    } else {
                        let r = p.size * 0.34;
                        set_col(
                            brush,
                            if is_light {
                                Rgba::new(217, 119, 6, p.opacity * 0.62 * pulse)
                            } else {
                                Rgba::new(254, 243, 199, p.opacity * 0.72 * pulse)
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
        AmbientTheme::Starfield => {
            // Deep indigo nebula wash (cached, 0 COM allocs) + parallax twinkling stars + shooting star
            let sky = if is_light {
                &pipe.starfield_sky_light_grad
            } else {
                &pipe.starfield_sky_dark_grad
            };
            unsafe {
                sky.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                sky.SetEndPoint(D2D_POINT_2F {
                    x: 0.0,
                    y: pill.bottom(),
                });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), sky);
            }
            if !is_compact {
                let n1_pt = D2D_POINT_2F {
                    x: pill.x + pill.w * 0.28,
                    y: pill.y + pill.h * 0.44,
                };
                let n2_pt = D2D_POINT_2F {
                    x: pill.x + pill.w * 0.74,
                    y: pill.y + pill.h * 0.62,
                };
                let n1_rgb = if is_light { (99, 102, 241) } else { (139, 92, 246) };
                let n2_rgb = if is_light { (14, 165, 233) } else { (56, 189, 248) };
                unsafe {
                    for &(scale, a_mul) in &[(1.05f32, 0.022f32), (0.72, 0.030), (0.42, 0.036)] {
                        let a = if is_light { a_mul * 0.75 } else { a_mul };
                        set_col(brush, Rgba::new(n1_rgb.0, n1_rgb.1, n1_rgb.2, a));
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: n1_pt,
                                radiusX: pill.w * 0.34 * scale,
                                radiusY: pill.h * 0.36 * scale,
                            },
                            brush,
                        );
                        set_col(brush, Rgba::new(n2_rgb.0, n2_rgb.1, n2_rgb.2, a * 0.92));
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: n2_pt,
                                radiusX: pill.w * 0.32 * scale,
                                radiusY: pill.h * 0.34 * scale,
                            },
                            brush,
                        );
                    }
                }
            }
            let count = if is_compact { 12 } else { 22 };
            for (i, p) in state.ambient.particles.iter().take(count).enumerate() {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let tw = 0.28 + 0.72 * (0.5 + 0.5 * (t * (1.8 + p.variant as f32 * 0.7) + p.phase).sin());
                let sc = match p.variant {
                    0 => {
                        if is_light {
                            Rgba::new(79, 70, 229, p.opacity * 0.65 * tw)
                        } else {
                            Rgba::new(224, 242, 254, p.opacity * tw)
                        }
                    }
                    1 => {
                        if is_light {
                            Rgba::new(2, 132, 199, p.opacity * 0.55 * tw)
                        } else {
                            Rgba::new(199, 210, 254, p.opacity * 0.92 * tw)
                        }
                    }
                    _ => {
                        if is_light {
                            Rgba::new(124, 58, 237, p.opacity * 0.52 * tw)
                        } else {
                            Rgba::new(254, 243, 199, p.opacity * 0.88 * tw)
                        }
                    }
                };
                unsafe {
                    if !is_compact && i % 6 == 0 {
                        let s = (2.6 + p.size * 0.55) * (0.72 + 0.28 * tw);
                        let prev = get_transform(ctx);
                        ctx.SetTransform(&make_xform(cx, cy, s, s, t * 10.0 + p.phase * 25.0));
                        set_col(brush, sc);
                        ctx.FillGeometry(&pipe.geos.starburst, brush, None);
                        ctx.SetTransform(&prev);
                    } else {
                        let r = (0.75 + p.variant as f32 * 0.42) * if is_compact { 0.85 } else { 1.0 };
                        set_col(brush, sc.mul_alpha(0.32));
                        ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: cx, y: cy },
                                radiusX: r * 2.2,
                                radiusY: r * 2.2,
                            },
                            brush,
                        );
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
            // Periodic diagonal shooting star with tapered luminous tail
            let cycle = (t * 0.26).rem_euclid(1.0);
            if cycle < 0.34 {
                let u = cycle / 0.34;
                let fade = (u * PI).sin();
                let sx = pill.x + pill.w * (0.12 + u * 0.78);
                let sy = pill.y + pill.h * (0.14 + u * 0.62);
                let tail_len = if is_compact { 22.0 } else { 52.0 };
                let tx = sx - tail_len;
                let ty = sy - tail_len * (pill.h / pill.w.max(1.0)) * 0.72;
                let head_c = if is_light {
                    Rgba::new(2, 132, 199, 0.85 * fade)
                } else {
                    Rgba::new(255, 255, 255, 0.92 * fade)
                };
                let tail_c = if is_light {
                    Rgba::new(99, 102, 241, 0.30 * fade)
                } else {
                    Rgba::new(125, 211, 252, 0.36 * fade)
                };
                unsafe {
                    set_col(brush, tail_c);
                    ctx.DrawLine(
                        D2D_POINT_2F { x: tx, y: ty },
                        D2D_POINT_2F { x: sx, y: sy },
                        brush,
                        if is_compact { 1.4 } else { 2.2 },
                        Some(&pipe.round_stroke),
                    );
                    set_col(brush, head_c);
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: sx, y: sy },
                            radiusX: if is_compact { 1.5 } else { 2.1 },
                            radiusY: if is_compact { 1.5 } else { 2.1 },
                        },
                        brush,
                    );
                }
            }
        }
        AmbientTheme::Fireflies => {
            // Twilight emerald-indigo wash (cached, 0 COM allocs) + softly blinking bokeh fireflies
            let glow = if is_light {
                &pipe.firefly_glow_light_grad
            } else {
                &pipe.firefly_glow_dark_grad
            };
            unsafe {
                glow.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                glow.SetEndPoint(D2D_POINT_2F {
                    x: 0.0,
                    y: pill.bottom(),
                });
                ctx.FillRectangle(&to_d2d_rect(wash_rect), glow);
            }
            let count = if is_compact { 10 } else { 16 };
            for p in state.ambient.particles.iter().take(count) {
                let cx = pill.x + p.u * pill.w;
                let cy = pill.y + p.v * pill.h;
                let blink = ((t * (1.1 + p.variant as f32 * 0.45) + p.phase).sin() * 0.5 + 0.5).powi(2);
                if blink < 0.06 {
                    continue;
                }
                let r = (if is_compact { 1.5 } else { 2.4 } + p.variant as f32 * 0.55) * (0.75 + 0.35 * blink);
                let pt = D2D_POINT_2F { x: cx, y: cy };
                let (outer_c, mid_c, core_c) = if is_light {
                    (
                        Rgba::new(101, 163, 13, 0.14 * blink * p.opacity),
                        Rgba::new(202, 138, 4, 0.38 * blink * p.opacity),
                        Rgba::new(180, 83, 9, 0.85 * blink * p.opacity),
                    )
                } else {
                    (
                        Rgba::new(163, 230, 53, 0.15 * blink * p.opacity),
                        Rgba::new(250, 204, 21, 0.36 * blink * p.opacity),
                        Rgba::new(254, 249, 195, 0.96 * blink * p.opacity),
                    )
                };
                unsafe {
                    set_col(brush, outer_c);
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt,
                            radiusX: r * 3.8,
                            radiusY: r * 3.8,
                        },
                        brush,
                    );
                    set_col(brush, mid_c);
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt,
                            radiusX: r * 1.9,
                            radiusY: r * 1.9,
                        },
                        brush,
                    );
                    set_col(brush, core_c);
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: pt,
                            radiusX: r * 0.65,
                            radiusY: r * 0.65,
                        },
                        brush,
                    );
                }
            }
        }
        AmbientTheme::None => {}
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
