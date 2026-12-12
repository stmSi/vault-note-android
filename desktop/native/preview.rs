use super::*;
use ::image::{DynamicImage, Frame, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage};
use std::{collections::HashMap, io::Cursor};

const THUMB: u32 = 272;
const FULL: u32 = 3072;
const MAX_DECODE: u64 = 192 * 1024 * 1024;

pub(super) fn supported(file: &VaultAttachment) -> bool {
    matches!(
        file.mime_type.as_str(),
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "application/pdf"
    )
}

fn raster(bytes: &[u8], edge: u32) -> Option<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if !matches!(
        reader.format()?,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP
    ) {
        return None;
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(32768);
    limits.max_image_height = Some(32768);
    limits.max_alloc = Some(MAX_DECODE);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > MAX_DECODE / 4
        || decoder.total_bytes() > MAX_DECODE
    {
        return None;
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if width.max(height) > edge {
        image = image.thumbnail(edge, edge);
    }
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Some(image.into_rgba8())
}

fn first_page(bytes: Zeroizing<Vec<u8>>, edge: u32) -> Option<RgbaImage> {
    use hayro::{
        PixmapSettings, RenderCache, hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
    };
    let doc = Pdf::new(Arc::new(bytes)).ok()?;
    let page = doc.pages().first()?;
    let (w, h) = page.render_dimensions();
    let scale = edge as f32 / w.max(h);
    if !scale.is_finite()
        || !w.is_finite()
        || !h.is_finite()
        || w.min(h) <= 0.
        || w.min(h) * scale < 1.
    {
        return None;
    }
    let pixmap = hayro::render(
        page,
        &RenderCache::new(),
        &Default::default(),
        &Default::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    RgbaImage::from_raw(
        pixmap.width().into(),
        pixmap.height().into(),
        pixmap.data_as_u8_slice().to_vec(),
    )
}

async fn load(
    pool: &tokio::runtime::Handle,
    rt: Arc<RuntimeState>,
    file: VaultAttachment,
    edge: u32,
) -> Option<Arc<RenderImage>> {
    // Acquiring the permit before spawning means a cancelled view cannot
    // leave a queue of expensive stale requests behind it.
    static WORKERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let permit = WORKERS.acquire().await.ok()?;
    pool.spawn_blocking(move || {
        let _permit = permit;
        let pdf = file.mime_type == "application/pdf";
        let bytes = rt
            .with_services(|s| {
                s.attachments
                    .preview_bytes(&file.id, pdf, 100 * 1024 * 1024)
            })
            .ok()?;
        let mut pixels = if pdf {
            first_page(bytes, edge)?
        } else {
            raster(&bytes, edge)?
        };
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2); // GPUI consumes straight-alpha BGRA.
        }
        Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
    })
    .await
    .ok()
    .flatten()
}

#[derive(Default)]
pub(super) struct Gallery {
    files: Vec<VaultAttachment>,
    pub thumbs: HashMap<String, Option<Arc<RenderImage>>>,
    pub viewer: Option<Viewer>,
    thumbnails: Option<Task<()>>,
    full: Option<Task<()>>,
}

pub(super) struct Viewer {
    pub file: VaultAttachment,
    pub image: Option<Arc<RenderImage>>,
    pub loading: bool,
    pub zoom: f32,
    pub offset: Point<Pixels>,
    pub drag: Option<Point<Pixels>>,
}

impl Viewer {
    pub const HEADER: f32 = 72.;
    pub const FOOTER: f32 = 48.;
    pub fn viewport(w: &Window) -> Size<Pixels> {
        let size = w.viewport_size();
        gpui::size(
            size.width,
            (size.height - px(Self::HEADER + Self::FOOTER)).max(px(1.)),
        )
    }
    pub fn geometry(&self, viewport: Size<Pixels>) -> Bounds<Pixels> {
        let Some(image) = &self.image else {
            return Bounds::default();
        };
        let dim = image.size(0);
        let (width, height) = (dim.width.0 as f32, dim.height.0 as f32);
        let fit = ((f32::from(viewport.width) - 40.) / width)
            .min((f32::from(viewport.height) - 40.) / height)
            .max(0.01);
        let scaled = size(px(width * fit * self.zoom), px(height * fit * self.zoom));
        let center = point(
            (viewport.width - scaled.width) / 2.,
            (viewport.height - scaled.height) / 2.,
        );
        let clamp = |margin: Pixels, offset: Pixels| {
            let limit = (-margin).max(px(0.));
            margin + offset.clamp(-limit, limit)
        };
        Bounds::new(
            point(
                clamp(center.x, self.offset.x),
                clamp(center.y, self.offset.y),
            ),
            scaled,
        )
    }
    pub fn adjust(&mut self, viewport: Size<Pixels>, factor: f32, anchor: Point<Pixels>) {
        let old = self.zoom;
        self.zoom = if factor == 0. {
            1.
        } else {
            (old * factor).clamp(1., 8.)
        };
        let ratio = self.zoom / old;
        self.offset = self.offset * ratio + anchor * (1. - ratio);
        self.clamp(viewport);
    }
    pub fn clamp(&mut self, viewport: Size<Pixels>) {
        let bounds = self.geometry(viewport);
        self.offset = bounds.origin
            - point(
                (viewport.width - bounds.size.width) / 2.,
                (viewport.height - bounds.size.height) / 2.,
            );
    }
}

impl Vault {
    pub(super) fn sync_gallery(&mut self, w: &mut Window, cx: &mut Cx) {
        let files = self
            .editor
            .as_ref()
            .filter(|_| self.auth.unlocked)
            .map(|e| e.files.as_slice())
            .unwrap_or_default();
        if files == self.gallery.files {
            return;
        }
        let files = files.to_vec();
        self.close_preview(w);
        self.gallery.thumbnails = None;
        for image in self.gallery.thumbs.drain().filter_map(|(_, image)| image) {
            let _ = w.drop_image(image);
        }
        self.gallery.files = files.clone();
        if files.is_empty() {
            return;
        }
        let rt = self.runtime.clone();
        let pool = self.pool.clone();
        self.gallery.thumbnails = Some(cx.spawn_in(w, async move |this, cx| {
            for file in files.into_iter().filter(supported) {
                let id = file.id.clone();
                let image = load(&pool, rt.clone(), file, THUMB).await;
                if this
                    .update(cx, |v, cx| {
                        if v.auth.unlocked {
                            v.gallery.thumbs.insert(id, image);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
    pub(super) fn close_preview(&mut self, w: &mut Window) {
        self.gallery.full = None;
        if let Some(image) = self.gallery.viewer.take().and_then(|v| v.image) {
            let _ = w.drop_image(image);
        }
    }
    pub(super) fn open_preview(&mut self, id: String, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let file = self
            .gallery
            .files
            .iter()
            .find(|f| f.id == id && supported(f))
            .cloned()
            .ok_or(AppError::NotFound)?;
        self.flush(cx)?;
        self.close_preview(w);
        w.blur();
        self.gallery.viewer = Some(Viewer {
            file: file.clone(),
            image: None,
            loading: true,
            zoom: 1.,
            offset: Point::default(),
            drag: None,
        });
        let rt = self.runtime.clone();
        let pool = self.pool.clone();
        self.gallery.full = Some(cx.spawn_in(w, async move |this, cx| {
            let image = load(&pool, rt, file, FULL).await;
            this.update(cx, |v, cx| {
                if let Some(viewer) = &mut v.gallery.viewer
                    && viewer.file.id == id
                {
                    viewer.loading = false;
                    viewer.image = image;
                    cx.notify();
                }
            })
            .ok();
        }));
        Ok(())
    }
}
