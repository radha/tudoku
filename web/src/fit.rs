//! How big a font fits the window, and which cell a point lands on.

use tudoku::ui::{MIN_H, MIN_W};

/// The widest a cell gets, in pixels.
const MAX_CELL_W: f64 = 12.0;
/// The tallest a cell gets, in pixels.
const MAX_CELL_H: f64 = 24.0;
/// Below this cell width the page shows the still image instead.
const MIN_CELL_W: f64 = 6.0;
/// Below this cell height the page shows the still image instead.
const MIN_CELL_H: f64 = 12.0;

/// The largest font size (px) at which `MIN_W + 0.5` by `MIN_H + 0.5` cells fit the space,
/// with cells capped at 12×24 px. `None` when a cell would be under 6 px wide or 12 px tall.
/// `ch_per_px` and `line_per_px` are one cell's width and height per pixel of font size.
pub fn font_px(avail_w: f64, avail_h: f64, ch_per_px: f64, line_per_px: f64) -> Option<f64> {
    if !(avail_w > 0.0 && avail_h > 0.0 && ch_per_px > 0.0 && line_per_px > 0.0) {
        return None;
    }
    let by_w = avail_w / ((f64::from(MIN_W) + 0.5) * ch_per_px);
    let by_h = avail_h / ((f64::from(MIN_H) + 0.5) * line_per_px);
    let f = by_w
        .min(by_h)
        .min(MAX_CELL_W / ch_per_px)
        .min(MAX_CELL_H / line_per_px);
    (ch_per_px * f >= MIN_CELL_W && line_per_px * f >= MIN_CELL_H).then_some(f)
}

/// The cell under a point, given relative to the grid's top-left corner. `w` and `h` are the
/// grid's size in pixels. `None` outside the grid.
pub fn cell_at(x: f64, y: f64, w: f64, h: f64, cols: u16, rows: u16) -> Option<(u16, u16)> {
    if !(x >= 0.0 && y >= 0.0 && x < w && y < h) || cols == 0 || rows == 0 {
        return None;
    }
    let col = ((x / w * f64::from(cols)) as u16).min(cols - 1);
    let row = ((y / h * f64::from(rows)) as u16).min(rows - 1);
    Some((col, row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_laptop_window_gets_a_live_game() {
        let f = font_px(1280.0, 680.0, 0.6, 1.2).unwrap();
        assert!(103.5 * 0.6 * f <= 1280.0 + 1e-9);
        assert!(39.5 * 1.2 * f <= 680.0 + 1e-9);
        assert!(0.6 * f >= 6.0);
    }

    #[test]
    fn a_big_monitor_hits_the_cap() {
        let f = font_px(2560.0, 1400.0, 0.6, 1.2).unwrap();
        assert!((0.6 * f - 12.0).abs() < 1e-9);
    }

    #[test]
    fn a_phone_gets_the_still() {
        assert_eq!(font_px(390.0, 800.0, 0.6, 1.2), None);
    }

    #[test]
    fn a_short_wide_window_gets_the_still() {
        assert_eq!(font_px(2000.0, 400.0, 0.6, 1.2), None);
    }

    #[test]
    fn a_cell_under_12_px_tall_gets_the_still_even_if_wide_enough() {
        // Width: 0.6 * 10.3 = 6.18 px passes; height: 1.14 * 10.3 = 11.7 px does not.
        assert_eq!(font_px(640.0, 1000.0, 0.6, 1.14), None);
    }

    #[test]
    fn cells_are_capped_in_height_too() {
        // The width cap would allow f = 20; the height cap allows only 24 / 1.5 = 16.
        let f = font_px(2560.0, 1400.0, 0.6, 1.5).unwrap();
        assert!((1.5 * f - 24.0).abs() < 1e-9);
        assert!(0.6 * f < 12.0);
    }

    #[test]
    fn cell_at_maps_corners_and_rejects_outside() {
        assert_eq!(cell_at(0.0, 0.0, 1030.0, 390.0, 103, 39), Some((0, 0)));
        assert_eq!(
            cell_at(1029.9, 389.9, 1030.0, 390.0, 103, 39),
            Some((102, 38))
        );
        assert_eq!(cell_at(1030.0, 10.0, 1030.0, 390.0, 103, 39), None);
        assert_eq!(cell_at(10.0, 390.0, 1030.0, 390.0, 103, 39), None);
        assert_eq!(cell_at(-0.1, 10.0, 1030.0, 390.0, 103, 39), None);
        assert_eq!(cell_at(10.0, -0.1, 1030.0, 390.0, 103, 39), None);
    }
}
