//! Monet-inspired palette for the workbench.
//!
//! The app is deliberately dark, but never black: every surface is a muted
//! blue-green, sage or warm grey drawn from the Water Lilies palette. Radii
//! stay in the 4–6 px range so the UI reads as a precision tool rather than a
//! toy.

use gpui_kit::component::Theme;
use gpui_kit::*;

pub const APP_BG: u32 = 0x16242C;
pub const STAGE_BG: u32 = 0x1B2C34;
pub const PANEL: u32 = 0x1E2D36;
pub const PANEL_RAISED: u32 = 0x283B43;
pub const CARD: u32 = 0x31474F;
pub const SIDEBAR: u32 = 0x19262E;
pub const BORDER: u32 = 0x3A5058;
pub const BORDER_STRONG: u32 = 0x4B656D;

pub const TEXT: u32 = 0xEEE8DB;
pub const TEXT_MUTED: u32 = 0xA9B8B5;
pub const TEXT_FAINT: u32 = 0x7E918F;

pub const PRIMARY: u32 = 0x86BDB7;
pub const PRIMARY_HOVER: u32 = 0x9CCFC9;
pub const PRIMARY_ACTIVE: u32 = 0x74A9A3;
pub const PRIMARY_FG: u32 = 0x0E1A1D;

pub const ROSE: u32 = 0xC9939A;
pub const SAGE: u32 = 0x93AC8C;
pub const LAVENDER: u32 = 0xAA9FC4;
pub const AMBER: u32 = 0xD8B27A;
pub const DANGER: u32 = 0xC97B70;
pub const SUCCESS: u32 = 0x93AC8C;
pub const WARNING: u32 = AMBER;

pub const CLIP_TEXT: u32 = SAGE;
pub const CLIP_PATH: u32 = LAVENDER;
pub const CLIP_BUTTON: u32 = ROSE;
pub const PLAYHEAD: u32 = 0xD08E92;

pub fn opaque(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn alpha(hex: u32, a: f32) -> Hsla {
    let c: Hsla = rgb(hex).into();
    Hsla { a, ..c }
}

pub fn install(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.background = opaque(APP_BG);
        theme.foreground = opaque(TEXT);
        theme.border = opaque(BORDER);
        theme.primary = opaque(PRIMARY);
        theme.primary_hover = opaque(PRIMARY_HOVER);
        theme.primary_active = opaque(PRIMARY_ACTIVE);
        theme.primary_foreground = opaque(PRIMARY_FG);
        theme.secondary = opaque(PANEL_RAISED);
        theme.secondary_hover = opaque(CARD);
        theme.secondary_active = opaque(PANEL);
        theme.secondary_foreground = opaque(TEXT);
        theme.muted = opaque(PANEL_RAISED);
        theme.muted_foreground = opaque(TEXT_MUTED);
        theme.accent = opaque(ROSE);
        theme.accent_foreground = opaque(PRIMARY_FG);
        theme.danger = opaque(DANGER);
        theme.danger_foreground = opaque(TEXT);
        theme.success = opaque(SUCCESS);
        theme.success_foreground = opaque(PRIMARY_FG);
        theme.warning = opaque(WARNING);
        theme.warning_foreground = opaque(PRIMARY_FG);
        theme.info = opaque(PRIMARY);
        theme.info_foreground = opaque(PRIMARY_FG);
        theme.popover = opaque(PANEL);
        theme.popover_foreground = opaque(TEXT);
        theme.input = opaque(BORDER);
        theme.colors.list = opaque(PANEL);
        theme.list_hover = opaque(PANEL_RAISED);
        theme.list_active = opaque(CARD);
        theme.list_active_border = opaque(PRIMARY);
        theme.selection = alpha(PRIMARY, 0.24);
        theme.ring = alpha(PRIMARY, 0.55);
        theme.caret = opaque(PRIMARY);
        theme.scrollbar = opaque(PANEL);
        theme.scrollbar_thumb = opaque(BORDER_STRONG);
        theme.scrollbar_thumb_hover = opaque(PRIMARY);
        theme.sidebar = opaque(SIDEBAR);
        theme.sidebar_accent = opaque(PANEL_RAISED);
        theme.sidebar_accent_foreground = opaque(TEXT);

        theme.radius = px(4.0);
        theme.radius_lg = px(6.0);
        theme.window_radius = px(6.0);
        theme.shadow = false;
        theme.focus_ring = false;
        theme.font_family = "Noto Sans CJK SC".into();
        theme.mono_font_family = "Noto Sans Mono".into();
        theme.font_size = px(13.0);
        theme.mono_font_size = px(12.0);
    });
}
