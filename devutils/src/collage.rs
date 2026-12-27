// Code produced by Claude Opus 5.5

use super::{Image, image_ops::open};
use image::{
    DynamicImage, ImageBuffer, Rgba,
    imageops::{self, FilterType},
};
type Canvas = ImageBuffer<Rgba<u8>, Vec<u8>>;
use core::error::Log;

/// Gap between the tile edge and the outermost posters, as a fraction of the tile.
const PAD: f32 = 0.05;
/// Height of the front poster, as a fraction of the tile height.
const FRONT_HEIGHT: f32 = 0.80;
/// Size of the side posters relative to the front one.
const BACK_SCALE: f32 = 0.84;
/// Brightness of the blurred backdrop and of the side posters.
const BACKDROP_DIM: f32 = 0.45;
const BACK_DIM: f32 = 0.65;
/// Poster corner radius and shadow blur, in px.
const RADIUS: f32 = 6.0;
const SHADOW: f32 = 6.0;

/// Builds a collection collage without cropping any poster: the first poster
/// sits in front, up to two more fan out behind it, all over a blurred,
/// darkened copy of the first. A fourth poster would be fully hidden behind
/// the front one at this size, so at most three are drawn.
pub fn collage(paths: impl IntoIterator<Item = String>, width: u32, height: u32) -> Option<Image> {
    let imgs: Vec<DynamicImage> = paths
        .into_iter()
        .filter_map(|path| open(&path).log_err())
        .take(3)
        .collect();

    let canvas = compose(&imgs, width, height)?;

    Some(Image {
        width: canvas.width(),
        height: canvas.height(),
        bytes: canvas.into_raw(),
    })
}

fn compose(imgs: &[DynamicImage], width: u32, height: u32) -> Option<Canvas> {
    let first = imgs.first()?;
    let mut canvas = backdrop(first, width, height);

    let (w, h) = (width as f32, height as f32);
    let pad = w * PAD;
    let front_h = h * FRONT_HEIGHT;
    let back_h = front_h * BACK_SCALE;

    // (image, height, x, brightness), drawn back to front.
    let mut slots: Vec<(&DynamicImage, f32, f32, f32)> = Vec::with_capacity(3);

    match imgs {
        [] => return None,
        [only] => {
            let fit_h = h - pad * 2.0;
            let fit_w = poster_width(only, fit_h).min(w - pad * 2.0);
            slots.push((only, fit_h, (w - fit_w) / 2.0, 1.0));
        }
        [front, back] => {
            slots.push((back, back_h, pad, BACK_DIM));
            let fw = poster_width(front, front_h);
            slots.push((front, front_h, w - pad - fw, 1.0));
        }
        [front, left, right, ..] => {
            slots.push((left, back_h, pad, BACK_DIM));
            let rw = poster_width(right, back_h);
            slots.push((right, back_h, w - pad - rw, BACK_DIM));
            let fw = poster_width(front, front_h);
            slots.push((front, front_h, (w - fw) / 2.0, 1.0));
        }
    }

    for (img, ph, x, dim) in slots {
        let y = (h - ph) / 2.0;
        draw_poster(&mut canvas, img, x, y, ph, dim);
    }

    Some(canvas)
}

/// Width of `img` when scaled to `height`, keeping its aspect ratio.
fn poster_width(img: &DynamicImage, height: f32) -> f32 {
    height * img.width() as f32 / img.height().max(1) as f32
}

/// A blurred, darkened fill of `img`. The blur runs at 1/8 size, which is
/// cheap and looks the same once scaled back up.
fn backdrop(img: &DynamicImage, width: u32, height: u32) -> Canvas {
    let small = img.resize_to_fill(
        (width / 8).max(1),
        (height / 8).max(1),
        FilterType::Triangle,
    );
    let small = imageops::blur(&small, 2.0);
    let mut canvas = imageops::resize(&small, width, height, FilterType::Triangle);
    scale_rgb(&mut canvas, BACKDROP_DIM);
    canvas
}

fn draw_poster(canvas: &mut Canvas, img: &DynamicImage, x: f32, y: f32, height: f32, dim: f32) {
    let ph = height.round().max(1.0) as u32;
    let pw = poster_width(img, height).round().max(1.0) as u32;
    let (x, y) = (x.round() as i64, y.round() as i64);

    // Soft shadow: a dark rounded rect, blurred, offset slightly down.
    let margin = (SHADOW * 2.0) as u32;
    let mut shadow = Canvas::new(pw + margin * 2, ph + margin * 2);
    for (sx, sy, px) in shadow.enumerate_pixels_mut() {
        let inside = sx >= margin && sx < margin + pw && sy >= margin && sy < margin + ph;
        *px = Rgba([0, 0, 0, if inside { 150 } else { 0 }]);
    }
    let shadow = imageops::fast_blur(&shadow, SHADOW);
    imageops::overlay(canvas, &shadow, x - margin as i64, y - margin as i64 + 3);

    let mut poster = img.resize_exact(pw, ph, FilterType::CatmullRom).to_rgba8();
    scale_rgb(&mut poster, dim);
    round_corners(&mut poster, RADIUS);
    imageops::overlay(canvas, &poster, x, y);
}

/// Multiplies the colour channels by `factor`, leaving alpha alone.
fn scale_rgb(img: &mut Canvas, factor: f32) {
    if factor >= 1.0 {
        return;
    }
    for Rgba([r, g, b, _]) in img.pixels_mut() {
        *r = (*r as f32 * factor) as u8;
        *g = (*g as f32 * factor) as u8;
        *b = (*b as f32 * factor) as u8;
    }
}

/// Makes the corners outside `radius` transparent, with a 1px soft edge.
fn round_corners(img: &mut Canvas, radius: f32) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let r = radius.min(w / 2.0).min(h / 2.0);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let cx = fx.clamp(r, w - r);
        let cy = fy.clamp(r, h - r);
        let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
        let coverage = (r - dist + 0.5).clamp(0.0, 1.0);
        px.0[3] = (px.0[3] as f32 * coverage) as u8;
    }
}
