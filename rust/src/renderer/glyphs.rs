use std::f32::consts::{PI, TAU};

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1PathGeometry, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ELLIPSE,
};

use crate::state::{BatteryState, RectF, Rgba, SkinPalette, WirelessKind};

use super::{fill_round, get_transform, make_xform, set_col, stroke_round, CachedGeometries};

pub(super) fn draw_orb(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    cx: f32,
    cy: f32,
    r: f32,
    accent: Rgba,
    is_light: bool,
    alpha: f32,
) {
    let col = accent.adaptive_bar(is_light);
    let ell = D2D1_ELLIPSE {
        point: D2D_POINT_2F { x: cx, y: cy },
        radiusX: r,
        radiusY: r,
    };
    unsafe {
        set_col(brush, col.with_alpha(0.24 * alpha));
        ctx.FillEllipse(&ell, brush);
        set_col(brush, col.with_alpha(0.75 * alpha));
        ctx.DrawEllipse(&ell, brush, 1.0, None);
        set_col(brush, col.with_alpha(alpha));
        ctx.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: 3.6,
                radiusY: 3.6,
            },
            brush,
        );
    }
}

pub(super) fn draw_battery_icon(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    r: RectF,
    bat: BatteryState,
    is_light: bool,
    alpha: f32,
) {
    let body = RectF::new(r.x, r.y, r.w - 2.5, r.h);
    let outline = if is_light {
        Rgba::new(15, 23, 42, 0.48 * alpha)
    } else {
        Rgba::new(255, 255, 255, 0.45 * alpha)
    };
    stroke_round(ctx, brush, body, 3.0, outline, 1.0);
    fill_round(
        ctx,
        brush,
        RectF::new(body.right() + 0.8, r.y + r.h * 0.30, 1.8, r.h * 0.40),
        0.9,
        outline,
    );
    let fill_col = if bat.is_charging {
        if is_light {
            Rgba::new(5, 150, 105, alpha)
        } else {
            Rgba::new(52, 211, 153, alpha)
        }
    } else if bat.has_battery && bat.percent <= 20 {
        if is_light {
            Rgba::new(225, 29, 72, alpha)
        } else {
            Rgba::new(251, 113, 133, alpha)
        }
    } else if bat.has_battery && bat.percent <= 40 {
        if is_light {
            Rgba::new(217, 119, 6, alpha)
        } else {
            Rgba::new(251, 191, 36, alpha)
        }
    } else if is_light {
        Rgba::new(5, 150, 105, alpha)
    } else {
        Rgba::new(52, 211, 153, alpha)
    };
    let ratio = if bat.has_battery {
        (bat.percent as f32 / 100.0).clamp(0.08, 1.0)
    } else {
        1.0
    };
    let inner_w = (body.w - 3.6) * ratio;
    fill_round(
        ctx,
        brush,
        RectF::new(body.x + 1.8, body.y + 1.8, inner_w, body.h - 3.6),
        1.6,
        fill_col,
    );
}

pub(super) fn battery_text_color(bat: BatteryState, pal: SkinPalette, alpha: f32) -> Rgba {
    if !bat.has_battery {
        return if pal.is_light {
            Rgba::new(3, 105, 161, alpha)
        } else {
            Rgba::new(56, 189, 248, alpha)
        };
    }
    if bat.is_charging {
        return if pal.is_light {
            Rgba::new(4, 120, 87, alpha)
        } else {
            Rgba::new(110, 231, 183, alpha)
        };
    }
    if bat.percent <= 20 {
        return if pal.is_light {
            Rgba::new(190, 18, 60, alpha)
        } else {
            Rgba::new(253, 164, 175, alpha)
        };
    }
    pal.primary_text.mul_alpha(alpha)
}

pub(super) fn wireless_battery_color(percent: u8, is_light: bool, alpha: f32) -> Rgba {
    if percent <= 20 {
        if is_light {
            Rgba::new(190, 18, 60, alpha)
        } else {
            Rgba::new(253, 164, 175, alpha)
        }
    } else if percent <= 40 {
        if is_light {
            Rgba::new(180, 83, 9, alpha)
        } else {
            Rgba::new(252, 211, 77, alpha)
        }
    } else if is_light {
        Rgba::new(4, 120, 87, alpha)
    } else {
        Rgba::new(110, 231, 183, alpha)
    }
}

pub(super) fn draw_wireless_icon(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    kind: WirelessKind,
    cx: f32,
    cy: f32,
    col: Rgba,
) {
    set_col(brush, col);
    unsafe {
        match kind {
            WirelessKind::Mouse => {
                stroke_round(
                    ctx,
                    brush,
                    RectF::new(cx - 4.0, cy - 5.0, 8.0, 10.0),
                    4.0,
                    col,
                    1.25,
                );
                ctx.DrawLine(
                    D2D_POINT_2F { x: cx, y: cy - 3.3 },
                    D2D_POINT_2F { x: cx, y: cy - 0.8 },
                    brush,
                    1.25,
                    Some(stroke),
                );
            }
            WirelessKind::Keyboard => {
                stroke_round(
                    ctx,
                    brush,
                    RectF::new(cx - 6.0, cy - 4.0, 12.0, 8.0),
                    2.0,
                    col,
                    1.2,
                );
                for &dx in &[-3.6f32, -1.2, 1.2, 3.6] {
                    ctx.FillRectangle(
                        &D2D_RECT_F {
                            left: cx + dx - 0.65,
                            top: cy - 1.9,
                            right: cx + dx + 0.65,
                            bottom: cy - 0.6,
                        },
                        brush,
                    );
                }
                ctx.FillRectangle(
                    &D2D_RECT_F {
                        left: cx - 3.2,
                        top: cy + 0.8,
                        right: cx + 3.2,
                        bottom: cy + 2.0,
                    },
                    brush,
                );
            }
            WirelessKind::Audio => {
                ctx.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy + 0.4 },
                        radiusX: 4.5,
                        radiusY: 4.5,
                    },
                    brush,
                    1.2,
                    None,
                );
                fill_round(ctx, brush, RectF::new(cx - 5.6, cy - 0.6, 2.4, 4.8), 1.0, col);
                fill_round(ctx, brush, RectF::new(cx + 3.2, cy - 0.6, 2.4, 4.8), 1.0, col);
            }
            WirelessKind::Gamepad | WirelessKind::Other => {
                ctx.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy },
                        radiusX: 4.2,
                        radiusY: 4.2,
                    },
                    brush,
                    1.15,
                    None,
                );
                ctx.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy },
                        radiusX: 1.7,
                        radiusY: 1.7,
                    },
                    brush,
                );
            }
        }
    }
}

pub(super) fn draw_folder_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    col: Rgba,
) {
    let body = RectF::new(cx - 4.2, cy - 2.6, 8.4, 6.2);
    stroke_round(ctx, brush, body, 1.4, col, 1.05);
    set_col(brush, col);
    unsafe {
        ctx.DrawLine(
            D2D_POINT_2F {
                x: body.x + 0.8,
                y: body.y - 1.1,
            },
            D2D_POINT_2F {
                x: body.x + 3.6,
                y: body.y - 1.1,
            },
            brush,
            1.15,
            Some(stroke),
        );
    }
}

pub(super) fn draw_speaker_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    x: f32,
    y: f32,
    s: f32,
    muted: bool,
) {
    unsafe {
        let bx = x + s * 0.12;
        ctx.FillRectangle(
            &D2D_RECT_F {
                left: bx,
                top: y + s * 0.34,
                right: bx + s * 0.25,
                bottom: y + s * 0.66,
            },
            brush,
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: bx + s * 0.22,
                y: y + s * 0.34,
            },
            D2D_POINT_2F {
                x: x + s * 0.56,
                y: y + s * 0.14,
            },
            brush,
            1.5,
            Some(stroke),
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + s * 0.56,
                y: y + s * 0.14,
            },
            D2D_POINT_2F {
                x: x + s * 0.56,
                y: y + s * 0.86,
            },
            brush,
            1.5,
            Some(stroke),
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + s * 0.56,
                y: y + s * 0.86,
            },
            D2D_POINT_2F {
                x: bx + s * 0.22,
                y: y + s * 0.66,
            },
            brush,
            1.5,
            Some(stroke),
        );
        if muted {
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: x + s * 0.72,
                    y: y + s * 0.34,
                },
                D2D_POINT_2F {
                    x: x + s * 0.96,
                    y: y + s * 0.66,
                },
                brush,
                1.4,
                Some(stroke),
            );
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: x + s * 0.96,
                    y: y + s * 0.34,
                },
                D2D_POINT_2F {
                    x: x + s * 0.72,
                    y: y + s * 0.66,
                },
                brush,
                1.4,
                Some(stroke),
            );
        } else {
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: x + s * 0.76,
                    y: y + s * 0.36,
                },
                D2D_POINT_2F {
                    x: x + s * 0.82,
                    y: y + s * 0.50,
                },
                brush,
                1.4,
                Some(stroke),
            );
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: x + s * 0.82,
                    y: y + s * 0.50,
                },
                D2D_POINT_2F {
                    x: x + s * 0.76,
                    y: y + s * 0.64,
                },
                brush,
                1.4,
                Some(stroke),
            );
        }
    }
}

pub(super) fn draw_bolt_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    unsafe {
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + w * 0.62,
                y,
            },
            D2D_POINT_2F {
                x: x + w * 0.16,
                y: y + h * 0.54,
            },
            brush,
            1.8,
            None,
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + w * 0.16,
                y: y + h * 0.54,
            },
            D2D_POINT_2F {
                x: x + w * 0.56,
                y: y + h * 0.54,
            },
            brush,
            1.8,
            None,
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + w * 0.56,
                y: y + h * 0.54,
            },
            D2D_POINT_2F {
                x: x + w * 0.36,
                y: y + h,
            },
            brush,
            1.8,
            None,
        );
    }
}

pub(super) fn draw_spark_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    cx: f32,
    cy: f32,
    r: f32,
) {
    unsafe {
        ctx.DrawLine(
            D2D_POINT_2F { x: cx, y: cy - r },
            D2D_POINT_2F { x: cx, y: cy + r },
            brush,
            1.7,
            None,
        );
        ctx.DrawLine(
            D2D_POINT_2F { x: cx - r, y: cy },
            D2D_POINT_2F { x: cx + r, y: cy },
            brush,
            1.7,
            None,
        );
    }
}

pub(super) fn draw_sun_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    col: Rgba,
) {
    set_col(brush, col);
    unsafe {
        ctx.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r * 0.44,
                radiusY: r * 0.44,
            },
            brush,
        );
        for i in 0..8 {
            let ang = (i as f32) * (TAU / 8.0);
            let (s, c) = ang.sin_cos();
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: cx + c * r * 0.68,
                    y: cy + s * r * 0.68,
                },
                D2D_POINT_2F {
                    x: cx + c * r,
                    y: cy + s * r,
                },
                brush,
                1.35,
                Some(stroke),
            );
        }
    }
}

pub(super) fn draw_capslock_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    col: Rgba,
    active: bool,
) {
    set_col(brush, col);
    unsafe {
        let apex = D2D_POINT_2F { x: cx, y: cy - r * 0.92 };
        let l_wing = D2D_POINT_2F { x: cx - r * 0.85, y: cy + r * 0.02 };
        let r_wing = D2D_POINT_2F { x: cx + r * 0.85, y: cy + r * 0.02 };
        let l_in = D2D_POINT_2F { x: cx - r * 0.36, y: cy + r * 0.02 };
        let r_in = D2D_POINT_2F { x: cx + r * 0.36, y: cy + r * 0.02 };
        let l_bot = D2D_POINT_2F { x: cx - r * 0.36, y: cy + r * 0.48 };
        let r_bot = D2D_POINT_2F { x: cx + r * 0.36, y: cy + r * 0.48 };
        ctx.DrawLine(apex, l_wing, brush, 1.35, Some(stroke));
        ctx.DrawLine(apex, r_wing, brush, 1.35, Some(stroke));
        ctx.DrawLine(l_wing, l_in, brush, 1.35, Some(stroke));
        ctx.DrawLine(r_wing, r_in, brush, 1.35, Some(stroke));
        ctx.DrawLine(l_in, l_bot, brush, 1.35, Some(stroke));
        ctx.DrawLine(r_in, r_bot, brush, 1.35, Some(stroke));
        ctx.DrawLine(l_bot, r_bot, brush, 1.35, Some(stroke));
        let bar_y = cy + r * 0.84;
        ctx.DrawLine(
            D2D_POINT_2F { x: cx - r * 0.46, y: bar_y },
            D2D_POINT_2F { x: cx + r * 0.46, y: bar_y },
            brush,
            if active { 2.0 } else { 1.25 },
            Some(stroke),
        );
    }
}

pub(super) fn draw_power_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    col: Rgba,
) {
    set_col(brush, col);
    unsafe {
        ctx.DrawEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy + 0.6 },
                radiusX: r * 0.88,
                radiusY: r * 0.88,
            },
            brush,
            1.45,
            Some(stroke),
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: cx,
                y: cy - r * 1.15,
            },
            D2D_POINT_2F {
                x: cx,
                y: cy - r * 0.05,
            },
            brush,
            1.65,
            Some(stroke),
        );
    }
}

pub(super) fn draw_diamond_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    col: Rgba,
) {
    set_col(brush, col);
    unsafe {
        let top = D2D_POINT_2F { x: cx, y: cy - r };
        let rt = D2D_POINT_2F { x: cx + r, y: cy };
        let bt = D2D_POINT_2F { x: cx, y: cy + r };
        let lt = D2D_POINT_2F { x: cx - r, y: cy };
        ctx.DrawLine(top, rt, brush, 1.35, Some(stroke));
        ctx.DrawLine(rt, bt, brush, 1.35, Some(stroke));
        ctx.DrawLine(bt, lt, brush, 1.35, Some(stroke));
        ctx.DrawLine(lt, top, brush, 1.35, Some(stroke));
    }
}

pub(super) fn draw_note_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    x: f32,
    y: f32,
) {
    unsafe {
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + 4.0,
                y: y + 14.0,
            },
            D2D_POINT_2F {
                x: x + 4.0,
                y: y + 3.0,
            },
            brush,
            1.8,
            Some(stroke),
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + 4.0,
                y: y + 3.0,
            },
            D2D_POINT_2F {
                x: x + 14.0,
                y: y + 1.0,
            },
            brush,
            1.8,
            Some(stroke),
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: x + 14.0,
                y: y + 1.0,
            },
            D2D_POINT_2F {
                x: x + 14.0,
                y: y + 12.0,
            },
            brush,
            1.8,
            Some(stroke),
        );
        ctx.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: x + 2.2,
                    y: y + 14.5,
                },
                radiusX: 2.8,
                radiusY: 2.2,
            },
            brush,
        );
        ctx.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: x + 12.2,
                    y: y + 12.5,
                },
                radiusX: 2.8,
                radiusY: 2.2,
            },
            brush,
        );
    }
}

pub(super) fn draw_cached_prev_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    geos: &CachedGeometries,
    cx: f32,
    cy: f32,
) {
    unsafe {
        let prev = get_transform(ctx);
        ctx.SetTransform(&make_xform(cx, cy, 1.0, 1.0, 0.0));
        ctx.FillRectangle(
            &D2D_RECT_F {
                left: -5.5,
                top: -5.0,
                right: -3.5,
                bottom: 5.0,
            },
            brush,
        );
        ctx.FillGeometry(&geos.tri_prev, brush, None);
        ctx.SetTransform(&prev);
    }
}

pub(super) fn draw_cached_next_glyph(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    geos: &CachedGeometries,
    cx: f32,
    cy: f32,
) {
    unsafe {
        let prev = get_transform(ctx);
        ctx.SetTransform(&make_xform(cx, cy, 1.0, 1.0, 0.0));
        ctx.FillRectangle(
            &D2D_RECT_F {
                left: 3.5,
                top: -5.0,
                right: 5.5,
                bottom: 5.0,
            },
            brush,
        );
        ctx.FillGeometry(&geos.tri_next, brush, None);
        ctx.SetTransform(&prev);
    }
}

pub(super) fn build_cached_geometries(factory: &ID2D1Factory1) -> Result<CachedGeometries> {
    let pt = |x: f32, y: f32| D2D_POINT_2F { x, y };
    let bz = |x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32| D2D1_BEZIER_SEGMENT {
        point1: pt(x1, y1),
        point2: pt(x2, y2),
        point3: pt(x3, y3),
    };

    // Cloud A: tall central cumulus silhouette + soft flat base
    let cloud_a = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(-1.12, 0.22), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(-1.22, -0.04, -0.92, -0.26, -0.66, -0.20));
        s.AddBezier(&bz(-0.62, -0.58, -0.14, -0.82, 0.24, -0.54));
        s.AddBezier(&bz(0.46, -0.64, 0.80, -0.44, 0.78, -0.16));
        s.AddBezier(&bz(1.10, -0.18, 1.24, 0.06, 1.08, 0.22));
        s.AddLine(pt(-1.12, 0.22));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };
    let cloud_crest_a = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(-0.98, -0.02), D2D1_FIGURE_BEGIN_HOLLOW);
        s.AddBezier(&bz(-0.88, -0.20, -0.74, -0.22, -0.62, -0.18));
        s.AddBezier(&bz(-0.56, -0.54, -0.14, -0.78, 0.22, -0.52));
        s.AddBezier(&bz(0.46, -0.60, 0.74, -0.42, 0.76, -0.16));
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        s.Close()?;
        g
    };

    // Cloud B: sweeping low-profile layered cirrus-cumulus
    let cloud_b = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(-1.20, 0.20), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(-1.28, -0.02, -1.00, -0.28, -0.68, -0.24));
        s.AddBezier(&bz(-0.52, -0.54, -0.10, -0.60, 0.14, -0.34));
        s.AddBezier(&bz(0.38, -0.62, 0.88, -0.52, 0.90, -0.16));
        s.AddBezier(&bz(1.18, -0.14, 1.30, 0.08, 1.14, 0.20));
        s.AddLine(pt(-1.20, 0.20));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };
    let cloud_crest_b = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(-1.02, -0.06), D2D1_FIGURE_BEGIN_HOLLOW);
        s.AddBezier(&bz(-0.88, -0.24, -0.76, -0.26, -0.64, -0.22));
        s.AddBezier(&bz(-0.48, -0.50, -0.10, -0.56, 0.14, -0.32));
        s.AddBezier(&bz(0.38, -0.58, 0.84, -0.48, 0.88, -0.14));
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        s.Close()?;
        g
    };

    // Static crescent moon centered at (0, 0), positioned via SetTransform
    let crescent_moon = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(-2.0, -9.0), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(8.5, -9.5, 10.5, 6.0, -0.5, 8.5));
        s.AddBezier(&bz(4.5, 4.0, 4.0, -5.2, -2.0, -9.0));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    // Crystalline 6-point snowflake with double barbs + hexagonal inner ring
    let snowflake = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        for arm in 0..6 {
            let rad = arm as f32 * PI / 3.0;
            let (sin, cos) = rad.sin_cos();
            s.BeginFigure(pt(0.0, 0.0), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddLine(pt(cos, sin));
            s.EndFigure(D2D1_FIGURE_END_OPEN);

            for &(frac, blen) in &[(0.48f32, 0.24f32), (0.74, 0.22)] {
                let bx = cos * frac;
                let by = sin * frac;
                let b1 = pt(
                    bx + (rad + PI / 3.0).cos() * blen,
                    by + (rad + PI / 3.0).sin() * blen,
                );
                let b2 = pt(
                    bx + (rad - PI / 3.0).cos() * blen,
                    by + (rad - PI / 3.0).sin() * blen,
                );
                s.BeginFigure(b1, D2D1_FIGURE_BEGIN_HOLLOW);
                s.AddLine(pt(bx, by));
                s.AddLine(b2);
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
        }
        let hr = 0.30;
        s.BeginFigure(pt(hr, 0.0), D2D1_FIGURE_BEGIN_HOLLOW);
        for arm in 1..6 {
            let rad = arm as f32 * PI / 3.0;
            s.AddLine(pt(rad.cos() * hr, rad.sin() * hr));
        }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    let sakura_petal = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(0.0, 0.95), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(-0.78, 0.35, -0.85, -0.58, -0.26, -0.82));
        s.AddLine(pt(0.0, -0.50));
        s.AddLine(pt(0.26, -0.82));
        s.AddBezier(&bz(0.85, -0.58, 0.78, 0.35, 0.0, 0.95));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    let sakura_inner = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(0.0, 0.88), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(-0.34, 0.45, -0.30, 0.05, 0.0, -0.05));
        s.AddBezier(&bz(0.30, 0.05, 0.34, 0.45, 0.0, 0.88));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    let sakura_blossom = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        for k in 0..5 {
            let rad = k as f32 * TAU / 5.0 - PI * 0.5;
            let (dy, dx) = rad.sin_cos();
            let px = -dy;
            let py = dx;
            s.BeginFigure(pt(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(pt(dx * 0.52 + px * 0.32, dy * 0.52 + py * 0.32));
            s.AddLine(pt(dx * 0.98 + px * 0.14, dy * 0.98 + py * 0.14));
            s.AddLine(pt(dx * 0.78, dy * 0.78));
            s.AddLine(pt(dx * 0.98 - px * 0.14, dy * 0.98 - py * 0.14));
            s.AddLine(pt(dx * 0.52 - px * 0.32, dy * 0.52 - py * 0.32));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        s.Close()?;
        g
    };

    // Smooth cubic Bezier 5-lobe Japanese Momiji maple leaf
    let maple_leaf = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(0.0, 0.72), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(-0.18, 0.52, -0.52, 0.62, -0.68, 0.50));
        s.AddBezier(&bz(-0.56, 0.34, -0.52, 0.24, -0.44, 0.20));
        s.AddBezier(&bz(-0.74, 0.16, -0.96, 0.04, -1.00, -0.10));
        s.AddBezier(&bz(-0.72, -0.14, -0.54, -0.22, -0.34, -0.20));
        s.AddBezier(&bz(-0.34, -0.52, -0.18, -0.82, 0.0, -1.04));
        s.AddBezier(&bz(0.18, -0.82, 0.34, -0.52, 0.34, -0.20));
        s.AddBezier(&bz(0.54, -0.22, 0.72, -0.14, 1.00, -0.10));
        s.AddBezier(&bz(0.96, 0.04, 0.74, 0.16, 0.44, 0.20));
        s.AddBezier(&bz(0.52, 0.24, 0.56, 0.34, 0.68, 0.50));
        s.AddBezier(&bz(0.52, 0.62, 0.18, 0.52, 0.0, 0.72));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    // Sculpted fan-shaped golden Ginkgo leaf with central notch
    let ginkgo_leaf = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(0.0, 0.74), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(-0.34, 0.46, -0.88, 0.08, -0.92, -0.36));
        s.AddBezier(&bz(-0.68, -0.78, -0.28, -0.90, -0.06, -0.58));
        s.AddLine(pt(0.0, -0.34));
        s.AddLine(pt(0.06, -0.58));
        s.AddBezier(&bz(0.28, -0.90, 0.68, -0.78, 0.92, -0.36));
        s.AddBezier(&bz(0.88, 0.08, 0.34, 0.46, 0.0, 0.74));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    // Smooth concave cubic Bezier 4-point optical diamond sparkle
    let starburst = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(0.0, -1.0), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bz(0.08, -0.24, 0.24, -0.08, 1.0, 0.0));
        s.AddBezier(&bz(0.24, 0.08, 0.08, 0.24, 0.0, 1.0));
        s.AddBezier(&bz(-0.08, 0.24, -0.24, 0.08, -1.0, 0.0));
        s.AddBezier(&bz(-0.24, -0.08, -0.08, -0.24, 0.0, -1.0));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    let hex_flare = unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(1.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        for k in 1..6 {
            let rad = k as f32 * PI / 3.0;
            s.AddLine(pt(rad.cos(), rad.sin()));
        }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g
    };

    let make_tri = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)| -> Result<ID2D1PathGeometry> {
        unsafe {
            let g = factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(pt(p0.0, p0.1), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(pt(p1.0, p1.1));
            s.AddLine(pt(p2.0, p2.1));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            Ok(g.into())
        }
    };

    Ok(CachedGeometries {
        cloud_a: cloud_a.into(),
        cloud_b: cloud_b.into(),
        cloud_crest_a: cloud_crest_a.into(),
        cloud_crest_b: cloud_crest_b.into(),
        crescent_moon: crescent_moon.into(),
        snowflake: snowflake.into(),
        sakura_petal: sakura_petal.into(),
        sakura_inner: sakura_inner.into(),
        sakura_blossom: sakura_blossom.into(),
        maple_leaf: maple_leaf.into(),
        ginkgo_leaf: ginkgo_leaf.into(),
        starburst: starburst.into(),
        hex_flare: hex_flare.into(),
        tri_play: make_tri((-4.0, -6.5), (7.0, 0.0), (-4.0, 6.5))?,
        tri_prev: make_tri((5.0, -5.0), (-2.6, 0.0), (5.0, 5.0))?,
        tri_next: make_tri((-5.0, -5.0), (2.6, 0.0), (-5.0, 5.0))?,
    })
}
