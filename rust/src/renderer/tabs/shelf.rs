use crate::state::{FileLockStatus, HitAction, IslandAppState, RectF, Rgba, SkinPalette};

use super::super::glyphs::draw_folder_glyph;
use super::super::{draw_text, fill_round, is_hovered, stroke_round, GpuPipeline};
use super::{amber_col, emerald_col, rose_col, sky_col};

pub(super) fn draw_shelf_tab(
    pipe: &GpuPipeline,
    state: &IslandAppState,
    body: RectF,
    pal: SkinPalette,
    alpha: f32,
    hits: &mut Vec<(RectF, HitAction)>,
) {
    let ctx = &pipe.ctx;
    let brush = &pipe.brush;
    let area = RectF::new(body.x, body.y, body.w, (body.h - 28.0).max(96.0));
    let mut locked_count = 0usize;
    let is_empty = state.shelf.items.is_empty();

    if is_empty {
        fill_round(ctx, brush, area, 14.0, pal.card_fill.mul_alpha(alpha));
        stroke_round(ctx, brush, area, 14.0, pal.card_border.mul_alpha(alpha), 1.2);
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "Kéo thả ảnh, PDF, Word từ máy vào thanh đảo này",
            RectF::new(area.x + 12.0, area.y + 30.0, area.w - 24.0, 22.0),
            pal.primary_text.mul_alpha(alpha),
        );
        draw_text(
            pipe,
            &pipe.formats.center_small,
            "Giữ 8 tệp • Chạm mở, Chuột phải copy lẻ, Quét khóa & Mở thư mục",
            RectF::new(area.x + 12.0, area.y + 54.0, area.w - 24.0, 20.0),
            pal.muted_text.mul_alpha(alpha),
        );
    } else {
        let cols = 4usize;
        let gap = 7.0;
        let card_w = (area.w - gap * (cols - 1) as f32) / cols as f32;
        let card_h = (area.h - gap) * 0.5;
        let em_c = emerald_col(pal.is_light, alpha);
        let rs_c = rose_col(pal.is_light, alpha);
        let am_c = amber_col(pal.is_light, alpha);
        let sk_c = sky_col(pal.is_light, alpha);

        for (i, item) in state.shelf.items.iter().take(8).enumerate() {
            let col = (i % cols) as f32;
            let row = (i / cols) as f32;
            let cr = RectF::new(
                area.x + col * (card_w + gap),
                area.y + row * (card_h + gap),
                card_w,
                card_h,
            );
            let is_locked = matches!(item.lock_status, FileLockStatus::Locked(_));
            if is_locked {
                locked_count += 1;
            }

            let del_hit = RectF::new(cr.right() - 18.0, cr.y, 18.0, 19.0);
            let loc_hit = RectF::new(cr.right() - 34.5, cr.y, 16.5, 19.0);
            let lock_r = RectF::new(cr.x + 6.0, cr.y + 35.5, cr.w - 12.0, 14.5);
            let del_hover = is_hovered(state, del_hit);
            let loc_hover = is_hovered(state, loc_hit);
            let lock_hover = is_locked && is_hovered(state, lock_r);
            let card_hover = is_hovered(state, cr) && !del_hover && !loc_hover;

            let fill_c = if is_locked {
                rs_c.with_alpha(if pal.is_light { 0.09 } else { 0.12 } * alpha)
            } else if card_hover {
                pal.tab_active_fill.mul_alpha(alpha)
            } else {
                pal.card_fill.mul_alpha(alpha)
            };
            let border_c = if is_locked {
                rs_c.mul_alpha(if lock_hover { 0.92 } else { 0.72 })
            } else if card_hover {
                pal.tab_active_border.mul_alpha(alpha)
            } else {
                pal.card_border.mul_alpha(alpha)
            };
            fill_round(ctx, brush, cr, 10.0, fill_c);
            stroke_round(
                ctx,
                brush,
                cr,
                10.0,
                border_c,
                if is_locked { 1.25 } else { 1.0 },
            );

            // Push full-card OpenFile FIRST so specific top-right / lock actions pushed later win!
            hits.push((cr, HitAction::OpenFile(i)));

            // Row 1: 4-char clamped EXT badge | Size | Folder locate | × delete
            let badge_col = match item.ext.as_str() {
                "PDF" => {
                    if pal.is_light {
                        Rgba::new(185, 28, 28, alpha)
                    } else {
                        Rgba::new(248, 113, 113, alpha)
                    }
                }
                "PNG" | "JPG" | "JPEG" | "WEBP" => em_c,
                "DOC" | "DOCX" => {
                    if pal.is_light {
                        Rgba::new(29, 78, 216, alpha)
                    } else {
                        Rgba::new(96, 165, 250, alpha)
                    }
                }
                "XLS" | "XLSX" | "CSV" => {
                    if pal.is_light {
                        Rgba::new(21, 128, 61, alpha)
                    } else {
                        Rgba::new(74, 222, 128, alpha)
                    }
                }
                "ZIP" | "RAR" | "7Z" => {
                    if pal.is_light {
                        Rgba::new(126, 34, 206, alpha)
                    } else {
                        Rgba::new(192, 132, 252, alpha)
                    }
                }
                _ => pal.secondary_text.mul_alpha(alpha),
            };
            let mut ext_short = crate::renderer::StackStr::<8>::new();
            for ch in item.ext.chars().take(4) {
                let _ = std::fmt::Write::write_char(&mut ext_short, ch);
            }
            let tag_r = RectF::new(cr.x + 5.5, cr.y + 4.2, 31.0, 14.2);
            fill_round(
                ctx,
                brush,
                tag_r,
                4.0,
                badge_col.with_alpha(if pal.is_light { 0.14 } else { 0.22 } * alpha),
            );
            draw_text(
                pipe,
                &pipe.formats.small_bold,
                ext_short.as_str(),
                tag_r,
                badge_col,
            );

            let size_r = RectF::new(cr.x + 37.5, cr.y + 4.2, (cr.w - 73.5).max(26.0), 14.2);
            let sz_txt = item.formatted_size();
            draw_text(
                pipe,
                &pipe.formats.micro_right,
                &sz_txt,
                size_r,
                pal.muted_text.mul_alpha(0.92 * alpha),
            );

            draw_folder_glyph(
                ctx,
                brush,
                &pipe.round_stroke,
                loc_hit.x + 8.0,
                cr.y + 11.5,
                if loc_hover {
                    sk_c
                } else {
                    pal.muted_text.mul_alpha(0.85 * alpha)
                },
            );
            hits.push((loc_hit, HitAction::RevealFile(i)));

            let del_r = RectF::new(cr.right() - 16.5, cr.y + 4.0, 13.5, 14.5);
            draw_text(
                pipe,
                &pipe.formats.small_bold,
                "×",
                del_r,
                if del_hover {
                    rs_c
                } else {
                    pal.muted_text.mul_alpha(alpha)
                },
            );
            hits.push((del_hit, HitAction::RemoveFile(i)));

            // Row 2: file name (15.5 DIP height preserves Vietnamese diacritics cleanly)
            draw_text(
                pipe,
                &pipe.formats.micro_lead,
                &item.file_name,
                RectF::new(cr.x + 6.0, cr.y + 19.2, cr.w - 12.0, 15.5),
                pal.primary_text.mul_alpha(alpha),
            );

            // Row 3: File Lock badge (clickable when Locked to inspect all locking apps!)
            let lock_buf;
            let (lock_text, lock_fg, lock_bg) = match &item.lock_status {
                FileLockStatus::Unscanned => (
                    "Chưa quét",
                    pal.muted_text.mul_alpha(0.92 * alpha),
                    pal.track_well
                        .mul_alpha(if pal.is_light { 0.45 } else { 0.55 } * alpha),
                ),
                FileLockStatus::Scanning => (
                    "Đang quét…",
                    am_c,
                    am_c.with_alpha(if pal.is_light { 0.14 } else { 0.20 } * alpha),
                ),
                FileLockStatus::Clean => (
                    "Sạch",
                    em_c,
                    em_c.with_alpha(if pal.is_light { 0.14 } else { 0.20 } * alpha),
                ),
                FileLockStatus::Locked(apps) => {
                    let app = apps.first().map(|s| s.as_str()).unwrap_or("App");
                    lock_buf = if apps.len() > 1 {
                        sfmt!(48, "Khóa: {} +{}", app, apps.len() - 1)
                    } else {
                        sfmt!(48, "Khóa: {}", app)
                    };
                    (
                        lock_buf.as_str(),
                        rs_c,
                        rs_c.with_alpha(
                            (if lock_hover { 0.28 } else if pal.is_light { 0.16 } else { 0.22 })
                                * alpha,
                        ),
                    )
                }
                FileLockStatus::Missing => (
                    "Tệp mất",
                    am_c,
                    am_c.with_alpha(if pal.is_light { 0.14 } else { 0.20 } * alpha),
                ),
                FileLockStatus::Error => (
                    "Lỗi quét",
                    rs_c,
                    rs_c.with_alpha(if pal.is_light { 0.14 } else { 0.22 } * alpha),
                ),
            };
            fill_round(ctx, brush, lock_r, 4.5, lock_bg);
            draw_text(
                pipe,
                &pipe.formats.micro_lead,
                lock_text,
                RectF::new(lock_r.x + 4.0, lock_r.y, lock_r.w - 8.0, lock_r.h),
                lock_fg,
            );
            if is_locked {
                hits.push((lock_r, HitAction::InspectLock(i)));
            }
        }
    }

    // Bottom bar (by = body.y + 120.0, h = 22.0)
    let by = body.y + 120.0;
    let count_buf = if locked_count > 0 {
        sfmt!(48, "{}/8 tệp • {} khóa", state.shelf.items.len(), locked_count)
    } else {
        sfmt!(48, "{}/8 tệp đang giữ", state.shelf.items.len())
    };
    draw_text(
        pipe,
        &pipe.formats.body_med,
        count_buf.as_str(),
        RectF::new(body.x, by, 180.0, 22.0),
        if locked_count > 0 {
            rose_col(pal.is_light, alpha)
        } else {
            pal.muted_text.mul_alpha(alpha)
        },
    );

    let btn_a = if is_empty { alpha * 0.45 } else { alpha };

    let clear_btn = RectF::new(body.right() - 62.0, by, 62.0, 22.0);
    let clr_hover = !is_empty && is_hovered(state, clear_btn);
    let rs_btn = rose_col(pal.is_light, btn_a);
    fill_round(
        ctx,
        brush,
        clear_btn,
        8.0,
        if clr_hover {
            rs_btn.with_alpha(0.18 * btn_a)
        } else {
            pal.card_fill.mul_alpha(btn_a)
        },
    );
    stroke_round(
        ctx,
        brush,
        clear_btn,
        8.0,
        if clr_hover {
            rs_btn.mul_alpha(0.65)
        } else {
            pal.card_border.mul_alpha(btn_a)
        },
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        "Xóa hết",
        clear_btn,
        rs_btn,
    );
    if !is_empty {
        hits.push((clear_btn, HitAction::ClearFiles));
    }

    let copy_btn = RectF::new(clear_btn.x - 88.0, by, 82.0, 22.0);
    let copy_hover = !is_empty && is_hovered(state, copy_btn);
    fill_round(
        ctx,
        brush,
        copy_btn,
        8.0,
        if copy_hover {
            pal.tab_active_fill.mul_alpha(btn_a)
        } else {
            pal.card_fill.mul_alpha(btn_a)
        },
    );
    stroke_round(
        ctx,
        brush,
        copy_btn,
        8.0,
        if copy_hover {
            pal.tab_active_border.mul_alpha(btn_a)
        } else {
            pal.card_border.mul_alpha(btn_a)
        },
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        "Copy tất cả",
        copy_btn,
        if copy_hover {
            pal.primary_text.mul_alpha(btn_a)
        } else {
            pal.secondary_text.mul_alpha(btn_a)
        },
    );
    if !is_empty {
        hits.push((copy_btn, HitAction::CopyAllFiles));
    }

    let scan_btn = RectF::new(copy_btn.x - 82.0, by, 76.0, 22.0);
    let scan_hover = !is_empty && is_hovered(state, scan_btn);
    let scanning = state.shelf_lock_scanning;
    let scan_tint = if scanning {
        amber_col(pal.is_light, btn_a)
    } else {
        sky_col(pal.is_light, btn_a)
    };
    fill_round(
        ctx,
        brush,
        scan_btn,
        8.0,
        if scanning {
            scan_tint.with_alpha(if pal.is_light { 0.16 } else { 0.22 } * btn_a)
        } else if scan_hover {
            pal.tab_active_fill.mul_alpha(btn_a)
        } else {
            pal.card_fill.mul_alpha(btn_a)
        },
    );
    stroke_round(
        ctx,
        brush,
        scan_btn,
        8.0,
        if scanning || scan_hover {
            scan_tint.mul_alpha(0.68)
        } else {
            pal.card_border.mul_alpha(btn_a)
        },
        1.0,
    );
    draw_text(
        pipe,
        &pipe.formats.center_small,
        if scanning { "Đang quét…" } else { "Quét khóa" },
        scan_btn,
        if scanning || scan_hover {
            scan_tint
        } else {
            pal.secondary_text.mul_alpha(btn_a)
        },
    );
    if !is_empty {
        hits.push((scan_btn, HitAction::ScanFileLocks));
    }
}
