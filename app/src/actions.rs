use rune::{ClipboardContent, ClipboardImage, FileDialogOptions, ImageLimits, SubtreeCaptureOptions, Tx};

use crate::state::{ExportFormat, RawImage, NO_IMAGE_IN_CLIPBOARD};
use crate::Shot;

pub const EXPORT_KEY: &str = "export-paper";
const MAX_SOURCE_SIDE: u32 = 16_384;

pub fn paste(_: &mut Shot, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut Shot, content, _| {
        match content.image().and_then(ClipboardImage::to_rgba) {
            Some(img) => {
                let (width, height) = img.dimensions();
                s.ed.load_base(RawImage { width, height, rgba: img.into_raw() });
            }
            None => s.ed.notice = Some(NO_IMAGE_IN_CLIPBOARD.into()),
        }
    });
}

pub fn open_file(_: &mut Shot, tx: &mut Tx) {
    let options = FileDialogOptions::new().filter("圖片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"]);
    tx.open_file(options, |s: &mut Shot, answer, _| {
        let Ok(Some(path)) = answer else { return };
        match decode_file(&path) {
            Ok(img) => s.ed.load_base(img),
            Err(e) => s.ed.notice = Some(format!("無法開啟圖片：{e}")),
        }
    });
}

fn decode_file(path: &std::path::Path) -> Result<RawImage, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let limits = ImageLimits::new().with_max_source_side(MAX_SOURCE_SIDE);
    let (width, height, rgba) = rune::raster_rgba_contain(&bytes, MAX_SOURCE_SIDE, MAX_SOURCE_SIDE, limits)
        .map_err(|e| e.to_string())?;
    Ok(RawImage { width, height, rgba })
}

/// Captures the always-mounted unzoomed copy; a copy mounted only for the capture comes back as a low-res placeholder.
/// `job` runs on a worker thread so large screenshots don't freeze the window while they encode.
fn export(s: &mut Shot, tx: &mut Tx, job: impl FnOnce(u32, u32, Vec<u8>) -> ExportDone + Send + 'static) {
    s.ed.finish_editing(true);
    let (Some(base), Some(handle)) = (&s.ed.base, s.handle.clone()) else { return };
    let (w, h) = (base.width, base.height);
    s.ed.notice = Some("匯出中…".into());
    tx.capture_subtree_with(EXPORT_KEY, SubtreeCaptureOptions::new().scale(1.0), move |s: &mut Shot, result, _| {
        let Ok(pixels) = result else {
            s.ed.notice = Some("匯出失敗".into());
            return;
        };
        std::thread::spawn(move || {
            let done = match pixels.to_rgba().and_then(|(cw, ch, rgba)| crop_rgba(cw, ch, &rgba, w, h)) {
                Some(rgba) => job(w, h, rgba),
                None => ExportDone::Failed("匯出失敗".into()),
            };
            handle.update(move |s, tx| match done {
                ExportDone::Copy(img) => {
                    tx.copy_rich(ClipboardContent::new("").with_image(img));
                    s.ed.notice = Some("已複製到剪貼簿".into());
                }
                ExportDone::Saved(msg) | ExportDone::Failed(msg) => s.ed.notice = Some(msg),
            });
        });
    });
}

enum ExportDone {
    Copy(ClipboardImage),
    Saved(String),
    Failed(String),
}

fn encode(format: ExportFormat, w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    match format {
        ExportFormat::Png => rune::encode_png_rgba8(w, h, rgba),
        ExportFormat::Webp => rune::encode_webp_lossless(w, h, rgba),
    }
    .map_err(|e| e.to_string())
}

pub fn copy(s: &mut Shot, tx: &mut Tx) {
    export(s, tx, |w, h, rgba| {
        match encode(ExportFormat::Png, w, h, &rgba).ok().and_then(ClipboardImage::from_png) {
            Some(img) => ExportDone::Copy(img),
            None => ExportDone::Failed("複製失敗".into()),
        }
    });
}

pub fn save(s: &mut Shot, tx: &mut Tx) {
    s.ed.finish_editing(true);
    if s.ed.base.is_none() {
        return;
    }
    let format = s.ed.format;
    let options = FileDialogOptions { file_name: Some(format!("shotmark.{}", format.ext())), ..FileDialogOptions::new() }
        .filter(format.ext().to_uppercase(), &[format.ext()]);
    tx.save_file(options, move |s: &mut Shot, answer, tx| {
        let Ok(Some(path)) = answer else { return };
        export(s, tx, move |w, h, rgba| {
            match encode(format, w, h, &rgba).and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string())) {
                Ok(()) => ExportDone::Saved(format!("已儲存 {}", path.display())),
                Err(e) => ExportDone::Failed(format!("儲存失敗：{e}")),
            }
        });
    });
}

/// Rounding the zoomed size back up can add a row or column; trim it so exports match the source.
fn crop_rgba(cw: u32, ch: u32, rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    if cw < w || ch < h {
        return None;
    }
    let row = w as usize * 4;
    Some((0..h as usize).flat_map(|y| &rgba[y * cw as usize * 4..][..row]).copied().collect())
}

#[cfg(test)]
mod tests {
    use super::crop_rgba;

    #[test]
    fn crop_trims_extra_row_and_column() {
        let px = |v: u8| [v, v, v, 255];
        let src: Vec<u8> = [1, 2, 9, 3, 4, 9, 9, 9, 9].iter().flat_map(|&v| px(v)).collect();
        let out = crop_rgba(3, 3, &src, 2, 2).unwrap();
        let expect: Vec<u8> = [1, 2, 3, 4].iter().flat_map(|&v| px(v)).collect();
        assert_eq!(out, expect);
    }

    #[test]
    fn crop_rejects_smaller_capture() {
        assert!(crop_rgba(1, 1, &[0; 4], 2, 2).is_none());
    }
}
