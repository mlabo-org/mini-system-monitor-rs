//! Apple HIG Liquid Glass design tokens and GPU-safe drawing primitives.
//!
//! Enforces strict separation between the translucent Liquid Glass control/chrome
//! layer (toolbars, segmented switches, pill badges, action buttons, preference
//! trays) and the calm, high-contrast content layer (system metrics, quota rows,
//! token summaries, detail tables), with full Light/Dark parity and concentric
//! corner radii (`R_inner = max(R_outer - padding, 4.0)`).

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Margin, Mesh, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, Vec2, epaint::Vertex,
};

pub const MAIN_CARD_RADIUS: f32 = 16.0;
pub const DETAIL_CARD_RADIUS: f32 = 14.0;
pub const CONTROL_TRAY_RADIUS: f32 = 12.0;
pub const CONTROL_TRAY_INSET: f32 = 3.0;
pub const DETAIL_CARD_PAD_X: i8 = 12;
pub const DETAIL_CARD_PAD_Y: i8 = 10;
pub const SCROLL_EDGE_FADE_HEIGHT: f32 = 14.0;

/// Computes an Apple HIG concentric inner corner radius from its parent radius
/// and inner inset/padding, clamping at `4.0` pt so small controls never become
/// sharp rectangles.
pub const fn concentric_radius(outer_radius: f32, padding: f32) -> f32 {
    let inner = outer_radius - padding;
    if inner > 4.0 { inner } else { 4.0 }
}

/// Builds a translucent `Color32` by fading alpha only while preserving the
/// source unmultiplied RGB, preventing muddy gray bands when fading over Light
/// Mode surfaces.
pub fn fade_alpha_only(rgb: [u8; 3], alpha: f32) -> Color32 {
    let clamped = alpha.clamp(0.0, 1.0);
    let alpha_u8 = (clamped * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], alpha_u8)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub canvas_rgb: [u8; 3],
    pub ambient_rgb: [u8; 3],
    pub ambient_top_alpha: f32,
    pub accent_green: Color32,
    pub panel_bg: Color32,
    pub panel_stroke: Color32,
    pub card_bg: Color32,
    pub card_elevated: Color32,
    pub card_stroke: Color32,
    pub card_specular_top: Color32,
    pub card_shadow: Color32,
    pub glass_fill: Color32,
    pub glass_fill_hover: Color32,
    pub glass_fill_active: Color32,
    pub glass_stroke: Color32,
    pub glass_stroke_active: Color32,
    pub glass_specular_top: Color32,
    pub glass_sheen_rgb: [u8; 3],
    pub glass_sheen_alpha: f32,
    pub track_bg: Color32,
    pub track_stroke: Color32,
    pub text_main: Color32,
    pub text_muted: Color32,
    pub text_subtle: Color32,
    pub codex_accent: Color32,
    pub antigravity_accent: Color32,
    pub token_accent: Color32,
    pub warning_amber: Color32,
    pub error_red: Color32,
    pub extreme_bg: Color32,
}

impl Palette {
    pub fn for_theme(theme: egui::Theme) -> Self {
        match theme {
            egui::Theme::Dark => Self {
                is_dark: true,
                // Dark Mode progression: Base (#14171D) -> Secondary (#1D2129) -> Elevated (#272C36)
                canvas_rgb: [20, 23, 29],
                ambient_rgb: [130, 180, 255],
                ambient_top_alpha: 0.08,
                accent_green: Color32::from_rgb(56, 214, 134),
                panel_bg: Color32::from_rgb(20, 23, 29),
                panel_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                card_bg: Color32::from_rgb(29, 33, 41),
                card_elevated: Color32::from_rgb(39, 44, 54),
                card_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                card_specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 58),
                card_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                glass_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                glass_fill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 32),
                glass_fill_active: Color32::from_rgba_unmultiplied(255, 255, 255, 48),
                glass_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 56),
                glass_stroke_active: Color32::from_rgba_unmultiplied(255, 255, 255, 96),
                glass_specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 108),
                glass_sheen_rgb: [255, 255, 255],
                glass_sheen_alpha: 0.11,
                track_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                track_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                text_main: Color32::from_rgb(242, 245, 249),
                text_muted: Color32::from_rgb(162, 172, 185),
                text_subtle: Color32::from_rgb(118, 128, 143),
                codex_accent: Color32::from_rgb(96, 168, 255),
                antigravity_accent: Color32::from_rgb(72, 212, 188),
                token_accent: Color32::from_rgb(248, 194, 86),
                warning_amber: Color32::from_rgb(244, 176, 68),
                error_red: Color32::from_rgb(252, 104, 98),
                extreme_bg: Color32::from_rgb(15, 18, 23),
            },
            egui::Theme::Light => Self {
                is_dark: false,
                // Crisp Apple cool-light canvas so frosted-white Liquid Glass controls lift cleanly
                canvas_rgb: [234, 239, 246],
                ambient_rgb: [255, 255, 255],
                ambient_top_alpha: 0.52,
                accent_green: Color32::from_rgb(22, 136, 74),
                panel_bg: Color32::from_rgb(234, 239, 246),
                panel_stroke: Color32::from_rgba_unmultiplied(24, 34, 48, 24),
                card_bg: Color32::from_rgb(249, 251, 254),
                card_elevated: Color32::from_rgb(241, 245, 250),
                card_stroke: Color32::from_rgba_unmultiplied(24, 34, 48, 28),
                card_specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 240),
                card_shadow: Color32::from_rgba_unmultiplied(20, 32, 52, 22),
                glass_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 186),
                glass_fill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 222),
                glass_fill_active: Color32::from_rgba_unmultiplied(255, 255, 255, 248),
                glass_stroke: Color32::from_rgba_unmultiplied(24, 34, 48, 36),
                glass_stroke_active: Color32::from_rgba_unmultiplied(0, 102, 214, 118),
                glass_specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
                glass_sheen_rgb: [255, 255, 255],
                glass_sheen_alpha: 0.42,
                track_bg: Color32::from_rgba_unmultiplied(24, 34, 48, 24),
                track_stroke: Color32::from_rgba_unmultiplied(24, 34, 48, 18),
                text_main: Color32::from_rgb(29, 29, 31),
                text_muted: Color32::from_rgb(78, 86, 98),
                text_subtle: Color32::from_rgb(106, 115, 128),
                codex_accent: Color32::from_rgb(0, 102, 214),
                antigravity_accent: Color32::from_rgb(14, 128, 112),
                token_accent: Color32::from_rgb(164, 102, 10),
                warning_amber: Color32::from_rgb(172, 100, 14),
                error_red: Color32::from_rgb(202, 46, 42),
                extreme_bg: Color32::from_rgb(245, 248, 252),
            },
        }
    }
}

/// Paints a vertical gradient strip that preserves unmultiplied RGB and fades
/// alpha only (`top_alpha` -> `bottom_alpha`).
pub fn paint_vertical_fade_strip(
    painter: &egui::Painter,
    rect: Rect,
    rgb: [u8; 3],
    top_alpha: f32,
    bottom_alpha: f32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let top = fade_alpha_only(rgb, top_alpha);
    let bottom = fade_alpha_only(rgb, bottom_alpha);
    let mut mesh = Mesh::default();
    let uv = Pos2::ZERO;
    mesh.vertices.push(Vertex {
        pos: rect.left_top(),
        uv,
        color: top,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_top(),
        uv,
        color: top,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_bottom(),
        uv,
        color: bottom,
    });
    mesh.vertices.push(Vertex {
        pos: rect.left_bottom(),
        uv,
        color: bottom,
    });
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Paints an edge-to-edge opaque window canvas matching `clear_color`, plus a
/// subtle unmultiplied-RGB top ambient sheen so glass controls read with depth
/// without ever leaking dark border bands in Light Mode.
pub fn paint_canvas_backdrop(painter: &egui::Painter, rect: Rect, palette: Palette) {
    painter.rect_filled(rect, 0.0, palette.panel_bg);
    let sheen_height = (rect.height() * 0.24).clamp(48.0, 96.0);
    let sheen_rect = Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), sheen_height));
    paint_vertical_fade_strip(
        painter,
        sheen_rect,
        palette.ambient_rgb,
        palette.ambient_top_alpha,
        0.0,
    );
}

/// Paints a calm, high-contrast content-layer surface with subtle outer lift,
/// hairline border, and crisp top specular rim.
pub fn paint_content_card(painter: &egui::Painter, rect: Rect, radius: f32, palette: Palette) {
    let shadow_rect = rect.translate(Vec2::new(0.0, 1.5));
    painter.rect_filled(shadow_rect, radius, palette.card_shadow);
    painter.rect_filled(rect, radius, palette.card_bg);

    // Subtle glass-like top highlight band kept strictly inside the rounded corners.
    let top_inset = radius.min(rect.width() * 0.35);
    let sheen_height = (rect.height() * 0.16).clamp(10.0, 22.0);
    let sheen_rect = Rect::from_min_max(
        Pos2::new(rect.left() + top_inset, rect.top() + 1.0),
        Pos2::new(
            rect.right() - top_inset,
            (rect.top() + sheen_height).min(rect.bottom()),
        ),
    );
    let sheen_alpha = if palette.is_dark { 0.04 } else { 0.35 };
    paint_vertical_fade_strip(
        painter,
        sheen_rect,
        palette.glass_sheen_rgb,
        sheen_alpha,
        0.0,
    );

    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, palette.card_stroke),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + top_inset, rect.top() + 1.0),
            Pos2::new(rect.right() - top_inset, rect.top() + 1.0),
        ],
        Stroke::new(1.0_f32, palette.card_specular_top),
    );
}

/// Paints an Apple HIG Liquid Glass control/chrome capsule (toolbars, segmented
/// controls, buttons, pills) with translucent fill, top-half liquid sheen,
/// glass edge stroke, and specular top rim.
pub fn paint_glass_surface(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    hovered: bool,
    active: bool,
    accent: Option<Color32>,
    palette: Palette,
) {
    let radius = radius.min(rect.height() * 0.5).min(rect.width() * 0.5);

    if active || hovered {
        let shadow_rect = rect.translate(Vec2::new(0.0, 1.0));
        painter.rect_filled(shadow_rect, radius, palette.card_shadow);
    }

    let fill = if active {
        palette.glass_fill_active
    } else if hovered {
        palette.glass_fill_hover
    } else {
        palette.glass_fill
    };
    painter.rect_filled(rect, radius, fill);

    if let Some(tint) = accent {
        let [r, g, b, _] = tint.to_srgba_unmultiplied();
        let tint_alpha = if active {
            if palette.is_dark { 0.22 } else { 0.14 }
        } else if hovered {
            if palette.is_dark { 0.12 } else { 0.08 }
        } else if palette.is_dark {
            0.08
        } else {
            0.05
        };
        painter.rect_filled(rect, radius, fade_alpha_only([r, g, b], tint_alpha));
    }

    // Upper-half specular sheen inside the capsule without clipping issues.
    let sheen_inset_x = radius.min(rect.width() * 0.35);
    let sheen_rect = Rect::from_min_max(
        Pos2::new(rect.left() + sheen_inset_x, rect.top() + 1.0),
        Pos2::new(
            rect.right() - sheen_inset_x,
            rect.top() + rect.height() * 0.38,
        ),
    );
    paint_vertical_fade_strip(
        painter,
        sheen_rect,
        palette.glass_sheen_rgb,
        if active {
            palette.glass_sheen_alpha * 1.15
        } else {
            palette.glass_sheen_alpha
        },
        0.0,
    );

    let border_color = match (active, accent) {
        (true, Some(tint)) => {
            let [r, g, b, _] = tint.to_srgba_unmultiplied();
            fade_alpha_only([r, g, b], if palette.is_dark { 0.65 } else { 0.55 })
        }
        (true, None) => palette.glass_stroke_active,
        (false, _) => palette.glass_stroke,
    };
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, border_color),
        StrokeKind::Inside,
    );

    // Crisp 1px top specular highlight characteristic of Liquid Glass.
    let highlight_inset = (radius * 0.72).min(rect.width() * 0.3);
    if rect.width() > highlight_inset * 2.0 + 4.0 {
        painter.line_segment(
            [
                Pos2::new(rect.left() + highlight_inset, rect.top() + 1.0),
                Pos2::new(rect.right() - highlight_inset, rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, palette.glass_specular_top),
        );
    }
}

/// Paints a soft top Scroll Edge Effect fade using the canvas base RGB so
/// scrolling content softens cleanly beneath glass headers in both Light and
/// Dark modes.
pub fn paint_scroll_edge_fade(painter: &egui::Painter, scroll_rect: Rect, palette: Palette) {
    let fade_rect = Rect::from_min_size(
        scroll_rect.left_top(),
        Vec2::new(
            scroll_rect.width(),
            SCROLL_EDGE_FADE_HEIGHT.min(scroll_rect.height()),
        ),
    );
    paint_vertical_fade_strip(painter, fade_rect, palette.canvas_rgb, 0.92, 0.0);
}

/// Paints a rounded progress track with a subtle recessed rim and highlighted
/// accent bar.
pub fn paint_glass_track(
    painter: &egui::Painter,
    rect: Rect,
    percent: f32,
    accent: Color32,
    palette: Palette,
) {
    let clamped = percent.clamp(0.0, 100.0) / 100.0;
    let bar_height = 5.0;
    let track = Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - bar_height),
        Vec2::new(rect.width(), bar_height),
    );
    let radius = bar_height * 0.5;
    painter.rect_filled(track, radius, palette.track_bg);
    painter.rect_stroke(
        track,
        radius,
        Stroke::new(0.75_f32, palette.track_stroke),
        StrokeKind::Inside,
    );

    let fill_width = track.width() * clamped;
    if fill_width > 0.5 {
        let fill = Rect::from_min_size(track.left_top(), Vec2::new(fill_width, track.height()));
        painter.rect_filled(fill, radius, accent);
        if fill_width > 6.0 {
            let rim = fade_alpha_only([255, 255, 255], if palette.is_dark { 0.34 } else { 0.45 });
            painter.line_segment(
                [
                    Pos2::new(fill.left() + radius, fill.top() + 1.0),
                    Pos2::new(fill.right() - radius, fill.top() + 1.0),
                ],
                Stroke::new(1.0_f32, rim),
            );
        }
    }
}

/// Draws an interactive Liquid Glass capsule button with consistent sizing,
/// hover feedback, optional selected highlight, and optional prominent accent
/// fill (reserved strictly for 1–2 primary actions per view).
#[allow(clippy::too_many_arguments)]
pub fn draw_glass_button(
    ui: &mut egui::Ui,
    label: &str,
    min_size: Vec2,
    font_size: f32,
    enabled: bool,
    selected: bool,
    prominent_fill: Option<Color32>,
    palette: Palette,
) -> egui::Response {
    let font_id = FontId::proportional(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id.clone(), palette.text_main);
    let desired = Vec2::new(
        (galley.size().x + 18.0).max(min_size.x),
        (galley.size().y + 8.0).max(min_size.y),
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(desired, sense);
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let radius = (rect.height() * 0.5).min(12.0);
        let hovered = enabled && response.hovered();

        if let Some(fill) = prominent_fill {
            let [r, g, b, _] = fill.to_srgba_unmultiplied();
            let base = if hovered {
                fade_alpha_only([r, g, b], 0.92)
            } else {
                fill
            };
            painter.rect_filled(rect, radius, base);
            let sheen_inset = (radius * 0.7).min(rect.width() * 0.25);
            let sheen_rect = Rect::from_min_max(
                Pos2::new(rect.left() + sheen_inset, rect.top() + 1.0),
                Pos2::new(rect.right() - sheen_inset, rect.center().y),
            );
            paint_vertical_fade_strip(&painter, sheen_rect, [255, 255, 255], 0.22, 0.0);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, fade_alpha_only([255, 255, 255], 0.35)),
                StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                font_id,
                Color32::WHITE,
            );
        } else {
            paint_glass_surface(
                &painter,
                rect,
                radius,
                hovered,
                selected,
                selected.then_some(palette.codex_accent),
                palette,
            );
            let text_color = if !enabled {
                palette.text_subtle
            } else {
                palette.text_main
            };
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                font_id,
                text_color,
            );
        }
    }

    response
}

/// Draws a compact, clean macOS-style vertical stepper (`▲` / `▼`) matching the
/// exact height of neighboring controls, with vector-centered triangles and no
/// heavy glass sheen so small controls stay crisp and level. Returns `+1`, `-1`,
/// or `0`.
pub fn draw_glass_stepper(
    ui: &mut egui::Ui,
    can_increment: bool,
    can_decrement: bool,
    tooltip_increment: &str,
    tooltip_decrement: &str,
    height: f32,
    palette: Palette,
) -> i8 {
    let width = 18.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let mid_y = rect.center().y;
    let top_rect = Rect::from_min_max(rect.left_top(), Pos2::new(rect.right(), mid_y));
    let bottom_rect = Rect::from_min_max(Pos2::new(rect.left(), mid_y), rect.right_bottom());

    let top_resp = ui
        .interact(
            top_rect,
            ui.make_persistent_id("glass_stepper_inc"),
            if can_increment {
                Sense::click()
            } else {
                Sense::hover()
            },
        )
        .on_hover_text(tooltip_increment);
    let top_resp = if can_increment {
        top_resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        top_resp
    };

    let bottom_resp = ui
        .interact(
            bottom_rect,
            ui.make_persistent_id("glass_stepper_dec"),
            if can_decrement {
                Sense::click()
            } else {
                Sense::hover()
            },
        )
        .on_hover_text(tooltip_decrement);
    let bottom_resp = if can_decrement {
        bottom_resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        bottom_resp
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let radius = 5.0_f32;
        painter.rect_filled(rect, radius, palette.card_bg);

        if can_increment && top_resp.hovered() {
            painter.rect_filled(
                top_rect,
                CornerRadius {
                    nw: radius as u8,
                    ne: radius as u8,
                    sw: 0,
                    se: 0,
                },
                palette.glass_fill_hover,
            );
        }
        if can_decrement && bottom_resp.hovered() {
            painter.rect_filled(
                bottom_rect,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: radius as u8,
                    se: radius as u8,
                },
                palette.glass_fill_hover,
            );
        }

        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, palette.glass_stroke),
            StrokeKind::Inside,
        );
        painter.line_segment(
            [
                Pos2::new(rect.left() + 1.0, mid_y),
                Pos2::new(rect.right() - 1.0, mid_y),
            ],
            Stroke::new(0.75_f32, palette.glass_stroke),
        );

        let half_w = 3.0_f32;
        let half_h = 2.0_f32;
        let up_c = Pos2::new(top_rect.center().x, top_rect.center().y + 0.25);
        let up_color = if can_increment {
            palette.text_main
        } else {
            palette.text_subtle
        };
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(up_c.x, up_c.y - half_h),
                Pos2::new(up_c.x + half_w, up_c.y + half_h),
                Pos2::new(up_c.x - half_w, up_c.y + half_h),
            ],
            up_color,
            Stroke::NONE,
        ));

        let dn_c = Pos2::new(bottom_rect.center().x, bottom_rect.center().y - 0.25);
        let dn_color = if can_decrement {
            palette.text_main
        } else {
            palette.text_subtle
        };
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(dn_c.x - half_w, dn_c.y - half_h),
                Pos2::new(dn_c.x + half_w, dn_c.y - half_h),
                Pos2::new(dn_c.x, dn_c.y + half_h),
            ],
            dn_color,
            Stroke::NONE,
        ));
    }

    if can_increment && top_resp.clicked() {
        1
    } else if can_decrement && bottom_resp.clicked() {
        -1
    } else {
        0
    }
}

/// Draws a single concentric segment inside a Liquid Glass segmented control.
pub fn draw_glass_segment_item(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    accent: Option<Color32>,
    radius: f32,
    palette: Palette,
) -> egui::Response {
    let font_id = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id.clone(), palette.text_main);
    let desired = Vec2::new((galley.size().x + 16.0).max(40.0), 22.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let hovered = response.hovered();
        if selected {
            paint_glass_surface(&painter, rect, radius, hovered, true, accent, palette);
        } else if hovered {
            painter.rect_filled(rect, radius, palette.glass_fill_hover);
        }
        let text_color = if selected || hovered {
            palette.text_main
        } else {
            palette.text_muted
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font_id,
            text_color,
        );
    }

    response
}

/// Draws a Liquid Glass chrome container tray (e.g. view-switcher bar or
/// preferences bar) with specular top edge and concentric inner margin.
pub fn draw_glass_tray(
    ui: &mut egui::Ui,
    radius: f32,
    margin: Margin,
    palette: Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let bg_idx = ui.painter().add(Shape::Noop);
    let response = egui::Frame::NONE
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        })
        .response;
    let rect = response.rect;
    let mut tray_shapes = Vec::new();
    collect_glass_tray_shapes(&mut tray_shapes, rect, radius, palette);
    ui.painter().set(bg_idx, Shape::Vec(tray_shapes));
}

fn collect_glass_tray_shapes(shapes: &mut Vec<Shape>, rect: Rect, radius: f32, palette: Palette) {
    let radius = radius.min(rect.height() * 0.5).min(rect.width() * 0.5);
    let shadow_rect = rect.translate(Vec2::new(0.0, 1.0));
    shapes.push(Shape::rect_filled(shadow_rect, radius, palette.card_shadow));
    shapes.push(Shape::rect_filled(rect, radius, palette.glass_fill));

    let sheen_inset_x = radius.min(rect.width() * 0.35);
    let sheen_rect = Rect::from_min_max(
        Pos2::new(rect.left() + sheen_inset_x, rect.top() + 1.0),
        Pos2::new(
            rect.right() - sheen_inset_x,
            rect.top() + rect.height() * 0.38,
        ),
    );
    if sheen_rect.width() > 0.0 && sheen_rect.height() > 0.0 {
        let top = fade_alpha_only(palette.glass_sheen_rgb, palette.glass_sheen_alpha * 0.85);
        let bottom = fade_alpha_only(palette.glass_sheen_rgb, 0.0);
        let mut mesh = Mesh::default();
        let uv = Pos2::ZERO;
        mesh.vertices.push(Vertex {
            pos: sheen_rect.left_top(),
            uv,
            color: top,
        });
        mesh.vertices.push(Vertex {
            pos: sheen_rect.right_top(),
            uv,
            color: top,
        });
        mesh.vertices.push(Vertex {
            pos: sheen_rect.right_bottom(),
            uv,
            color: bottom,
        });
        mesh.vertices.push(Vertex {
            pos: sheen_rect.left_bottom(),
            uv,
            color: bottom,
        });
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        shapes.push(Shape::mesh(mesh));
    }

    shapes.push(Shape::rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, palette.glass_stroke),
        StrokeKind::Inside,
    ));
    let highlight_inset = (radius * 0.7).min(rect.width() * 0.3);
    if rect.width() > highlight_inset * 2.0 + 4.0 {
        shapes.push(Shape::line_segment(
            [
                Pos2::new(rect.left() + highlight_inset, rect.top() + 1.0),
                Pos2::new(rect.right() - highlight_inset, rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, palette.glass_specular_top),
        ));
    }
}

/// Draws a calm content-layer card container for detail windows (replacing flat
/// `ui.group` / basic `Frame` boxes) with concentric radius and top specular
/// hairline.
pub fn draw_content_card_frame(
    ui: &mut egui::Ui,
    radius: f32,
    margin: Margin,
    palette: Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let bg_idx = ui.painter().add(Shape::Noop);
    let response = egui::Frame::NONE
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        })
        .response;
    let rect = response.rect;
    let mut card_shapes = Vec::new();
    collect_content_card_shapes(&mut card_shapes, rect, radius, palette);
    ui.painter().set(bg_idx, Shape::Vec(card_shapes));
}

fn collect_content_card_shapes(shapes: &mut Vec<Shape>, rect: Rect, radius: f32, palette: Palette) {
    let shadow_rect = rect.translate(Vec2::new(0.0, 1.5));
    shapes.push(Shape::rect_filled(shadow_rect, radius, palette.card_shadow));
    shapes.push(Shape::rect_filled(rect, radius, palette.card_bg));

    let top_inset = radius.min(rect.width() * 0.35);
    let sheen_height = (rect.height() * 0.14).clamp(10.0, 20.0);
    let sheen_rect = Rect::from_min_max(
        Pos2::new(rect.left() + top_inset, rect.top() + 1.0),
        Pos2::new(
            rect.right() - top_inset,
            (rect.top() + sheen_height).min(rect.bottom()),
        ),
    );
    if sheen_rect.width() > 0.0 && sheen_rect.height() > 0.0 {
        let top = fade_alpha_only(
            palette.glass_sheen_rgb,
            if palette.is_dark { 0.035 } else { 0.30 },
        );
        let bottom = fade_alpha_only(palette.glass_sheen_rgb, 0.0);
        let mut mesh = Mesh::default();
        let uv = Pos2::ZERO;
        mesh.vertices.push(Vertex {
            pos: sheen_rect.left_top(),
            uv,
            color: top,
        });
        mesh.vertices.push(Vertex {
            pos: sheen_rect.right_top(),
            uv,
            color: top,
        });
        mesh.vertices.push(Vertex {
            pos: sheen_rect.right_bottom(),
            uv,
            color: bottom,
        });
        mesh.vertices.push(Vertex {
            pos: sheen_rect.left_bottom(),
            uv,
            color: bottom,
        });
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        shapes.push(Shape::mesh(mesh));
    }

    shapes.push(Shape::rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, palette.card_stroke),
        StrokeKind::Inside,
    ));
    if rect.width() > top_inset * 2.0 + 4.0 {
        shapes.push(Shape::line_segment(
            [
                Pos2::new(rect.left() + top_inset, rect.top() + 1.0),
                Pos2::new(rect.right() - top_inset, rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, palette.card_specular_top),
        ));
    }
}

/// Applies Liquid Glass widget visuals (ComboBox, DragValue, popups, selection)
/// to an egui `Style` for both Dark and Light themes.
pub fn apply_widget_visuals(style: &mut egui::Style, palette: Palette) {
    let control_radius = CornerRadius::same(concentric_radius(CONTROL_TRAY_RADIUS, 4.0) as u8);
    let popup_radius = CornerRadius::same(DETAIL_CARD_RADIUS as u8);

    style.visuals.panel_fill = Color32::TRANSPARENT;
    style.visuals.window_fill = palette.card_bg;
    style.visuals.window_stroke = Stroke::new(1.0_f32, palette.glass_stroke);
    style.visuals.window_corner_radius = popup_radius;
    style.visuals.menu_corner_radius = popup_radius;
    style.visuals.extreme_bg_color = palette.extreme_bg;

    style.visuals.widgets.noninteractive.bg_fill = palette.card_bg;
    style.visuals.widgets.noninteractive.weak_bg_fill = palette.card_bg;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.card_stroke);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_muted);
    style.visuals.widgets.noninteractive.corner_radius = control_radius;

    style.visuals.widgets.inactive.bg_fill = palette.glass_fill;
    style.visuals.widgets.inactive.weak_bg_fill = palette.glass_fill;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.glass_stroke);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text_main);
    style.visuals.widgets.inactive.corner_radius = control_radius;

    style.visuals.widgets.hovered.bg_fill = palette.glass_fill_hover;
    style.visuals.widgets.hovered.weak_bg_fill = palette.glass_fill_hover;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.glass_stroke_active);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text_main);
    style.visuals.widgets.hovered.corner_radius = control_radius;

    style.visuals.widgets.active.bg_fill = palette.glass_fill_active;
    style.visuals.widgets.active.weak_bg_fill = palette.glass_fill_active;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.codex_accent);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text_main);
    style.visuals.widgets.active.corner_radius = control_radius;

    style.visuals.widgets.open.bg_fill = palette.glass_fill_active;
    style.visuals.widgets.open.weak_bg_fill = palette.glass_fill_active;
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.codex_accent);
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.text_main);
    style.visuals.widgets.open.corner_radius = control_radius;

    style.visuals.selection.bg_fill = {
        let [r, g, b, _] = palette.codex_accent.to_srgba_unmultiplied();
        fade_alpha_only([r, g, b], if palette.is_dark { 0.34 } else { 0.22 })
    };
    style.visuals.selection.stroke = Stroke::new(1.0_f32, palette.codex_accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concentric_radius_subtracts_padding_with_minimum_floor() {
        assert_eq!(concentric_radius(16.0, 6.0), 10.0);
        assert_eq!(concentric_radius(14.0, 6.0), 8.0);
        assert_eq!(concentric_radius(12.0, 3.0), 9.0);
        assert_eq!(concentric_radius(8.0, 6.0), 4.0);
        assert_eq!(concentric_radius(6.0, 10.0), 4.0);
    }

    #[test]
    fn fade_alpha_only_preserves_unmultiplied_rgb_without_dark_mud() {
        let light_canvas = Palette::for_theme(egui::Theme::Light).canvas_rgb;
        let half = fade_alpha_only(light_canvas, 0.5);
        let [r, g, b, a] = half.to_srgba_unmultiplied();
        assert!((i16::from(r) - i16::from(light_canvas[0])).abs() <= 2);
        assert!((i16::from(g) - i16::from(light_canvas[1])).abs() <= 2);
        assert!((i16::from(b) - i16::from(light_canvas[2])).abs() <= 2);
        assert!((i16::from(a) - 128).abs() <= 1);

        let zero = fade_alpha_only([255, 255, 255], 0.0);
        assert_eq!(zero.a(), 0);
        let full = fade_alpha_only([255, 255, 255], 1.5);
        assert_eq!(full, Color32::WHITE);
    }

    #[test]
    fn dark_mode_progresses_base_to_secondary_to_elevated() {
        let dark = Palette::for_theme(egui::Theme::Dark);
        let luma = |c: Color32| u16::from(c.r()) + u16::from(c.g()) + u16::from(c.b());
        assert!(luma(dark.panel_bg) < luma(dark.card_bg));
        assert!(luma(dark.card_bg) < luma(dark.card_elevated));
    }

    #[test]
    fn light_and_dark_palettes_maintain_high_text_contrast() {
        fn rel_luminance(c: Color32) -> f64 {
            let chan = |v: u8| {
                let s = f64::from(v) / 255.0;
                if s <= 0.03928 {
                    s / 12.92
                } else {
                    ((s + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
        }
        fn contrast_ratio(a: Color32, b: Color32) -> f64 {
            let la = rel_luminance(a);
            let lb = rel_luminance(b);
            let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
            (hi + 0.05) / (lo + 0.05)
        }

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let p = Palette::for_theme(theme);
            assert!(
                contrast_ratio(p.text_main, p.card_bg) >= 10.0,
                "main text contrast too low for {theme:?}"
            );
            assert!(
                contrast_ratio(p.text_muted, p.card_bg) >= 4.5,
                "muted text contrast too low for {theme:?}"
            );
            assert!(
                contrast_ratio(p.text_main, p.panel_bg) >= 10.0,
                "canvas text contrast too low for {theme:?}"
            );
        }
    }
}
