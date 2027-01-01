//! Biểu tượng SVG nhúng sẵn; đường dẫn khác chuyển cho bộ asset của gpui-kit.

use std::borrow::Cow;

use gpui_kit::*;

pub struct Assets;

macro_rules! svg_icon {
    ($body:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"##,
            $body,
            "</svg>"
        )
    };
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        let svg = match path {
            // Logo peaVoice: quả đậu với ba hạt.
            "pv/logo.svg" => svg_icon!(
                r##"<path fill="#000" stroke="none" fill-rule="evenodd" d="M21.5 2.5C20 14.5 12 21.5 2.5 21.5C3.5 11 10 3 21.5 2.5ZM7.6 14a2.2 2.2 0 1 0 0 4.4a2.2 2.2 0 1 0 0-4.4ZM12 9.3a2.6 2.6 0 1 0 0 5.2a2.6 2.6 0 1 0 0-5.2ZM16.6 5.4a2.1 2.1 0 1 0 0 4.2a2.1 2.1 0 1 0 0-4.2Z"/>"##
            ),
            "pv/play.svg" => svg_icon!(r#"<path d="M8 5.5v13l10.5-6.5z"/>"#),
            "pv/stop.svg" => svg_icon!(r#"<rect x="6.5" y="6.5" width="11" height="11" rx="1.5"/>"#),
            "pv/trash.svg" => svg_icon!(
                r#"<path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 12.5h9l1-12.5M10 11v5M14 11v5"/>"#
            ),
            "pv/folder.svg" => svg_icon!(
                r#"<path d="M3.5 6.5h5.5l2 2.5h9.5v10h-17z"/>"#
            ),
            "pv/upload.svg" => svg_icon!(r#"<path d="M12 15V4M8 8l4-4 4 4M5 15v5h14v-5"/>"#),
            "pv/save.svg" => svg_icon!(r#"<path d="M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6"/>"#),
            "pv/refresh.svg" => svg_icon!(r#"<path d="M20 11a8 8 0 1 0-2.3 6.3M20 5v6h-6"/>"#),
            "pv/down.svg" => svg_icon!(r#"<path d="M6 9l6 6 6-6"/>"#),
            "pv/plus.svg" => svg_icon!(r#"<path d="M12 5v14M5 12h14"/>"#),
            "pv/x.svg" => svg_icon!(r#"<path d="M6 6l12 12M18 6L6 18"/>"#),
            "pv/minus.svg" => svg_icon!(r#"<path d="M5 12h14"/>"#),
            "pv/square.svg" => svg_icon!(r#"<rect x="5" y="5" width="14" height="14"/>"#),
            "pv/restore.svg" => svg_icon!(r#"<path d="M8 8V5h11v11h-3M5 8h11v11H5z"/>"#),
            "pv/mic.svg" => svg_icon!(
                r#"<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>"#
            ),
            "pv/chip.svg" => svg_icon!(
                r#"<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>"#
            ),
            "pv/sliders.svg" => svg_icon!(
                r#"<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>"#
            ),
            "pv/warn.svg" => svg_icon!(r#"<path d="M12 3.5L2.5 20h19zM12 10v4.5M12 17.5v.5"/>"#),
            _ => return gpui_kit::assets::Assets.load(path),
        };
        Ok(Some(Cow::Borrowed(svg.as_bytes())))
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
