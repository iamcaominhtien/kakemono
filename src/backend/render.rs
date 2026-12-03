//! Rasterisation of pages and page regions, and SVG export of whole pages.

use crate::common::geom::Rect;
use base64::Engine;
use hayro::vello_cpu::color::palette::css::{TRANSPARENT, WHITE};
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};
use hayro_interpret::InterpreterSettings;
use hayro_interpret::util::TransformExt;
use hayro_syntax::Pdf;
use kurbo::Affine;
use std::collections::{HashMap, HashSet};

/// Most pixels of a picture drawn or decoded (40 million: 160 MB in RGBA,
/// more than a 36-megapixel photo): an SVG or a metafile that would be
/// larger is drawn smaller, and a bitmap that says it is larger is not
/// shown. A file of a few bytes can declare any size; this keeps memory
/// use bounded.
pub const MAX_RASTER_PIXELS: u64 = 40_000_000;
/// Most pixels the filters of an SVG picture drawn as a bitmap are drawn
/// over, all its filters together (10 million): each filter can cover the
/// whole picture, and 200 blurs over 20 million pixels each took minutes
/// (over 40 million pixels in all, 14 s). A picture with many filters is
/// drawn smaller.
pub(crate) const MAX_FILTERED_PIXELS: u64 = 10_000_000;
/// Most characters of text in an SVG picture, counted with the copies that
/// `<use>` makes (20 000): usvg lays out its text as it reads it, looking
/// for a font for each character, and 240 kB of text took 18 s. A picture
/// with more is left out (Word keeps a PNG beside an SVG, taken instead).
pub(crate) const MAX_SVG_TEXT_CHARS: u64 = 20_000;
/// Most elements of an SVG picture, counted with the copies that `<use>`
/// makes, that is read at all (1 million): a few lines of `<use>` can ask
/// for billions. A picture with more is left out.
pub(crate) const MAX_SVG_ELEMENTS: u64 = 1_000_000;
/// Most bytes of path data (`d`, `points`) of an SVG picture, counted with
/// the copies that `<use>` makes, that is read at all (64 MiB): usvg keeps
/// each copy, and 8.5 kB of `<use>` over a path of 1500 segments took
/// 1.9 GB to read. A picture with more is left out.
pub(crate) const MAX_SVG_PATH_BYTES: u64 = 64 * 1024 * 1024;
/// Most nodes of an SVG picture kept as SVG, once read (100 000): usvg's
/// writer writes each copy that `<use>` makes in full. A picture with more
/// is kept as a PNG.
pub(crate) const MAX_SVG_NODES: u64 = 100_000;
/// Most points of the paths of an SVG picture kept as SVG, once read
/// (1 million, about 20 MB written). A picture with more is kept as a PNG.
pub(crate) const MAX_SVG_POINTS: u64 = 1_000_000;
/// Most points of the paths of an SVG picture drawn as a PNG (10 million):
/// a picture with more is left out.
pub(crate) const MAX_RASTER_SVG_POINTS: u64 = 10_000_000;
/// Most filters of an SVG picture kept as SVG (16): a PDF draws each as a
/// bitmap. A picture with more is kept as a PNG.
pub(crate) const MAX_SVG_FILTERS: usize = 16;
/// Longest SVG picture, in bytes: as read (decompressed) and as written
/// (32 MiB). A longer one is left out, or kept as a PNG once read.
pub(crate) const MAX_SVG_BYTES: usize = 32 * 1024 * 1024;
/// Largest width or height of a rendered bitmap, in pixels: the scale is
/// reduced for regions that would exceed it, to keep memory use sane.
const MAX_BITMAP_SIDE_PX: f32 = 6000.0;
/// Background of exported SVG pages (opaque white, as on paper).
const SVG_BACKGROUND: [u8; 4] = [255, 255, 255, 255];
/// Start of an embedded PNG image in the SVG output.
const PNG_DATA_URI: &str = "data:image/png;base64,";
/// Start of an embedded JPEG image, the replacement for [`PNG_DATA_URI`].
const JPEG_DATA_URI: &str = "data:image/jpeg;base64,";
/// Embedded PNGs shorter than this (in base64 characters, about 150 kB of
/// data) are left alone: recompressing them saves little.
const MIN_RECOMPRESS_LEN: usize = 200_000;
/// Recompressed images are scaled down to fit in a square of this many
/// pixels, which is more than any screen needs for one image.
const MAX_IMAGE_SIDE_PX: u32 = 2600;
/// JPEG quality of recompressed images: visually lossless for photographs
/// and plots at a fraction of the PNG size.
const JPEG_QUALITY: u8 = 88;
/// A rendered region whose PNG is smaller than this (bytes) stays a PNG:
/// small pictures are line art or save little.
const PHOTO_MIN_PNG_BYTES: usize = 64_000;
/// A rendered region with at least this many distinct colours is a
/// photograph or a painting, which JPEG compresses well. Line art, plots
/// and text, even anti-aliased, have far fewer and stay PNG (sharp edges).
const PHOTO_MIN_COLOURS: usize = 4096;

/// Start of the line that draws a glyph in hayro's SVG output.
const GLYPH_USE_PREFIX: &str = "<use xlink:href=\"#";
/// Attribute holding the placement of a glyph.
const TRANSFORM_ATTR: &str = "transform=\"";
/// Start of the line that defines a glyph outline in hayro's SVG output.
const GLYPH_DEF_PREFIX: &str = "<path id=\"";
/// End of the definition of a glyph that draws nothing (a space).
const BLANK_GLYPH_SUFFIX: &str = " d=\"\"/>";
/// The attribute hayro's SVG output gives a picture without the PDF's
/// `/Interpolate` flag: nearest-neighbour scaling. When the browser shrinks
/// such a picture it drops whole rows of pixels, so that the thin gap
/// between a tick mark and its label vanishes and the tick runs into the
/// label. See [`smooth_fine_images`].
const PIXELATED_STYLE: &str = " style=\"image-rendering: pixelated\"";
/// A picture whose pixels are smaller than this (in points) is smoothed;
/// larger pixels are blocks the author meant to show (a heat map of 14 by
/// 14 cells), and stay sharp.
const PIXELATED_MIN_PIXEL_PT: f64 = 1.0;

/// How hard the PNG pictures drawn from the PDF are compressed. Every
/// level keeps the pixels exactly; they differ in time and size only. On a
/// 1185-page textbook, compressing its 651 pictures took 0.75 s with
/// `Fast`, 2.9 s with `Balanced` and 26 s with `High`, for 59, 46 and
/// 42 MB of PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PngCompression {
    /// Several times faster than `Balanced`, for files about a quarter
    /// larger: for converting many documents on a slow machine.
    Fast,
    /// The default.
    #[default]
    Balanced,
    /// Slightly smaller files (about a tenth) for ten times the time.
    High,
}

impl PngCompression {
    /// The level of the `png` crate.
    fn level(self) -> png::Compression {
        match self {
            Self::Fast => png::Compression::Fast,
            Self::Balanced => png::Compression::Balanced,
            Self::High => png::Compression::High,
        }
    }
}

/// Encodes a pixmap as a PNG at the `compression` level: opaque pixmaps as
/// RGB, others as RGBA with straight alpha (as `Pixmap::into_png`, which
/// gives the `Balanced` level byte for byte).
fn encode_png(pixmap: Pixmap, compression: PngCompression) -> Option<Vec<u8>> {
    if compression == PngCompression::Balanced {
        return pixmap.into_png().ok();
    }
    let (width, height) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
    let (color, pixels) = match pixmap.try_take_rgb8(hayro::vello_cpu::peniko::ImageAlphaType::Alpha) {
        hayro::vello_cpu::Pixels::Rgb8(pixels) => (png::ColorType::Rgb, pixels),
        hayro::vello_cpu::Pixels::Rgba8(pixels) => (png::ColorType::Rgba, pixels),
    };
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(compression.level());
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    Some(data)
}

/// Draws pages and page regions of one PDF. Keeps the render caches between
/// calls, so it should be reused for all the pictures a thread draws.
pub struct PageRenderer<'a> {
    /// The PDF to draw from.
    pdf: &'a Pdf,
    /// Cache of the bitmap renderer (decoded images, fonts, ...).
    cache: RenderCache<'a>,
    /// Cache of the SVG renderer.
    svg_cache: hayro_svg::RenderCache<'a>,
    /// Interpreter settings shared by both renderers.
    settings: InterpreterSettings,
    /// How hard PNG pictures are compressed.
    png: PngCompression,
}

impl<'a> PageRenderer<'a> {
    /// A renderer with empty caches for `pdf`.
    pub fn new(pdf: &'a Pdf) -> Self {
        Self {
            pdf,
            cache: RenderCache::new(),
            svg_cache: hayro_svg::RenderCache::new(),
            settings: InterpreterSettings::default(),
            png: PngCompression::default(),
        }
    }

    /// The same renderer, compressing its PNG pictures at `compression`.
    #[must_use]
    pub fn with_png_compression(mut self, compression: PngCompression) -> Self {
        self.png = compression;
        self
    }

    /// Renders `rect` (page points, top-left origin) of a page at `scale`
    /// pixels per point and returns PNG data together with the pixel size.
    ///
    /// The scale is lowered when the bitmap would be larger than
    /// [`MAX_BITMAP_SIDE_PX`] on a side. With `transparent` the background is
    /// transparent instead of white. Returns `None` when the page does not
    /// exist or the PNG cannot be encoded.
    pub fn region_png(&self, page: usize, rect: Rect, scale: f32, transparent: bool) -> Option<(Vec<u8>, u32, u32)> {
        let pixmap = self.region_pixmap(page, rect, scale, transparent)?;
        let (width, height) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
        let png = encode_png(pixmap, self.png)?;
        Some((png, width, height))
    }

    /// Like [`Self::region_png`], but a picture with many colours (a
    /// photograph, a painted illustration) is given as a JPEG when that is
    /// less than half the size (see [`PHOTO_MIN_PNG_BYTES`]). Returns the
    /// data and whether it is a JPEG.
    pub fn region_picture(&self, page: usize, rect: Rect, scale: f32, transparent: bool) -> Option<(Vec<u8>, bool)> {
        let pixmap = self.region_pixmap(page, rect, scale, transparent)?;
        let (width, height) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
        // On white, every pixel is opaque: premultiplied is plain RGBA.
        let rgba = (!transparent).then(|| pixmap.data_as_u8_slice().to_vec());
        let png = encode_png(pixmap, self.png)?;
        crate::common::cancel::check();
        if let Some(rgba) = rgba
            && png.len() >= PHOTO_MIN_PNG_BYTES
            && many_colours(&rgba, PHOTO_MIN_COLOURS)
            && let Some(jpeg) = encode_jpeg(&rgba, width, height)
            && jpeg.len() * 2 < png.len()
        {
            return Some((jpeg, true));
        }
        Some((png, false))
    }

    /// Renders `rect` of a page into a pixmap (see [`Self::region_png`]).
    fn region_pixmap(&self, page: usize, rect: Rect, scale: f32, transparent: bool) -> Option<Pixmap> {
        let page = self.pdf.pages().get(page)?;
        let (scale, width, height) = region_bitmap(rect, scale);
        let (width_px, height_px) = (width as u16, height as u16);
        let mut ctx = RenderContext::new(width_px, height_px);
        let transform = Affine::scale(scale as f64)
            * Affine::translate((-rect.x0 as f64, -rect.y0 as f64))
            * page.initial_transform(true).to_kurbo();
        render_into(
            page,
            &self.cache,
            &self.settings,
            &RenderSettings::default(),
            &mut ctx,
            transform,
        );
        crate::common::cancel::check();
        ctx.flush();
        crate::common::cancel::check();
        let mut pixmap = Pixmap::new(width_px, height_px);
        ctx.render_with(
            &mut pixmap,
            &mut Resources::default(),
            RasterizerSettings {
                target_init: TargetInit::Clear(if transparent { TRANSPARENT } else { WHITE }),
                ..Default::default()
            },
        );
        crate::common::cancel::check();
        Some(pixmap)
    }

    /// Renders a whole page on white at `scale` pixels per point (see
    /// [`Self::region_png`]). Returns `None` when the page does not exist.
    pub fn page_png(&self, page: usize, scale: f32) -> Option<(Vec<u8>, u32, u32)> {
        let pdf_page = self.pdf.pages().get(page)?;
        let (width, height) = pdf_page.render_dimensions();
        self.region_png(page, Rect::new(0.0, 0.0, width, height), scale, false)
    }

    /// Like [`Self::page_svg`], but without the glyphs whose origin
    /// `remove(x, y)` selects. Used to draw a page whose text is supplied
    /// separately as HTML. Glyph outlines that are no longer referenced are
    /// dropped as well.
    ///
    /// Relies on hayro's SVG layout: one element per line, glyphs drawn by
    /// `<use>` elements referring to `<path id="gN">` definitions. Lines are
    /// written without their leading indentation.
    pub fn page_svg_without_text(&self, page: usize, remove: &dyn Fn(f32, f32) -> bool) -> Option<String> {
        self.page_svg_without_glyphs(page, remove, false)
    }

    /// [`PageRenderer::page_svg_without_text`], also removing the glyphs of
    /// Type 3 fonts, which the SVG draws as groups (`<g id="e12">`) holding
    /// the glyph's outline placed by its own transform, used without one.
    /// For a figure drawn again with its edited text (matplotlib writes its
    /// labels in Type 3 fonts).
    pub fn page_svg_without_all_text(&self, page: usize, remove: &dyn Fn(f32, f32) -> bool) -> Option<String> {
        self.page_svg_without_glyphs(page, remove, true)
    }

    /// The page without the glyphs whose origin `remove` accepts; with
    /// `type3`, those drawn as groups too.
    fn page_svg_without_glyphs(&self, page: usize, remove: &dyn Fn(f32, f32) -> bool, type3: bool) -> Option<String> {
        let svg = self.page_svg(page)?;
        let group_origins = if type3 {
            group_glyph_origins(&svg)
        } else {
            HashMap::new()
        };

        // Blank glyphs (spaces) draw nothing and can always go.
        let blank: HashSet<&str> = svg
            .lines()
            .filter(|line| line.trim_end().ends_with(BLANK_GLYPH_SUFFIX))
            .filter_map(glyph_def)
            .collect();

        let mut dropped_lines = Vec::new();
        let mut referenced: HashSet<&str> = HashSet::new();
        for line in svg.lines() {
            if let Some(&(x, y)) = group_use(line).and_then(|id| group_origins.get(id))
                && remove(x, y)
            {
                dropped_lines.push(true);
                continue;
            }
            match glyph_use(line) {
                Some((id, x, y)) if blank.contains(id) || remove(x, y) => dropped_lines.push(true),
                Some((id, _, _)) => {
                    referenced.insert(id);
                    dropped_lines.push(false);
                }
                None => dropped_lines.push(false),
            }
        }
        let mut out = String::with_capacity(svg.len() / 2);
        for (line, dropped) in svg.lines().zip(dropped_lines) {
            if dropped || glyph_def(line).is_some_and(|id| !referenced.contains(id)) {
                continue;
            }
            out.push_str(line.trim_start());
            out.push('\n');
        }
        Some(out)
    }

    /// The page as an SVG document on a white background, with large opaque
    /// embedded images recompressed (see [`compact_images`]) and fine ones
    /// smoothed when scaled (see [`smooth_fine_images`]). Returns `None`
    /// when the page does not exist.
    pub fn page_svg(&self, page: usize) -> Option<String> {
        let pdf_page = self.pdf.pages().get(page)?;
        let svg = hayro_svg::convert(
            pdf_page,
            &self.svg_cache,
            &self.settings,
            &hayro_svg::SvgRenderSettings {
                bg_color: SVG_BACKGROUND,
            },
        );
        Some(smooth_fine_images(compact_images(svg)))
    }
}

/// The fonts SVG text is drawn with: the system's, those of the folders in
/// `KAKEMONO_FONT_DIRS` (loaded once), and those given with
/// [`crate::add_font`] (added when they change).
pub(crate) fn svg_fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    /// The fonts, with the number of added fonts they hold.
    static FONTS: std::sync::Mutex<Option<(usize, std::sync::Arc<resvg::usvg::fontdb::Database>)>> =
        std::sync::Mutex::new(None);
    let mut fonts = FONTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let added = crate::layout::fonts::added_fonts();
    if let Some((count, database)) = fonts.as_ref()
        && *count == added.len()
    {
        return database.clone();
    }
    let mut database = (*system_svg_fonts()).clone();
    for data in &added {
        database.load_font_source(resvg::usvg::fontdb::Source::Binary(data.clone()));
    }
    if !added.is_empty() {
        set_generic_families(&mut database);
    }
    let database = std::sync::Arc::new(database);
    *fonts = Some((added.len(), database.clone()));
    database
}

/// Preferred `serif` families for SVG text, in order (Liberation and Tinos
/// share the metrics of Times New Roman).
const SVG_SERIF_FAMILIES: &[&str] = &[
    "Liberation Serif",
    "Tinos",
    "Times New Roman",
    "Times",
    "DejaVu Serif",
    "Noto Serif",
    "Nimbus Roman",
    "FreeSerif",
    "Georgia",
];

/// Preferred `sans-serif` families for SVG text, in order (Liberation and Arimo
/// share the metrics of Arial).
const SVG_SANS_FAMILIES: &[&str] = &[
    "Liberation Sans",
    "Arimo",
    "Arial",
    "Helvetica Neue",
    "Helvetica",
    "DejaVu Sans",
    "Noto Sans",
    "Nimbus Sans",
    "FreeSans",
    "Segoe UI",
];

/// Preferred `monospace` families for SVG text, in order (Liberation and
/// Cousine share the metrics of Courier New).
const SVG_MONO_FAMILIES: &[&str] = &[
    "Liberation Mono",
    "Cousine",
    "Courier New",
    "Menlo",
    "SF Mono",
    "Monaco",
    "Consolas",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "Nimbus Mono PS",
    "FreeMono",
    "Courier",
];

/// Maps `serif`, `sans-serif` and `monospace` to the first installed family
/// in each preference list, keeping any existing mapping that already
/// resolves, and falling back to an available face when none is listed.
fn set_generic_families(fonts: &mut resvg::usvg::fontdb::Database) {
    use resvg::usvg::fontdb::Family;
    if let Some(family) = pick_generic_family(fonts, SVG_SERIF_FAMILIES, Family::Serif, false) {
        fonts.set_serif_family(family);
    }
    if let Some(family) = pick_generic_family(fonts, SVG_SANS_FAMILIES, Family::SansSerif, false) {
        fonts.set_sans_serif_family(family);
    }
    if let Some(family) = pick_generic_family(fonts, SVG_MONO_FAMILIES, Family::Monospace, true) {
        fonts.set_monospace_family(family);
    }
}

/// The family name to bind `generic` to in `fonts`, or `None` when the
/// current binding already resolves and no preferred family is present (or
/// when `fonts` is empty).
fn pick_generic_family(
    fonts: &resvg::usvg::fontdb::Database,
    preferred: &[&str],
    generic: resvg::usvg::fontdb::Family<'_>,
    prefer_monospaced: bool,
) -> Option<String> {
    use resvg::usvg::fontdb::{Family, Query};
    let has = |family| {
        fonts
            .query(&Query {
                families: &[family],
                ..Default::default()
            })
            .is_some()
    };
    if let Some(&name) = preferred.iter().find(|&&name| has(Family::Name(name))) {
        return Some(name.to_string());
    }
    if has(generic) {
        return None;
    }
    if prefer_monospaced
        && let Some(name) = fonts
            .faces()
            .filter(|face| face.monospaced)
            .find_map(|face| face.families.first().map(|(name, _)| name.clone()))
    {
        return Some(name);
    }
    fonts
        .faces()
        .find_map(|face| face.families.first().map(|(name, _)| name.clone()))
}

/// The fonts of the system and of `KAKEMONO_FONT_DIRS`, loaded once.
fn system_svg_fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = resvg::usvg::fontdb::Database::new();
            fonts.load_system_fonts();
            if let Some(dirs) = std::env::var_os("KAKEMONO_FONT_DIRS") {
                for dir in std::env::split_paths(&dirs) {
                    fonts.load_fonts_dir(dir);
                }
            }
            // Map each font file once: otherwise it is read again for every
            // piece of text drawn.
            let ids: Vec<_> = fonts.faces().map(|face| face.id).collect();
            for id in ids {
                // SAFETY: font files are not changed while a document is
                // converted; one that were could only give wrong glyphs.
                unsafe {
                    fonts.make_shared_face_data(id);
                }
            }
            set_generic_families(&mut fonts);
            std::sync::Arc::new(fonts)
        })
        .clone()
}

/// The options SVG pictures are read with: the fonts of [`svg_fonts`], and
/// only the pictures inside that are data (a path would read a file of this
/// machine into the output) and whose size is known and within the pixel
/// cap, or SVG (drawn within this one).
pub(crate) fn svg_options() -> resvg::usvg::Options<'static> {
    use resvg::usvg;
    usvg::Options {
        fontdb: svg_fonts(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|mime, data, options| {
                let allowed = match declared_size(&data) {
                    Some(_) => within_pixel_cap(&data),
                    // An SVG inside: within the caps of an SVG picture.
                    None => mime == "image/svg+xml" && super::svg::within_read_caps(&data),
                };
                allowed
                    .then(|| (usvg::ImageHrefResolver::default_data_resolver())(mime, data, options))
                    .flatten()
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    }
}

/// The scale (pixels per point) and the pixel size at which `tree` is drawn
/// at `scale`, or smaller when it would have more than [`MAX_RASTER_PIXELS`];
/// `None` when it cannot be drawn within them.
pub(crate) fn plan_raster(tree: &resvg::usvg::Tree, scale: f32) -> Option<(f32, resvg::tiny_skia::IntSize)> {
    // The pixmap is the size rounded up to whole pixels: counted so. Each
    // nested group drawn apart (opacity, clip, mask, filter) takes a
    // pixmap of its own, at most the size of the picture: they share the
    // cap.
    let filters = tree.filters().len() as u64;
    let budget = (MAX_RASTER_PIXELS / (1 + isolated_depth(tree.root()))).min(MAX_FILTERED_PIXELS / filters.max(1));
    let base = tree.size().to_int_size();
    let pixels = f64::from(base.width()) * f64::from(base.height()) * f64::from(scale).powi(2);
    let scale = if pixels > budget as f64 {
        // Rounded down a little, so that the rounded size stays within.
        (f64::from(scale) * (budget as f64 / pixels).sqrt() * 0.999) as f32
    } else {
        scale
    };
    let size = base.scale_by(scale)?;
    // A side rounded up to one pixel can still leave too many.
    if u64::from(size.width()) * u64::from(size.height()) > budget {
        return None;
    }
    Some((scale, size))
}

/// Draws an SVG picture of a page (one written by
/// [`PageRenderer::page_svg`], or a reduced copy of it) as a PNG on white,
/// at `scale` pixels per point, or smaller when it would have more than
/// [`MAX_RASTER_PIXELS`]. Returns `None` when the SVG cannot be read.
pub fn svg_to_png(svg: &str, scale: f32) -> Option<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_str(svg, &svg_options()).ok()?;
    png_of_tree(&tree, scale)
}

/// [`svg_to_png`] for an SVG whose pictures are named by paths relative to
/// the folder `resources`. The error says why the SVG cannot be drawn.
///
/// # Errors
/// When `svg` does not parse, or has no size, or is too large to draw.
pub fn svg_to_png_in(svg: &str, scale: f32, resources: Option<&std::path::Path>) -> Result<Vec<u8>, String> {
    let mut options = resvg::usvg::Options {
        resources_dir: resources.map(std::path::Path::to_path_buf),
        ..svg_options()
    };
    if resources.is_some() {
        // The pictures it names by a path are read, from that folder.
        options.image_href_resolver.resolve_string = resvg::usvg::ImageHrefResolver::default_string_resolver();
    }
    let tree = resvg::usvg::Tree::from_str(svg, &options).map_err(|err| err.to_string())?;
    png_of_tree(&tree, scale).ok_or_else(|| "the picture is empty or too large to draw".to_string())
}

/// Draws the parsed SVG `tree` as [`svg_to_png`] draws an SVG.
pub(crate) fn png_of_tree(tree: &resvg::usvg::Tree, scale: f32) -> Option<Vec<u8>> {
    use resvg::tiny_skia;
    let (scale, size) = plan_raster(tree, scale)?;
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())?;
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().ok()
}

/// The most groups drawn apart (each on a pixmap of its own) nested in
/// `group`, itself included.
fn isolated_depth(group: &resvg::usvg::Group) -> u64 {
    let inner = group
        .children()
        .iter()
        .filter_map(|node| match node {
            resvg::usvg::Node::Group(child) => Some(isolated_depth(child)),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    inner + u64::from(group.should_isolate())
}

/// Whether the bitmap `data` has at most [`MAX_RASTER_PIXELS`] pixels, by
/// the size its header gives; `true` when it has none that can be read
/// (it is not a bitmap, or it is damaged: decoding it fails early).
pub fn within_pixel_cap(data: &[u8]) -> bool {
    declared_size(data).is_none_or(|(width, height)| u64::from(width) * u64::from(height) <= MAX_RASTER_PIXELS)
}

/// The size in pixels the header of the bitmap `data` gives, before any
/// pixel is read; `None` when it is not a bitmap or its header is damaged.
pub fn declared_size(data: &[u8]) -> Option<(u32, u32)> {
    // A PNG's size is in its first chunk (IHDR): the decoder would not
    // give it before finding pixel data.
    if data.starts_with(b"\x89PNG\r\n\x1a\n") && data.get(12..16) == Some(b"IHDR") {
        let side = |at: usize| {
            data.get(at..at + 4)
                .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        };
        return Some((side(16)?, side(20)?));
    }
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        return webp_size(data);
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    // The size as declared: the default limits would refuse to read a
    // large one, which would pass as "no size".
    reader.no_limits();
    reader.into_dimensions().ok()
}

/// The size in pixels of the WebP picture `data`, from its first chunk:
/// `VP8X` (extended: the canvas), `VP8L` (lossless) or `VP8 ` (lossy).
fn webp_size(data: &[u8]) -> Option<(u32, u32)> {
    let body = data.get(20..)?;
    let le = |bytes: &[u8]| {
        bytes
            .iter()
            .rev()
            .fold(0u32, |value, &byte| (value << 8) | u32::from(byte))
    };
    match data.get(12..16)? {
        b"VP8X" => Some((le(body.get(4..7)?) + 1, le(body.get(7..10)?) + 1)),
        b"VP8L" => {
            if *body.first()? != 0x2f {
                return None;
            }
            let bits = le(body.get(1..5)?);
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b"VP8 " => {
            if body.get(3..6)? != [0x9d, 0x01, 0x2a] {
                return None;
            }
            Some((le(body.get(6..8)?) & 0x3fff, le(body.get(8..10)?) & 0x3fff))
        }
        _ => None,
    }
}

/// Lets the browser smooth the pictures of an SVG page whose pixels are
/// smaller than [`PIXELATED_MIN_PIXEL_PT`], as PDF viewers do, by removing
/// their [`PIXELATED_STYLE`]. The size of a pixel is read from the
/// `transform="matrix(a b c d e f)"` of the `<image>` (the square root of
/// the area a pixel covers); pictures placed otherwise are left alone.
fn smooth_fine_images(svg: String) -> String {
    if !svg.contains(PIXELATED_STYLE) {
        return svg;
    }
    let mut out = String::with_capacity(svg.len());
    for line in svg.split_inclusive('\n') {
        let pixel_pt = line.contains(PIXELATED_STYLE).then(|| image_pixel_pt(line)).flatten();
        match pixel_pt {
            Some(size) if size < PIXELATED_MIN_PIXEL_PT => out.push_str(&line.replacen(PIXELATED_STYLE, "", 1)),
            _ => out.push_str(line),
        }
    }
    out
}

/// The size of a pixel (in points) of the `<image>` element on `line`,
/// from its `matrix(...)` transform; `None` when there is no such element.
fn image_pixel_pt(line: &str) -> Option<f64> {
    let rest = &line[line.find("<image ")?..];
    let matrix = &rest[rest.find("matrix(")? + "matrix(".len()..];
    let values: Vec<f64> = matrix[..matrix.find(')')?]
        .split([' ', ','])
        .filter(|value| !value.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [x_scale, y_skew, x_skew, y_scale, ..] = values.as_slice() else {
        return None;
    };
    Some((x_scale * y_scale - y_skew * x_skew).abs().sqrt())
}

/// Parses a line that draws a glyph: returns the referenced glyph id and
/// the glyph origin on the page, or `None` for any other line.
///
/// Glyphs are written one per line as
/// `<use xlink:href="#g12" transform="matrix(a b c d e f)" .../>`
/// (or `translate(e f)`), where (e, f) is the glyph origin on the page.
fn glyph_use(line: &str) -> Option<(&str, f32, f32)> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix(GLYPH_USE_PREFIX)?;
    let id = &rest[..rest.find('"')?];
    let transform = &rest[rest.find(TRANSFORM_ATTR)? + TRANSFORM_ATTR.len()..];
    let transform = &transform[..transform.find('"')?];
    let inner = transform
        .strip_prefix("matrix(")
        .or_else(|| transform.strip_prefix("translate("))?
        .strip_suffix(')')?;
    let nums: Vec<f32> = inner
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    let n = nums.len();
    (n >= 2).then(|| (id, nums[n - 2], nums[n - 1]))
}

/// The origins of the glyphs an SVG page draws as groups: for each
/// `<g id="e12">` whose first child is a `<path ... transform="matrix(a b c
/// d x y)">`, its id and (x, y).
fn group_glyph_origins(svg: &str) -> HashMap<&str, (f32, f32)> {
    let mut origins = HashMap::new();
    let mut lines = svg.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(id) = line
            .trim_start()
            .strip_prefix("<g id=\"")
            .and_then(|rest| rest.strip_suffix("\">"))
        else {
            continue;
        };
        let Some(child) = lines.peek().map(|child| child.trim_start()) else {
            continue;
        };
        if !child.starts_with("<path ") {
            continue;
        }
        if let Some(start) = child.find("transform=\"matrix(") {
            let inner = &child[start + "transform=\"matrix(".len()..];
            let nums: Vec<f32> = inner[..inner.find(')').unwrap_or(0)]
                .split([' ', ','])
                .filter_map(|part| part.parse().ok())
                .collect();
            if nums.len() == 6 {
                origins.insert(id, (nums[4], nums[5]));
            }
        }
    }
    origins
}

/// The id of a group a line uses without a transform (`<use
/// xlink:href="#e12"/>`), or `None`.
fn group_use(line: &str) -> Option<&str> {
    line.trim().strip_prefix("<use xlink:href=\"#")?.strip_suffix("\"/>")
}

/// Parses a line that defines a glyph outline (`<path id="g12" .../>`):
/// returns the glyph id, or `None` for any other line (including paths
/// whose id is not `g` followed by digits).
fn glyph_def(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix(GLYPH_DEF_PREFIX)?;
    let id = &rest[..rest.find('"')?];
    (id.starts_with('g') && id[1..].chars().all(|ch| ch.is_ascii_digit()) && id.len() > 1).then_some(id)
}

/// Photographs are embedded in the SVG as lossless PNG, which can be
/// enormous. Opaque images above a size threshold are re-encoded as JPEG
/// (and scaled down if they are far larger than any screen needs).
///
/// An image is replaced only when its JPEG is smaller than the PNG; images
/// with any transparent pixel and images that cannot be decoded are kept.
fn compact_images(svg: String) -> String {
    if !svg.contains(PNG_DATA_URI) {
        return svg;
    }
    let engine = base64::engine::general_purpose::STANDARD;
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg.as_str();
    while let Some(pos) = rest.find(PNG_DATA_URI) {
        let start = pos + PNG_DATA_URI.len();
        let len = rest[start..].find('"').unwrap_or(rest.len() - start);
        let payload = &rest[start..start + len];
        let replacement = recompress_png(&engine, payload);
        out.push_str(&rest[..pos]);
        match replacement {
            Some(jpeg) => {
                out.push_str(JPEG_DATA_URI);
                out.push_str(&engine.encode(jpeg));
            }
            None => {
                out.push_str(PNG_DATA_URI);
                out.push_str(payload);
            }
        }
        rest = &rest[start + len..];
    }
    out.push_str(rest);
    out
}

/// The JPEG replacement for one base64 PNG `payload`, or `None` when the
/// image should stay as it is: too short to be worth it, not decodable,
/// not fully opaque, or not smaller as JPEG (compared in base64 length).
fn recompress_png(engine: &base64::engine::GeneralPurpose, payload: &str) -> Option<Vec<u8>> {
    let len = payload.len();
    (len >= MIN_RECOMPRESS_LEN)
        .then(|| engine.decode(payload).ok())
        .flatten()
        .and_then(|png| image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok())
        .and_then(|img| {
            // Transparency cannot be kept in a JPEG.
            if img.color().has_alpha() && img.to_rgba8().pixels().any(|pixel| pixel.0[3] != 255) {
                return None;
            }
            let img = if img.width().max(img.height()) > MAX_IMAGE_SIDE_PX {
                img.resize(
                    MAX_IMAGE_SIDE_PX,
                    MAX_IMAGE_SIDE_PX,
                    image::imageops::FilterType::Triangle,
                )
            } else {
                img
            };
            let mut jpeg = Vec::new();
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY);
            img.to_rgb8().write_with_encoder(encoder).ok()?;
            Some(jpeg)
        })
        // Base64 turns 3 bytes into 4 characters.
        .filter(|jpeg| jpeg.len() * 4 / 3 < len)
}

/// Whether the RGBA pixels hold at least `min` distinct colours (alpha
/// ignored). Stops counting as soon as they do. The colours seen are bits
/// of a 2^24-bit set (2 MB), much faster than hashing every pixel of a
/// picture of few colours, which is read to the end.
fn many_colours(rgba: &[u8], min: usize) -> bool {
    let mut seen = vec![0u64; (1 << 24) / 64];
    let mut count = 0usize;
    for pixel in rgba.as_chunks::<4>().0 {
        let colour = (usize::from(pixel[0]) << 16) | (usize::from(pixel[1]) << 8) | usize::from(pixel[2]);
        let (word, bit) = (colour / 64, 1u64 << (colour % 64));
        if seen[word] & bit == 0 {
            seen[word] |= bit;
            count += 1;
            if count >= min {
                return true;
            }
        }
    }
    false
}

/// The opaque RGBA pixels as a JPEG of quality [`JPEG_QUALITY`].
fn encode_jpeg(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(jpeg)
}

/// The scale and pixel size of the bitmap of `rect` (page points) drawn at
/// `scale` pixels per point by [`PageRenderer::region_png`]: the scale is
/// lowered so that no side exceeds [`MAX_BITMAP_SIDE_PX`]. The HTML gives
/// pictures this size before they are drawn, so that the page does not move
/// when they load.
pub fn region_bitmap(rect: Rect, scale: f32) -> (f32, u32, u32) {
    let scale = scale
        .min(MAX_BITMAP_SIDE_PX / rect.width().max(1.0))
        .min(MAX_BITMAP_SIDE_PX / rect.height().max(1.0));
    let width = (rect.width() * scale).ceil().max(1.0) as u32;
    let height = (rect.height() * scale).ceil().max(1.0) as u32;
    (scale, width, height)
}

#[cfg(test)]
mod smoothing_tests {
    use super::smooth_fine_images;

    #[test]
    fn fine_pictures_are_smoothed_and_coarse_ones_stay_sharp() {
        let line = |scale: f64| {
            format!(
                "<image transform=\"matrix({scale} 0 0 {scale} 10 20)\" xlink:href=\"data:image/png;base64,AAAA\" \
width=\"484\" height=\"209\" preserveAspectRatio=\"none\" style=\"image-rendering: pixelated\"/>\n"
            )
        };
        // A scanned figure: 0.59 pt per pixel, smoothed.
        assert!(!smooth_fine_images(line(0.588843)).contains("pixelated"));
        // A heat map of big cells: 1.8 pt per pixel, kept sharp.
        assert!(smooth_fine_images(line(1.8)).contains("pixelated"));
    }
}

#[cfg(test)]
mod svg_tests {
    use super::{MAX_RASTER_PIXELS, declared_size, svg_to_png, within_pixel_cap};

    /// The pixels of the PNG `png`.
    fn pixels(png: &[u8]) -> u64 {
        let (width, height) = declared_size(png).unwrap();
        u64::from(width) * u64::from(height)
    }

    #[test]
    fn nested_groups_drawn_apart_share_the_cap() {
        let open = r#"<g opacity="0.9">"#.repeat(30);
        let close = "</g>".repeat(30);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="30000" height="30000">{open}<rect width="30000" height="30000" fill="red"/>{close}</svg>"#
        );
        let png = svg_to_png(&svg, 2.0).expect("drawn smaller");
        assert!(pixels(&png) * 31 <= MAX_RASTER_PIXELS, "{} pixels", pixels(&png));
    }

    #[test]
    fn a_thin_svg_counts_its_rounded_pixels() {
        // 2e8 × 0.01 points: 2e6 pixels as floats, 2e8 once rounded up.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200000000" height="0.01"><rect width="10" height="10"/></svg>"#;
        assert!(svg_to_png(svg, 2.0).is_none_or(|png| pixels(&png) <= MAX_RASTER_PIXELS));
    }

    /// The header of a WebP picture of `width` × `height` pixels, as each of
    /// its three kinds of first chunk gives it.
    fn webp_headers(width: u32, height: u32) -> [Vec<u8>; 3] {
        let riff = |chunk: &[u8], body: &[u8]| {
            let mut data = b"RIFF\0\0\0\0WEBP".to_vec();
            data.extend(chunk);
            data.extend((body.len() as u32).to_le_bytes());
            data.extend(body);
            data
        };
        let (wide, high) = (width - 1, height - 1);
        let mut extended = vec![0u8; 4];
        extended.extend(&wide.to_le_bytes()[..3]);
        extended.extend(&high.to_le_bytes()[..3]);
        let mut lossless = vec![0x2f];
        lossless.extend((wide | (high << 14)).to_le_bytes());
        let mut lossy = vec![0x10, 0x02, 0x00, 0x9d, 0x01, 0x2a];
        lossy.extend((width as u16).to_le_bytes());
        lossy.extend((height as u16).to_le_bytes());
        [
            riff(b"VP8X", &extended),
            riff(b"VP8L", &lossless),
            riff(b"VP8 ", &lossy),
        ]
    }

    #[test]
    fn the_size_of_a_webp_picture_is_read() {
        for header in webp_headers(16_383, 9_000) {
            assert_eq!(declared_size(&header), Some((16_383, 9_000)));
        }
    }

    #[test]
    fn an_svg_draws_only_pictures_it_can_size_within_the_cap() {
        let [_, lossless, _] = webp_headers(16_383, 16_383);
        assert!(!within_pixel_cap(&lossless));
        let [_, small, _] = webp_headers(100, 100);
        assert!(within_pixel_cap(&small));
    }

    #[test]
    fn a_huge_svg_is_drawn_within_the_pixel_cap() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="30000" height="30000"><rect width="10" height="10"/></svg>"#;
        let png = svg_to_png(svg, 2.0).expect("drawn smaller");
        let (width, height) = image::ImageReader::new(std::io::Cursor::new(&png))
            .with_guessed_format()
            .unwrap()
            .into_dimensions()
            .unwrap();
        assert!(
            u64::from(width) * u64::from(height) <= MAX_RASTER_PIXELS,
            "{width}x{height}"
        );
        assert!(width > 1000 && width == height, "{width}x{height}");
    }

    #[test]
    fn generic_families_resolve_without_liberation_fonts() {
        use resvg::usvg::{self, fontdb};

        let mut database = (*super::system_svg_fonts()).clone();
        let liberation_ids: Vec<_> = database
            .faces()
            .filter(|face| face.families.iter().any(|(name, _)| name.starts_with("Liberation")))
            .map(|face| face.id)
            .collect();
        for id in liberation_ids {
            database.remove_face(id);
        }
        assert!(
            database.faces().next().is_some(),
            "test expects at least one non-Liberation font"
        );
        database.set_serif_family("Liberation Serif");
        database.set_sans_serif_family("Liberation Sans");
        database.set_monospace_family("Liberation Mono");
        super::set_generic_families(&mut database);

        for family in [
            fontdb::Family::Serif,
            fontdb::Family::SansSerif,
            fontdb::Family::Monospace,
        ] {
            assert!(
                database
                    .query(&fontdb::Query {
                        families: &[family],
                        ..Default::default()
                    })
                    .is_some(),
                "generic family {family:?} should resolve without Liberation fonts"
            );
        }

        let fontdb = std::sync::Arc::new(database);
        for css_family in ["sans-serif", "monospace", "serif"] {
            let svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"300\" height=\"100\">\
                 <text x=\"5\" y=\"20\" font-family=\"{css_family}\" font-size=\"12\">hello</text></svg>"
            );
            let options = usvg::Options {
                fontdb: fontdb.clone(),
                ..Default::default()
            };
            let tree = usvg::Tree::from_str(&svg, &options).unwrap();
            assert!(
                tree.root().abs_bounding_box().width() > 0.0,
                "SVG text with font-family={css_family} should draw glyphs"
            );
        }
    }

    #[test]
    fn generic_families_prefer_liberation_when_installed() {
        use resvg::usvg::fontdb::{Family, Query};

        let database = super::system_svg_fonts();
        for (preferred, generic) in [
            ("Liberation Serif", Family::Serif),
            ("Liberation Sans", Family::SansSerif),
            ("Liberation Mono", Family::Monospace),
        ] {
            let Some(expected_id) = database.query(&Query {
                families: &[Family::Name(preferred)],
                ..Default::default()
            }) else {
                continue;
            };
            let actual_id = database.query(&Query {
                families: &[generic],
                ..Default::default()
            });
            assert_eq!(actual_id, Some(expected_id), "{generic:?} should prefer {preferred}");
        }
    }

    #[test]
    fn generic_families_fall_back_to_any_loaded_face() {
        use resvg::usvg::fontdb::{Family, Query};

        let mut database = (*super::system_svg_fonts()).clone();
        let Some(kept_id) = database
            .faces()
            .find(|face| {
                face.families.first().is_some_and(|(name, _)| {
                    !super::SVG_SERIF_FAMILIES.contains(&name.as_str())
                        && !super::SVG_SANS_FAMILIES.contains(&name.as_str())
                        && !super::SVG_MONO_FAMILIES.contains(&name.as_str())
                })
            })
            .map(|face| face.id)
        else {
            return;
        };
        let drop_ids: Vec<_> = database
            .faces()
            .filter(|face| face.id != kept_id)
            .map(|face| face.id)
            .collect();
        for id in drop_ids {
            database.remove_face(id);
        }
        database.set_serif_family("No Such Serif");
        database.set_sans_serif_family("No Such Sans");
        database.set_monospace_family("No Such Mono");
        super::set_generic_families(&mut database);

        for generic in [Family::Serif, Family::SansSerif, Family::Monospace] {
            assert_eq!(
                database.query(&Query {
                    families: &[generic],
                    ..Default::default()
                }),
                Some(kept_id),
                "{generic:?} should fall back to the only loaded face"
            );
        }
    }
}
