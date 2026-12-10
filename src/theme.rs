use chrono::{DateTime, Datelike, Local, Timelike};
use iced::theme::Palette;
use iced::{Color, Theme};

const BASE_HUE: f64 = 0.38;
const SAT_MAX: f64 = 0.55;

pub struct M3 {
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub surface: Color,
    pub surface_container: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub error: Color,
    pub error_container: Color,
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [u8; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (i as i32) % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let lerp = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    [lerp(a[0], b[0]), lerp(a[1], b[1]), lerp(a[2], b[2])]
}

fn relative_luminance(c: [u8; 3]) -> f64 {
    fn channel(v: u8) -> f64 {
        let v = v as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(c[0]) + 0.7152 * channel(c[1]) + 0.0722 * channel(c[2])
}

fn on_color(bg: [u8; 3]) -> [u8; 3] {
    let l = relative_luminance(bg);
    let contrast_white = 1.05 / (l + 0.05);
    let contrast_black = (l + 0.05) / 0.05;
    if contrast_white >= contrast_black {
        [255, 255, 255]
    } else {
        [0x1f, 0x1f, 0x1f]
    }
}

fn primary_rgb(now: DateTime<Local>) -> [u8; 3] {
    let sec = (now.hour() * 3600 + now.minute() * 60 + now.second()) as f64;
    let daylight = 1.0 - ((sec / 86400.0) - 0.5).abs() * 2.0;
    let season_shift = match now.month() {
        3..=5 => -0.04,
        6..=8 => 0.0,
        9..=11 => -0.06,
        _ => 0.05,
    };
    let hue = (BASE_HUE + season_shift).rem_euclid(1.0);
    let val = (0.14 + daylight * 0.38).clamp(0.08, 0.90);
    hsv_to_rgb(hue, SAT_MAX, val)
}

fn to_color(c: [u8; 3]) -> Color {
    Color::from_rgb8(c[0], c[1], c[2])
}

pub fn palette_now() -> M3 {
    let primary = primary_rgb(Local::now());
    let on_primary = on_color(primary);
    let primary_container = mix(primary, [255, 255, 255], 0.75);
    let on_primary_container = mix(primary, [0, 0, 0], 0.55);

    M3 {
        primary: to_color(primary),
        on_primary: to_color(on_primary),
        primary_container: to_color(primary_container),
        on_primary_container: to_color(on_primary_container),
        surface: to_color([0xf8, 0xfa, 0xfd]),
        surface_container: to_color([0xee, 0xf2, 0xf8]),
        on_surface: to_color([0x1b, 0x1c, 0x1e]),
        on_surface_variant: to_color([0x44, 0x47, 0x4e]),
        outline: to_color([0x74, 0x77, 0x7f]),
        error: to_color([0xb3, 0x26, 0x1e]),
        error_container: to_color([0xf9, 0xde, 0xdc]),
    }
}

pub fn iced_theme(m: &M3) -> Theme {
    Theme::custom(
        "Norrsken M3".to_string(),
        Palette {
            background: m.surface,
            text: m.on_surface,
            primary: m.primary,
            success: m.primary,
            danger: m.error,
        },
    )
}
