use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

// Keep the artwork local, including when the application runs offline.
pub struct Artwork;
const PICTURES: &[(&str, &[u8])] = &[
    ("art/pin.svg", include_bytes!("art/pin.svg")),
    ("art/trash.svg", include_bytes!("art/trash.svg")),
    ("art/clip.svg", include_bytes!("art/clip.svg")),
    ("art/bag.svg", include_bytes!("art/bag.svg")),
    ("art/night.svg", include_bytes!("art/night.svg")),
    ("art/book.svg", include_bytes!("art/book.svg")),
    ("art/journal.svg", include_bytes!("art/journal.svg")),
    ("art/trip.svg", include_bytes!("art/trip.svg")),
];

impl AssetSource for Artwork {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = PICTURES.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut names = gpui_component_assets::Assets.list(path)?;
        names.extend(
            PICTURES
                .iter()
                .filter(|(name, _)| name.starts_with(path))
                .map(|(name, _)| SharedString::from(*name)),
        );
        Ok(names)
    }
}
