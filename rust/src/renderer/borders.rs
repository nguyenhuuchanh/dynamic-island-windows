use std::f32::consts::{PI, TAU};

use windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::{ID2D1PathGeometry, D2D1_ELLIPSE};

use crate::state::{BorderStyle, IslandAppState, RectF, Rgba};

use super::{clamp_notch_radii, get_transform, make_xform, set_col, GpuPipeline};

pub(super) const CONTOUR_SAMPLES: usize = 65;

/// Soft fade near `u = 0.0` and `u = 1.0` so glowing ribbons melt seamlessly into `y = 0`.
fn ear_tip_fade(u: f32) -> f32 {
    (u / 0.06).min((1.0 - u) / 0.06).clamp(0.0, 1.0)
}

fn lerp_rgb(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let k = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * k,
        g: a.g + (b.g - a.g) * k,
        b: a.b + (b.b - a.b) * k,
        a: a.a + (b.a - a.a) * k,
    }
}

fn mix_core(col: Rgba, white_mix: f32, alpha: f32, is_light: bool) -> Rgba {
    if is_light {
        col.adaptive_bar(true).with_alpha(alpha)
    } else {
        Rgba {
            r: (col.r + (1.0 - col.r) * white_mix).min(1.0),
            g: (col.g + (1.0 - col.g) * white_mix).min(1.0),
            b: (col.b + (1.0 - col.b) * white_mix).min(1.0),
            a: alpha,
        }
    }
}

/// Recomputes 65 pre-sampled points + normals along the inset U-contour ONLY when `clip_key` changes,
/// eliminating all per-frame `sin_cos` contour math and all `CreatePathGeometry()` COM allocations!
pub(super) fn ensure_border_samples(
    pipe: &mut GpuPipeline,
    pill: RectF,
    bottom_r: f32,
    ear_r: f32,
    clip_key: [f32; 6],
) {
    if pipe.border_samples_key == clip_key {
        return;
    }
    let inset = 0.75;
    let notch_rect = RectF::new(
        pill.x + inset,
        pill.y,
        (pill.w - inset * 2.0).max(8.0),
        (pill.h - inset).max(8.0),
    );
    let (br, er) = clamp_notch_radii(
        notch_rect,
        (bottom_r - inset).max(0.0),
        (ear_r + inset * 0.5).max(0.0),
    );
    for i in 0..CONTOUR_SAMPLES {
        let u = i as f32 / (CONTOUR_SAMPLES - 1) as f32;
        pipe.border_samples[i] = sample_notch_contour_with_normal(notch_rect, br, er, u);
    }
    pipe.border_samples_key = clip_key;
}

#[inline]
fn sample_cached(
    samples: &[((f32, f32), (f32, f32)); CONTOUR_SAMPLES],
    u_raw: f32,
) -> ((f32, f32), (f32, f32)) {
    let f = u_raw.clamp(0.0, 1.0) * (CONTOUR_SAMPLES - 1) as f32;
    let idx = (f as usize).min(CONTOUR_SAMPLES - 2);
    let t = f - idx as f32;
    let (p0, n0) = samples[idx];
    let (p1, n1) = samples[idx + 1];
    (
        (p0.0 + (p1.0 - p0.0) * t, p0.1 + (p1.1 - p0.1) * t),
        (n0.0 + (n1.0 - n0.0) * t, n0.1 + (n1.1 - n0.1) * t),
    )
}

/// Draws a smooth polyline span along the pre-sampled U-contour with zero heap or COM allocations.
/// Uses `flat_stroke` (flat butt caps) so adjacent colored spans meet cleanly without double-alpha bright beads.
fn stroke_contour_span(
    pipe: &GpuPipeline,
    u0: f32,
    u1: f32,
    segs: usize,
    col: Rgba,
    width: f32,
) {
    let segs = segs.max(1);
    set_col(&pipe.brush, col);
    let (mut prev, _) = sample_cached(&pipe.border_samples, u0);
    unsafe {
        for i in 1..=segs {
            let u = u0 + (u1 - u0) * (i as f32 / segs as f32);
            let (cur, _) = sample_cached(&pipe.border_samples, u);
            pipe.ctx.DrawLine(
                D2D_POINT_2F {
                    x: prev.0,
                    y: prev.1,
                },
                D2D_POINT_2F { x: cur.0, y: cur.1 },
                &pipe.brush,
                width,
                Some(&pipe.flat_stroke),
            );
            prev = cur;
        }
    }
}

pub(super) fn draw_animated_border(
    pipe: &GpuPipeline,
    state: &IslandAppState,
    pill: RectF,
    accent: Rgba,
    contour_geo: Option<&ID2D1PathGeometry>,
    crop_left_dip: f32,
) {
    let is_compact = pill.h < 50.0;
    let is_light = state.skin.is_light();
    let samples = &pipe.border_samples;
    let music_playing = state.media.has_media && state.media.is_playing;
    let bar_accent = accent.adaptive_bar(is_light);

    match state.border_style {
        BorderStyle::Static => {}
        BorderStyle::AppleGlow => {
            // Upgraded 3-layer Apple Intelligence harmonic mesh glow (inspired by IntelligenceGlow + MusicGlow):
            // (1) soft wide ambient aura -> (2) saturated mid bloom -> (3) crisp specular filament core.
            // Dense 1-segment chunks eliminate visible flat color bands along the bottom edge while keeping COM allocs at 0.
            let chunks: usize = if is_compact { 30 } else { 42 };
            let subs: usize = 1;
            let drift = 0.085 * (state.border_breath_phase * 0.7).sin()
                + 0.032 * (state.border_breath_phase * 0.33).sin();
            let energy = if music_playing {
                1.0 + 0.22 * (state.eq_phase * 1.15).sin().abs()
            } else {
                1.0
            };
            let aura_a = if is_light { 0.14 } else { 0.12 };
            let mid_a = if is_light { 0.44 } else { 0.38 };
            let core_a = if is_light { 0.94 } else { 0.92 };

            for c in 0..chunks {
                let u0 = c as f32 / chunks as f32;
                let u1 = (c + 1) as f32 / chunks as f32;
                let umid = (u0 + u1) * 0.5;
                let fade = ear_tip_fade(umid);
                if fade <= 0.01 {
                    continue;
                }
                let col = apple_glow_color(umid - state.border_phase + drift);
                let wave = 0.55
                    + 0.28 * (umid * TAU - state.border_breath_phase).sin()
                    + 0.17 * (umid * PI * 3.0 + state.border_breath_phase * 1.4).cos();
                let shimmer = wave.clamp(0.32, 1.05) * fade * energy;
                let tone = if is_light { col.adaptive_bar(true) } else { col };

                stroke_contour_span(
                    pipe,
                    u0,
                    u1,
                    subs,
                    tone.with_alpha((aura_a * shimmer).min(0.28)),
                    5.8 * energy,
                );
                stroke_contour_span(
                    pipe,
                    u0,
                    u1,
                    subs,
                    tone.with_alpha((mid_a * shimmer).min(0.68)),
                    3.0,
                );
                stroke_contour_span(
                    pipe,
                    u0,
                    u1,
                    subs,
                    mix_core(col, 0.38, (core_a * shimmer).min(0.98), is_light),
                    1.35,
                );
            }
        }
        BorderStyle::LiquidChrome => {
            // Brushed titanium-cyan liquid glass rim with 2 counter-gliding mercury highlights
            // + subtle cursor-following specular glint along the U-contour.
            let base_col = if is_light {
                Rgba::new(51, 65, 85, 0.30)
            } else {
                Rgba::new(203, 213, 225, 0.26)
            };
            if let Some(geo) = contour_geo {
                unsafe {
                    set_col(&pipe.brush, base_col);
                    pipe.ctx
                        .DrawGeometry(geo, &pipe.brush, 2.2, Some(&pipe.round_stroke));
                    set_col(
                        &pipe.brush,
                        if is_light {
                            Rgba::new(14, 116, 144, 0.42)
                        } else {
                            Rgba::new(224, 242, 254, 0.48)
                        },
                    );
                    pipe.ctx
                        .DrawGeometry(geo, &pipe.brush, 0.95, Some(&pipe.round_stroke));
                }
            }

            let h1 = state.border_phase.rem_euclid(1.0);
            let h2 = (1.0 - state.border_phase * 0.78).rem_euclid(1.0);
            let span = 0.16f32;
            let tiers = 5usize;
            for &(center, tint) in &[
                (
                    h1,
                    if is_light {
                        Rgba::new(2, 132, 199, 1.0)
                    } else {
                        Rgba::new(186, 230, 253, 1.0)
                    },
                ),
                (
                    h2,
                    if is_light {
                        Rgba::new(99, 102, 241, 1.0)
                    } else {
                        Rgba::new(224, 231, 255, 1.0)
                    },
                ),
            ] {
                for t in 0..tiers {
                    let f0 = t as f32 / tiers as f32;
                    let f1 = (t + 1) as f32 / tiers as f32;
                    let s0 = (center - span * 0.5 + span * f0).max(0.0);
                    let s1 = (center - span * 0.5 + span * f1).min(1.0);
                    if s1 <= s0 + 0.002 {
                        continue;
                    }
                    let fm = (f0 + f1) * 0.5;
                    let bell = (fm * PI).sin().powi(2) * ear_tip_fade((s0 + s1) * 0.5);
                    stroke_contour_span(pipe, s0, s1, 2, tint.with_alpha(0.24 * bell), 4.0);
                    stroke_contour_span(
                        pipe,
                        s0,
                        s1,
                        2,
                        mix_core(tint, 0.72, 0.94 * bell, is_light),
                        1.65,
                    );
                }
            }

            // Local cursor-reactive chrome glint when hovering over the island
            if let Some((hx, _)) = state.hover_point {
                let u_ptr = ((hx - crop_left_dip - pill.x) / pill.w.max(1.0)).clamp(0.0, 1.0);
                // Bottom edge spans roughly u in [0.22..0.78]
                let cu = 0.22 + u_ptr * 0.56;
                let g0 = (cu - 0.075).max(0.05);
                let g1 = (cu + 0.075).min(0.95);
                stroke_contour_span(
                    pipe,
                    g0,
                    g1,
                    8,
                    mix_core(Rgba::new(125, 211, 252, 1.0), 0.85, 0.55, is_light),
                    2.1,
                );
            }
        }
        BorderStyle::EmberPulse => {
            // Molten amber -> coral crimson -> white-hot core surging symmetrically
            // from bottom center (u = 0.5) outward toward both top ears (0.0 & 1.0).
            let prog = state.border_phase.rem_euclid(1.0);
            let span = 0.24f32;
            let travel = 0.52 + span;
            let front = prog * travel;
            let tiers = if is_compact { 5usize } else { 7usize };
            let c_tail = Rgba::new(225, 29, 72, 1.0);
            let c_mid = Rgba::new(249, 115, 22, 1.0);
            let c_head = Rgba::new(253, 224, 71, 1.0);

            for dir in [-1.0f32, 1.0f32] {
                for t in 0..tiers {
                    let f0 = t as f32 / tiers as f32;
                    let f1 = (t + 1) as f32 / tiers as f32;
                    let dist0 = (front - span * (1.0 - f0)).max(0.0);
                    let dist1 = (front - span * (1.0 - f1)).max(0.0);
                    if dist1 <= dist0 + 0.002 {
                        continue;
                    }
                    let u_a = (0.5 + dir * dist0).clamp(0.0, 1.0);
                    let u_b = (0.5 + dir * dist1).clamp(0.0, 1.0);
                    let (u0, u1) = if u_a <= u_b { (u_a, u_b) } else { (u_b, u_a) };
                    if u1 <= u0 + 0.002 {
                        continue;
                    }
                    let fm = (f0 + f1) * 0.5;
                    let grad_c = if fm < 0.5 {
                        lerp_rgb(c_tail, c_mid, fm * 2.0)
                    } else {
                        lerp_rgb(c_mid, c_head, (fm - 0.5) * 2.0)
                    };
                    let fade = (0.20 + 0.80 * fm) * ear_tip_fade((u0 + u1) * 0.5);
                    let tone = if is_light {
                        grad_c.adaptive_bar(true)
                    } else {
                        grad_c
                    };
                    stroke_contour_span(pipe, u0, u1, 2, tone.with_alpha(0.20 * fade), 4.6);
                    stroke_contour_span(pipe, u0, u1, 2, tone.with_alpha(0.55 * fade), 2.5);
                    stroke_contour_span(
                        pipe,
                        u0,
                        u1,
                        2,
                        mix_core(grad_c, 0.58 * fm, 0.94 * fade, is_light),
                        1.25,
                    );
                }

                // Rising ember sparks drifting outward along contour normal
                let spark_count = if is_compact { 2usize } else { 4usize };
                for k in 1..=spark_count {
                    let fk = k as f32;
                    let su = 0.5 + dir * (front - span * (0.12 + fk * 0.16));
                    if su <= 0.02 || su >= 0.98 {
                        continue;
                    }
                    let ((px, py), (nx, ny)) = sample_cached(samples, su);
                    let wobble = (state.border_breath_phase * 2.5 + fk * 2.3).sin();
                    let off = (1.6 + fk * 0.7) * wobble.abs();
                    let sx = px + nx * off;
                    let sy = py + ny * off - fk * 0.35;
                    let sa = (0.82 - fk * 0.15).max(0.20) * ear_tip_fade(su);
                    let sr = (1.25 - fk * 0.15).max(0.55);
                    unsafe {
                        set_col(&pipe.brush, c_mid.with_alpha(0.35 * sa));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: sx, y: sy },
                                radiusX: sr * 2.0,
                                radiusY: sr * 2.0,
                            },
                            &pipe.brush,
                        );
                        set_col(
                            &pipe.brush,
                            if is_light {
                                Rgba::new(225, 29, 72, sa)
                            } else {
                                Rgba::new(254, 240, 138, sa)
                            },
                        );
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: sx, y: sy },
                                radiusX: sr,
                                radiusY: sr,
                            },
                            &pipe.brush,
                        );
                    }
                }
            }
            // Subtle warm molten core heartbeat at bottom center u=0.5
            let core_pulse = 0.55 + 0.45 * (state.border_breath_phase * 2.0).sin();
            stroke_contour_span(
                pipe,
                0.46,
                0.54,
                6,
                mix_core(c_head, 0.55, 0.55 * core_pulse, is_light),
                2.0,
            );
        }
        BorderStyle::SoundWave => {
            // Audio-reactive standing-wave contour inspired by MusicGlow:
            // blends 3 symmetric harmonic bands driven by eq_phase when music plays, calm ripple when idle.
            let segs: usize = if is_compact { 22 } else { 28 };
            let p = if music_playing {
                state.eq_phase
            } else {
                state.border_breath_phase * 0.85
            };
            let amp_gain = if music_playing { 1.0 } else { 0.38 };
            let secondary = Rgba::new(168, 85, 247, 1.0);
            let tertiary = Rgba::new(56, 189, 248, 1.0);

            for i in 0..segs {
                let u0 = i as f32 / segs as f32;
                let u1 = (i + 1) as f32 / segs as f32;
                let um = (u0 + u1) * 0.5;
                let fade = ear_tip_fade(um);
                if fade <= 0.01 {
                    continue;
                }
                let sym = (um - 0.5).abs() * 2.0; // 0 at bottom center, 1 at top ears
                let bass = (p * 1.4 - sym * PI * 2.0).sin().abs().powf(1.5);
                let mids = (p * 2.2 + sym * PI * 4.5).cos().abs();
                let highs = (p * 3.1 - sym * PI * 7.0).sin().abs();
                let energy = ((0.48 * bass + 0.34 * mids + 0.18 * highs) * amp_gain + 0.16)
                    .clamp(0.14, 1.15);

                let c_mix = if sym < 0.5 {
                    lerp_rgb(bar_accent, tertiary, sym * 0.8)
                } else {
                    lerp_rgb(tertiary, secondary, (sym - 0.5) * 1.6)
                };
                let sw_halo = (2.8 + 3.4 * energy).min(6.4);
                let sw_core = (1.1 + 1.45 * energy).min(2.7);
                stroke_contour_span(
                    pipe,
                    u0,
                    u1,
                    1,
                    c_mix.with_alpha((0.18 * energy * fade).min(0.32)),
                    sw_halo,
                );
                stroke_contour_span(
                    pipe,
                    u0,
                    u1,
                    1,
                    mix_core(c_mix, 0.36 * energy, (0.88 * energy * fade).min(0.96), is_light),
                    sw_core,
                );
            }
        }
        BorderStyle::Comet => {
            let span = 0.28f32;
            let travel = 1.0 + span;
            const EXP_TIERS: [(f32, f32, usize, f32, f32, f32); 5] = [
                (0.00, 0.22, 3, 0.90, 0.16, 0.05),
                (0.22, 0.44, 3, 1.18, 0.32, 0.12),
                (0.44, 0.66, 3, 1.48, 0.54, 0.22),
                (0.66, 0.85, 3, 1.80, 0.78, 0.38),
                (0.85, 1.00, 3, 2.15, 0.96, 0.62),
            ];
            const CMP_TIERS: [(f32, f32, usize, f32, f32, f32); 3] = [
                (0.00, 0.40, 3, 1.00, 0.20, 0.08),
                (0.40, 0.76, 3, 1.48, 0.56, 0.24),
                (0.76, 1.00, 3, 2.05, 0.95, 0.60),
            ];
            let tiers: &[(f32, f32, usize, f32, f32, f32)] =
                if is_compact { &CMP_TIERS } else { &EXP_TIERS };
            let glow_segs: usize = if is_compact { 10 } else { 14 };
            let spark_count: usize = if is_compact { 3 } else { 5 };

            for head_offset in [0.0f32, 0.5] {
                let head = (state.border_phase + head_offset).rem_euclid(1.0) * travel;
                let u_lo = (head - span).max(0.0);
                let u_hi = head.min(1.0);
                if u_hi <= u_lo + 0.004 {
                    continue;
                }

                let gf = ear_tip_fade((u_lo + u_hi) * 0.5);
                stroke_contour_span(
                    pipe,
                    u_lo,
                    u_hi,
                    glow_segs,
                    bar_accent.with_alpha(0.20 * gf),
                    3.8,
                );

                for &(t0, t1, segs, sw, a, white_mix) in tiers {
                    let s0 = (head - span * (1.0 - t0)).max(0.0);
                    let s1 = (head - span * (1.0 - t1)).min(1.0);
                    if s1 <= s0 + 0.002 {
                        continue;
                    }
                    let fade = ear_tip_fade((s0 + s1) * 0.5);
                    let col = mix_core(bar_accent, white_mix, a * fade, is_light);
                    stroke_contour_span(pipe, s0, s1, segs, col, sw);
                }

                // Shedding stardust sparks along outward normal
                for k in 1..=spark_count {
                    let fk = k as f32;
                    let u = head - span * (0.08 + fk * 0.14);
                    if u <= 0.01 || u >= 0.99 {
                        continue;
                    }
                    let ((px, py), (nx, ny)) = sample_cached(samples, u);
                    let wobble =
                        (state.border_breath_phase * 2.2 + fk * 2.1 + head_offset * 9.0).sin();
                    let off = wobble * (0.8 + fk * 0.45);
                    let sx = px + nx * off;
                    let sy = py + ny * off;
                    let sr = (1.35 - fk * 0.16).max(0.55);
                    let sa = (0.85 - fk * 0.13).max(0.18) * ear_tip_fade(u);
                    unsafe {
                        set_col(&pipe.brush, bar_accent.with_alpha(sa * 0.42));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: sx, y: sy },
                                radiusX: sr * 2.1,
                                radiusY: sr * 2.1,
                            },
                            &pipe.brush,
                        );
                        set_col(
                            &pipe.brush,
                            if is_light {
                                bar_accent.with_alpha(sa)
                            } else {
                                Rgba::new(255, 255, 255, sa)
                            },
                        );
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: sx, y: sy },
                                radiusX: sr,
                                radiusY: sr,
                            },
                            &pipe.brush,
                        );
                    }
                }

                if head > 0.01 && head < 0.99 {
                    let hf = ear_tip_fade(head);
                    let ((hx, hy), _) = sample_cached(samples, head);
                    let hpt = D2D_POINT_2F { x: hx, y: hy };
                    unsafe {
                        set_col(&pipe.brush, bar_accent.with_alpha(0.32 * hf));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: hpt,
                                radiusX: 5.0,
                                radiusY: 5.0,
                            },
                            &pipe.brush,
                        );
                        let prev = get_transform(&pipe.ctx);
                        pipe.ctx.SetTransform(&make_xform(
                            hpt.x,
                            hpt.y,
                            4.6 * (0.5 + 0.5 * hf),
                            4.6 * (0.5 + 0.5 * hf),
                            state.border_phase * 360.0,
                        ));
                        set_col(
                            &pipe.brush,
                            if is_light {
                                bar_accent.with_alpha(0.92 * hf)
                            } else {
                                Rgba::new(255, 255, 255, 0.90 * hf)
                            },
                        );
                        pipe.ctx
                            .FillGeometry(&pipe.geos.starburst, &pipe.brush, None);
                        pipe.ctx.SetTransform(&prev);
                        set_col(&pipe.brush, Rgba::new(255, 255, 255, 0.98 * hf));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: hpt,
                                radiusX: 1.4,
                                radiusY: 1.4,
                            },
                            &pipe.brush,
                        );
                    }
                }
            }
        }
        BorderStyle::PlasmaArc => {
            let span = 0.25f32;
            let travel = 1.0 + span;
            let segs: usize = if is_compact { 12 } else { 18 };
            let snap = (state.border_breath_phase * 5.5).floor();
            let mut pts = [D2D_POINT_2F { x: 0.0, y: 0.0 }; 20];

            for (idx, head_offset) in [0.0f32, 0.5].iter().enumerate() {
                let head = (state.border_phase + head_offset).rem_euclid(1.0) * travel;
                let u_lo = (head - span).max(0.0);
                let u_hi = head.min(1.0);
                if u_hi <= u_lo + 0.008 {
                    continue;
                }
                for i in 0..=segs {
                    let frac = i as f32 / segs as f32;
                    let u = u_lo + (u_hi - u_lo) * frac;
                    let ((px, py), (nx, ny)) = sample_cached(samples, u);
                    let taper = (frac * PI).sin() * ear_tip_fade(u);
                    let hval =
                        (i as f32 * 12.9898 + snap * 78.233 + idx as f32 * 43.1).sin() * 43758.5453;
                    let jitter = (hval.fract().abs() * 2.0 - 1.0) * 2.2 * taper;
                    pts[i] = D2D_POINT_2F {
                        x: px + nx * jitter,
                        y: py + ny * jitter,
                    };
                }
                let fade = ear_tip_fade((u_lo + u_hi) * 0.5);
                let c_outer = if is_light {
                    Rgba::new(2, 132, 199, 0.26 * fade)
                } else {
                    Rgba::new(56, 189, 248, 0.20 * fade)
                };
                let c_mid = if is_light {
                    Rgba::new(124, 58, 237, 0.72 * fade)
                } else {
                    Rgba::new(168, 85, 247, 0.58 * fade)
                };
                let c_core = if is_light {
                    Rgba::new(3, 105, 161, 0.96 * fade)
                } else {
                    Rgba::new(255, 255, 255, 0.96 * fade)
                };
                unsafe {
                    for (col, sw) in [(c_outer, 4.6f32), (c_mid, 2.3), (c_core, 1.15)] {
                        set_col(&pipe.brush, col);
                        for i in 0..segs {
                            pipe.ctx.DrawLine(
                                pts[i],
                                pts[i + 1],
                                &pipe.brush,
                                sw,
                                Some(&pipe.round_stroke),
                            );
                        }
                    }

                    let tip_pt = pts[segs];
                    let tail_pt = pts[0];
                    if head > 0.02 && head < 0.98 {
                        let hf = ear_tip_fade(head);
                        set_col(&pipe.brush, c_outer.with_alpha(0.42 * hf));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: tip_pt,
                                radiusX: 4.5,
                                radiusY: 4.5,
                            },
                            &pipe.brush,
                        );
                        let prev = get_transform(&pipe.ctx);
                        pipe.ctx
                            .SetTransform(&make_xform(tip_pt.x, tip_pt.y, 4.2, 4.2, snap * 37.0));
                        set_col(
                            &pipe.brush,
                            if is_light {
                                Rgba::new(79, 70, 229, 0.95 * hf)
                            } else {
                                Rgba::new(224, 242, 254, 0.95 * hf)
                            },
                        );
                        pipe.ctx
                            .FillGeometry(&pipe.geos.starburst, &pipe.brush, None);
                        pipe.ctx.SetTransform(&prev);
                    }
                    if u_lo > 0.02 && u_lo < 0.98 {
                        set_col(&pipe.brush, c_mid.with_alpha(0.68 * ear_tip_fade(u_lo)));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: tail_pt,
                                radiusX: 2.1,
                                radiusY: 2.1,
                            },
                            &pipe.brush,
                        );
                    }
                }
            }
        }
        BorderStyle::Prism => {
            let span = 0.36f32;
            let travel = 1.0 + span;
            let tiers: usize = if is_compact { 8 } else { 10 };
            let subs: usize = 2;

            for head_offset in [0.0f32, 0.5] {
                let head = (state.border_phase + head_offset).rem_euclid(1.0) * travel;
                for tier in 0..tiers {
                    let t0 = tier as f32 / tiers as f32;
                    let t1 = (tier + 1) as f32 / tiers as f32;
                    let s0 = (head - span * (1.0 - t0)).max(0.0);
                    let s1 = (head - span * (1.0 - t1)).min(1.0);
                    if s1 <= s0 + 0.002 {
                        continue;
                    }
                    let tm = (t0 + t1) * 0.5;
                    let raw_col = prism_color(state.border_phase + head_offset + tm * 0.55);
                    let col = if is_light {
                        raw_col.adaptive_bar(true)
                    } else {
                        raw_col
                    };
                    let fade = (0.25 + 0.75 * tm) * ear_tip_fade((s0 + s1) * 0.5);
                    stroke_contour_span(pipe, s0, s1, subs, col.with_alpha(0.22 * fade), 3.6);
                    stroke_contour_span(pipe, s0, s1, subs, col.with_alpha(0.92 * fade), 1.85);
                }
                if head > 0.01 && head < 0.99 {
                    let hf = ear_tip_fade(head);
                    let head_col = prism_color(state.border_phase + head_offset + 0.55);
                    let hc = if is_light {
                        head_col.adaptive_bar(true)
                    } else {
                        head_col
                    };
                    let ((hx, hy), _) = sample_cached(samples, head);
                    let hpt = D2D_POINT_2F { x: hx, y: hy };
                    unsafe {
                        set_col(&pipe.brush, hc.with_alpha(0.32 * hf));
                        pipe.ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: hpt,
                                radiusX: 5.0,
                                radiusY: 5.0,
                            },
                            &pipe.brush,
                        );
                        let prev = get_transform(&pipe.ctx);
                        pipe.ctx.SetTransform(&make_xform(
                            hpt.x,
                            hpt.y,
                            4.8 * (0.5 + 0.5 * hf),
                            4.8 * (0.5 + 0.5 * hf),
                            -state.border_phase * 240.0,
                        ));
                        set_col(
                            &pipe.brush,
                            if is_light {
                                hc.with_alpha(0.95 * hf)
                            } else {
                                Rgba::new(255, 255, 255, 0.94 * hf)
                            },
                        );
                        pipe.ctx
                            .FillGeometry(&pipe.geos.starburst, &pipe.brush, None);
                        pipe.ctx.SetTransform(&prev);
                    }
                }
            }
        }
        BorderStyle::Breath => {
            let p = state.border_breath_phase;
            let pulse = if music_playing {
                (p.sin().max(0.0).powi(2) + 0.55 * (p + 1.1).sin().max(0.0).powi(4)).min(1.0)
            } else {
                0.5 + 0.5 * p.sin()
            };
            if let Some(geo) = contour_geo {
                unsafe {
                    set_col(&pipe.brush, bar_accent.with_alpha(0.12 + 0.28 * pulse));
                    pipe.ctx
                        .DrawGeometry(geo, &pipe.brush, 4.8, Some(&pipe.round_stroke));
                    set_col(&pipe.brush, bar_accent.with_alpha(0.34 + 0.52 * pulse));
                    pipe.ctx
                        .DrawGeometry(geo, &pipe.brush, 1.5, Some(&pipe.round_stroke));
                }
            }
            let half_span = 0.055 + 0.045 * pulse;
            for center_u in [0.14f32, 0.86f32] {
                let u0 = (center_u - half_span).clamp(0.0, 1.0);
                let u1 = (center_u + half_span).clamp(0.0, 1.0);
                stroke_contour_span(pipe, u0, u1, 12, bar_accent.with_alpha(0.30 * pulse), 4.2);
                stroke_contour_span(
                    pipe,
                    u0,
                    u1,
                    12,
                    mix_core(bar_accent, 0.78, 0.25 + 0.65 * pulse, is_light),
                    1.65,
                );
            }
        }
    }
}

/// Samples position and outward unit normal along the visible U-contour of a top-docked notch.
fn sample_notch_contour_with_normal(
    rect: RectF,
    bottom_r: f32,
    ear_r: f32,
    u_raw: f32,
) -> ((f32, f32), (f32, f32)) {
    let (br, er) = clamp_notch_radii(rect, bottom_r, ear_r);
    let x = rect.x;
    let y = rect.y;
    let r = rect.right();
    let b = rect.bottom();

    let l_ear = 0.5 * PI * er;
    let l_wall = (rect.h - er - br).max(0.0);
    let l_bot_arc = 0.5 * PI * br;
    let l_bot = (rect.w - 2.0 * br).max(0.0);
    let perim = (2.0 * l_ear + 2.0 * l_wall + 2.0 * l_bot_arc + l_bot).max(0.001);
    let mut d = u_raw.clamp(0.0, 1.0) * perim;

    if d <= l_ear && er > 0.001 {
        let a = -PI * 0.5 + (d / er);
        let (s, c) = a.sin_cos();
        return ((x - er + c * er, y + er + s * er), (-c, -s));
    }
    d = (d - l_ear).max(0.0);

    if d <= l_wall {
        return ((x, y + er + d), (-1.0, 0.0));
    }
    d = (d - l_wall).max(0.0);

    if d <= l_bot_arc && br > 0.001 {
        let a = PI - (d / br);
        let (s, c) = a.sin_cos();
        return ((x + br + c * br, b - br + s * br), (c, s));
    }
    d = (d - l_bot_arc).max(0.0);

    if d <= l_bot {
        return ((x + br + d, b), (0.0, 1.0));
    }
    d = (d - l_bot).max(0.0);

    if d <= l_bot_arc && br > 0.001 {
        let a = PI * 0.5 - (d / br);
        let (s, c) = a.sin_cos();
        return ((r - br + c * br, b - br + s * br), (c, s));
    }
    d = (d - l_bot_arc).max(0.0);

    if d <= l_wall {
        return ((r, b - br - d), (1.0, 0.0));
    }
    d = (d - l_wall).max(0.0);

    if er > 0.001 {
        let a = PI + (d / er).min(PI * 0.5);
        let (s, c) = a.sin_cos();
        ((r + er + c * er, y + er + s * er), (-c, -s))
    } else {
        ((r, y), (1.0, 0.0))
    }
}

fn apple_glow_color(phase: f32) -> Rgba {
    const STOPS: [(f32, f32, f32); 5] = [
        (56.0, 189.0, 248.0),
        (129.0, 140.0, 248.0),
        (192.0, 132.0, 252.0),
        (244.0, 63.0, 94.0),
        (251.0, 191.0, 36.0),
    ];
    let p = phase.rem_euclid(1.0) * STOPS.len() as f32;
    let i0 = (p.floor() as usize) % STOPS.len();
    let i1 = (i0 + 1) % STOPS.len();
    let f = p - p.floor();
    let a = STOPS[i0];
    let b = STOPS[i1];
    Rgba {
        r: (a.0 + (b.0 - a.0) * f) / 255.0,
        g: (a.1 + (b.1 - a.1) * f) / 255.0,
        b: (a.2 + (b.2 - a.2) * f) / 255.0,
        a: 1.0,
    }
}

pub(super) fn border_chip_color(
    style: BorderStyle,
    phase: f32,
    accent: Rgba,
    is_light: bool,
) -> Rgba {
    let base = match style {
        BorderStyle::AppleGlow => apple_glow_color(phase),
        BorderStyle::LiquidChrome => Rgba::new(148, 210, 242, 1.0),
        BorderStyle::EmberPulse => Rgba::new(249, 115, 22, 1.0),
        BorderStyle::SoundWave => accent,
        BorderStyle::Comet => accent,
        BorderStyle::PlasmaArc => Rgba::new(56, 189, 248, 1.0),
        BorderStyle::Prism => prism_color(phase),
        BorderStyle::Breath => accent,
        BorderStyle::Static => {
            return if is_light {
                Rgba::new(71, 85, 105, 1.0)
            } else {
                Rgba::new(148, 163, 184, 1.0)
            };
        }
    };
    base.adaptive_ink(is_light)
}

fn prism_color(phase: f32) -> Rgba {
    const STOPS: [(f32, f32, f32); 5] = [
        (56.0, 189.0, 248.0),
        (129.0, 140.0, 248.0),
        (244.0, 114.0, 182.0),
        (251.0, 191.0, 36.0),
        (52.0, 211.0, 153.0),
    ];
    let p = phase.rem_euclid(1.0) * STOPS.len() as f32;
    let i0 = (p.floor() as usize) % STOPS.len();
    let i1 = (i0 + 1) % STOPS.len();
    let f = p - p.floor();
    let a = STOPS[i0];
    let b = STOPS[i1];
    Rgba {
        r: (a.0 + (b.0 - a.0) * f) / 255.0,
        g: (a.1 + (b.1 - a.1) * f) / 255.0,
        b: (a.2 + (b.2 - a.2) * f) / 255.0,
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::GlassSkin;

    #[test]
    fn border_chip_color_meets_contrast_on_daylight_and_dark() {
        let light_pal = GlassSkin::CrystalDaylight.palette();
        let dark_bg = GlassSkin::Obsidian.palette().pill_bottom;
        let accent = Rgba::new(250, 204, 21, 1.0);
        for style in BorderStyle::ALL {
            let c_light = border_chip_color(style, 0.25, accent, true);
            assert!(
                light_pal.pill_top.contrast_ratio(c_light) >= 4.0,
                "light contrast low for {style:?}: {}",
                light_pal.pill_top.contrast_ratio(c_light)
            );
            let c_dark = border_chip_color(style, 0.25, accent, false);
            assert!(
                dark_bg.contrast_ratio(c_dark) >= 4.0,
                "dark contrast low for {style:?}: {}",
                dark_bg.contrast_ratio(c_dark)
            );
        }
    }
}
