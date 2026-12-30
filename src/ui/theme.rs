use egui::{
    Color32, CornerRadius, Frame, Margin, Pos2, Rect, Response, ScrollArea, Sense, Stroke, Style,
    TextEdit, Ui, Vec2, Visuals,
};
use crate::core::{NodeCategory, NodeType};

use crate::ui::icons::{UiIcon, ui_icon_image};

pub const BG_CANVAS: Color32 = Color32::from_rgb(0x11, 0x10, 0x0F);
pub const BG_WINDOW: Color32 = Color32::from_rgb(0x16, 0x15, 0x14);
pub const BG_CHROME: Color32 = Color32::from_rgb(0x16, 0x15, 0x14);
pub const BG_ACTIVITY_BAR: Color32 = Color32::from_rgb(0x1E, 0x1C, 0x1A);
pub const BG_TERMINAL_BODY: Color32 = Color32::from_rgb(0x14, 0x13, 0x12);
pub const BG_STATUS_BAR: Color32 = BG_CANVAS;
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x20, 0x1E, 0x1C);
pub const BG_SURFACE_HEADER: Color32 = Color32::from_rgb(0x28, 0x25, 0x22);
pub const BG_SURFACE_CARD: Color32 = Color32::from_rgb(0x23, 0x21, 0x1E);
pub const BG_WIDGET: Color32 = Color32::from_rgb(0x16, 0x15, 0x14);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x2A, 0x27, 0x24);
pub const BG_PRESSED: Color32 = Color32::from_rgb(0x33, 0x2F, 0x2B);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x26, 0x24, 0x21);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x35, 0x32, 0x2E);
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x4A, 0x45, 0x3F);
pub const WIDGET_OUTLINE: Color32 = Color32::from_rgb(0x38, 0x34, 0x30);
pub const NODE_BORDER: Color32 = Color32::from_rgb(0x33, 0x30, 0x2C);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF3, 0xEF, 0xEA);
pub const TEXT_INPUT: Color32 = Color32::from_rgb(0xE4, 0xE0, 0xDA);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xAC, 0xA6, 0x9E);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x7D, 0x77, 0x70);

pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xE8, 0x92, 0x2D);
pub const ACCENT_AMBER_HOVER: Color32 = Color32::from_rgb(0xF5, 0xA0, 0x3B);
pub const ACCENT_SOURCE: Color32 = Color32::from_rgb(0x58, 0xB9, 0x8D);
pub const ACCENT_PROCESSING: Color32 = Color32::from_rgb(0xD9, 0x70, 0x8A);
pub const ACCENT_OUTPUT: Color32 = Color32::from_rgb(0x6B, 0x9A, 0xD9);

pub const PORT_INPUT_COLOR: Color32 = Color32::from_rgb(0x6F, 0xA8, 0xE8);
pub const PORT_OUTPUT_COLOR: Color32 = Color32::from_rgb(0x58, 0xB9, 0x8D);
pub const WIRE_IDLE_COLOR: Color32 = Color32::from_rgb(0x82, 0xB6, 0xD8);
pub const WIRE_ACTIVE_COLOR: Color32 = Color32::from_rgb(0x9A, 0xD0, 0xF5);

pub const STOP_BTN_BG: Color32 = Color32::from_rgb(0x2C, 0x1B, 0x1A);
pub const STOP_BTN_HOVER_BG: Color32 = Color32::from_rgb(0x3A, 0x23, 0x21);
pub const STOP_BTN_BORDER: Color32 = Color32::from_rgb(0x63, 0x35, 0x31);
pub const STOP_BTN_HOVER_BORDER: Color32 = Color32::from_rgb(0x7D, 0x42, 0x3D);

pub const LOOP_ON_BG: Color32 = Color32::from_rgb(0x1B, 0x2E, 0x24);
pub const LOOP_ON_HOVER_BG: Color32 = Color32::from_rgb(0x24, 0x3D, 0x30);
pub const LOOP_ON_BORDER: Color32 = Color32::from_rgb(0x2F, 0x5E, 0x45);
pub const LOOP_ON_TEXT: Color32 = Color32::from_rgb(0x7E, 0xE0, 0xAC);

pub const STATUS_GREEN: Color32 = Color32::from_rgb(0x5A, 0xB8, 0x75);
pub const STATUS_YELLOW: Color32 = Color32::from_rgb(0xDF, 0xB2, 0x3B);
pub const STATUS_RED: Color32 = Color32::from_rgb(0xD9, 0x68, 0x5F);

pub const MENU_BG: Color32 = Color32::from_rgb(0x1E, 0x1D, 0x1B);
pub const MENU_BORDER: Color32 = Color32::from_rgb(0x3D, 0x39, 0x34);
pub const MENU_ITEM_HOVER: Color32 = Color32::from_rgb(0x2F, 0x2B, 0x27);
pub const MENU_ITEM_SELECTED: Color32 = Color32::from_rgb(0x38, 0x33, 0x2D);
pub const MENU_SEPARATOR: Color32 = Color32::from_rgb(0x30, 0x2D, 0x29);
pub const MENU_SHORTCUT_FG: Color32 = Color32::from_rgb(0x8D, 0x87, 0x7F);
pub const MENU_DISABLED_FG: Color32 = Color32::from_rgb(0x63, 0x5E, 0x58);
pub const CLOSE_BTN_HOVER_BG: Color32 = Color32::from_rgb(0x36, 0x25, 0x23);
pub const CLOSE_BTN_HOVER_FG: Color32 = Color32::from_rgb(0xF2, 0x9A, 0x94);
pub const WIN_CLOSE_RED: Color32 = Color32::from_rgb(0xE8, 0x11, 0x23);
pub const WIN_CLOSE_PRESSED: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);

/// Canvas node geometry constants (multiples of 5 for clean 100% default scale).
pub const NODE_DEFAULT_WIDTH: f32 = 230.0;
pub const NODE_MIN_WIDTH: f32 = 195.0;
pub const NODE_HEADER_HEIGHT: f32 = 30.0;
pub const NODE_PORT_ROW_HEIGHT: f32 = 18.0;
pub const NODE_FOOTER_HEIGHT: f32 = 10.0;
pub const PORT_RADIUS: f32 = 4.0;

/// Apply Phonoodle's Warm Obsidian & Amber-Gold visual theme to `egui::Context`.
pub fn apply_studio_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_WINDOW;
    visuals.window_fill = MENU_BG;
    visuals.extreme_bg_color = BG_WIDGET;
    visuals.faint_bg_color = BG_SURFACE;
    visuals.code_bg_color = BG_TERMINAL_BODY;
    visuals.window_stroke = Stroke::new(1.0, MENU_BORDER);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    visuals.selection.bg_fill = ACCENT_AMBER;
    visuals.selection.stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.slider_trailing_fill = true;

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = BG_WIDGET;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = BG_SURFACE_CARD;
    visuals.widgets.inactive.weak_bg_fill = BG_SURFACE_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_INPUT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = BG_PRESSED;
    visuals.widgets.active.weak_bg_fill = BG_PRESSED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x6B, 0x65, 0x5E));
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.widgets.open.bg_fill = BG_HOVER;
    visuals.widgets.open.weak_bg_fill = BG_HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x6B, 0x65, 0x5D));
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(10.0, 4.0);
    style.spacing.menu_margin = Margin::same(5);
    style.spacing.slider_width = 120.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        floating: true,
        floating_width: 6.0,
        floating_allocated_width: 0.0,
        bar_width: 7.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        handle_min_length: 24.0,
        foreground_color: true,
        dormant_handle_opacity: 0.0,
        dormant_background_opacity: 0.0,
        active_handle_opacity: 0.90,
        active_background_opacity: 0.0,
        interact_handle_opacity: 1.0,
        interact_background_opacity: 0.35,
        fade: egui::style::ScrollFadeStyle {
            strength: 0.0,
            size: 0.0,
        },
        ..egui::style::ScrollStyle::floating()
    };
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style);
}

#[must_use]
pub const fn category_color(cat: NodeCategory) -> Color32 {
    match cat {
        NodeCategory::Source => ACCENT_SOURCE,
        NodeCategory::Processing => ACCENT_PROCESSING,
        NodeCategory::Output => ACCENT_OUTPUT,
    }
}

#[must_use]
pub const fn node_accent_color(node_type: NodeType) -> Color32 {
    category_color(node_type.spec().category)
}

/// Style descriptor for `studio_button` matching Python QSS idle/hover/pressed/disabled states.
#[derive(Clone, Copy, Debug)]
pub struct ButtonStyle {
    pub idle_bg: Color32,
    pub hover_bg: Color32,
    pub pressed_bg: Color32,
    pub idle_border: Color32,
    pub hover_border: Color32,
    pub idle_fg: Color32,
    pub hover_fg: Color32,
    pub padding: Vec2,
    pub min_size: Vec2,
    pub corner: u8,
    pub enabled: bool,
}

/// Native `egui::Button` with explicit idle/hover/pressed visuals matching Python Qt stylesheets.
pub fn studio_button<'a>(
    ui: &mut Ui,
    st: ButtonStyle,
    atoms: impl egui::IntoAtoms<'a>,
) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = st.padding;
        let cr = CornerRadius::same(st.corner);
        let stroke = |c: Color32| {
            if c == Color32::TRANSPARENT {
                Stroke::NONE
            } else {
                Stroke::new(1.0, c)
            }
        };
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.bg_fill = st.idle_bg;
        w.inactive.weak_bg_fill = st.idle_bg;
        w.inactive.bg_stroke = stroke(st.idle_border);
        w.inactive.fg_stroke = Stroke::new(1.0, st.idle_fg);
        w.inactive.corner_radius = cr;
        w.hovered.bg_fill = st.hover_bg;
        w.hovered.weak_bg_fill = st.hover_bg;
        w.hovered.bg_stroke = stroke(st.hover_border);
        w.hovered.fg_stroke = Stroke::new(1.0, st.hover_fg);
        w.hovered.corner_radius = cr;
        w.active.bg_fill = st.pressed_bg;
        w.active.weak_bg_fill = st.pressed_bg;
        w.active.bg_stroke = stroke(st.hover_border);
        w.active.fg_stroke = Stroke::new(1.0, st.hover_fg);
        w.active.corner_radius = cr;
        w.noninteractive.bg_fill = st.idle_bg;
        w.noninteractive.weak_bg_fill = st.idle_bg;
        w.noninteractive.bg_stroke = stroke(st.idle_border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, st.idle_fg);
        w.noninteractive.corner_radius = cr;
        let resp = ui.add_enabled(
            st.enabled,
            egui::Button::new(atoms)
                .min_size(st.min_size)
                .corner_radius(cr),
        );
        if st.enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    })
    .inner
}

/// Custom Python-matched `QCheckBox` with 14x14 rounded box, hover border `#6B655E`, amber checked
/// state, white check mark, and zero orange outline when click-and-held.
pub fn studio_checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    label: &str,
    font_sz: f32,
    scale: f32,
) -> Response {
    let scale = scale.clamp(0.15, 2.5);
    let box_sz = (12.0 * scale).max(3.0);
    let gap = (6.0 * scale).max(1.5);
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(font_sz),
        TEXT_SECONDARY,
    );
    let total_w = (box_sz + gap + galley.size().x + 2.0 * scale).max(box_sz + 4.0 * scale);
    let total_h = (16.0 * scale).max(galley.size().y);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click());

    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }

    let hovered = resp.hovered();
    let ind_rect = Rect::from_center_size(
        Pos2::new(rect.left() + box_sz * 0.5, rect.center().y),
        Vec2::splat(box_sz),
    );
    let (fill, border_col) = if *checked {
        (
            if hovered { ACCENT_AMBER_HOVER } else { ACCENT_AMBER },
            ACCENT_AMBER_HOVER,
        )
    } else {
        (
            Color32::from_rgb(0x17, 0x16, 0x15),
            if hovered {
                Color32::from_rgb(0x6B, 0x65, 0x5E)
            } else {
                Color32::from_rgb(0x44, 0x40, 0x3B)
            },
        )
    };
    let box_cr = (3.0 * scale).round().clamp(1.0, 4.0) as u8;
    ui.painter()
        .rect_filled(ind_rect, CornerRadius::same(box_cr), fill);
    ui.painter().rect_stroke(
        ind_rect,
        CornerRadius::same(box_cr),
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );
    if *checked {
        let p0 = Pos2::new(ind_rect.left() + box_sz * 0.22, ind_rect.top() + box_sz * 0.52);
        let p1 = Pos2::new(ind_rect.left() + box_sz * 0.43, ind_rect.top() + box_sz * 0.74);
        let p2 = Pos2::new(ind_rect.left() + box_sz * 0.79, ind_rect.top() + box_sz * 0.28);
        ui.painter().line_segment(
            [p0, p1],
            Stroke::new((1.8 * scale).max(0.9), Color32::WHITE),
        );
        ui.painter().line_segment(
            [p1, p2],
            Stroke::new((1.8 * scale).max(0.9), Color32::WHITE),
        );
    }
    let text_col = if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY };
    ui.painter().text(
        Pos2::new(ind_rect.right() + gap, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(font_sz),
        text_col,
    );
    let label_owned = label.to_owned();
    let is_checked = *checked;
    resp.widget_info(move || {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, is_checked, &label_owned)
    });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Custom Python-matched horizontal `QSlider`: 4px dark groove, solid amber `#E8922D` sub-page,
/// and solid white `#FFFFFF` circular handle.
pub fn studio_slider(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    width: f32,
    scale: f32,
) -> Response {
    let scale = scale.clamp(0.15, 2.5);
    let h = (16.0 * scale).max(4.0);
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(width.max(12.0 * scale), h), Sense::click_and_drag());
    let span = (max - min).max(1e-6);
    let r_handle = (5.0 * scale).clamp(1.6, 8.0);
    let track_left = rect.left() + r_handle;
    let track_right = (rect.right() - r_handle).max(track_left + 2.0);
    let track_w = track_right - track_left;

    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let frac = ((pos.x - track_left) / track_w).clamp(0.0, 1.0);
        let next = (min + frac * span).clamp(min, max);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            resp.mark_changed();
        }
    }

    let frac = ((*value - min) / span).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let groove_h = (3.5 * scale).clamp(1.2, 5.5);
    let groove_rect = Rect::from_min_max(
        Pos2::new(track_left, cy - groove_h * 0.5),
        Pos2::new(track_right, cy + groove_h * 0.5),
    );
    ui.painter().rect_filled(
        groove_rect,
        CornerRadius::same(2),
        Color32::from_rgb(0x2E, 0x2B, 0x28),
    );

    let handle_x = track_left + frac * track_w;
    if frac > 0.0 {
        let sub_rect = Rect::from_min_max(
            groove_rect.min,
            Pos2::new(handle_x, groove_rect.max.y),
        );
        ui.painter()
            .rect_filled(sub_rect, CornerRadius::same(2), ACCENT_AMBER);
    }
    if resp.hovered() || resp.dragged() {
        ui.painter().circle_filled(
            Pos2::new(handle_x, cy),
            r_handle + 2.5,
            Color32::from_rgba_unmultiplied(0xE8, 0x92, 0x2D, 0x45),
        );
    }
    ui.painter()
        .circle_filled(Pos2::new(handle_x, cy), r_handle, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Modern IDE-style menu row (clean left icon/check gutter, left label, right-aligned shortcut
/// or submenu chevron, rounded pill hover highlight).
pub struct MenuItem<'a> {
    label: &'a str,
    icon: Option<UiIcon>,
    shortcut: Option<&'a str>,
    checked: Option<bool>,
    submenu: bool,
    enabled: bool,
    gutter: bool,
}

impl<'a> MenuItem<'a> {
    #[must_use]
    pub const fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            shortcut: None,
            checked: None,
            submenu: false,
            enabled: true,
            gutter: true,
        }
    }

    #[must_use]
    pub const fn icon(mut self, icon: UiIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub const fn shortcut(mut self, shortcut: &'a str) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    #[must_use]
    pub const fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    #[must_use]
    pub const fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }

    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[must_use]
    pub const fn gutter(mut self, gutter: bool) -> Self {
        self.gutter = gutter;
        self
    }

    pub fn ui(self, ui: &mut Ui) -> Response {
        let w = ui.available_width().max(110.0);
        let h = 26.0;
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
        let submenu_open = self.submenu
            && egui::containers::menu::MenuState::from_ui(ui, |s, _| {
                s.open_item == Some(egui::containers::menu::SubMenu::id_from_widget_id(resp.id))
            });
        let hovered = self.enabled && (resp.hovered() || submenu_open);

        if hovered {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(5), MENU_ITEM_HOVER);
        }

        let fg = if !self.enabled {
            MENU_DISABLED_FG
        } else if hovered {
            Color32::WHITE
        } else {
            TEXT_INPUT
        };
        let right_fg = if !self.enabled {
            MENU_DISABLED_FG
        } else if hovered {
            Color32::from_rgb(0xD8, 0xD2, 0xC9)
        } else {
            MENU_SHORTCUT_FG
        };

        let cy = rect.center().y;
        let label_x = if self.gutter {
            let icon_x = rect.left() + 17.0;
            if self.checked == Some(true) {
                let p0 = Pos2::new(icon_x - 4.5, cy + 0.5);
                let p1 = Pos2::new(icon_x - 1.5, cy + 3.5);
                let p2 = Pos2::new(icon_x + 4.5, cy - 3.0);
                let ck_col = if self.enabled { ACCENT_AMBER } else { MENU_DISABLED_FG };
                ui.painter().line_segment([p0, p1], Stroke::new(1.6, ck_col));
                ui.painter().line_segment([p1, p2], Stroke::new(1.6, ck_col));
            } else if let Some(ic) = self.icon {
                let ic_rect = Rect::from_center_size(Pos2::new(icon_x, cy), Vec2::splat(14.0));
                let mut img = ui_icon_image(ic, 14.0);
                if !self.enabled {
                    img = img.tint(Color32::from_gray(115));
                }
                img.paint_at(ui, ic_rect);
            }
            rect.left() + 33.0
        } else {
            rect.left() + 10.0
        };

        let right_edge = rect.right() - 10.0;
        let mut right_reserve = 10.0;
        if self.submenu {
            let stroke = Stroke::new(1.3, right_fg);
            let p0 = Pos2::new(right_edge - 5.0, cy - 3.5);
            let p1 = Pos2::new(right_edge - 1.0, cy);
            let p2 = Pos2::new(right_edge - 5.0, cy + 3.5);
            ui.painter().line_segment([p0, p1], stroke);
            ui.painter().line_segment([p1, p2], stroke);
            right_reserve = 20.0;
        } else if let Some(sc) = self.shortcut {
            let sc_w = paint_shortcut_keycaps(ui, sc, right_edge, cy, self.enabled, hovered);
            right_reserve = sc_w + 26.0;
        }

        let label_clip = Rect::from_min_max(
            Pos2::new(label_x, rect.top()),
            Pos2::new((rect.right() - right_reserve).max(label_x + 20.0), rect.bottom()),
        );
        let (lgalley, l_truncated) = layout_elided_line(
            ui,
            self.label,
            egui::FontId::proportional(12.5),
            fg,
            label_clip.width(),
        );
        let lpos = Pos2::new(label_x, cy - lgalley.size().y * 0.5);
        ui.painter().with_clip_rect(label_clip).galley(lpos, lgalley, fg);

        let lbl_owned = self.label.to_owned();
        let enabled = self.enabled;
        resp.widget_info(move || {
            egui::WidgetInfo::labeled(egui::Role::Button, enabled, &lbl_owned)
        });
        let mut resp = if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        };
        if l_truncated {
            resp = resp.on_hover_text(self.label);
        }
        resp
    }
}

fn split_shortcut_tokens(sc: &str) -> Vec<&str> {
    if let Some(prefix) = sc.strip_suffix("++") {
        let mut parts: Vec<&str> = prefix.split('+').filter(|s| !s.is_empty()).collect();
        parts.push("+");
        return parts;
    }
    sc.split('+').filter(|s| !s.is_empty()).collect()
}

fn paint_shortcut_keycaps(
    ui: &Ui,
    sc: &str,
    right_edge: f32,
    cy: f32,
    enabled: bool,
    hovered: bool,
) -> f32 {
    let tokens = split_shortcut_tokens(sc);
    if tokens.is_empty() {
        return 0.0;
    }
    let key_fg = if !enabled {
        MENU_DISABLED_FG
    } else if hovered {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xD2, 0xCC, 0xC4)
    };
    let key_bg = if !enabled {
        Color32::from_rgb(0x1D, 0x1B, 0x19)
    } else if hovered {
        Color32::from_rgb(0x36, 0x32, 0x2E)
    } else {
        Color32::from_rgb(0x28, 0x25, 0x22)
    };
    let key_border = if !enabled {
        Color32::from_rgb(0x2D, 0x2A, 0x27)
    } else if hovered {
        Color32::from_rgb(0x56, 0x50, 0x49)
    } else {
        Color32::from_rgb(0x41, 0x3C, 0x37)
    };

    let mut caps = Vec::with_capacity(tokens.len());
    for tok in tokens {
        let galley = ui
            .painter()
            .layout_no_wrap(tok.to_owned(), egui::FontId::proportional(10.5), key_fg);
        let cap_w = (galley.size().x + 9.0).max(18.0);
        caps.push((galley, cap_w));
    }

    let gap = 4.0;
    let total_w: f32 = caps.iter().map(|(_, w)| *w).sum::<f32>()
        + gap * caps.len().saturating_sub(1) as f32;
    let mut cursor_x = right_edge;
    for (galley, cap_w) in caps.into_iter().rev() {
        let cap_rect = Rect::from_min_size(
            Pos2::new(cursor_x - cap_w, cy - 8.5),
            Vec2::new(cap_w, 17.0),
        );
        ui.painter()
            .rect_filled(cap_rect, CornerRadius::same(4), key_bg);
        ui.painter().rect_stroke(
            cap_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, key_border),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            Pos2::new(
                cap_rect.center().x - galley.size().x * 0.5,
                cap_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            key_fg,
        );
        cursor_x -= cap_w + gap;
    }
    total_w
}

/// Thin horizontal separator line matching Antigravity / VS Code popup menus.
pub fn studio_menu_separator(ui: &mut Ui) {
    let w = ui.available_width().max(60.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 9.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 8.0, rect.center().y),
            Pos2::new(rect.right() - 8.0, rect.center().y),
        ],
        Stroke::new(1.0, MENU_SEPARATOR),
    );
}

/// Lays out single-line text clamped to `max_width` (`max_rows = 1`, `break_anywhere = true`)
/// and reports `(galley, is_truncated)`.
#[must_use]
pub fn layout_elided_line(
    ui: &Ui,
    text: &str,
    font_id: egui::FontId,
    color: Color32,
    max_width: f32,
) -> (std::sync::Arc<egui::Galley>, bool) {
    let max_w = max_width.max(12.0);
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let truncated = galley.elided || galley.rect.width() > max_w + 0.5;
    (galley, truncated)
}

/// Renders single-line elided text in `ui` and displays `hover_text` on hover whenever
/// truncated (or whenever `always_hover` is `true`).
pub fn studio_truncated_label(
    ui: &mut Ui,
    text: &str,
    font_id: egui::FontId,
    color: Color32,
    hover_text: Option<&str>,
    always_hover: bool,
) -> egui::Response {
    let max_w = ui.available_width().max(12.0);
    let (galley, truncated) = layout_elided_line(ui, text, font_id, color, max_w);
    let sz = Vec2::new(galley.size().x.min(max_w), galley.size().y.max(14.0));
    let (rect, mut resp) = ui.allocate_exact_size(sz, Sense::hover());
    let clip = rect.intersect(ui.clip_rect());
    let pos = Pos2::new(rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter().with_clip_rect(clip).galley(pos, galley, color);
    let owned = text.to_owned();
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &owned));
    if truncated || always_hover {
        let tip = hover_text.unwrap_or(text);
        if !tip.is_empty() {
            resp = resp.on_hover_text(tip);
        }
    }
    resp
}

/// Custom Python-matched `_FloatingComboPopup`: `#1E1D1B` / `#3D3934` rounded floating menu,
/// optional `"Filter..."` box (>7 items), comfortable 26px pill rows, and right check mark.
#[allow(clippy::too_many_arguments)]
pub fn studio_combo_box(
    ui: &mut Ui,
    _id_key: &str,
    selected_label: &str,
    items: &[String],
    selected_idx: Option<usize>,
    filter_buf: &mut String,
    width: f32,
    font_sz: f32,
    scale: f32,
) -> Option<usize> {
    let scale = scale.clamp(0.15, 2.5);
    let btn_h = (19.0 * scale).clamp(5.0, 28.0);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(width.max(16.0 * scale), btn_h), Sense::click());
    let popup_id = egui::Popup::default_response_id(&resp);
    let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);

    if resp.clicked() {
        filter_buf.clear();
    }
    let hovered = resp.hovered();
    let border_col = if is_open {
        ACCENT_AMBER
    } else if hovered {
        Color32::from_rgb(0x6B, 0x65, 0x5D)
    } else {
        WIDGET_OUTLINE
    };
    let cr = (5.0 * scale).round().clamp(1.0, 5.0) as u8;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(cr), BG_WIDGET);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(cr),
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );

    let chevron_sz = (10.5 * scale).clamp(3.5, 15.0);
    let chev_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 9.5 * scale, rect.center().y),
        Vec2::splat(chevron_sz),
    );
    ui_icon_image(UiIcon::ChevronDown, chevron_sz).paint_at(ui, chev_rect);

    let label_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 7.0 * scale, rect.top() + 0.5),
        Pos2::new((chev_rect.left() - 3.5 * scale).max(rect.left() + 7.0 * scale + 4.0), rect.bottom() - 0.5),
    );
    let (galley, combo_truncated) = layout_elided_line(
        ui,
        selected_label,
        egui::FontId::proportional(font_sz),
        TEXT_INPUT,
        label_rect.width(),
    );
    let text_pos = Pos2::new(
        label_rect.left(),
        label_rect.center().y - galley.size().y * 0.5,
    );
    ui.painter()
        .with_clip_rect(label_rect)
        .galley(text_pos, galley, TEXT_INPUT);

    let sel_owned = selected_label.to_owned();
    let mut resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if combo_truncated {
        resp = resp.on_hover_text(selected_label);
    }
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &sel_owned));

    let mut picked = None;
    let popup_w = width.max(220.0);
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(3.0)
        .width(popup_w)
        .frame(
            Frame::NONE
                .fill(MENU_BG)
                .stroke(Stroke::new(1.0, MENU_BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(5)),
        )
        .show(|ui| {
            ui.set_width((popup_w - 10.0).max(120.0));
            if items.len() > 7 {
                let te_frame = Frame::NONE
                    .fill(BG_WIDGET)
                    .stroke(Stroke::new(1.0, BORDER_STRONG))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(8, 4));
                te_frame.show(ui, |ui| {
                    ui.add(
                        TextEdit::singleline(filter_buf)
                            .hint_text("Filter...")
                            .frame(Frame::NONE)
                            .font(egui::FontId::proportional(11.5))
                            .text_color(TEXT_INPUT)
                            .desired_width(ui.available_width()),
                    );
                });
                ui.add_space(4.0);
            }

            let needle = filter_buf.trim().to_ascii_lowercase();
            ui.scope(|ui| {
                let w = &mut ui.visuals_mut().widgets;
                w.inactive.fg_stroke.color = Color32::WHITE;
                w.hovered.fg_stroke.color = Color32::WHITE;
                w.active.fg_stroke.color = Color32::WHITE;
                let s = &mut ui.spacing_mut().scroll;
                s.floating = false;
                s.bar_width = 6.0;
                s.bar_inner_margin = 4.0;
                s.bar_outer_margin = 2.0;
                s.dormant_handle_opacity = 0.55;
                s.active_handle_opacity = 0.90;
                s.interact_handle_opacity = 1.0;
                ScrollArea::vertical()
                    .max_height(190.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (idx, item) in items.iter().enumerate() {
                            if !needle.is_empty() && !item.to_ascii_lowercase().contains(&needle) {
                                continue;
                            }
                            let row_w = ui.available_width().max(120.0);
                            let (row_r, row_resp) =
                                ui.allocate_exact_size(Vec2::new(row_w, 26.0), Sense::click());
                            let is_sel = selected_idx == Some(idx);
                            let is_hov = row_resp.hovered();
                            let bg = match (is_sel, is_hov) {
                                (true, true) => MENU_ITEM_SELECTED,
                                (true, false) => MENU_ITEM_HOVER,
                                (false, true) => MENU_ITEM_HOVER,
                                (false, false) => Color32::TRANSPARENT,
                            };
                            if bg != Color32::TRANSPARENT {
                                ui.painter().rect_filled(row_r, CornerRadius::same(5), bg);
                            }
                            let right_pad = if is_sel { 24.0 } else { 10.0 };
                            let text_clip = Rect::from_min_max(
                                Pos2::new(row_r.left() + 10.0, row_r.top()),
                                Pos2::new(row_r.right() - right_pad, row_r.bottom()),
                            );
                            let row_fg = if is_hov || is_sel {
                                Color32::WHITE
                            } else {
                                TEXT_INPUT
                            };
                            let (rgalley, row_truncated) = layout_elided_line(
                                ui,
                                item,
                                egui::FontId::proportional(12.0),
                                row_fg,
                                text_clip.width().max(20.0),
                            );
                            let rpos = Pos2::new(
                                text_clip.left(),
                                text_clip.center().y - rgalley.size().y * 0.5,
                            );
                            ui.painter().with_clip_rect(text_clip).galley(rpos, rgalley, row_fg);

                            if is_sel {
                                let cx = row_r.right() - 12.0;
                                let cy = row_r.center().y;
                                let p0 = Pos2::new(cx - 4.0, cy + 0.5);
                                let p1 = Pos2::new(cx - 1.5, cy + 3.0);
                                let p2 = Pos2::new(cx + 4.0, cy - 2.5);
                                ui.painter().line_segment([p0, p1], Stroke::new(1.5, ACCENT_AMBER));
                                ui.painter().line_segment([p1, p2], Stroke::new(1.5, ACCENT_AMBER));
                            }

                            let item_owned = item.clone();
                            let mut row_resp = row_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if row_truncated {
                                row_resp = row_resp.on_hover_text(item);
                            }
                            row_resp.widget_info(move || {
                                egui::WidgetInfo::selected(egui::Role::Button, true, is_sel, &item_owned)
                            });
                            if row_resp.clicked() {
                                picked = Some(idx);
                                ui.close();
                            }
                        }
                    });
            });
        });

    picked
}
