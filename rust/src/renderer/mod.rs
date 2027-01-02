macro_rules! sfmt {
    ($cap:expr, $($arg:tt)*) => {{
        let mut s = crate::renderer::StackStr::<$cap>::new();
        let _ = std::fmt::Write::write_fmt(&mut s, format_args!($($arg)*));
        s
    }};
}

mod ambient;
mod borders;
mod glyphs;
mod tabs;

use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use windows::core::{w, Interface, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Brush, ID2D1Device, ID2D1DeviceContext, ID2D1Factory,
    ID2D1Factory1, ID2D1Geometry, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND,
    D2D1_DASH_STYLE_SOLID, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINE_JOIN_ROUND,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
    DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use crate::state::{
    AlbumArtData, AmbientTheme, BorderStyle, GlassSkin, HitAction, IslandAppState, IslandMode,
    RectF, Rgba, COMPACT_W, EXPANDED_H, EXPANDED_W, HUD_W,
};

const D2DERR_RECREATE_TARGET_HR: i32 = 0x8899_000Cu32 as i32;
const DXGI_ERROR_DEVICE_REMOVED_HR: i32 = 0x887A_0005u32 as i32;
const DXGI_ERROR_DEVICE_RESET_HR: i32 = 0x887A_0007u32 as i32;
const DXGI_ERROR_DRIVER_INTERNAL_ERROR_HR: i32 = 0x887A_0020u32 as i32;
const DXGI_ERROR_ACCESS_LOST_HR: i32 = 0x887A_0026u32 as i32;
const DEVICE_RECOVERY_COOLDOWN: Duration = Duration::from_secs(2);

/// Zero-heap stack UTF-8 formatter so 60 FPS UI numbers/labels allocate 0 bytes on the heap.
pub(super) struct StackStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackStr<N> {
    pub(super) fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
        }
    }

    pub(super) fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> std::fmt::Write for StackStr<N> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let rem = N.saturating_sub(self.len);
        if rem == 0 {
            return Ok(());
        }
        let bytes = s.as_bytes();
        let copy_len = if bytes.len() <= rem {
            bytes.len()
        } else {
            let mut k = rem;
            while k > 0 && (bytes[k] & 0b1100_0000) == 0b1000_0000 {
                k -= 1;
            }
            k
        };
        self.buf[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
        self.len += copy_len;
        Ok(())
    }
}

pub(super) struct TextFormats {
    pub(super) title: IDWriteTextFormat,
    pub(super) body_semi: IDWriteTextFormat,
    pub(super) body_med: IDWriteTextFormat,
    pub(super) small_semi: IDWriteTextFormat,
    pub(super) small_bold: IDWriteTextFormat,
    pub(super) micro_lead: IDWriteTextFormat,
    pub(super) micro_right: IDWriteTextFormat,
    pub(super) pomo_big: IDWriteTextFormat,
    pub(super) center_small: IDWriteTextFormat,
    pub(super) center_tab: IDWriteTextFormat,
    pub(super) right_small: IDWriteTextFormat,
}

pub(super) struct CachedGeometries {
    pub(super) cloud_a: ID2D1PathGeometry,
    pub(super) cloud_b: ID2D1PathGeometry,
    pub(super) cloud_crest_a: ID2D1PathGeometry,
    pub(super) cloud_crest_b: ID2D1PathGeometry,
    pub(super) crescent_moon: ID2D1PathGeometry,
    pub(super) snowflake: ID2D1PathGeometry,
    pub(super) sakura_petal: ID2D1PathGeometry,
    pub(super) sakura_inner: ID2D1PathGeometry,
    pub(super) sakura_blossom: ID2D1PathGeometry,
    pub(super) maple_leaf: ID2D1PathGeometry,
    pub(super) ginkgo_leaf: ID2D1PathGeometry,
    pub(super) starburst: ID2D1PathGeometry,
    #[allow(dead_code)]
    pub(super) hex_flare: ID2D1PathGeometry,
    pub(super) tri_play: ID2D1PathGeometry,
    pub(super) tri_prev: ID2D1PathGeometry,
    pub(super) tri_next: ID2D1PathGeometry,
}

pub(super) struct GpuPipeline {
    d3d_device: ID3D11Device,
    _dxgi_factory: IDXGIFactory2,
    swap_chain: IDXGISwapChain1,
    pub(super) d2d_factory: ID2D1Factory1,
    d2d_device: ID2D1Device,
    pub(super) ctx: ID2D1DeviceContext,
    target_bitmap: Option<ID2D1Bitmap1>,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    dcomp_visual: IDCompositionVisual,
    visual_offset_x: f32,
    pub(super) brush: ID2D1SolidColorBrush,
    pub(super) brush_base: ID2D1Brush,
    pub(super) white_h_grad: ID2D1LinearGradientBrush,
    pub(super) sunbeam_v_grad: ID2D1LinearGradientBrush,
    pub(super) cloud_sky_dark_grad: ID2D1LinearGradientBrush,
    pub(super) cloud_sky_light_grad: ID2D1LinearGradientBrush,
    pub(super) cloud_dark_grads: [ID2D1LinearGradientBrush; 6],
    pub(super) cloud_light_grad: ID2D1LinearGradientBrush,
    pub(super) aurora_grads: [ID2D1LinearGradientBrush; 3],
    pub(super) snow_mist_dark_grad: ID2D1LinearGradientBrush,
    pub(super) snow_mist_light_grad: ID2D1LinearGradientBrush,
    pub(super) snow_drift_dark_grad: ID2D1LinearGradientBrush,
    pub(super) snow_drift_light_grad: ID2D1LinearGradientBrush,
    pub(super) sakura_wash_grad: ID2D1LinearGradientBrush,
    pub(super) autumn_wash_grad: ID2D1LinearGradientBrush,
    pub(super) starfield_sky_dark_grad: ID2D1LinearGradientBrush,
    pub(super) starfield_sky_light_grad: ID2D1LinearGradientBrush,
    pub(super) firefly_glow_dark_grad: ID2D1LinearGradientBrush,
    pub(super) firefly_glow_light_grad: ID2D1LinearGradientBrush,
    pub(super) radial_emerald_grad: ID2D1RadialGradientBrush,
    pub(super) radial_sky_grad: ID2D1RadialGradientBrush,
    pub(super) radial_indigo_grad: ID2D1RadialGradientBrush,
    pub(super) radial_rose_grad: ID2D1RadialGradientBrush,
    pub(super) radial_warm_grad: ID2D1RadialGradientBrush,
    pub(super) radial_firefly_grad: ID2D1RadialGradientBrush,
    pub(super) round_stroke: ID2D1StrokeStyle,
    pub(super) flat_stroke: ID2D1StrokeStyle,
    pub(super) geos: CachedGeometries,
    pub(super) formats: TextFormats,
    cached_art_id: u64,
    #[allow(dead_code)]
    pub(super) cached_art_bmp: Option<ID2D1Bitmap1>,
    pub(super) cached_art_squircle_bmp: Option<ID2D1Bitmap1>,
    pub(super) cached_art_circle_bmp: Option<ID2D1Bitmap1>,
    cached_clip_key: [f32; 6],
    cached_clip_geo: Option<ID2D1PathGeometry>,
    cached_contour_key: [f32; 6],
    cached_contour_geo: Option<ID2D1PathGeometry>,
    cached_shadow_key: [f32; 6],
    cached_shadow_geos: [Option<ID2D1PathGeometry>; 3],
    pub(super) border_samples_key: [f32; 6],
    pub(super) border_samples: [((f32, f32), (f32, f32)); borders::CONTOUR_SAMPLES],
    cached_grad_skin: Option<GlassSkin>,
    cached_bg_grad: Option<ID2D1LinearGradientBrush>,
    cached_wash_key: [u8; 3],
    cached_wash_grad: Option<ID2D1LinearGradientBrush>,
    cached_ambient_glow_key: [u8; 3],
    cached_ambient_glow_grad: Option<ID2D1RadialGradientBrush>,
    pub(super) cached_spark_key: (u64, u32, u32),
    pub(super) cached_spark_geos: [Option<ID2D1PathGeometry>; 4],
    pub(super) cached_pomo_arc_key: (u32, u32, u32, u32),
    pub(super) cached_pomo_arc_geo: Option<ID2D1PathGeometry>,
    px_w: u32,
    px_h: u32,
    dpi: f32,
    use_gpu_hw: bool,
}

pub struct D2DRenderer {
    pipe: Option<GpuPipeline>,
    last_device_loss: Option<Instant>,
}

impl D2DRenderer {
    pub fn new() -> Self {
        Self {
            pipe: None,
            last_device_loss: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.pipe.is_some()
    }

    pub fn surface_size(&self) -> Option<(u32, u32)> {
        self.pipe.as_ref().map(|p| (p.px_w, p.px_h))
    }

    pub fn set_visual_offset_x(&mut self, offset_x_px: f32, commit: bool) {
        let Some(ref mut p) = self.pipe else {
            return;
        };
        if (p.visual_offset_x - offset_x_px).abs() <= 0.25 {
            return;
        }
        unsafe {
            if p.dcomp_visual.SetOffsetX2(offset_x_px).is_ok() {
                p.visual_offset_x = offset_x_px;
                if commit {
                    let _ = p.dcomp_device.Commit();
                }
            }
        }
    }

    pub fn suspend(&mut self) {
        self.pipe = None;
    }

    /// Release idle D2D/D3D11/DXGI caches without tearing down the live swap chain.
    pub fn trim_idle(&mut self) {
        let Some(ref p) = self.pipe else {
            return;
        };
        unsafe {
            p.d2d_device.ClearResources(0);
            if let Ok(d3d_ctx) = p.d3d_device.GetImmediateContext() {
                d3d_ctx.ClearState();
                d3d_ctx.Flush();
            }
            if let Ok(dxgi3) = p.d3d_device.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
            }
        }
    }

    pub fn ensure_ready(
        &mut self,
        hwnd: HWND,
        dpi: f32,
        use_gpu_hw: bool,
        px_w: u32,
        px_h: u32,
    ) -> Result<()> {
        let clamped_dpi = dpi.clamp(72.0, 288.0);
        if let Some(ref p) = self.pipe {
            if (p.dpi - clamped_dpi).abs() < 1.0 && p.use_gpu_hw == use_gpu_hw {
                return self.resize_surface(px_w, px_h);
            }
        } else if let Some(lost_at) = self.last_device_loss {
            if lost_at.elapsed() < DEVICE_RECOVERY_COOLDOWN {
                return Ok(());
            }
        }
        self.pipe = None;
        self.pipe = Some(create_pipeline(hwnd, clamped_dpi, use_gpu_hw, px_w, px_h)?);
        self.last_device_loss = None;
        Ok(())
    }

    pub fn resize_surface(&mut self, px_w: u32, px_h: u32) -> Result<()> {
        let w = px_w.max(16);
        let h = px_h.max(16);
        let Some(ref mut p) = self.pipe else {
            return Ok(());
        };
        if p.px_w == w && p.px_h == h {
            return Ok(());
        }
        unsafe {
            p.ctx.SetTarget(None);
        }
        p.target_bitmap = None;
        p.cached_clip_geo = None;
        p.cached_contour_geo = None;
        p.cached_shadow_geos = [None, None, None];
        let resize_res: Result<()> = unsafe {
            p.swap_chain.ResizeBuffers(
                2,
                w,
                h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            )?;
            let surface: IDXGISurface = p.swap_chain.GetBuffer(0)?;
            let bmp_props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: p.dpi,
                dpiY: p.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: ManuallyDrop::new(None),
            };
            let bmp = p.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&bmp_props))?;
            p.ctx.SetTarget(&bmp);
            p.target_bitmap = Some(bmp);
            p.px_w = w;
            p.px_h = h;
            let _ = p.dcomp_device.Commit();
            Ok(())
        };
        if let Err(err) = resize_res {
            self.suspend();
            self.last_device_loss = Some(Instant::now());
            return Err(err);
        }
        Ok(())
    }

    pub fn render(
        &mut self,
        state: &IslandAppState,
        hits: &mut Vec<(RectF, HitAction)>,
        crop_left_dip: f32,
    ) -> Result<()> {
        hits.clear();
        let Some(ref mut pipe) = self.pipe else {
            return Ok(());
        };

        // Sync cached album art bitmaps (raw + pre-masked squircle + pre-masked circular vinyl) only on track change
        if let Some(ref art) = state.media.art {
            if pipe.cached_art_id != art.id {
                pipe.cached_art_bmp = upload_art_bitmap(&pipe.ctx, art, pipe.dpi).ok();
                pipe.cached_art_squircle_bmp =
                    upload_art_squircle_bitmap(&pipe.ctx, art, pipe.dpi).ok();
                pipe.cached_art_circle_bmp =
                    upload_art_circle_bitmap(&pipe.ctx, art, pipe.dpi).ok();
                pipe.cached_art_id = art.id;
            }
        } else if pipe.cached_art_id != 0 {
            pipe.cached_art_bmp = None;
            pipe.cached_art_squircle_bmp = None;
            pipe.cached_art_circle_bmp = None;
            pipe.cached_art_id = 0;
        }

        let (mut pill, radius) = state.current_pill_rect();
        pill.x -= crop_left_dip;
        let ear_r = state.current_ear_radius();
        let (bottom_r, ear_r) = clamp_notch_radii(pill, radius, ear_r);
        let notch_bounds = RectF::new(pill.x - ear_r, pill.y, pill.w + ear_r * 2.0, pill.h);
        let pal = state.skin.palette();
        let accent = state.rendered_accent();
        // Decouple outer notch shell geometry settling from internal tab/button springs!
        let geom_settled = state.geometry_settled();

        let clip_key = [pill.x, pill.y, pill.w, pill.h, bottom_r, ear_r];
        if pipe.cached_clip_geo.is_none() || pipe.cached_clip_key != clip_key {
            pipe.cached_clip_geo =
                build_notch_path(&pipe.d2d_factory, pill, bottom_r, ear_r).ok();
            pipe.cached_clip_key = clip_key;
        }
        if pipe.cached_contour_geo.is_none() || pipe.cached_contour_key != clip_key {
            pipe.cached_contour_geo =
                build_notch_contour_open(&pipe.d2d_factory, pill, bottom_r, ear_r).ok();
            pipe.cached_contour_key = clip_key;
        }
        if geom_settled && state.border_style != BorderStyle::Static {
            borders::ensure_border_samples(pipe, pill, bottom_r, ear_r, clip_key);
        }

        let clip_geo = match pipe.cached_clip_geo {
            Some(ref g) => g.clone(),
            None => build_notch_path(&pipe.d2d_factory, pill, bottom_r, ear_r)?,
        };

        unsafe {
            pipe.ctx.BeginDraw();
            pipe.ctx.SetTransform(&Matrix3x2::identity());
            pipe.ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            // 1. Shadow silhouettes
            if !geom_settled {
                if let Some(ref contour_geo) = pipe.cached_contour_geo {
                    pipe.ctx.SetTransform(&Matrix3x2::translation(0.0, 2.0));
                    set_col(&pipe.brush, Rgba::new(0, 0, 0, 0.14));
                    pipe.ctx.DrawGeometry(
                        contour_geo,
                        &pipe.brush,
                        4.2,
                        Some(&pipe.round_stroke),
                    );
                    pipe.ctx.SetTransform(&Matrix3x2::identity());
                }
            } else {
                draw_shadow_layers(
                    &pipe.d2d_factory,
                    &pipe.ctx,
                    &pipe.brush,
                    &mut pipe.cached_shadow_key,
                    &mut pipe.cached_shadow_geos,
                    clip_key,
                    pill,
                    bottom_r,
                    ear_r,
                );
            }

            // 2. Liquid Glass notch background gradient (allocated once per skin, endpoints updated in place)
            if pipe.cached_grad_skin != Some(state.skin) || pipe.cached_bg_grad.is_none() {
                pipe.cached_bg_grad = create_v_gradient(
                    &pipe.ctx,
                    pill.y,
                    pill.bottom(),
                    pal.pill_top,
                    pal.pill_bottom,
                )
                .ok();
                pipe.cached_grad_skin = Some(state.skin);
            } else if let Some(ref bg_grad) = pipe.cached_bg_grad {
                bg_grad.SetStartPoint(D2D_POINT_2F { x: 0.0, y: pill.y });
                bg_grad.SetEndPoint(D2D_POINT_2F {
                    x: 0.0,
                    y: pill.bottom(),
                });
            }
            if let Some(ref bg_grad) = pipe.cached_bg_grad {
                pipe.ctx.FillGeometry(&clip_geo, bg_grad, None);
            } else {
                set_col(&pipe.brush, pal.pill_top);
                pipe.ctx.FillGeometry(&clip_geo, &pipe.brush, None);
            }

            let alpha = state.content_alpha.pos.clamp(0.0, 1.0);
            if !geom_settled {
                // Fast WARP morph path during outer shell open/close
                if state.media.has_media && state.media.is_playing && state.mode != IslandMode::Hud
                {
                    set_col(&pipe.brush, accent.with_alpha(0.10));
                    pipe.ctx.FillGeometry(&clip_geo, &pipe.brush, None);
                }

                pipe.ctx
                    .PushAxisAlignedClip(&to_d2d_rect(pill), D2D1_ANTIALIAS_MODE_ALIASED);
                match state.mode {
                    IslandMode::Compact => {
                        if pill.w <= COMPACT_W + 76.0 {
                            let fade =
                                (1.0 - ((pill.w - COMPACT_W) / 76.0).clamp(0.0, 1.0)) * alpha;
                            if fade > 0.02 {
                                tabs::draw_compact(pipe, state, pill, pal, accent, fade);
                            }
                        }
                    }
                    IslandMode::Hud => {
                        if pill.w >= HUD_W - 64.0 {
                            let fade =
                                ((pill.w - (HUD_W - 64.0)) / 64.0).clamp(0.0, 1.0) * alpha;
                            if fade > 0.02 {
                                tabs::draw_hud(pipe, state, pill, pal, accent, fade);
                            }
                        }
                    }
                    IslandMode::Expanded => {
                        if pill.w >= EXPANDED_W - 140.0 && pill.h >= EXPANDED_H - 72.0 {
                            let panel_fade =
                                ((pill.w - (EXPANDED_W - 140.0)) / 140.0).clamp(0.0, 1.0);
                            if panel_fade > 0.02 {
                                tabs::draw_expanded(
                                    pipe,
                                    state,
                                    pill,
                                    pal,
                                    accent,
                                    panel_fade,
                                    panel_fade * alpha,
                                    hits,
                                );
                            }
                        }
                    }
                }
                pipe.ctx.PopAxisAlignedClip();

                set_col(&pipe.brush, pal.border_base);
                if let Some(ref contour_geo) = pipe.cached_contour_geo {
                    pipe.ctx
                        .DrawGeometry(contour_geo, &pipe.brush, 1.25, Some(&pipe.round_stroke));
                }
            } else {
                // Prepare cached music ambient radial glow & wash brush (minimal COM churn, clipped to pill)
                let music_expanded = state.mode == IslandMode::Expanded
                    && state.active_tab == crate::state::ExpandedTab::Music
                    && state.media.has_media;
                let want_wash = state.media.has_media
                    && state.media.is_playing
                    && state.mode != IslandMode::Hud
                    && !music_expanded;
                if music_expanded {
                    let qr = ((accent.r * 255.0).round().clamp(0.0, 255.0) as u8) & !1;
                    let qg = ((accent.g * 255.0).round().clamp(0.0, 255.0) as u8) & !1;
                    let qb = ((accent.b * 255.0).round().clamp(0.0, 255.0) as u8) & !1;
                    let gkey = [qr, qg, qb];
                    if pipe.cached_ambient_glow_grad.is_none()
                        || pipe.cached_ambient_glow_key != gkey
                    {
                        pipe.cached_ambient_glow_grad =
                            create_radial_glow_gradient(&pipe.ctx, (qr, qg, qb)).ok();
                        pipe.cached_ambient_glow_key = gkey;
                    }
                    if let Some(ref gg) = pipe.cached_ambient_glow_grad {
                        let base_op = if state.media.is_playing {
                            if pal.is_light { 0.14 } else { 0.25 }
                        } else if pal.is_light {
                            0.07
                        } else {
                            0.13
                        };
                        let pulse = if state.media.is_playing {
                            0.90 + 0.10 * (state.eq_phase * 0.45).sin()
                        } else {
                            1.0
                        };
                        let art_cx = pill.x + 45.0 + state.tab_slide_x.pos * 0.35;
                        let art_cy = pill.y + 78.0;
                        gg.SetCenter(D2D_POINT_2F {
                            x: art_cx,
                            y: art_cy,
                        });
                        gg.SetGradientOriginOffset(D2D_POINT_2F { x: 0.0, y: 0.0 });
                        gg.SetRadiusX(pill.w * 0.50);
                        gg.SetRadiusY(pill.h * 0.78);
                        gg.SetOpacity(base_op * pulse * alpha);
                    }
                }
                if want_wash {
                    let key = [
                        (accent.r * 255.0) as u8,
                        (accent.g * 255.0) as u8,
                        (accent.b * 255.0) as u8,
                    ];
                    if pipe.cached_wash_grad.is_none() || pipe.cached_wash_key != key {
                        pipe.cached_wash_grad = create_h_gradient(
                            &pipe.ctx,
                            notch_bounds.x,
                            notch_bounds.x + notch_bounds.w * 0.62,
                            accent.with_alpha(1.0),
                            accent.with_alpha(0.0),
                        )
                        .ok();
                        pipe.cached_wash_key = key;
                    }
                    let wash_a = if state.mode == IslandMode::Compact {
                        0.14
                    } else {
                        0.16
                    };
                    if let Some(ref wg) = pipe.cached_wash_grad {
                        wg.SetStartPoint(D2D_POINT_2F {
                            x: notch_bounds.x,
                            y: 0.0,
                        });
                        wg.SetEndPoint(D2D_POINT_2F {
                            x: notch_bounds.x + notch_bounds.w * 0.62,
                            y: 0.0,
                        });
                        wg.SetOpacity(wash_a);
                    }
                }

                // Only allocate an offscreen geometric clip layer if ambient weather or click ripples are active!
                let need_clip_layer =
                    state.theme != AmbientTheme::None || state.has_active_ripples();
                if need_clip_layer {
                    if let Ok(clip_base) = clip_geo.cast::<ID2D1Geometry>() {
                        let mut layer_params = D2D1_LAYER_PARAMETERS1 {
                            contentBounds: to_d2d_rect(notch_bounds),
                            geometricMask: ManuallyDrop::new(Some(clip_base)),
                            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            maskTransform: Matrix3x2::identity(),
                            opacity: 1.0,
                            opacityBrush: ManuallyDrop::new(None),
                            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                        };
                        pipe.ctx.PushLayer(&layer_params, None);

                        ambient::draw_ambient_effects(pipe, state, pill);
                        if music_expanded {
                            if let Some(ref gg) = pipe.cached_ambient_glow_grad {
                                pipe.ctx.FillRectangle(&to_d2d_rect(notch_bounds), gg);
                            }
                        } else if want_wash {
                            if let Some(ref wg) = pipe.cached_wash_grad {
                                pipe.ctx.FillRectangle(&to_d2d_rect(notch_bounds), wg);
                            }
                        }
                        ambient::draw_ripples(&pipe.ctx, &pipe.brush, state, crop_left_dip);

                        pipe.ctx.PopLayer();
                        ManuallyDrop::drop(&mut layer_params.geometricMask);
                    } else if music_expanded {
                        if let Some(ref gg) = pipe.cached_ambient_glow_grad {
                            pipe.ctx.FillGeometry(&clip_geo, gg, None);
                        }
                    } else if want_wash {
                        if let Some(ref wg) = pipe.cached_wash_grad {
                            pipe.ctx.FillGeometry(&clip_geo, wg, None);
                        }
                    }
                } else if music_expanded {
                    if let Some(ref gg) = pipe.cached_ambient_glow_grad {
                        pipe.ctx.FillGeometry(&clip_geo, gg, None);
                    }
                } else if want_wash {
                    if let Some(ref wg) = pipe.cached_wash_grad {
                        pipe.ctx.FillGeometry(&clip_geo, wg, None);
                    }
                }

                // 4. Mode content
                match state.mode {
                    IslandMode::Compact => {
                        tabs::draw_compact(pipe, state, pill, pal, accent, alpha)
                    }
                    IslandMode::Hud => tabs::draw_hud(pipe, state, pill, pal, accent, alpha),
                    IslandMode::Expanded => {
                        tabs::draw_expanded(pipe, state, pill, pal, accent, 1.0, alpha, hits)
                    }
                }

                // Subtle interactive cursor-tracking specular glass glint along bottom rim (0 alloc via white_h_grad)
                if let Some((hx, _)) = state.hover_point {
                    let min_gx = pill.x + bottom_r + 12.0;
                    let max_gx = pill.right() - bottom_r - 12.0;
                    if max_gx > min_gx {
                        let gx = (hx - crop_left_dip).clamp(min_gx, max_gx);
                        let hw = ((max_gx - min_gx) * 0.35).clamp(24.0, 72.0);
                        let gl_l = (gx - hw).max(pill.x + bottom_r);
                        let gl_r = (gx + hw).min(pill.right() - bottom_r);
                        let glint_a = if pal.is_light { 0.45 } else { 0.24 };
                        pipe.white_h_grad.SetOpacity(glint_a);
                        if gl_l < gx {
                            pipe.white_h_grad
                                .SetStartPoint(D2D_POINT_2F { x: gl_l, y: 0.0 });
                            pipe.white_h_grad
                                .SetEndPoint(D2D_POINT_2F { x: gx, y: 0.0 });
                            pipe.ctx.FillRectangle(
                                &D2D_RECT_F {
                                    left: gl_l,
                                    top: pill.bottom() - 2.0,
                                    right: gx,
                                    bottom: pill.bottom() - 0.5,
                                },
                                &pipe.white_h_grad,
                            );
                        }
                        if gx < gl_r {
                            // Reverse start/end points so stop 1.0 (white) is at gx and stop 0.0 (transparent) is at gl_r!
                            pipe.white_h_grad
                                .SetStartPoint(D2D_POINT_2F { x: gl_r, y: 0.0 });
                            pipe.white_h_grad
                                .SetEndPoint(D2D_POINT_2F { x: gx, y: 0.0 });
                            pipe.ctx.FillRectangle(
                                &D2D_RECT_F {
                                    left: gx,
                                    top: pill.bottom() - 2.0,
                                    right: gl_r,
                                    bottom: pill.bottom() - 0.5,
                                },
                                &pipe.white_h_grad,
                            );
                        }
                        pipe.white_h_grad.SetOpacity(1.0);
                    }
                }

                // 5. Open U-contour glass rim + zero-alloc animated U-contour border
                set_col(&pipe.brush, pal.border_base);
                if let Some(ref contour_geo) = pipe.cached_contour_geo {
                    pipe.ctx
                        .DrawGeometry(contour_geo, &pipe.brush, 1.25, Some(&pipe.round_stroke));
                }
                if state.border_style != BorderStyle::Static {
                    let contour_clone = pipe.cached_contour_geo.clone();
                    borders::draw_animated_border(
                        pipe,
                        state,
                        pill,
                        accent,
                        contour_clone.as_ref(),
                        crop_left_dip,
                    );
                }
            }

            let end_res = pipe.ctx.EndDraw(None, None);
            if let Err(err) = end_res {
                self.suspend();
                self.last_device_loss = Some(Instant::now());
                return Err(err);
            }

            let pres_hr = pipe.swap_chain.Present(0, DXGI_PRESENT(0));
            if is_device_lost_hr(pres_hr.0) {
                self.suspend();
                self.last_device_loss = Some(Instant::now());
                return pres_hr.ok();
            }
        }
        Ok(())
    }
}

fn is_device_lost_hr(hr: i32) -> bool {
    matches!(
        hr,
        D2DERR_RECREATE_TARGET_HR
            | DXGI_ERROR_DEVICE_REMOVED_HR
            | DXGI_ERROR_DEVICE_RESET_HR
            | DXGI_ERROR_DRIVER_INTERNAL_ERROR_HR
            | DXGI_ERROR_ACCESS_LOST_HR
    )
}

fn create_pipeline(
    hwnd: HWND,
    dpi: f32,
    use_gpu_hw: bool,
    px_w: u32,
    px_h: u32,
) -> Result<GpuPipeline> {
    let px_w = px_w.max(16);
    let px_h = px_h.max(16);

    let feature_levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];

    let mut d3d_device: Option<ID3D11Device> = None;
    if use_gpu_hw {
        let hw_res = unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            )
        };
        if hw_res.is_err() {
            d3d_device = None;
        }
    }
    if d3d_device.is_none() {
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            )?;
        }
    }
    let d3d_device = d3d_device.unwrap();
    let dxgi_device: IDXGIDevice = d3d_device.cast()?;
    let dxgi_factory: IDXGIFactory2 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))? };

    let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: px_w,
        Height: px_h,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
        Flags: 0,
    };
    let swap_chain =
        unsafe { dxgi_factory.CreateSwapChainForComposition(&d3d_device, &sc_desc, None)? };

    let d2d_factory: ID2D1Factory1 =
        unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
    let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
    unsafe {
        d2d_device.SetMaximumTextureMemory(24 << 20);
    }
    let ctx = unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };

    let surface: IDXGISurface = unsafe { swap_chain.GetBuffer(0)? };
    let bmp_props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        colorContext: ManuallyDrop::new(None),
    };
    let target_bitmap = unsafe { ctx.CreateBitmapFromDxgiSurface(&surface, Some(&bmp_props))? };
    unsafe {
        ctx.SetTarget(&target_bitmap);
        ctx.SetDpi(dpi, dpi);
        ctx.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    }

    let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device)? };
    let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true)? };
    let dcomp_visual = unsafe { dcomp_device.CreateVisual()? };
    unsafe {
        dcomp_visual.SetContent(&swap_chain)?;
        dcomp_target.SetRoot(&dcomp_visual)?;
        dcomp_device.Commit()?;
    }

    let brush = unsafe {
        ctx.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            None,
        )?
    };
    let brush_base: ID2D1Brush = brush.cast()?;
    let white_h_grad = create_h_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(255, 255, 255, 0.0),
        Rgba::new(255, 255, 255, 1.0),
    )?;
    let sunbeam_v_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(255, 247, 237, 1.0),
        Rgba::new(253, 186, 116, 0.0),
    )?;
    let cloud_sky_dark_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(30, 58, 138, 0.16),
        Rgba::new(56, 189, 248, 0.06),
    )?;
    let cloud_sky_light_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(2, 132, 199, 0.14),
        Rgba::new(56, 189, 248, 0.03),
    )?;
    let cloud_dark_grads = [
        create_v_gradient(
            &ctx,
            -0.78,
            0.25,
            Rgba::new(99, 102, 241, 0.16),
            Rgba::new(56, 189, 248, 0.0),
        )?,
        create_v_gradient(
            &ctx,
            -0.78,
            0.25,
            Rgba::new(125, 211, 252, 0.17),
            Rgba::new(125, 211, 252, 0.0),
        )?,
        create_v_gradient(
            &ctx,
            -0.78,
            0.25,
            Rgba::new(186, 230, 253, 0.20),
            Rgba::new(186, 230, 253, 0.0),
        )?,
        create_v_gradient(
            &ctx,
            -0.78,
            0.25,
            Rgba::new(224, 242, 254, 0.21),
            Rgba::new(224, 242, 254, 0.0),
        )?,
        create_v_gradient(
            &ctx,
            -0.78,
            0.25,
            Rgba::new(241, 245, 249, 0.18),
            Rgba::new(241, 245, 249, 0.0),
        )?,
        create_v_gradient(
            &ctx,
            -0.78,
            0.25,
            Rgba::new(248, 250, 252, 0.19),
            Rgba::new(248, 250, 252, 0.0),
        )?,
    ];
    let cloud_light_grad = create_v_gradient(
        &ctx,
        -0.78,
        0.25,
        Rgba::new(14, 165, 233, 1.0),
        Rgba::new(14, 165, 233, 0.0),
    )?;
    let aurora_grads = [
        create_v_gradient(
            &ctx,
            0.0,
            1.0,
            Rgba::new(16, 185, 129, 1.0),
            Rgba::new(16, 185, 129, 0.01),
        )?,
        create_v_gradient(
            &ctx,
            0.0,
            1.0,
            Rgba::new(56, 189, 248, 1.0),
            Rgba::new(56, 189, 248, 0.01),
        )?,
        create_v_gradient(
            &ctx,
            0.0,
            1.0,
            Rgba::new(129, 140, 248, 1.0),
            Rgba::new(129, 140, 248, 0.01),
        )?,
    ];
    let snow_mist_dark_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(186, 230, 253, 0.15),
        Rgba::new(186, 230, 253, 0.0),
    )?;
    let snow_mist_light_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(56, 189, 248, 0.18),
        Rgba::new(186, 230, 253, 0.0),
    )?;
    let snow_drift_dark_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(224, 242, 254, 0.18),
        Rgba::new(224, 242, 254, 0.03),
    )?;
    let snow_drift_light_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(56, 189, 248, 0.22),
        Rgba::new(224, 242, 254, 0.03),
    )?;
    let sakura_wash_grad = create_h_gradient(
        &ctx,
        1.0,
        0.0,
        Rgba::new(244, 114, 182, 1.0),
        Rgba::new(244, 114, 182, 0.0),
    )?;
    let autumn_wash_grad = create_h_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(245, 158, 11, 0.18),
        Rgba::new(234, 88, 12, 0.02),
    )?;
    let starfield_sky_dark_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(15, 23, 62, 0.34),
        Rgba::new(67, 56, 202, 0.09),
    )?;
    let starfield_sky_light_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(14, 116, 144, 0.12),
        Rgba::new(129, 140, 248, 0.06),
    )?;
    let firefly_glow_dark_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(6, 78, 59, 0.22),
        Rgba::new(15, 23, 42, 0.06),
    )?;
    let firefly_glow_light_grad = create_v_gradient(
        &ctx,
        0.0,
        1.0,
        Rgba::new(16, 185, 129, 0.11),
        Rgba::new(217, 249, 157, 0.06),
    )?;
    let radial_emerald_grad = create_radial_glow_gradient(&ctx, (16, 185, 129))?;
    let radial_sky_grad = create_radial_glow_gradient(&ctx, (56, 189, 248))?;
    let radial_indigo_grad = create_radial_glow_gradient(&ctx, (139, 92, 246))?;
    let radial_rose_grad = create_radial_glow_gradient(&ctx, (244, 114, 182))?;
    let radial_warm_grad = create_radial_glow_gradient(&ctx, (253, 186, 116))?;
    let radial_firefly_grad = create_radial_glow_gradient(&ctx, (190, 242, 100))?;

    let round_stroke = unsafe {
        ID2D1Factory::CreateStrokeStyle(
            &d2d_factory,
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 2.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            },
            None,
        )?
    };
    let flat_stroke = unsafe {
        ID2D1Factory::CreateStrokeStyle(
            &d2d_factory,
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_FLAT,
                endCap: D2D1_CAP_STYLE_FLAT,
                dashCap: D2D1_CAP_STYLE_FLAT,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 2.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            },
            None,
        )?
    };

    let geos = glyphs::build_cached_geometries(&d2d_factory)?;
    let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
    let formats = create_text_formats(&dwrite)?;

    Ok(GpuPipeline {
        d3d_device,
        _dxgi_factory: dxgi_factory,
        swap_chain,
        d2d_factory,
        d2d_device,
        ctx,
        target_bitmap: Some(target_bitmap),
        dcomp_device,
        _dcomp_target: dcomp_target,
        dcomp_visual,
        visual_offset_x: 0.0,
        brush,
        brush_base,
        white_h_grad,
        sunbeam_v_grad,
        cloud_sky_dark_grad,
        cloud_sky_light_grad,
        cloud_dark_grads,
        cloud_light_grad,
        aurora_grads,
        snow_mist_dark_grad,
        snow_mist_light_grad,
        snow_drift_dark_grad,
        snow_drift_light_grad,
        sakura_wash_grad,
        autumn_wash_grad,
        starfield_sky_dark_grad,
        starfield_sky_light_grad,
        firefly_glow_dark_grad,
        firefly_glow_light_grad,
        radial_emerald_grad,
        radial_sky_grad,
        radial_indigo_grad,
        radial_rose_grad,
        radial_warm_grad,
        radial_firefly_grad,
        round_stroke,
        flat_stroke,
        geos,
        formats,
        cached_art_id: 0,
        cached_art_bmp: None,
        cached_art_squircle_bmp: None,
        cached_art_circle_bmp: None,
        cached_clip_key: [0.0; 6],
        cached_clip_geo: None,
        cached_contour_key: [0.0; 6],
        cached_contour_geo: None,
        cached_shadow_key: [0.0; 6],
        cached_shadow_geos: [None, None, None],
        border_samples_key: [0.0; 6],
        border_samples: [((0.0, 0.0), (0.0, 1.0)); borders::CONTOUR_SAMPLES],
        cached_grad_skin: None,
        cached_bg_grad: None,
        cached_wash_key: [0; 3],
        cached_wash_grad: None,
        cached_ambient_glow_key: [0; 3],
        cached_ambient_glow_grad: None,
        cached_spark_key: (0, 0, 0),
        cached_spark_geos: [None, None, None, None],
        cached_pomo_arc_key: (0, 0, 0, 0),
        cached_pomo_arc_geo: None,
        px_w,
        px_h,
        dpi,
        use_gpu_hw,
    })
}

fn create_text_formats(dw: &IDWriteFactory) -> Result<TextFormats> {
    let make = |size: f32, weight, align, ellipsis: bool| -> Result<IDWriteTextFormat> {
        let fmt = unsafe {
            dw.CreateTextFormat(
                w!("Segoe UI Variable Display"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("vi-VN"),
            )?
        };
        unsafe {
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if ellipsis {
                if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&fmt) {
                    let tr = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&tr, &sign);
                }
            }
        }
        Ok(fmt)
    };

    Ok(TextFormats {
        title: make(13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
        body_semi: make(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
        body_med: make(11.0, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
        small_semi: make(10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
        small_bold: make(9.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
        micro_lead: make(9.2, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
        micro_right: make(9.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING, false)?,
        pomo_big: make(16.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
        center_small: make(10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, true)?,
        center_tab: make(11.2, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
        right_small: make(10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING, false)?,
    })
}

fn upload_art_bitmap(ctx: &ID2D1DeviceContext, art: &AlbumArtData, dpi: f32) -> Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: Default::default(),
        colorContext: ManuallyDrop::new(None),
    };
    unsafe {
        ctx.CreateBitmap(
            D2D_SIZE_U {
                width: art.width,
                height: art.height,
            },
            Some(art.pixels.as_ptr() as *const _),
            art.width * 4,
            &props,
        )
    }
}

/// Pre-masks album cover once per track with an anti-aliased `r = 14/62` squircle so the Music tab
/// renders at 60 FPS with 1 `DrawBitmap` call and 0 per-frame `PushLayer` / geometry allocations!
fn upload_art_squircle_bitmap(
    ctx: &ID2D1DeviceContext,
    art: &AlbumArtData,
    dpi: f32,
) -> Result<ID2D1Bitmap1> {
    let w = art.width as usize;
    let h = art.height as usize;
    let side = w.min(h).max(1);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let mut pixels = vec![0u8; side * side * 4];
    let half = side as f32 * 0.5;
    let rad = (side as f32 * (14.0 / 62.0)).clamp(2.0, half);
    let inner = (half - rad).max(0.0);
    for y in 0..side {
        let qy = (y as f32 + 0.5 - half).abs() - inner;
        for x in 0..side {
            let qx = (x as f32 + 0.5 - half).abs() - inner;
            let out_x = qx.max(0.0);
            let out_y = qy.max(0.0);
            let sdf = (out_x * out_x + out_y * out_y).sqrt() + qx.max(qy).min(0.0) - rad;
            let cov = (0.5 - sdf / 1.15).clamp(0.0, 1.0);
            if cov > 0.001 {
                let sidx = ((y + oy) * w + (x + ox)) * 4;
                let didx = (y * side + x) * 4;
                if sidx + 3 < art.pixels.len() {
                    pixels[didx] = (art.pixels[sidx] as f32 * cov).round() as u8;
                    pixels[didx + 1] = (art.pixels[sidx + 1] as f32 * cov).round() as u8;
                    pixels[didx + 2] = (art.pixels[sidx + 2] as f32 * cov).round() as u8;
                    pixels[didx + 3] = (art.pixels[sidx + 3] as f32 * cov).round() as u8;
                }
            }
        }
    }
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: Default::default(),
        colorContext: ManuallyDrop::new(None),
    };
    unsafe {
        ctx.CreateBitmap(
            D2D_SIZE_U {
                width: side as u32,
                height: side as u32,
            },
            Some(pixels.as_ptr() as *const _),
            (side * 4) as u32,
            &props,
        )
    }
}

fn upload_art_circle_bitmap(
    ctx: &ID2D1DeviceContext,
    art: &AlbumArtData,
    dpi: f32,
) -> Result<ID2D1Bitmap1> {
    let w = art.width as usize;
    let h = art.height as usize;
    let side = w.min(h).max(1);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let mut pixels = vec![0u8; side * side * 4];
    let c = side as f32 * 0.5;
    let rad = c - 0.5;
    for y in 0..side {
        let dy = y as f32 + 0.5 - c;
        for x in 0..side {
            let dx = x as f32 + 0.5 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = ((rad - dist) / 1.2 + 0.5).clamp(0.0, 1.0);
            if cov > 0.001 {
                let sidx = ((y + oy) * w + (x + ox)) * 4;
                let didx = (y * side + x) * 4;
                if sidx + 3 < art.pixels.len() {
                    pixels[didx] = (art.pixels[sidx] as f32 * cov).round() as u8;
                    pixels[didx + 1] = (art.pixels[sidx + 1] as f32 * cov).round() as u8;
                    pixels[didx + 2] = (art.pixels[sidx + 2] as f32 * cov).round() as u8;
                    pixels[didx + 3] = (art.pixels[sidx + 3] as f32 * cov).round() as u8;
                }
            }
        }
    }
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: Default::default(),
        colorContext: ManuallyDrop::new(None),
    };
    unsafe {
        ctx.CreateBitmap(
            D2D_SIZE_U {
                width: side as u32,
                height: side as u32,
            },
            Some(pixels.as_ptr() as *const _),
            (side * 4) as u32,
            &props,
        )
    }
}

pub(super) fn clamp_notch_radii(rect: RectF, bottom_r: f32, ear_r: f32) -> (f32, f32) {
    let br = bottom_r.max(0.0).min(rect.w * 0.5).min(rect.h);
    let max_ear = (rect.h - br).max(0.0);
    let er = ear_r.max(0.0).min(max_ear);
    (br, er)
}

pub(super) fn build_notch_path(
    factory: &ID2D1Factory1,
    rect: RectF,
    bottom_r: f32,
    ear_r: f32,
) -> Result<ID2D1PathGeometry> {
    let (br, er) = clamp_notch_radii(rect, bottom_r, ear_r);
    let x = rect.x;
    let y = rect.y;
    let r = rect.right();
    let b = rect.bottom();
    let ear_sz = D2D_SIZE_F {
        width: er,
        height: er,
    };
    let bot_sz = D2D_SIZE_F {
        width: br,
        height: br,
    };
    unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(D2D_POINT_2F { x: x - er, y }, D2D1_FIGURE_BEGIN_FILLED);
        s.AddLine(D2D_POINT_2F { x: r + er, y });
        if er > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: r, y: y + er },
                size: ear_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        } else {
            s.AddLine(D2D_POINT_2F { x: r, y });
        }
        s.AddLine(D2D_POINT_2F { x: r, y: b - br });
        if br > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: r - br, y: b },
                size: bot_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        }
        s.AddLine(D2D_POINT_2F { x: x + br, y: b });
        if br > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x, y: b - br },
                size: bot_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        }
        s.AddLine(D2D_POINT_2F { x, y: y + er });
        if er > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: x - er, y },
                size: ear_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        } else {
            s.AddLine(D2D_POINT_2F { x, y });
        }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        Ok(g.into())
    }
}

pub(super) fn build_notch_contour_open(
    factory: &ID2D1Factory1,
    rect: RectF,
    bottom_r: f32,
    ear_r: f32,
) -> Result<ID2D1PathGeometry> {
    let (br, er) = clamp_notch_radii(rect, bottom_r, ear_r);
    let x = rect.x;
    let y = rect.y;
    let r = rect.right();
    let b = rect.bottom();
    let ear_sz = D2D_SIZE_F {
        width: er,
        height: er,
    };
    let bot_sz = D2D_SIZE_F {
        width: br,
        height: br,
    };
    unsafe {
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(D2D_POINT_2F { x: x - er, y }, D2D1_FIGURE_BEGIN_HOLLOW);
        if er > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x, y: y + er },
                size: ear_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        } else {
            s.AddLine(D2D_POINT_2F { x, y });
        }
        s.AddLine(D2D_POINT_2F { x, y: b - br });
        if br > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: x + br, y: b },
                size: bot_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        }
        s.AddLine(D2D_POINT_2F { x: r - br, y: b });
        if br > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: r, y: b - br },
                size: bot_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        }
        s.AddLine(D2D_POINT_2F { x: r, y: y + er });
        if er > 0.01 {
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: r + er, y },
                size: ear_sz,
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        } else {
            s.AddLine(D2D_POINT_2F { x: r, y });
        }
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        s.Close()?;
        Ok(g.into())
    }
}

fn draw_shadow_layers(
    factory: &ID2D1Factory1,
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    cached_key: &mut [f32; 6],
    cached_geos: &mut [Option<ID2D1PathGeometry>; 3],
    clip_key: [f32; 6],
    pill: RectF,
    bottom_r: f32,
    ear_r: f32,
) {
    let layers = [
        (4.0f32, 3.6f32, 3.6f32, 0.045f32),
        (2.4, 2.3, 2.8, 0.075),
        (1.0, 1.2, 2.0, 0.12),
    ];
    let need_rebuild = *cached_key != clip_key || cached_geos.iter().any(|g| g.is_none());
    if need_rebuild {
        for (idx, &(pad_x, drop_y, _, _)) in layers.iter().enumerate() {
            let shadow_rect =
                RectF::new(pill.x - pad_x, pill.y, pill.w + pad_x * 2.0, pill.h + drop_y);
            cached_geos[idx] = build_notch_contour_open(
                factory,
                shadow_rect,
                bottom_r + pad_x * 0.65,
                (ear_r - pad_x * 0.25).max(3.0),
            )
            .ok();
        }
        *cached_key = clip_key;
    }
    for (idx, &(_, _, stroke_w, alpha)) in layers.iter().enumerate() {
        if let Some(ref geo) = cached_geos[idx] {
            set_col(brush, Rgba::new(0, 0, 0, alpha));
            unsafe {
                ctx.DrawGeometry(geo, brush, stroke_w, None);
            }
        }
    }
}

pub(super) fn is_hovered(state: &IslandAppState, r: RectF) -> bool {
    match state.hover_point {
        Some((hx, hy)) => r.contains(hx, hy),
        None => false,
    }
}

pub(super) fn get_transform(ctx: &ID2D1DeviceContext) -> Matrix3x2 {
    let mut m = Matrix3x2::identity();
    unsafe {
        ctx.GetTransform(&mut m);
    }
    m
}

pub(super) fn make_xform(tx: f32, ty: f32, sx: f32, sy: f32, deg: f32) -> Matrix3x2 {
    let (sin, cos) = deg.to_radians().sin_cos();
    Matrix3x2 {
        M11: sx * cos,
        M12: sx * sin,
        M21: -sy * sin,
        M22: sy * cos,
        M31: tx,
        M32: ty,
    }
}

pub(super) fn create_v_gradient(
    ctx: &ID2D1DeviceContext,
    y0: f32,
    y1: f32,
    c0: Rgba,
    c1: Rgba,
) -> Result<ID2D1LinearGradientBrush> {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: to_d2d_color(c0),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: to_d2d_color(c1),
        },
    ];
    unsafe {
        let coll = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        ctx.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: 0.0, y: y0 },
                endPoint: D2D_POINT_2F { x: 0.0, y: y1 },
            },
            Some(&D2D1_BRUSH_PROPERTIES {
                opacity: 1.0,
                transform: Matrix3x2::identity(),
            }),
            &coll,
        )
    }
}

pub(super) fn create_radial_glow_gradient(
    ctx: &ID2D1DeviceContext,
    rgb: (u8, u8, u8),
) -> Result<ID2D1RadialGradientBrush> {
    let (r, g, b) = rgb;
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: to_d2d_color(Rgba::new(r, g, b, 1.0)),
        },
        D2D1_GRADIENT_STOP {
            position: 0.26,
            color: to_d2d_color(Rgba::new(r, g, b, 0.64)),
        },
        D2D1_GRADIENT_STOP {
            position: 0.54,
            color: to_d2d_color(Rgba::new(r, g, b, 0.24)),
        },
        D2D1_GRADIENT_STOP {
            position: 0.80,
            color: to_d2d_color(Rgba::new(r, g, b, 0.05)),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: to_d2d_color(Rgba::new(r, g, b, 0.0)),
        },
    ];
    unsafe {
        let coll = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        ctx.CreateRadialGradientBrush(
            &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: D2D_POINT_2F { x: 0.0, y: 0.0 },
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: 1.0,
                radiusY: 1.0,
            },
            Some(&D2D1_BRUSH_PROPERTIES {
                opacity: 1.0,
                transform: Matrix3x2::identity(),
            }),
            &coll,
        )
    }
}

pub(super) fn create_h_gradient(
    ctx: &ID2D1DeviceContext,
    x0: f32,
    x1: f32,
    c0: Rgba,
    c1: Rgba,
) -> Result<ID2D1LinearGradientBrush> {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: to_d2d_color(c0),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: to_d2d_color(c1),
        },
    ];
    unsafe {
        let coll = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        ctx.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: x0, y: 0.0 },
                endPoint: D2D_POINT_2F { x: x1, y: 0.0 },
            },
            Some(&D2D1_BRUSH_PROPERTIES {
                opacity: 1.0,
                transform: Matrix3x2::identity(),
            }),
            &coll,
        )
    }
}

pub(super) fn fill_round(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    r: RectF,
    rad: f32,
    col: Rgba,
) {
    set_col(brush, col);
    unsafe {
        ctx.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(r),
                radiusX: rad,
                radiusY: rad,
            },
            brush,
        );
    }
}

pub(super) fn stroke_round(
    ctx: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    r: RectF,
    rad: f32,
    col: Rgba,
    w: f32,
) {
    set_col(brush, col);
    unsafe {
        ctx.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(r),
                radiusX: rad,
                radiusY: rad,
            },
            brush,
            w,
            None,
        );
    }
}

pub(super) fn ctx_fill_rect(ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: RectF) {
    unsafe {
        ctx.FillRectangle(&to_d2d_rect(r), brush);
    }
}

/// Zero-heap, zero-QueryInterface DirectWrite text draw (uses stack `[u16; 192]` + cached `brush_base`).
pub(super) fn draw_text(
    pipe: &GpuPipeline,
    fmt: &IDWriteTextFormat,
    text: &str,
    r: RectF,
    col: Rgba,
) {
    if text.is_empty() {
        return;
    }
    let mut stack_buf = [0u16; 192];
    let mut len = 0usize;
    let mut overflow: Option<Vec<u16>> = None;
    for u in text.encode_utf16() {
        if let Some(ref mut v) = overflow {
            v.push(u);
        } else if len < stack_buf.len() {
            stack_buf[len] = u;
            len += 1;
        } else {
            let mut v = Vec::with_capacity(len + 32);
            v.extend_from_slice(&stack_buf[..len]);
            v.push(u);
            overflow = Some(v);
        }
    }
    let slice: &[u16] = match overflow {
        Some(ref v) => v.as_slice(),
        None => &stack_buf[..len],
    };
    if slice.is_empty() {
        return;
    }
    set_col(&pipe.brush, col);
    let snapped = RectF::new(
        r.x.round(),
        r.y.round(),
        r.w.round().max(1.0),
        r.h.round().max(1.0),
    );
    let dr = to_d2d_rect(snapped);
    unsafe {
        pipe.ctx.DrawText(
            slice,
            fmt,
            &dr,
            &pipe.brush_base,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

pub(super) fn set_col(brush: &ID2D1SolidColorBrush, c: Rgba) {
    unsafe {
        brush.SetColor(&to_d2d_color(c));
    }
}

pub(super) fn to_d2d_color(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

pub(super) fn to_d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_device_lost_hr_covers_access_lost_and_driver_internal_error() {
        assert!(is_device_lost_hr(D2DERR_RECREATE_TARGET_HR));
        assert!(is_device_lost_hr(DXGI_ERROR_DEVICE_REMOVED_HR));
        assert!(is_device_lost_hr(DXGI_ERROR_DEVICE_RESET_HR));
        assert!(is_device_lost_hr(DXGI_ERROR_DRIVER_INTERNAL_ERROR_HR));
        assert!(is_device_lost_hr(DXGI_ERROR_ACCESS_LOST_HR));
        assert!(!is_device_lost_hr(0));
        assert!(!is_device_lost_hr(0x087A_0001u32 as i32)); // DXGI_STATUS_OCCLUDED
    }
}
