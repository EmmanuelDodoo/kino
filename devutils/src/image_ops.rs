use image::{DynamicImage, ImageReader, imageops};

use super::{Color, Image};
use core::error::{Context, Log, Result};
use registry::db;
use registry::models;
use std::path::{Path, PathBuf};

const DEFAULT_POSTER_PATH: &[u8] = include_bytes!("../../resources/images/default_poster.png");

pub(crate) fn open(path: &str) -> Result<DynamicImage> {
    ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .with_context(|| format!("Opening image at {path}"))
        .and_then(|reader| {
            reader
                .decode()
                .with_context(|| format!("Decoding iamge at {path}"))
        })
}

pub fn default_poster() -> Option<Image> {
    use std::io::Cursor;

    let default = Cursor::new(DEFAULT_POSTER_PATH);

    let img = ImageReader::new(default)
        .with_guessed_format()
        .context("Default poster opening")
        .and_then(|reader| reader.decode().context("Decoding default poster "))
        .ok()?;

    let img = img.to_rgba8();

    Some(Image {
        width: img.width(),
        height: img.height(),
        bytes: img.into_raw(),
    })
}

#[derive(Debug, Clone, Copy)]
struct Hsl {
    h: f32, // 0..360
    s: f32, // 0..1
    l: f32, // 0..1
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> Hsl {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let mut h = 0.0;
    let l = (max + min) / 2.0;
    let d = max - min;

    let s = if d == 0.0 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs())
    };

    if d != 0.0 {
        h = if max == r {
            60.0 * (((g - b) / d) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
    }

    if h < 0.0 {
        h += 360.0;
    }

    Hsl { h, s, l }
}

fn hsl_to_rgb(hsl: Hsl) -> [u8; 3] {
    let (h, s, l) = (hsl.h, hsl.s, hsl.l);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = l - c / 2.0;

    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    [
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    ]
}

fn adaptive_sample_color_compl(img: &DynamicImage) -> (Color, Color) {
    // Downscale to 1×1 for average color
    let small = imageops::resize(img, 2, 2, imageops::FilterType::CatmullRom);
    let pixel = small.get_pixel(0, 0);
    let [r, g, b, _] = pixel.0;

    let target = 7.0;
    let sample = (r, g, b, 1.0);
    let mut hsl = rgb_to_hsl(r, g, b);
    let bg_lum = relative_luminance(sample);
    let direction = if bg_lum < 0.5 { 1.0 } else { -1.0 };

    for _ in 0..20 {
        let [r, g, b] = hsl_to_rgb(hsl);
        let rgb = (r, g, b, 1.0);

        if relative_contrast(sample, rgb) >= target {
            return (sample, rgb);
        }
        hsl.l = (hsl.l + direction * 0.05).clamp(0.0, 1.0);
    }

    // guaranteed fallback
    if bg_lum < 0.5 {
        (sample, (255, 255, 255, 1.0))
    } else {
        (sample, (0, 0, 0, 1.0))
    }
}

pub fn sample_complement(path: &str) -> Option<(Color, Color)> {
    let img = open(path).log_err();

    img.as_ref().map(adaptive_sample_color_compl)
}

// fn adaptive_sample_color_compl(img: &DynamicImage) -> Color {
//     // Downscale to 1×1 for average color
//     let small = imageops::resize(img, 2, 2, imageops::FilterType::CatmullRom);
//     let pixel = small.get_pixel(0, 0);
//     let [r, g, b, _] = pixel.0;
//
//     let hsl = rgb_to_hsl(r, g, b);
//
//     // Shift hue by 180 degrees (complementary)
//     let mut sample = hsl;
//     sample.h = (sample.h + 180.0) % 360.0;
//
//     // Adjust luminance for contrast
//     // Dark image → brighter overlay; Bright image → darker overlay
//     sample.l = if sample.l < 0.5 { 0.8 } else { 0.2 };
//
//     // overlay.s = overlay.s.clamp(0.5, 0.9);
//     sample.s = sample.s.min(0.9);
//
//     let [r, g, b] = hsl_to_rgb(sample);
//
//     (r, g, b, 1.0)
// }
//
// pub fn sample_complement(path: &str) -> Option<Color> {
//     let img = open(path);
//
//     img.as_ref().map(adaptive_sample_color_compl)
// }

/// Returns the relative luminance of the [`Color`].
/// <https://www.w3.org/TR/WCAG21/#dfn-relative-luminance>
fn relative_luminance(color: Color) -> f32 {
    // As described in:
    // https://en.wikipedia.org/wiki/SRGB#The_reverse_transformation
    fn linear_component(u: f32) -> f32 {
        if u < 0.04045 {
            u / 12.92
        } else {
            ((u + 0.055) / 1.055).powf(2.4)
        }
    }

    let (r, g, b) = (
        linear_component((color.0 as f32) / 255.0),
        linear_component((color.1 as f32) / 255.0),
        linear_component((color.2 as f32) / 255.0),
    );

    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Returns the [relative contrast ratio] of the [`Color`] against another one.
///
/// [relative contrast ratio]: https://www.w3.org/TR/WCAG21/#dfn-contrast-ratio
fn relative_contrast(a: Color, b: Color) -> f32 {
    let lum_a = relative_luminance(a);
    let lum_b = relative_luminance(b);

    (lum_a.max(lum_b) + 0.05) / (lum_a.min(lum_b) + 0.05)
}

pub fn save_generated_poster(
    id: registry::models::VideoId,
    img: Image,
    db: PathBuf,
    path: PathBuf,
) {
    tracing::debug!("Saving generated thumbnail on {id}");
    use image::{ImageBuffer, Rgba, codecs::jpeg::JpegEncoder};
    use registry::{db, models::VideoId};
    use rusqlite::types::ToSqlOutput;

    let path = crate::source::poster_path(&path, &id);

    let Some(img): Option<ImageBuffer<Rgba<u8>, _>> =
        ImageBuffer::from_raw(img.width, img.height, img.bytes)
    else {
        tracing::error!("Error saving generated poster image buffer on {id}");
        return;
    };

    let mut file = match std::fs::File::create(path.clone()) {
        Ok(file) => file,
        Err(error) => {
            tracing::error!("Error saving generated poster on {id}.\n{error}");
            return;
        }
    };

    let mut encoder = JpegEncoder::new(&mut file);

    if let Err(error) = encoder.encode_image(&img) {
        tracing::error!("Error saving generated poster on {id}.\n{error}");
        return;
    }

    let db = match db::Database::open(db) {
        Ok(db) => db,
        Err(error) => {
            tracing::error!("fetcher Db Error \n{error}");
            return;
        }
    };

    let table = match id {
        VideoId::Movie(_) => "movie",
        VideoId::Episode(_) => "episode",
    };

    let sql =
        format!("UPDATE {table} SET poster=:poster, generate_poster=:generate_poster WHERE id=:id");

    let path = {
        let path = ToSqlOutput::from(path.display().to_string());

        if let Err(error) = db.execute(crate::source::IMAGE_SQL, &[(":path", &path)]) {
            tracing::error!("Could not insert into image table. Error\n{error}")
        };

        path
    };

    match db.execute(
        &sql,
        &[
            (":id", &ToSqlOutput::from(id)),
            (":generate_poster", &ToSqlOutput::from(false)),
            (":poster", &path),
        ],
    ) {
        Ok(_) => {
            tracing::debug!("Generated poster {id} saved.")
        }
        Err(error) => {
            tracing::error!("Error saving generated poster on {id}.\n{error}");
        }
    }
}

pub async fn image_processor(db: impl AsRef<Path>) {
    tracing::debug!("Starting up image processor");
    use std::time::Duration;
    use tokio::time;

    let interval = Duration::from_secs(60);

    let mut db = match registry::db::Database::open(db) {
        Ok(db) => db,
        Err(error) => {
            tracing::error!("fetcher Db Error \n{error}");
            return;
        }
    };

    loop {
        let images = match get_imgs(&db) {
            Ok(imgs) => imgs,
            Err(error) => {
                tracing::error!("Image processor: Error\n{error}");
                time::sleep(interval).await;
                continue;
            }
        };

        let mut processed = Vec::new();

        for mut img in images {
            let Some((main, accent)) = sample_complement(&img.path.display().to_string()) else {
                continue;
            };

            img.set_main(main.0, main.1, main.2, main.3);
            img.set_accent(accent.0, accent.1, accent.2, accent.3);

            processed.push(img);
        }

        if let Err(error) = insert_imgs(&mut db, processed) {
            tracing::error!("Image processor: Error\n{error}");
        };

        time::sleep(interval).await;
    }
}

fn get_imgs(db: &db::Database) -> rusqlite::Result<Vec<models::image::Image>> {
    tracing::debug!("Fetching images for processing");
    let sql = "SELECT * FROM image WHERE NOT generated";

    let mut statement = db.prepare_cached(sql)?;

    statement
        .query_map([], |row| models::image::Image::from_row(row, ""))?
        .collect()
}

fn insert_imgs(db: &mut db::Database, imgs: Vec<models::image::Image>) -> rusqlite::Result<()> {
    use rusqlite::types::{ToSqlOutput, Value};
    let trans = db.transaction()?;

    let sql = "UPDATE image SET main=:main, accent=:accent, generated=TRUE WHERE path=:path";

    for img in imgs {
        let main = img
            .main
            .map(ToSqlOutput::from)
            .unwrap_or(ToSqlOutput::Owned(Value::Null));
        let accent = img
            .accent
            .map(ToSqlOutput::from)
            .unwrap_or(ToSqlOutput::Owned(Value::Null));

        let path = img.path.display().to_string();

        trans.execute(
            sql,
            &[
                (":main", &main),
                (":accent", &accent),
                (":path", &ToSqlOutput::from(path)),
            ],
        )?;
    }

    trans.commit()
}
