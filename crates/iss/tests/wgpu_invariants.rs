//! Pillar 5 Dual-Backend `wgpu` Invariant Gate.
//!
//! Compiles and passes under BOTH default features (`tiny-skia`) AND pure `wgpu`
//! (`--no-default-features --features wgpu`, zero `tiny-skia` dependency!), proving every
//! backend-agnostic and `wgpu`-critical structural invariant holds end-to-end.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::svg as adv_svg;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::Tree;
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::font::{Family, Style as FontStyle, Weight};
use iced::widget::image as widget_image;
use iced::widget::svg as widget_svg;
use iced::widget::Space;
use iced::{
    mouse, window, Background, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Size,
    Theme, Transformation, Vector,
};

use iss::*;

static MOCK_PARAGRAPH_BUILDS: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone)]
struct MockParagraph {
    content: String,
    font: Font,
    size: Pixels,
    line_height: adv_text::LineHeight,
    align_x: adv_text::Alignment,
    align_y: alignment::Vertical,
    wrapping: adv_text::Wrapping,
    shaping: adv_text::Shaping,
    bounds: Size,
    min_bounds: Size,
}

impl Default for MockParagraph {
    fn default() -> Self {
        Self {
            content: String::new(),
            font: Font::DEFAULT,
            size: Pixels(16.0),
            line_height: adv_text::LineHeight::default(),
            align_x: adv_text::Alignment::Default,
            align_y: alignment::Vertical::Top,
            wrapping: adv_text::Wrapping::default(),
            shaping: adv_text::Shaping::default(),
            bounds: Size::ZERO,
            min_bounds: Size::ZERO,
        }
    }
}

impl adv_text::Paragraph for MockParagraph {
    type Font = Font;

    fn with_text(text: adv_text::Text<&str, Font>) -> Self {
        MOCK_PARAGRAPH_BUILDS.fetch_add(1, Ordering::Relaxed);
        let lh = text.line_height.to_absolute(text.size).0;
        let w = (text.content.chars().count() as f32) * (text.size.0 * 0.55);
        Self {
            content: text.content.to_owned(),
            font: text.font,
            size: text.size,
            line_height: text.line_height,
            align_x: text.align_x,
            align_y: text.align_y,
            wrapping: text.wrapping,
            shaping: text.shaping,
            bounds: text.bounds,
            min_bounds: Size::new(w.min(text.bounds.width), lh.max(text.size.0)),
        }
    }

    fn with_spans<Link>(text: adv_text::Text<&[adv_text::Span<'_, Link, Font>], Font>) -> Self {
        let joined: String = text.content.iter().map(|s| s.text.as_ref()).collect();
        Self::with_text(adv_text::Text {
            content: joined.as_str(),
            bounds: text.bounds,
            size: text.size,
            line_height: text.line_height,
            font: text.font,
            align_x: text.align_x,
            align_y: text.align_y,
            shaping: text.shaping,
            wrapping: text.wrapping,
        })
    }

    fn resize(&mut self, new_bounds: Size) {
        self.bounds = new_bounds;
    }

    fn compare(&self, text: adv_text::Text<(), Font>) -> adv_text::Difference {
        if self.font != text.font
            || (self.size.0 - text.size.0).abs() > 1e-4
            || self.line_height != text.line_height
            || self.align_x != text.align_x
            || self.align_y != text.align_y
            || self.wrapping != text.wrapping
            || self.shaping != text.shaping
        {
            adv_text::Difference::Shape
        } else if (self.bounds.width - text.bounds.width).abs() > 1e-4
            || (self.bounds.height - text.bounds.height).abs() > 1e-4
        {
            adv_text::Difference::Bounds
        } else {
            adv_text::Difference::None
        }
    }

    fn size(&self) -> Pixels {
        self.size
    }

    fn font(&self) -> Font {
        self.font
    }

    fn line_height(&self) -> adv_text::LineHeight {
        self.line_height
    }

    fn align_x(&self) -> adv_text::Alignment {
        self.align_x
    }

    fn align_y(&self) -> alignment::Vertical {
        self.align_y
    }

    fn wrapping(&self) -> adv_text::Wrapping {
        self.wrapping
    }

    fn shaping(&self) -> adv_text::Shaping {
        self.shaping
    }

    fn bounds(&self) -> Size {
        self.bounds
    }

    fn min_bounds(&self) -> Size {
        self.min_bounds
    }

    fn hit_test(&self, _point: Point) -> Option<adv_text::Hit> {
        None
    }

    fn hit_span(&self, _point: Point) -> Option<usize> {
        None
    }

    fn span_bounds(&self, _index: usize) -> Vec<Rectangle> {
        Vec::new()
    }

    fn grapheme_position(&self, _line: usize, _index: usize) -> Option<Point> {
        Some(Point::ORIGIN)
    }
}

#[derive(Debug, Clone)]
struct RecordedQuad {
    bounds: Rectangle,
    bg: Option<Color>,
    border_color: Color,
    border_width: f32,
}

#[derive(Debug, Clone)]
struct RecordedImage {
    bounds: Rectangle,
    border_radius: [f32; 4],
    opacity: f32,
    rgba_size: Option<(u32, u32)>,
}

#[derive(Debug, Clone)]
struct RecordedSvg {
    color: Option<Color>,
    opacity: f32,
}

#[derive(Debug, Clone)]
struct RecordedText {
    content: String,
    font: Font,
    color: Color,
}

/// Non-`tiny-skia` recording renderer exercising the exact `wgpu` codepaths across all widgets
/// without requiring a live GPU surface.
struct MockWgpuRenderer {
    default_font: Font,
    quads: Vec<RecordedQuad>,
    images: Vec<RecordedImage>,
    svgs: Vec<RecordedSvg>,
    texts: Vec<RecordedText>,
    transformations: Vec<Transformation>,
}

impl Default for MockWgpuRenderer {
    fn default() -> Self {
        Self::with_font(Font::DEFAULT)
    }
}

impl MockWgpuRenderer {
    fn with_font(default_font: Font) -> Self {
        Self {
            default_font,
            quads: Vec::new(),
            images: Vec::new(),
            svgs: Vec::new(),
            texts: Vec::new(),
            transformations: Vec::new(),
        }
    }

    fn clear_records(&mut self) {
        self.quads.clear();
        self.images.clear();
        self.svgs.clear();
        self.texts.clear();
        self.transformations.clear();
    }
}

impl renderer::Renderer for MockWgpuRenderer {
    fn start_layer(&mut self, _bounds: Rectangle) {}
    fn end_layer(&mut self) {}
    fn start_transformation(&mut self, transformation: Transformation) {
        self.transformations.push(transformation);
    }
    fn end_transformation(&mut self) {}
    fn fill_quad(&mut self, quad: renderer::Quad, background: impl Into<Background>) {
        let bg = match background.into() {
            Background::Color(c) if c.a > 0.0 => Some(c),
            _ => None,
        };
        self.quads.push(RecordedQuad {
            bounds: quad.bounds,
            bg,
            border_color: quad.border.color,
            border_width: quad.border.width,
        });
    }
    fn reset(&mut self, _new_bounds: Rectangle) {
        self.clear_records();
    }
    fn allocate_image(
        &mut self,
        _handle: &adv_image::Handle,
        callback: impl FnOnce(Result<adv_image::Allocation, adv_image::Error>) + Send + 'static,
    ) {
        callback(Err(adv_image::Error::Unsupported));
    }
}

impl adv_image::Renderer for MockWgpuRenderer {
    type Handle = widget_image::Handle;

    fn load_image(&self, _handle: &Self::Handle) -> Result<adv_image::Allocation, adv_image::Error> {
        Err(adv_image::Error::Unsupported)
    }

    fn measure_image(&self, handle: &Self::Handle) -> Option<Size<u32>> {
        match handle {
            widget_image::Handle::Rgba { width, height, .. } => Some(Size::new(*width, *height)),
            _ => Some(Size::new(32, 32)),
        }
    }

    fn draw_image(
        &mut self,
        image: adv_image::Image<Self::Handle>,
        bounds: Rectangle,
        _clip_bounds: Rectangle,
    ) {
        let rgba_size = match &image.handle {
            widget_image::Handle::Rgba { width, height, .. } => Some((*width, *height)),
            _ => None,
        };
        let r = image.border_radius;
        self.images.push(RecordedImage {
            bounds,
            border_radius: [r.top_left, r.top_right, r.bottom_right, r.bottom_left],
            opacity: image.opacity,
            rgba_size,
        });
    }
}

impl adv_svg::Renderer for MockWgpuRenderer {
    fn measure_svg(&self, _handle: &widget_svg::Handle) -> Size<u32> {
        Size::new(24, 24)
    }

    fn draw_svg(&mut self, svg: adv_svg::Svg, _bounds: Rectangle, _clip_bounds: Rectangle) {
        self.svgs.push(RecordedSvg {
            color: svg.color,
            opacity: svg.opacity,
        });
    }
}

impl adv_text::Renderer for MockWgpuRenderer {
    type Font = Font;
    type Paragraph = MockParagraph;
    type Editor = ();

    const ICON_FONT: Font = Font::DEFAULT;
    const CHECKMARK_ICON: char = '\u{2713}';
    const ARROW_DOWN_ICON: char = '\u{25BE}';
    const SCROLL_UP_ICON: char = '\u{25B4}';
    const SCROLL_DOWN_ICON: char = '\u{25BE}';
    const SCROLL_LEFT_ICON: char = '\u{25C2}';
    const SCROLL_RIGHT_ICON: char = '\u{25B8}';
    const ICED_LOGO: char = '\u{2744}';

    fn default_font(&self) -> Font {
        self.default_font
    }

    fn default_size(&self) -> Pixels {
        Pixels(16.0)
    }

    fn fill_paragraph(
        &mut self,
        paragraph: &MockParagraph,
        _position: Point,
        color: Color,
        _clip_bounds: Rectangle,
    ) {
        self.texts.push(RecordedText {
            content: paragraph.content.clone(),
            font: paragraph.font,
            color,
        });
    }

    fn fill_editor(&mut self, _e: &(), _pos: Point, _color: Color, _clip: Rectangle) {}

    fn fill_text(
        &mut self,
        text: adv_text::Text<String, Font>,
        _pos: Point,
        color: Color,
        _clip: Rectangle,
    ) {
        self.texts.push(RecordedText {
            content: text.content,
            font: text.font,
            color,
        });
    }
}

type WgpuElem<'a, M = ()> = Element<'a, M, Theme, MockWgpuRenderer>;

struct DummyClipboard;
impl Clipboard for DummyClipboard {
    fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
        None
    }
    fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
}

fn color_near(a: Color, b: Color, tol: f32) -> bool {
    (a.r - b.r).abs() <= tol
        && (a.g - b.g).abs() <= tol
        && (a.b - b.b).abs() <= tol
        && (a.a - b.a).abs() <= tol
}

fn collect_leaf_bounds(layout: Layout<'_>, out: &mut Vec<Rectangle>) {
    let mut children = layout.children().peekable();
    if children.peek().is_none() {
        out.push(layout.bounds());
    } else {
        for c in children {
            collect_leaf_bounds(c, out);
        }
    }
}

struct MockOverlayHost<'a, M> {
    trigger: WgpuElem<'a, M>,
    overlay_content: WgpuElem<'a, M>,
}

impl<'a, M: 'a> MockOverlayHost<'a, M> {
    fn new(trigger: WgpuElem<'a, M>, overlay_content: WgpuElem<'a, M>) -> Self {
        Self {
            trigger,
            overlay_content,
        }
    }
}

impl<'a, M: 'a> Widget<M, Theme, MockWgpuRenderer> for MockOverlayHost<'a, M> {
    fn size(&self) -> Size<Length> {
        self.trigger.as_widget().size()
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.trigger), Tree::new(&self.overlay_content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.trigger, &self.overlay_content]);
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &MockWgpuRenderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.trigger
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut MockWgpuRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.trigger.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &MockWgpuRenderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, MockWgpuRenderer>> {
        let origin = layout.bounds().position() + translation;
        Some(overlay::Element::new(Box::new(MockSimpleOverlay {
            content: &mut self.overlay_content,
            tree: &mut tree.children[1],
            origin,
        })))
    }
}

struct MockSimpleOverlay<'a, 'b, M> {
    content: &'b mut WgpuElem<'a, M>,
    tree: &'b mut Tree,
    origin: Point,
}

impl<'a, 'b, M> overlay::Overlay<M, Theme, MockWgpuRenderer> for MockSimpleOverlay<'a, 'b, M> {
    fn layout(&mut self, renderer: &MockWgpuRenderer, bounds: Size) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(self.tree, renderer, &layout::Limits::new(Size::ZERO, bounds))
            .move_to(self.origin)
    }
    fn draw(
        &self,
        renderer: &mut MockWgpuRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.content.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }
    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &MockWgpuRenderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }
}

/// WGPU Invariant 1: `pure_2d_translation` works without `tiny-skia` and inverse-transforms
/// hover hit-testing onto the visually shifted bounds.
#[test]
fn wgpu_invariant_01_pure_2d_translation_without_tiny_skia() {
    let mut elem: WgpuElem = box_tw(
        Space::new().width(40).height(20),
        tw!("w-[40px] h-[20px] translate-x-4 translate-y-2 bg-[#EF4444] hover:bg-[#22C55E]"),
    );
    let mut renderer = MockWgpuRenderer::default();
    let mut tree = Tree::new(&elem);
    let vp = Rectangle::with_size(Size::new(120.0, 80.0));
    let node = elem
        .as_widget_mut()
        .layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, vp.size()));

    // Cursor over untranslated origin (10, 5) must NOT trigger hover (box shifted by +16, +8).
    elem.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Available(Point::new(10.0, 5.0)),
        &vp,
    );
    assert!(
        renderer
            .transformations
            .contains(&Transformation::translate(16.0, 8.0)),
        "pure 2D translation must emit Transformation::translate(16, 8) without tiny-skia, got {:?}",
        renderer.transformations
    );
    assert!(
        renderer
            .quads
            .iter()
            .any(|q| q.bg.is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0xEF4444)), 0.02))),
        "cursor at untranslated origin must stay base red, got {:?}",
        renderer.quads
    );

    // Cursor over visually translated rect (16 + 20, 8 + 10) MUST trigger hover green!
    renderer.clear_records();
    elem.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Available(Point::new(36.0, 18.0)),
        &vp,
    );
    assert!(
        renderer
            .quads
            .iter()
            .any(|q| q.bg.is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0x22C55E)), 0.02))),
        "cursor at translated rect must trigger hover green, got {:?}",
        renderer.quads
    );
}

/// WGPU Invariant 2: `IssImage` emits native hardware `Image::border_radius` from both own
/// `rounded-*` classes and ancestor `overflow-hidden rounded-*` (`RoundedClipGuard`).
#[test]
fn wgpu_invariant_02_iss_image_hardware_border_radius_and_rounded_clip() {
    let img_h = widget_image::Handle::from_rgba(4, 4, vec![255u8; 64]);
    let mut rec = MockWgpuRenderer::default();
    let vp = Rectangle::with_size(Size::new(100.0, 100.0));
    let lim = layout::Limits::new(Size::ZERO, vp.size());

    // Own `rounded-xl` (12px)
    let mut own: WgpuElem = image_tw(img_h.clone(), tw!("w-[80px] h-[60px] rounded-xl"));
    let mut t1 = Tree::new(&own);
    let n1 = own.as_widget_mut().layout(&mut t1, &rec, &lim);
    own.as_widget().draw(
        &t1,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n1),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert_eq!(
        rec.images.last().map(|i| i.border_radius),
        Some([12.0, 12.0, 12.0, 12.0]),
        "IssImage must emit hardware border_radius = 12.0 for rounded-xl"
    );

    // Ancestor `overflow-hidden rounded-2xl` (16px) inherited via `RoundedClipGuard`
    rec.clear_records();
    let mut clipped: WgpuElem = box_tw(
        image_tw(img_h, tw!("w-[80px] h-[60px]")),
        tw!("w-[80px] h-[60px] overflow-hidden rounded-2xl"),
    );
    let mut t2 = Tree::new(&clipped);
    let n2 = clipped.as_widget_mut().layout(&mut t2, &rec, &lim);
    clipped.as_widget().draw(
        &t2,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n2),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert_eq!(
        rec.images.last().map(|i| i.border_radius),
        Some([16.0, 16.0, 16.0, 16.0]),
        "IssImage inside overflow-hidden rounded-2xl must inherit hardware border_radius = 16.0"
    );
}

/// WGPU Invariant 3: `svg_tw` (`IssSvg`) and `svg_handle_tw` (`IssSvgHandle`) resolve dynamic
/// `dark_scope` and inherited `currentColor` cleanly on pure `wgpu`.
#[test]
fn wgpu_invariant_03_svg_dynamic_dark_scope_and_current_color() {
    let mut rec = MockWgpuRenderer::default();
    let vp = Rectangle::with_size(Size::new(64.0, 64.0));
    let lim = layout::Limits::new(Size::ZERO, vp.size());

    let svg_bytes =
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24"/></svg>"#;
    let svg_h = widget_svg::Handle::from_memory(svg_bytes.to_vec());

    // `svg_handle_tw` with own `dark:text-[#38BDF8]`
    let mut own_svg_h: WgpuElem = dark_scope(svg_handle_tw(
        svg_h.clone(),
        tw!("w-[24px] h-[24px] text-[#EF4444] dark:text-[#38BDF8] fill-current"),
    ));
    let mut t1 = Tree::new(&own_svg_h);
    let n1 = own_svg_h.as_widget_mut().layout(&mut t1, &rec, &lim);
    own_svg_h.as_widget().draw(
        &t1,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n1),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert!(
        rec.svgs
            .last()
            .and_then(|s| s.color)
            .is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0x38BDF8)), 0.01)),
        "svg_handle_tw must resolve dark:text-[#38BDF8] in dark_scope, got {:?}",
        rec.svgs
    );

    // `svg_handle_tw` inheriting ancestor `dark:text-[#22C55E]` via `fill-current`
    rec.clear_records();
    let mut inh_svg_h: WgpuElem = dark_scope(box_tw(
        svg_handle_tw(svg_h, tw!("w-[24px] h-[24px] fill-current")),
        tw!("text-[#EF4444] dark:text-[#22C55E]"),
    ));
    let mut t2 = Tree::new(&inh_svg_h);
    let n2 = inh_svg_h.as_widget_mut().layout(&mut t2, &rec, &lim);
    inh_svg_h.as_widget().draw(
        &t2,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n2),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert!(
        rec.svgs
            .last()
            .and_then(|s| s.color)
            .is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0x22C55E)), 0.01)),
        "svg_handle_tw fill-current must inherit ancestor dark:text-[#22C55E], got {:?}",
        rec.svgs
    );

    // `svg_tw` (`IssSvg`) resolves `dark_scope` + `currentColor` cleanly on BOTH backends.
    rec.clear_records();
    let scene = SvgScene::new(24.0, 24.0).rect(0.0, 0.0, 24.0, 24.0);
    let mut iss_svg: WgpuElem = dark_scope(box_tw(
        svg_tw(scene, tw!("w-[24px] h-[24px] fill-current")),
        tw!("text-[#EF4444] dark:text-[#38BDF8]"),
    ));
    let mut t3 = Tree::new(&iss_svg);
    let n3 = iss_svg.as_widget_mut().layout(&mut t3, &rec, &lim);
    iss_svg.as_widget().draw(
        &t3,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n3),
        mouse::Cursor::Unavailable,
        &vp,
    );
    #[cfg(not(feature = "tiny-skia"))]
    assert!(
        rec.quads
            .iter()
            .any(|q| q.bg.is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0x38BDF8)), 0.01))),
        "pure-wgpu IssSvg fallback must paint inherited dark:text-[#38BDF8], got {:?}",
        rec.quads
    );
    #[cfg(feature = "tiny-skia")]
    assert!(
        !rec.images.is_empty(),
        "tiny-skia IssSvg must emit cached raster handle"
    );
}

/// WGPU Invariant 4: `ScopedOverlay` propagates `dark_scope`, `dir_rtl`, `scale_scope(2.0)`, and
/// `theme_provider` into Iced `Widget::overlay` cleanly without `tiny-skia`.
#[test]
fn wgpu_invariant_04_scoped_overlay_propagates_dark_dir_scale_and_theme() {
    let custom_theme = Arc::new(theme! {
        color "brand" => IssColor::hex(0xA855F7),
    });
    let overlay_card: WgpuElem = box_tw(
        Space::new().width(40).height(20),
        tw!("w-[40px] h-[20px] bg-white dark:bg-(--color-brand) border-e-4 border-white shadow-md"),
    );
    let host: WgpuElem = Element::new(MockOverlayHost::new(
        Space::new().width(20).height(20).into(),
        overlay_card,
    ));
    let mut root: WgpuElem = dark_scope(dir_rtl(scale_scope(
        2.0,
        theme_provider(custom_theme, host),
    )));

    let mut rec = MockWgpuRenderer::default();
    let mut tree = Tree::new(&root);
    let vp = Rectangle::with_size(Size::new(200.0, 120.0));
    let node = root
        .as_widget_mut()
        .layout(&mut tree, &rec, &layout::Limits::new(Size::ZERO, vp.size()));

    {
        let mut ov = root
            .as_widget_mut()
            .overlay(&mut tree, Layout::new(&node), &rec, &vp, Vector::ZERO)
            .expect("overlay present");
        let ov_node = ov.as_overlay_mut().layout(&rec, vp.size());
        ov.as_overlay().draw(
            &mut rec,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&ov_node),
            mouse::Cursor::Unavailable,
        );
    }

    // 1. `dark_scope` + `theme_provider`: resolved `dark:bg-(--color-brand)` == `#A855F7`.
    assert!(
        rec.quads
            .iter()
            .any(|q| q.bg.is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0xA855F7)), 0.01))),
        "overlay must resolve dark:bg-(--color-brand) from dark_scope + theme_provider, got {:?}",
        rec.quads
    );
    // 2. `dir_rtl`: `border-e-4` flips to LEFT edge (`x == 0.0, width == 4.0`).
    assert!(
        rec.quads
            .iter()
            .any(|q| (q.bounds.x - 0.0).abs() < 0.5 && (q.bounds.width - 4.0).abs() < 0.5),
        "overlay must honor dir_rtl (border-e-4 flipped to left edge), got {:?}",
        rec.quads
    );
    // 3. `scale_scope(2.0)`: `shadow-md` inside overlay rasterizes at @2x physical scale
    //    (pixel width == 2x logical draw width!).
    let shadow_img = rec
        .images
        .iter()
        .find(|i| i.rgba_size.is_some())
        .expect("shadow-md image emitted in overlay");
    let (pw, _ph) = shadow_img.rgba_size.unwrap();
    let ratio = (pw as f32) / shadow_img.bounds.width.max(1.0);
    assert!(
        (ratio - 2.0).abs() < 0.15,
        "scale_scope(2.0) must propagate into overlay shadow-md (expected ~2x physical/logical ratio, got {ratio:.2}, img={shadow_img:?})"
    );
}

/// WGPU Invariant 5: `FallbackOpacityGuard` / `INHERITED_FALLBACK_OPACITY` propagates `opacity-50`
/// across nested `IssBox`, native `Container`, `IssText` (explicit + inherited color), `IssImage`,
/// `IssSvg`, and `IssSvgHandle` (and compounds nested `opacity-50` inside `opacity-50` to `0.25`).
#[test]
fn wgpu_invariant_05_fallback_opacity_propagation_across_nested_widgets() {
    let svg_bytes =
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="white"/></svg>"#;
    let svg_h = widget_svg::Handle::from_memory(svg_bytes.to_vec());
    let img_h = widget_image::Handle::from_rgba(2, 2, vec![255u8; 16]);
    let scene = SvgScene::new(16.0, 16.0).rect(0.0, 0.0, 16.0, 16.0);

    let mut root: WgpuElem = box_tw(
        flex_tw(
            vec![
                // Native Container fast-path box (`FeatureFlags::NONE`)
                box_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px] bg-white")),
                // Nested IssBox (`rounded-lg` + `ring-1`)
                box_tw(
                    Space::new().width(20).height(20),
                    tw!("w-[20px] h-[20px] bg-sky-500 rounded-lg ring-1 ring-white"),
                ),
                // Explicit-color IssText + inherited-color IssText
                text_tw("Explicit", tw!("text-white text-sm")).into(),
                text_tw("Inherited", tw!("text-sm")).into(),
                // IssImage
                image_tw(img_h, tw!("w-[16px] h-[16px]")),
                // IssSvgHandle: explicit tint, currentColor, and untinted
                svg_handle_tw(svg_h.clone(), tw!("w-[16px] h-[16px] fill-white")),
                svg_handle_tw(svg_h.clone(), tw!("w-[16px] h-[16px] fill-current")),
                svg_handle_tw(svg_h, tw!("w-[16px] h-[16px]")),
                // IssSvg
                svg_tw(scene, tw!("w-[16px] h-[16px] fill-white")),
            ],
            tw!("flex-row gap-1"),
        ),
        tw!("opacity-50 p-2"),
    );

    let mut rec = MockWgpuRenderer::default();
    let mut tree = Tree::new(&root);
    let vp = Rectangle::with_size(Size::new(300.0, 60.0));
    let node = root
        .as_widget_mut()
        .layout(&mut tree, &rec, &layout::Limits::new(Size::ZERO, vp.size()));
    root.as_widget().draw(
        &tree,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );

    assert!(
        rec.quads.len() >= 2 && rec.quads.iter().all(|q| {
            let bg_ok = q.bg.is_none_or(|c| (c.a - 0.5).abs() <= 0.02);
            let bd_ok = q.border_width <= 0.0 || (q.border_color.a - 0.5).abs() <= 0.02;
            bg_ok && bd_ok
        }),
        "every descendant quad (native Container + IssBox + ring) must dim to 0.50, got {:?}",
        rec.quads
    );
    assert_eq!(rec.texts.len(), 2, "both explicit and inherited IssText must draw");
    for t in &rec.texts {
        assert!(
            (t.color.a - 0.5).abs() <= 0.02,
            "IssText '{}' must dim to 0.50 (no missed dimming, no 0.25 double-dim), got {:?}",
            t.content,
            t.color
        );
    }
    assert_eq!(rec.svgs.len(), 3, "all 3 IssSvgHandle variants must draw");
    for s in &rec.svgs {
        let eff = s.color.map_or(1.0, |c| c.a) * s.opacity;
        assert!(
            (eff - 0.5).abs() <= 0.02,
            "IssSvgHandle effective opacity must be 0.50, got {eff} ({s:?})"
        );
    }
    assert!(
        rec.images.iter().any(|i| (i.opacity - 0.5).abs() <= 0.02),
        "IssImage must dim to 0.50, got {:?}",
        rec.images
    );

    // Nested `opacity-50` inside `opacity-50` compounds to `0.25`.
    rec.clear_records();
    let mut nested: WgpuElem = box_tw(
        box_tw(
            box_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px] bg-white")),
            tw!("opacity-50"),
        ),
        tw!("opacity-50"),
    );
    let mut nt = Tree::new(&nested);
    let nn = nested
        .as_widget_mut()
        .layout(&mut nt, &rec, &layout::Limits::new(Size::ZERO, vp.size()));
    nested.as_widget().draw(
        &nt,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&nn),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert!(
        rec.quads
            .iter()
            .any(|q| q.bg.is_some_and(|c| (c.a - 0.25).abs() <= 0.02)),
        "nested opacity-50 inside opacity-50 must compound to 0.25 on wgpu, got {:?}",
        rec.quads
    );
}

/// WGPU Invariant 6: Live CSS `transition-*` inside unified `IssBox` interpolates across
/// `RedrawRequested` events and returns to `RedrawRequest::Wait` (`0%` idle CPU) once settled.
#[test]
fn wgpu_invariant_06_live_css_transition_redraw_and_zero_idle_cpu() {
    let mut elem: WgpuElem = box_tw(
        Space::new().width(80).height(40),
        tw!("w-[80px] h-[40px] bg-white hover:bg-black transition-colors duration-150"),
    );
    let mut rec = MockWgpuRenderer::default();
    let mut tree = Tree::new(&elem);
    let vp = Rectangle::with_size(Size::new(80.0, 40.0));
    let node = elem
        .as_widget_mut()
        .layout(&mut tree, &rec, &layout::Limits::new(Size::ZERO, vp.size()));
    let mut clip = DummyClipboard;

    // Idle `RedrawRequested` at rest keeps `RedrawRequest::Wait`.
    let t0 = Instant::now();
    let mut msgs: Vec<()> = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    elem.as_widget_mut().update(
        &mut tree,
        &Event::Window(window::Event::RedrawRequested(t0)),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert_eq!(shell.redraw_request(), window::RedrawRequest::Wait);

    // Hover -> requests `NextFrame`.
    let over = mouse::Cursor::Available(Point::new(40.0, 20.0));
    let mut shell = Shell::new(&mut msgs);
    elem.as_widget_mut().update(
        &mut tree,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(40.0, 20.0),
        }),
        Layout::new(&node),
        over,
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert_eq!(shell.redraw_request(), window::RedrawRequest::NextFrame);

    // Anchor at `t_start`.
    let t_start = t0 + Duration::from_millis(10);
    let mut shell = Shell::new(&mut msgs);
    elem.as_widget_mut().update(
        &mut tree,
        &Event::Window(window::Event::RedrawRequested(t_start)),
        Layout::new(&node),
        over,
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert_eq!(shell.redraw_request(), window::RedrawRequest::NextFrame);

    // Mid-transition at +75ms: still requests `NextFrame` and renders intermediate gray.
    let t_mid = t_start + Duration::from_millis(75);
    let mut shell = Shell::new(&mut msgs);
    elem.as_widget_mut().update(
        &mut tree,
        &Event::Window(window::Event::RedrawRequested(t_mid)),
        Layout::new(&node),
        over,
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert_eq!(shell.redraw_request(), window::RedrawRequest::NextFrame);
    rec.clear_records();
    elem.as_widget().draw(
        &tree,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        over,
        &vp,
    );
    let mid_bg = rec.quads.last().and_then(|q| q.bg).expect("mid bg quad");
    assert!(
        mid_bg.r > 0.15 && mid_bg.r < 0.85 && (mid_bg.r - mid_bg.g).abs() < 0.01,
        "mid-transition at 75ms must interpolate to intermediate gray, got {mid_bg:?}"
    );

    // Settled at +160ms: returns to `RedrawRequest::Wait` and renders exact black.
    let t_end = t_start + Duration::from_millis(160);
    let mut shell = Shell::new(&mut msgs);
    elem.as_widget_mut().update(
        &mut tree,
        &Event::Window(window::Event::RedrawRequested(t_end)),
        Layout::new(&node),
        over,
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert_eq!(shell.redraw_request(), window::RedrawRequest::Wait);
    rec.clear_records();
    elem.as_widget().draw(
        &tree,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        over,
        &vp,
    );
    let end_bg = rec.quads.last().and_then(|q| q.bg).expect("end bg quad");
    assert!(
        color_near(end_bg, Color::BLACK, 0.01),
        "settled transition at >=150ms must reach exact black, got {end_bg:?}"
    );
}

/// WGPU Invariant 7: `IssText` inherits `renderer.default_font().family` under `font-medium` /
/// `font-semibold` / `italic`, and caches shaped paragraphs via its derived `TextStyleKey`.
#[test]
fn wgpu_invariant_07_iss_text_font_override_and_derived_cache_key() {
    let custom_default = Font::with_name("Adwaita Sans");
    let mut rec = MockWgpuRenderer::with_font(custom_default);
    let lim = layout::Limits::new(Size::ZERO, Size::new(300.0, 100.0));
    let vp = Rectangle::with_size(Size::new(300.0, 100.0));

    let mut elem: WgpuElem = text_tw("Hello", tw!("font-semibold italic text-base")).into();
    let mut tree = Tree::new(&elem);

    let before_first = MOCK_PARAGRAPH_BUILDS.load(Ordering::Relaxed);
    let node1 = elem.as_widget_mut().layout(&mut tree, &rec, &lim);
    let after_first = MOCK_PARAGRAPH_BUILDS.load(Ordering::Relaxed);
    assert!(
        after_first > before_first,
        "first layout must build paragraph"
    );

    // Second identical layout must hit `TextStyleKey` cache with ZERO extra paragraph builds!
    let _node2 = elem.as_widget_mut().layout(&mut tree, &rec, &lim);
    let after_second = MOCK_PARAGRAPH_BUILDS.load(Ordering::Relaxed);
    assert_eq!(
        after_second, after_first,
        "identical layout must hit derived TextStyleKey paragraph cache"
    );

    elem.as_widget().draw(
        &tree,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node1),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let drawn = rec.texts.last().expect("drawn text");
    assert_eq!(
        drawn.font.family,
        Family::Name("Adwaita Sans"),
        "font-semibold italic without explicit font-* family must inherit renderer.default_font().family"
    );
    assert_eq!(drawn.font.weight, Weight::Semibold);
    assert_eq!(drawn.font.style, FontStyle::Italic);
}

/// WGPU Invariant 8: `input_tw` honors `dark:placeholder:*`, `h-* + py-*`, outer `focus:ring-*`
/// alongside `focus:border-*`, and `flex-1` gap reservation cleanly on pure `wgpu`.
#[test]
fn wgpu_invariant_08_input_tw_dark_placeholder_height_py_focus_ring_and_flex1() {
    let mut rec = MockWgpuRenderer::default();
    let vp = Rectangle::with_size(Size::new(200.0, 80.0));
    let lim = layout::Limits::new(Size::ZERO, vp.size());

    // 1. `dark:placeholder:text-[#38BDF8]` + `h-10 py-2` (40px exact) + `focus:ring-2` + `focus:border-[#22C55E]`
    let mut focused_input: WgpuElem = dark_scope(
        iced::widget::TextInput::new("Search...", "")
            .on_input(|_| ())
            .tw(tw!(
                "w-[180px] h-10 py-2 bg-white dark:bg-[#18181B] border border-[#D4D4D8] focus:border-[#22C55E] focus:ring-2 focus:ring-[#3B82F6] placeholder:text-[#9CA3AF] dark:placeholder:text-[#38BDF8]"
            )),
    );
    let mut tree = Tree::new(&focused_input);
    let node = focused_input.as_widget_mut().layout(&mut tree, &rec, &lim);
    assert!(
        (node.bounds().height - 40.0).abs() <= 0.5,
        "h-10 py-2 input_tw must keep exact 40px height, got {:?}",
        node.bounds()
    );

    // Click to focus + dispatch RedrawRequested so Iced TextInput updates `last_status`.
    let mut clip = DummyClipboard;
    let mut msgs: Vec<()> = Vec::new();
    let click_pos = Point::new(40.0, 20.0);
    let mut shell = Shell::new(&mut msgs);
    focused_input.as_widget_mut().update(
        &mut tree,
        &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Layout::new(&node),
        mouse::Cursor::Available(click_pos),
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );
    let mut shell = Shell::new(&mut msgs);
    focused_input.as_widget_mut().update(
        &mut tree,
        &Event::Window(window::Event::RedrawRequested(Instant::now())),
        Layout::new(&node),
        mouse::Cursor::Available(click_pos),
        &rec,
        &mut clip,
        &mut shell,
        &vp,
    );

    focused_input.as_widget().draw(
        &tree,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Available(click_pos),
        &vp,
    );

    assert!(
        rec.texts.iter().any(|t| {
            t.content == "Search..."
                && color_near(t.color, to_iced_color(IssColor::hex(0x38BDF8)), 0.02)
        }),
        "dark:placeholder:text-[#38BDF8] must resolve in dark_scope, got {:?}",
        rec.texts
    );
    assert!(
        rec.quads.iter().any(|q| {
            (q.border_width - 2.0).abs() < 0.5
                && color_near(q.border_color, to_iced_color(IssColor::hex(0x3B82F6)), 0.02)
                || q.bg
                    .is_some_and(|c| color_near(c, to_iced_color(IssColor::hex(0x3B82F6)), 0.02))
        }),
        "focused input_tw must paint outer focus:ring-2 (#3B82F6), got {:?}",
        rec.quads
    );
    assert!(
        rec.quads
            .iter()
            .any(|q| color_near(q.border_color, to_iced_color(IssColor::hex(0x22C55E)), 0.02)),
        "focused input_tw must keep inner focus:border-[#22C55E], got {:?}",
        rec.quads
    );

    // 2. `flex-1` inside `row_tw` with `gap-4` (16px): input gets 144px, sibling starts at x=160px.
    let mut row_elem: WgpuElem = row_tw(
        vec![
            input_tw("Query", "", tw!("flex-1 h-10")).into(),
            box_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px]")),
        ],
        tw!("w-[200px] gap-4"),
    );
    let mut rt = Tree::new(&row_elem);
    let rn = row_elem
        .as_widget_mut()
        .layout(&mut rt, &rec, &layout::Limits::new(Size::ZERO, Size::new(200.0, 40.0)));
    let mut leaves = Vec::new();
    collect_leaf_bounds(Layout::new(&rn), &mut leaves);
    assert_eq!(leaves.len(), 2);
    assert!(
        (leaves[0].width - 144.0).abs() <= 0.5 && (leaves[1].x - 160.0).abs() <= 0.5,
        "flex-1 input_tw must reserve gap-4 (expected input width=144, sibling x=160), got {leaves:?}"
    );
}

/// WGPU Invariant 9: `Sides`/`Corners`/`Axes` `tw-merge` combinators + `iss::cn![]` + explicit
/// resets + bare `rounded` `4.0px` + exact subpixel `f32` `PosMode`.
#[test]
fn wgpu_invariant_09_tw_merge_cn_explicit_resets_bare_rounded_and_subpixel_pos() {
    let merged = cn![
        tw!("p-4 rounded-xl border-2 shadow-md bg-white dark:bg-[#18181B]"),
        true.then(|| tw!("px-6 rounded-t bg-transparent dark:bg-[#27272A] shadow-none")),
        None::<TwStyle>,
    ];
    let light = merged.as_style_ref().resolve_dark(false);
    assert_eq!(light.resolved_padding(), [16.0, 24.0, 16.0, 24.0]);
    assert_eq!(light.resolved_border_radius(), [4.0, 4.0, 12.0, 12.0]);
    assert_eq!(light.bg(), Some(IssColor::TRANSPARENT));
    assert_eq!(light.shadow(), Some(ShadowPreset::None));

    let dark = merged.as_style_ref().resolve_dark(true);
    assert_eq!(dark.bg(), Some(IssColor::hex(0x27272A)));

    // Bare `rounded` == 4.0px (`0.25rem`).
    assert_eq!(tw!("rounded").as_style_ref().resolved_border_radius(), [4.0; 4]);

    // Subpixel `PosMode::Absolute` & `PosMode::Relative` (`top-1/2 left-1/2` of 5x3 == (2.5, 1.5)).
    let rec = MockWgpuRenderer::default();
    let mut abs_root: WgpuElem = stack_tw(
        vec![box_tw(
            Space::new().width(10).height(1),
            tw!("absolute top-1/2 left-1/2 w-[10px] h-[1px]"),
        )],
        tw!("relative w-[5px] h-[3px]"),
    );
    let mut at = Tree::new(&abs_root);
    let an = abs_root
        .as_widget_mut()
        .layout(&mut at, &rec, &layout::Limits::new(Size::ZERO, Size::new(5.0, 3.0)));
    let mut leaves = Vec::new();
    collect_leaf_bounds(Layout::new(&an), &mut leaves);
    assert!(
        (leaves[0].x - 2.5).abs() < 1e-4 && (leaves[0].y - 1.5).abs() < 1e-4,
        "PosMode::Absolute must preserve exact subpixel (2.5, 1.5), got {:?}",
        leaves[0]
    );
}

// ============================================================================
// Milestone G1 Dual-Backend (`wgpu` + `tiny-skia`) External Boundary Invariants
// ============================================================================

#[derive(Default)]
struct WgpuMinimalHeadlessRenderer {
    quads: Vec<(Rectangle, Option<Color>)>,
}

impl iced::advanced::Renderer for WgpuMinimalHeadlessRenderer {
    fn fill_quad(&mut self, quad: renderer::Quad, background: impl Into<Background>) {
        let color = match background.into() {
            Background::Color(c) => Some(c),
            Background::Gradient(_) => None,
        };
        self.quads.push((quad.bounds, color));
    }
    fn reset(&mut self, _new_bounds: Rectangle) {
        self.quads.clear();
    }
    fn start_layer(&mut self, _bounds: Rectangle) {}
    fn end_layer(&mut self) {}
    fn start_transformation(&mut self, _transformation: Transformation) {}
    fn end_transformation(&mut self) {}
    fn allocate_image(
        &mut self,
        _handle: &adv_image::Handle,
        callback: impl FnOnce(Result<adv_image::Allocation, adv_image::Error>) + Send + 'static,
    ) {
        callback(Err(adv_image::Error::Unsupported));
    }
}

struct WgpuFocusableWidget {
    id: iced::widget::Id,
    explicit_report: bool,
}

#[derive(Default)]
struct WgpuFocusableState {
    focused: bool,
}

impl iced::advanced::widget::operation::Focusable for WgpuFocusableState {
    fn is_focused(&self) -> bool {
        self.focused
    }
    fn focus(&mut self) {
        self.focused = true;
    }
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for WgpuFocusableWidget {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<WgpuFocusableState>()
    }
    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(WgpuFocusableState::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(50.0), Length::Fixed(24.0))
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(50.0), Length::Fixed(24.0), Size::ZERO))
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn Operation,
    ) {
        let st = tree.state.downcast_mut::<WgpuFocusableState>();
        if !self.explicit_report {
            operation.focusable(Some(&self.id), layout.bounds(), st);
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn Clipboard,
        _shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let st = tree.state.downcast_mut::<WgpuFocusableState>();
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            st.focused = cursor.is_over(layout.bounds());
            if self.explicit_report {
                report_focused(st.focused);
            }
        }
    }
    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut R,
        _theme: &T,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

type ScopeSnap = (Option<bool>, IssDirection, f32, Option<IssColor>);

struct WgpuScopeLeaf {
    id: iced::widget::Id,
    visits: Arc<AtomicUsize>,
    snap: Arc<std::sync::Mutex<Option<ScopeSnap>>>,
}

impl WgpuScopeLeaf {
    fn new(id: &'static str) -> Self {
        Self {
            id: iced::widget::Id::new(id),
            visits: Arc::new(AtomicUsize::new(0)),
            snap: Arc::new(std::sync::Mutex::new(None)),
        }
    }
    fn record(&self) {
        let st = IssNodeState::new().with_data("open", "true");
        let resolved = resolve_style_in_scope(
            tw!("bg-white dark:bg-(--color-accent) data-[open=true]:border-sky-400"),
            &st,
        );
        *self.snap.lock().unwrap() = Some((
            current_theme_scope(),
            current_direction(),
            current_render_scale(),
            resolved.as_style_ref().bg(),
        ));
    }
}

impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for WgpuScopeLeaf {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(30.0), Length::Fixed(20.0))
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.record();
        layout::Node::new(limits.resolve(Length::Fixed(30.0), Length::Fixed(20.0), Size::ZERO))
    }
    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn Operation,
    ) {
        self.visits.fetch_add(1, Ordering::SeqCst);
        self.record();
        operation.container(Some(&self.id), layout.bounds());
    }
    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut R,
        _theme: &T,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        self.record();
    }
}

struct WgpuEarlyStopOp {
    stop_id: iced::widget::Id,
    stopped: bool,
    anon_containers: usize,
}

impl Operation for WgpuEarlyStopOp {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if !self.stopped {
            operate(self);
        }
    }
    fn container(&mut self, id: Option<&iced::widget::Id>, _bounds: Rectangle) {
        if let Some(id) = id {
            if id == &self.stop_id {
                self.stopped = true;
            }
        } else {
            self.anon_containers += 1;
        }
    }
}

/// WGPU Invariant 10 (Gaps 1, 2, 6, 7, 9): Pure-`wgpu` verification of `operation.container` +
/// `operation.traverse` early-stopping across `IssBox` + all 4 scope widgets + `ScopedOverlay`,
/// ambient getters (`current_theme_scope`, `current_direction`, `current_render_scale`),
/// `resolve_style_in_scope`, and `CapturedOverlayScope`.
#[test]
fn wgpu_invariant_10_operation_traverse_ambient_scopes_and_captured_overlay() {
    let tok = Arc::new(theme! { color "accent" => palette::VIOLET_500 });
    let leaf1 = WgpuScopeLeaf::new("wgpu-leaf-1");
    let v1 = Arc::clone(&leaf1.visits);
    let s1 = Arc::clone(&leaf1.snap);
    let leaf2 = WgpuScopeLeaf::new("wgpu-leaf-2");
    let v2 = Arc::clone(&leaf2.visits);

    let mut root: WgpuElem = dark_scope(dir_rtl(theme_provider(
        Arc::clone(&tok),
        scale_scope(
            2.0,
            box_tw(
                row_tw(
                    vec![
                        box_tw(Element::new(leaf1), tw!("w-[30px] h-[20px] ring-1")),
                        box_tw(Element::new(leaf2), tw!("w-[30px] h-[20px] dark:bg-zinc-900")),
                    ],
                    tw!("gap-2"),
                ),
                tw!("dark:bg-zinc-950 p-2"),
            ),
        ),
    )));

    let rec = MockWgpuRenderer::default();
    let mut tree = Tree::new(&root);
    let node = root
        .as_widget_mut()
        .layout(&mut tree, &rec, &layout::Limits::new(Size::ZERO, Size::new(160.0, 60.0)));

    assert_eq!(
        *s1.lock().unwrap(),
        Some((Some(true), IssDirection::Rtl, 2.0, Some(palette::VIOLET_500)))
    );

    let mut op = WgpuEarlyStopOp {
        stop_id: iced::widget::Id::new("wgpu-leaf-1"),
        stopped: false,
        anon_containers: 0,
    };
    root.as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &rec, &mut op);
    assert!(op.stopped);
    assert!(op.anon_containers >= 2);
    assert_eq!(v1.load(Ordering::SeqCst), 1);
    assert_eq!(v2.load(Ordering::SeqCst), 0);

    // CapturedOverlayScope across hoisted overlay boundary on pure wgpu
    let captured = with_theme_scope(true, || {
        with_direction(IssDirection::Rtl, || {
            with_iss_theme(Arc::clone(&tok), || {
                with_render_scale(3.0, CapturedOverlayScope::capture)
            })
        })
    });
    assert_eq!(current_theme_scope(), None);
    assert!(!is_current_direction_rtl());
    assert!((current_render_scale() - 1.0).abs() < 1e-4);

    let ov_leaf = WgpuScopeLeaf::new("wgpu-ov-leaf");
    let ov_snap = Arc::clone(&ov_leaf.snap);
    let mut ov_elem: WgpuElem = Element::new(ov_leaf);
    let mut ov_tree = Tree::new(&ov_elem);
    let raw = overlay::Element::new(Box::new(MockSimpleOverlay {
        content: &mut ov_elem,
        tree: &mut ov_tree,
        origin: Point::ORIGIN,
    }));
    let mut wrapped = captured.wrap_overlay(raw);
    let _ = wrapped.as_overlay_mut().layout(&rec, Size::new(80.0, 30.0));
    assert_eq!(
        *ov_snap.lock().unwrap(),
        Some((Some(true), IssDirection::Rtl, 3.0, Some(palette::VIOLET_500)))
    );
}

/// WGPU Invariant 11 (Gaps 3, 4, 5, 10, 11, 12, 13): Named `group-data` / `peer-data` >= 24 B,
/// `aria-invalid:*`, `IssNodeState::from_parts` + `&mut self` pushers, generic `live_focused`,
/// `scroll_box_tw_with`, `button_tw_state` / `input_tw_state`, and headless `surface_tw` on
/// pure `wgpu` (`--no-default-features --features wgpu`).
#[test]
fn wgpu_invariant_11_selectors_focus_scroll_controls_and_headless_surface() {
    // Gaps 3, 5, 12 via `tw!` + `IssNodeState::from_parts` + `&mut self` pushers
    let mut st = IssNodeState::from_parts(
        NodeStateFlags::NONE,
        [NodeAttr::data("orientation", "horizontal")],
    );
    st.push_data("state", "indeterminate")
        .push_aria("invalid", "true");
    let res = with_group_state(&IssGroupState::new().with_named_group("tabs", st.clone()), || {
        resolve_style_in_scope(
            tw!(
                "group-data-[orientation=horizontal]/tabs:flex-row \
                 aria-invalid:border-rose-500 \
                 data-[state=indeterminate]:bg-zinc-800"
            ),
            &st,
        )
    });
    assert_eq!(res.as_style_ref().flex_direction(), Some(FlexDirection::Row));
    assert_eq!(res.as_style_ref().border_color(), Some(palette::ROSE_500));
    assert_eq!(res.as_style_ref().bg(), Some(palette::ZINC_800));

    // Gap 4: generic focusable widget inside `box_tw` on pure wgpu
    let fid = iced::widget::Id::new("wgpu-custom-focus");
    let mut fbox: WgpuElem = box_tw(
        box_tw(
            Element::new(WgpuFocusableWidget {
                id: fid.clone(),
                explicit_report: false,
            }),
            tw!("bg-zinc-900 focus:bg-sky-500"),
        ),
        tw!("p-2 bg-zinc-800 focus-within:bg-emerald-500"),
    );
    let mut rec = MockWgpuRenderer::default();
    let mut ftree = Tree::new(&fbox);
    let fnode = fbox
        .as_widget_mut()
        .layout(&mut ftree, &rec, &layout::Limits::new(Size::ZERO, Size::new(100.0, 50.0)));
    fbox.as_widget_mut().operate(
        &mut ftree,
        Layout::new(&fnode),
        &rec,
        &mut iced::advanced::widget::operation::focusable::focus::<()>(fid),
    );
    fbox.as_widget().draw(
        &ftree,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&fnode),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(Size::new(100.0, 50.0)),
    );
    let sky = to_iced_color(palette::SKY_500);
    let em = to_iced_color(palette::EMERALD_500);
    assert!(
        rec.quads.iter().any(|q| q.bg == Some(sky)),
        "focus:bg-sky-500 must paint sky-500 on custom focusable widget"
    );
    assert!(
        rec.quads.iter().any(|q| q.bg == Some(em)),
        "focus-within:bg-emerald-500 must paint emerald-500 on ancestor"
    );

    // Gap 10: `scroll_box_tw_with` + `scroll_to` + `on_scroll` on pure wgpu
    let sid = iced::widget::Id::new("wgpu-scroll");
    let mut scroller: Element<'_, f32, Theme, MockWgpuRenderer> = scroll_box_tw_with(
        Space::new().width(80).height(300),
        tw!("w-[100px] h-[50px] overflow-y-auto"),
        Some(sid.clone()),
        Some(|v: iced::widget::scrollable::Viewport| v.absolute_offset().y),
    );
    let mut stree = Tree::new(&scroller);
    let snode = scroller
        .as_widget_mut()
        .layout(&mut stree, &rec, &layout::Limits::new(Size::ZERO, Size::new(100.0, 50.0)));
    scroller.as_widget_mut().operate(
        &mut stree,
        Layout::new(&snode),
        &rec,
        &mut iced::advanced::widget::operation::scrollable::scroll_to::<()>(
            sid,
            iced::widget::scrollable::AbsoluteOffset {
                x: Some(0.0),
                y: Some(90.0),
            },
        ),
    );
    let mut clip = DummyClipboard;
    let mut msgs = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    scroller.as_widget_mut().update(
        &mut stree,
        &Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -20.0 },
        }),
        Layout::new(&snode),
        mouse::Cursor::Available(Point::new(20.0, 20.0)),
        &rec,
        &mut clip,
        &mut shell,
        &Rectangle::with_size(Size::new(100.0, 50.0)),
    );
    assert!(msgs.iter().any(|&y| y > 90.0));

    // Gap 11: `button_tw_state` and `input_tw_state` on pure wgpu
    let mut btn: WgpuElem = button_tw_state(
        Space::new().width(30).height(20),
        tw!("bg-zinc-800 data-[loading]:bg-amber-400"),
        IssNodeState::new().with_data_flag("loading"),
    )
    .on_press(())
    .into();
    let mut b_rec = MockWgpuRenderer::default();
    let mut btree = Tree::new(&btn);
    let bnode = btn
        .as_widget_mut()
        .layout(&mut btree, &b_rec, &layout::Limits::new(Size::ZERO, Size::new(60.0, 30.0)));
    btn.as_widget().draw(
        &btree,
        &mut b_rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&bnode),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(Size::new(60.0, 30.0)),
    );
    let amber = to_iced_color(palette::AMBER_400);
    assert!(b_rec.quads.iter().any(|q| q.bg == Some(amber)));

    let mut inp: WgpuElem = input_tw_state(
        "Name",
        "",
        tw!("w-[100px] border border-zinc-700 aria-invalid:border-rose-500"),
        IssNodeState::new().aria_invalid(),
    )
    .into();
    let mut i_rec = MockWgpuRenderer::default();
    let mut itree = Tree::new(&inp);
    let inode = inp
        .as_widget_mut()
        .layout(&mut itree, &i_rec, &layout::Limits::new(Size::ZERO, Size::new(100.0, 36.0)));
    inp.as_widget().draw(
        &itree,
        &mut i_rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&inode),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(Size::new(100.0, 36.0)),
    );
    let rose = to_iced_color(palette::ROSE_500);
    assert!(i_rec.quads.iter().any(|q| q.border_color == rose));

    // Gap 13: Renderer-agnostic `flex_row_tw` / `surface_tw` with `Theme = ()` and `iced_core::Renderer`
    let mut headless: Element<'_, (), (), WgpuMinimalHeadlessRenderer> = dark_scope(flex_row_tw(
        vec![
            surface_tw(Space::new().width(20).height(20), tw!("flex-1 h-[20px] dark:bg-sky-500")),
            surface_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px] bg-emerald-500")),
        ],
        tw!("w-[100px] p-2 gap-2"),
    ));
    let mut h_rec = WgpuMinimalHeadlessRenderer::default();
    let mut htree = Tree::new(&headless);
    let hnode = headless
        .as_widget_mut()
        .layout(&mut htree, &h_rec, &layout::Limits::new(Size::ZERO, Size::new(100.0, 40.0)));
    headless.as_widget().draw(
        &htree,
        &mut h_rec,
        &(),
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&hnode),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(Size::new(100.0, 40.0)),
    );
    // 100 - 16(p-2) - 8(gap-2) - 20 = 56px
    assert!(
        h_rec
            .quads
            .iter()
            .any(|(b, c)| *c == Some(sky) && (b.width - 56.0).abs() < 0.5),
        "headless flex_row_tw + surface_tw must lay out flex-1 at 56px with dark:bg-sky-500, got {:?}",
        h_rec.quads
    );
}
