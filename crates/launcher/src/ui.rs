//! FastDeck's interface language (sidebar navigation, cards, accent, Allo Clean type)
//! translated to a dark palette for GPUI.
use gpui::{prelude::*, *};
use gpui_component::Theme;
use std::borrow::Cow;

/// Allo Clean (SIL OFL, see assets/fonts/OFL.txt). DirectWrite lists the bundled files under
/// these family names rather than the plain "Allo Clean" in their name tables.
pub const FONT: &str = "Allo Clean Sharp";
pub const FONT_SEMIBOLD: &str = "Allo Clean SemiBold Sharp";
const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/AlloClean-Regular.ttf"),
    include_bytes!("../assets/fonts/AlloClean-SemiBold.ttf"),
];

// FastDeck's token structure in a dark palette sampled from the Agent icon: a warm mauve cast for
// neutrals and the face's rose, coral and orange for accents.
pub const BG_WINDOW: u32 = 0x141215;
pub const BG_SIDEBAR: u32 = 0x0e0c0f;
pub const BG_SURFACE: u32 = 0x1b181c;
pub const BG_INPUT: u32 = 0x110f12;
pub const BG_HOVER: u32 = 0x261f25;
pub const BG_CHIP: u32 = 0x1f1b20;
pub const BORDER_SUBTLE: u32 = 0x2a2429;
pub const BORDER_CONTROL: u32 = 0x382f36;
pub const BORDER_HOVER: u32 = 0x53464f;
pub const TEXT_PRIMARY: u32 = 0xf6eff1;
pub const TEXT_SECONDARY: u32 = 0xb8aab0;
pub const TEXT_MUTED: u32 = 0x86777e;
/// Icon colors: rose (forehead), coral (brow) and orange (cheek).
pub const ROSE: u32 = 0xda607d;
pub const ACCENT: u32 = 0xfb6462;
pub const ORANGE: u32 = 0xfc7d3a;
pub const ACCENT_TEXT: u32 = 0xff9e86;
pub const ACCENT_SOFT: u32 = 0x2e1a20;
pub const ACCENT_BORDER: u32 = 0x74364a;
/// Dark ink for text on the warm gradient, which white would not contrast with enough.
pub const ON_ACCENT: u32 = 0x1d1013;
pub const SUCCESS: u32 = 0x34c48a;
pub const WARN: u32 = 0xe0a23a;
pub const DANGER: u32 = 0xc4383e;

/// Registers the fonts and points gpui-component inputs at the palette.
pub fn install(cx: &mut App) {
    cx.text_system()
        .add_fonts(FONTS.iter().map(|f| Cow::Borrowed(*f)).collect())
        .expect("load Allo Clean");
    let theme = Theme::global_mut(cx);
    theme.font_family = FONT.into();
    theme.font_size = px(14.);
    theme.radius = px(8.);
    theme.shadow = false;
    let colors = &mut theme.colors;
    colors.background = rgb(BG_INPUT).into();
    colors.foreground = rgb(TEXT_PRIMARY).into();
    colors.input = rgb(BORDER_CONTROL).into();
    colors.ring = rgb(ACCENT).into();
    colors.caret = rgb(ACCENT_TEXT).into();
    colors.muted = rgb(BG_CHIP).into();
    colors.muted_foreground = rgb(TEXT_MUTED).into();
    colors.selection = rgba(0xfb646259).into();
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Assistant,
    Mic,
    Models,
    Download,
    Play,
    Check,
    Refresh,
    Studio,
    Speaker,
    Keyboard,
    User,
    Key,
    Minimize,
    Maximize,
    Close,
}

impl Icon {
    fn path(self) -> &'static str {
        match self {
            Icon::Assistant => "icons/assistant.svg",
            Icon::Mic => "icons/mic.svg",
            Icon::Models => "icons/models.svg",
            Icon::Download => "icons/download.svg",
            Icon::Play => "icons/play.svg",
            Icon::Check => "icons/check.svg",
            Icon::Refresh => "icons/refresh.svg",
            Icon::Studio => "icons/studio.svg",
            Icon::Speaker => "icons/speaker.svg",
            Icon::Keyboard => "icons/keyboard.svg",
            Icon::User => "icons/user.svg",
            Icon::Key => "icons/key.svg",
            Icon::Minimize => "icons/minimize.svg",
            Icon::Maximize => "icons/maximize.svg",
            Icon::Close => "icons/close.svg",
        }
    }
    fn shape(path: &str) -> Option<&'static str> {
        Some(match path {
            "icons/assistant.svg" => {
                r#"<rect x="4" y="7.5" width="16" height="12" rx="3.5"/><path d="M12 3.5v4M9.5 12.5v1.5M14.5 12.5v1.5M2 12.5v3M22 12.5v3"/>"#
            }
            "icons/mic.svg" => {
                r#"<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>"#
            }
            "icons/models.svg" => {
                r#"<rect x="6" y="6" width="12" height="12" rx="2.5"/><path d="M9.5 2.5V6M14.5 2.5V6M9.5 18v3.5M14.5 18v3.5M2.5 9.5H6M2.5 14.5H6M18 9.5h3.5M18 14.5h3.5"/>"#
            }
            "icons/download.svg" => r#"<path d="M12 3.5v11.5M7 10.5l5 5 5-5M4.5 20h15"/>"#,
            "icons/play.svg" => r#"<path d="M7.5 5v14l11-7z"/>"#,
            "icons/check.svg" => r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#,
            "icons/refresh.svg" => r#"<path d="M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5"/>"#,
            "icons/studio.svg" => {
                r#"<rect x="3" y="4" width="18" height="13" rx="2.5"/><path d="M8.5 21h7M12 17v4"/>"#
            }
            "icons/speaker.svg" => {
                r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/><path d="M16 9a4.5 4.5 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11"/>"#
            }
            "icons/keyboard.svg" => {
                r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h1M10 10h1M13.5 10h1M17 10h.5M7.5 14h9"/>"#
            }
            "icons/user.svg" => {
                r#"<circle cx="12" cy="8" r="4"/><path d="M4.5 20.5a7.5 7.5 0 0 1 15 0"/>"#
            }
            "icons/key.svg" => {
                r#"<circle cx="8" cy="15.5" r="4"/><path d="M11 12.5L20 3.5M16 7.5l3 3"/>"#
            }
            "icons/minimize.svg" => r#"<path d="M6 12h12"/>"#,
            "icons/maximize.svg" => r#"<rect x="6" y="6" width="12" height="12" rx="1.5"/>"#,
            "icons/close.svg" => r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#,
            _ => return None,
        })
    }
}

/// Serves the line icons above as SVG files. Only their alpha matters: GPUI tints them.
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Icon::shape(path).map(|shape| {
            Cow::Owned(
                format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{shape}</svg>"#
                )
                .into_bytes(),
            )
        }))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

pub fn icon(icon: Icon, size: f32, color: u32) -> Svg {
    svg()
        .path(icon.path())
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

pub fn semibold(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .font_family(FONT_SEMIBOLD)
        .text_size(px(size))
        .text_color(rgb(TEXT_PRIMARY))
        .child(text.into())
}

pub fn muted(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(TEXT_SECONDARY))
        .child(text.into())
}

pub fn page_title(text: impl Into<SharedString>) -> Div {
    semibold(text, 30.)
}

pub fn section_heading(text: impl Into<SharedString>) -> Div {
    semibold(text, 17.)
}

pub fn field_label(text: impl Into<SharedString>) -> Div {
    semibold(text, 13.5)
}

pub fn row() -> Div {
    div().flex().items_center().gap_2()
}

pub fn column() -> Div {
    div().flex().flex_col().gap_2()
}

pub fn card() -> Div {
    column()
        .gap_3()
        .p_4()
        .bg(rgb(BG_SURFACE))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
}

pub fn divider() -> Div {
    div().h(px(1.)).w_full().bg(rgb(BORDER_SUBTLE))
}

/// Status pill such as "Default" or "Available".
pub fn badge(text: impl Into<SharedString>) -> Div {
    div()
        .px_2()
        .py_0p5()
        .rounded(px(6.))
        .bg(rgb(ACCENT_SOFT))
        .text_size(px(12.))
        .text_color(rgb(ACCENT_TEXT))
        .child(text.into())
}

fn button_base(id: &'static str, glyph: Option<Icon>, label: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .flex_none()
        .justify_center()
        .h(px(38.))
        .px_4()
        .rounded(px(9.))
        .when_some(glyph, |b, glyph| b.child(icon(glyph, 15., TEXT_PRIMARY)))
        .child(label)
}

/// Left-to-right blend across the icon's face colors.
pub fn accent_gradient(from: u32, to: u32) -> Background {
    linear_gradient(
        90.,
        linear_color_stop(rgb(from), 0.),
        linear_color_stop(rgb(to), 1.),
    )
}

/// Warm gradient call to action.
pub fn primary_button(
    id: &'static str,
    glyph: Option<Icon>,
    label: &'static str,
    disabled: bool,
) -> Stateful<Div> {
    let button = row()
        .id(id)
        .flex_none()
        .justify_center()
        .h(px(38.))
        .px_5()
        .rounded(px(9.))
        .bg(accent_gradient(ROSE, ORANGE))
        .text_color(rgb(ON_ACCENT))
        .font_family(FONT_SEMIBOLD)
        .when_some(glyph, |b, glyph| b.child(icon(glyph, 15., ON_ACCENT)))
        .child(label);
    if disabled {
        button.opacity(0.45)
    } else {
        button
            .cursor_pointer()
            .hover(|h| h.bg(accent_gradient(ACCENT, 0xfda04a)))
    }
}

/// Outlined neutral button.
pub fn secondary_button(
    id: &'static str,
    glyph: Option<Icon>,
    label: &'static str,
    disabled: bool,
) -> Stateful<Div> {
    let button = button_base(id, glyph, label)
        .bg(rgb(BG_SURFACE))
        .border_1()
        .border_color(rgb(BORDER_CONTROL))
        .text_size(px(13.5));
    if disabled {
        button.opacity(0.45)
    } else {
        button
            .cursor_pointer()
            .hover(|h| h.bg(rgb(BG_HOVER)).border_color(rgb(BORDER_HOVER)))
    }
}

/// Full-width sidebar entry with an icon and label, like FastDeck's navigation.
pub fn nav_item(id: &'static str, glyph: Icon, label: &'static str, active: bool) -> Stateful<Div> {
    row()
        .id(id)
        .h(px(46.))
        .px(px(15.))
        .gap(px(15.))
        .rounded(px(10.))
        .cursor_pointer()
        .child(icon(
            glyph,
            21.,
            if active { ACCENT_TEXT } else { TEXT_SECONDARY },
        ))
        .child(
            div()
                .flex_1()
                .text_size(px(15.5))
                .when(active, |d| d.font_family(FONT_SEMIBOLD))
                .child(label),
        )
        .when(active, |b| b.bg(rgb(ACCENT_SOFT)))
        .when(!active, |b| b.hover(|h| h.bg(rgb(BG_HOVER))))
}

/// One option of a segmented tab strip (active: soft rose fill with a rose hairline).
pub fn segment(
    id: (&'static str, usize),
    label: &'static str,
    active: bool,
    disabled: bool,
) -> Stateful<Div> {
    row()
        .id(id)
        .flex_1()
        .h(px(38.))
        .justify_center()
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(if active { ACCENT_BORDER } else { BG_INPUT }))
        .text_color(rgb(if active { ACCENT_TEXT } else { TEXT_SECONDARY }))
        .child(label)
        .when(active, |b| {
            b.bg(rgb(ACCENT_SOFT)).font_family(FONT_SEMIBOLD)
        })
        .when(!active && !disabled, |b| {
            b.cursor_pointer()
                .hover(|h| h.bg(rgb(BG_HOVER)).text_color(rgb(TEXT_PRIMARY)))
        })
}

/// Minimize, maximize and close, hit-tested by Windows so snap layouts keep working.
pub fn window_controls() -> Div {
    let button = |id: &'static str, glyph: Icon, area: WindowControlArea, danger: bool| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(36.))
            .h(px(28.))
            .rounded(px(6.))
            .window_control_area(area)
            .child(icon(glyph, 14., TEXT_SECONDARY))
            .hover(move |h| {
                if danger {
                    h.bg(rgb(DANGER))
                } else {
                    h.bg(rgb(BG_HOVER))
                }
            })
    };
    row()
        .gap_0p5()
        .child(button(
            "minimize",
            Icon::Minimize,
            WindowControlArea::Min,
            false,
        ))
        .child(button(
            "maximize",
            Icon::Maximize,
            WindowControlArea::Max,
            false,
        ))
        .child(button("close", Icon::Close, WindowControlArea::Close, true))
}
