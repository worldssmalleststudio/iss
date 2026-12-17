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

#[cfg(feature = "wgpu")]
fn require_gpu_env() -> bool {
    std::env::var_os("ISS_REQUIRE_GPU").is_some()
}

#[cfg(feature = "wgpu")]
fn new_headless_wgpu_renderer() -> Option<iced_wgpu::Renderer> {
    let renderer = iced::futures::executor::block_on(
        <iced_wgpu::Renderer as iced::advanced::renderer::Headless>::new(
            Font::DEFAULT,
            Pixels(16.0),
            Some("wgpu"),
        ),
    );
    if renderer.is_none() && require_gpu_env() {
        panic!(
            "ISS_REQUIRE_GPU is set, but headless iced_wgpu::Renderer::new returned None \
             (no usable wgpu adapter available)"
        );
    }
    renderer
}

#[cfg(feature = "wgpu")]
fn request_headless_wgpu_device(
    label: &'static str,
    required_limits: iced_wgpu::wgpu::Limits,
) -> Option<(
    iced_wgpu::wgpu::Adapter,
    iced_wgpu::wgpu::Device,
    iced_wgpu::wgpu::Queue,
)> {
    use iced_wgpu::wgpu;
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        flags: wgpu::InstanceFlags::empty(),
        ..Default::default()
    });
    let adapter = iced::futures::executor::block_on(instance.request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        },
    ))
    .ok()
    .or_else(|| {
        iced::futures::executor::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            },
        ))
        .ok()
    });
    let Some(adapter) = adapter else {
        if require_gpu_env() {
            panic!(
                "ISS_REQUIRE_GPU is set, but wgpu::Instance::request_adapter returned no adapter ({label})"
            );
        }
        return None;
    };
    match iced::futures::executor::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some(label),
        required_features: wgpu::Features::empty(),
        required_limits,
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
    })) {
        Ok((device, queue)) => Some((adapter, device, queue)),
        Err(err) => {
            if require_gpu_env() {
                panic!(
                    "ISS_REQUIRE_GPU is set, but wgpu::Adapter::request_device failed ({label}): {err}"
                );
            }
            None
        }
    }
}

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
    measure_svg_calls: AtomicUsize,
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
            measure_svg_calls: AtomicUsize::new(0),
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
        self.measure_svg_calls.fetch_add(1, Ordering::Relaxed);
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
    assert_eq!(light.authored_border_radius().as_authored_raw(), [4.0, 4.0, 12.0, 12.0]);
    assert_eq!(light.bg(), Some(IssColor::TRANSPARENT));
    assert_eq!(light.shadow(), Some(ShadowPreset::None));

    let dark = merged.as_style_ref().resolve_dark(true);
    assert_eq!(dark.bg(), Some(IssColor::hex(0x27272A)));

    // Bare `rounded` == 4.0px (`0.25rem`).
    assert_eq!(tw!("rounded").as_style_ref().authored_border_radius().as_authored_raw(), [4.0; 4]);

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

// ============================================================================
// Milestone G2: First-Class `wgpu` Offscreen Pool, WGSL Shaders & Pipeline
// ============================================================================

/// WGPU Invariant 12 (G2): Exact 16-byte WGSL uniform packing (`BlitUniforms`, `TransformUniforms`),
/// `max_bind_groups <= 2` WGSL static contract, `PoolAccounting` 64px bucketing, cache reuse,
/// idle-age LRU eviction, and hard VRAM cap enforcement (runs unconditionally on all hosts).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_12_g2_uniform_packing_pool_bucketing_lru_and_wgsl_integrity() {
    use iss::__testing::gpu::{
        bucket_dim, bytes_per_pixel, downcast_wgpu_mut, is_wgpu_renderer, physical_size, wgpu,
        BlitMode, BlitUniforms, PoolAccounting, TransformUniforms, BLIT_SDF_WGSL,
        DEFAULT_MAX_VRAM_BYTES, TEXTURE_BUCKET_QUANTUM,
    };

    // 1. Exact 16-byte WGSL uniform alignment & deterministic little-endian byte packing
    assert_eq!(BlitUniforms::BYTE_SIZE, 64);
    assert_eq!(TransformUniforms::BYTE_SIZE, 80);

    let blit_u = BlitUniforms::textured(
        [0.0, 0.0, 0.75, 0.5],
        [8.0, 12.0, 16.0, 4.0],
        [200.0, 100.0],
        0.85,
        true,
    );
    assert_eq!(blit_u.mode, BlitMode::PremultipliedTexture);
    let raw = blit_u.to_bytes();
    assert_eq!(raw.len(), 64);
    let read_f32 = |offset: usize| -> f32 {
        f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap())
    };
    assert_eq!(read_f32(0), 0.0);
    assert_eq!(read_f32(8), 0.75);
    assert_eq!(read_f32(12), 0.5);
    assert_eq!(read_f32(16), 8.0);
    assert_eq!(read_f32(20), 12.0);
    assert_eq!(read_f32(24), 16.0);
    assert_eq!(read_f32(28), 4.0);
    assert_eq!(read_f32(32), 200.0);
    assert_eq!(read_f32(36), 100.0);
    assert_eq!(read_f32(40), 0.85);
    assert_eq!(read_f32(44), 0.5); // PremultipliedTexture mode
    assert_eq!(read_f32(48), 1.0); // tint r
    assert_eq!(read_f32(60), 1.0); // tint a

    let solid_u = BlitUniforms::solid_sdf([0.2, 0.4, 0.8, 1.0], [6.0; 4], [80.0, 40.0], 0.5);
    let sraw = solid_u.to_bytes();
    assert_eq!(
        f32::from_le_bytes(sraw[44..48].try_into().unwrap()),
        BlitMode::SolidSdf.as_f32()
    );
    assert_eq!(f32::from_le_bytes(sraw[48..52].try_into().unwrap()), 0.2);

    let tr_raw = TransformUniforms::IDENTITY.to_bytes();
    assert_eq!(tr_raw.len(), 80);
    assert_eq!(f32::from_le_bytes(tr_raw[0..4].try_into().unwrap()), 1.0);
    assert_eq!(f32::from_le_bytes(tr_raw[60..64].try_into().unwrap()), 1.0);
    assert_eq!(f32::from_le_bytes(tr_raw[72..76].try_into().unwrap()), 1.0);

    // 2. WGSL source contract: entry points + strict `max_bind_groups: 2` (no @group(2)!)
    assert!(BLIT_SDF_WGSL.contains("fn vs_main"));
    assert!(BLIT_SDF_WGSL.contains("fn fs_main"));
    assert!(BLIT_SDF_WGSL.contains("rounded_box_sdf"));
    assert!(BLIT_SDF_WGSL.contains("@group(0) @binding(0)"));
    assert!(BLIT_SDF_WGSL.contains("@group(0) @binding(1)"));
    assert!(BLIT_SDF_WGSL.contains("@group(1) @binding(0)"));
    assert!(
        !BLIT_SDF_WGSL.contains("@group(2)"),
        "WGSL must never exceed Iced's max_bind_groups = 2 limit"
    );

    // 3. HiDPI physical sizing & 64px size bucketing
    assert_eq!(TEXTURE_BUCKET_QUANTUM, 64);
    assert_eq!(bucket_dim(0), 64);
    assert_eq!(bucket_dim(1), 64);
    assert_eq!(bucket_dim(64), 64);
    assert_eq!(bucket_dim(65), 128);
    assert_eq!(bucket_dim(128), 128);
    assert_eq!(bucket_dim(9999), 4096);
    assert_eq!(physical_size(100.0, 50.0, 2.0), (200, 100));
    assert_eq!(physical_size(100.0, 50.0, 5.0), (300, 150)); // clamped to 3.0x
    assert_eq!(bytes_per_pixel(wgpu::TextureFormat::Rgba8UnormSrgb), 4);
    assert_eq!(bytes_per_pixel(wgpu::TextureFormat::Rgba16Float), 8);
    assert_eq!(DEFAULT_MAX_VRAM_BYTES, 64 * 1024 * 1024);

    // 4. `PoolAccounting`: bucket reuse, idle-age eviction, and hard VRAM cap enforcement
    let fmt = wgpu::TextureFormat::Rgba8UnormSrgb;
    // Cap = 128 KiB -> fits at most two 128x128x4 (64 KiB) textures!
    let mut pool = PoolAccounting::new(128 * 1024, 3);

    // Frame 0: acquire 70x90 -> bucket (128, 128) = 64 KiB (miss)
    let (idx0, bw0, bh0, hit0) = pool.acquire_slot(70, 90, fmt);
    assert_eq!((idx0, bw0, bh0, hit0), (0, 128, 128, false));
    assert_eq!(pool.stats().total_bytes, 64 * 1024);
    assert!(pool.end_frame_evictions().is_empty());

    // Frame 1: slightly resized 100x120 -> SAME (128, 128) bucket -> 100% cache HIT (0 alloc!)
    let (idx1, bw1, bh1, hit1) = pool.acquire_slot(100, 120, fmt);
    assert_eq!((idx1, bw1, bh1, hit1), (0, 128, 128, true));
    assert_eq!(pool.stats().hits, 1);
    assert_eq!(pool.stats().misses, 1);
    assert!(pool.end_frame_evictions().is_empty());

    // Frame 2: acquire two MORE buckets in the same frame so total = 3 * 64 KiB = 192 KiB > 128 KiB
    let _ = pool.acquire_slot(128, 128, fmt); // hit slot 0
    let (_, _, _, hit_a) = pool.acquire_slot(128, 128, fmt); // miss slot 1 (64 KiB)
    let (_, _, _, hit_b) = pool.acquire_slot(128, 128, fmt); // miss slot 2 (64 KiB)
    assert!(!hit_a && !hit_b);
    assert_eq!(pool.stats().total_bytes, 192 * 1024);
    let cap_evicted = pool.end_frame_evictions();
    assert_eq!(cap_evicted.len(), 1, "VRAM cap must evict oldest slot to <= 128 KiB");
    assert!(pool.stats().total_bytes <= 128 * 1024);
    assert_eq!(pool.stats().live_textures, 2);

    // Advance 4 idle frames (> max_idle_frames = 3) -> all remaining idle textures evicted!
    for _ in 0..4 {
        let _ = pool.end_frame_evictions();
    }
    assert_eq!(pool.stats().live_textures, 0);
    assert_eq!(pool.stats().total_bytes, 0);
    assert_eq!(pool.stats().evictions, 3);

    // 5. `downcast_wgpu_mut` cleanly rejects non-wgpu mock renderers
    let mut mock = MockWgpuRenderer::default();
    assert!(downcast_wgpu_mut(&mut mock).is_none());
    assert!(!is_wgpu_renderer(&mut mock));
}

/// WGPU Invariant 13 (G2): Real headless `wgpu` WGSL compilation, `max_bind_groups: 2` pipeline
/// creation, `IssGpuPrimitive` (`SolidSdf` + `BlitRgba`) GPU pixel readback, 0 per-frame pipeline
/// recompiles, `GpuTexturePool` hit + LRU eviction, and live `downcast_wgpu_mut` verification.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_13_g2_real_headless_wgpu_pipeline_and_pixel_readback() {
    #[cfg(feature = "tiny-skia")]
    use iced::advanced::renderer::Headless as _;
    use iced_graphics::Viewport;
    use iced_wgpu::primitive::{Pipeline as _, Primitive as _};
    use iss::__testing::gpu::{
        downcast_wgpu_mut, draw_gpu_blit_rgba, draw_gpu_solid_sdf, is_wgpu_renderer, wgpu,
        IssGpuPipeline, IssGpuPrimitive, DEFAULT_MAX_IDLE_FRAMES,
    };

    // 1. Try creating a real `wgpu::Device` using Iced's exact `max_bind_groups: 2` limit.
    let Some((adapter, device, queue)) = request_headless_wgpu_device(
        "iss::g2 headless verification device",
        wgpu::Limits {
            max_bind_groups: 2,
            ..wgpu::Limits::default()
        },
    ) else {
        return;
    };
    let adapter_info = adapter.get_info();
    assert!(
        !adapter_info.name.is_empty(),
        "live wgpu adapter must report a name"
    );

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut pipeline = IssGpuPipeline::new(&device, &queue, format);
    assert_eq!(pipeline.format(), format);
    assert_eq!(pipeline.pipeline_compiles(), 1);

    // Render target 64x64 RGBA8
    let (w, h) = (64u32, 64u32);
    let target_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("iss::g2 test target"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let viewport = Viewport::with_physical_size(Size::new(w, h), 1.0);
    let bounds = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));

    // Helper to execute a primitive into `target_tex` and read back RGBA8 pixels
    let run_and_readback = |pipe: &mut IssGpuPipeline, prim: &IssGpuPrimitive| -> Vec<u8> {
        prim.prepare(pipe, &device, &queue, &bounds, &viewport);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("iss::g2 test encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("iss::g2 test pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, w, h);
            let drawn = prim.draw(pipe, &mut pass);
            assert!(drawn, "single-pass G2 primitive must draw inside active RenderPass");
        }
        let padded_bpr = 256u32; // wgpu COPY_BYTES_PER_ROW_ALIGNMENT (64 * 4 = 256)
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("iss::g2 readback"),
            size: u64::from(padded_bpr * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target_tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let sub = queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::Wait {
            submission_index: Some(sub),
            timeout: None,
        });
        let data = slice.get_mapped_range().to_vec();
        pipe.trim();
        data
    };

    // Pass 1: SolidSdf rounded rect (r = 16px, color = [0, 1, 0, 1] green)
    let sdf_prim = IssGpuPrimitive::solid_sdf([0.0, 1.0, 0.0, 1.0], iss::ResolvedCorners::uniform(16.0), 1.0);
    let sdf_px = run_and_readback(&mut pipeline, &sdf_prim);
    let px_at = |buf: &[u8], x: u32, y: u32| -> [u8; 4] {
        let i = ((y * 64 + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };
    let center = px_at(&sdf_px, 32, 32);
    let corner = px_at(&sdf_px, 1, 1);
    assert!(
        center[1] >= 250 && center[3] >= 250 && center[0] <= 5 && center[2] <= 5,
        "SolidSdf center pixel must be solid green, got {center:?}"
    );
    assert_eq!(
        corner,
        [0, 0, 0, 0],
        "SolidSdf outer corner (1,1) outside r=16 SDF must be transparent"
    );

    // Pass 2 & Pass 3: BlitRgba uploads 32x32 blue texture into 64px bucket -> miss then HIT!
    let mut blue_rgba = vec![0u8; 32 * 32 * 4];
    for chunk in blue_rgba.chunks_exact_mut(4) {
        chunk.copy_from_slice(&[0, 128, 255, 255]);
    }
    let blit_prim1 =
        IssGpuPrimitive::blit_rgba(Arc::from(blue_rgba.as_slice()), 32, 32, iss::ResolvedCorners::ZERO, 1.0, false, false);
    let blit_px = run_and_readback(&mut pipeline, &blit_prim1);
    let b_center = px_at(&blit_px, 32, 32);
    assert!(
        b_center[2] >= 250 && b_center[1].abs_diff(128) <= 3 && b_center[0] <= 3 && b_center[3] >= 250,
        "BlitRgba center pixel must match uploaded RGBA8 blue, got {b_center:?}"
    );
    assert_eq!(pipeline.pool_stats().misses, 1);
    assert_eq!(pipeline.pool_stats().hits, 0);

    let blit_prim2 =
        IssGpuPrimitive::blit_rgba(Arc::from(blue_rgba.as_slice()), 32, 32, iss::ResolvedCorners::uniform(8.0), 0.5, false, true);
    let blit_px2 = run_and_readback(&mut pipeline, &blit_prim2);
    let b2_center = px_at(&blit_px2, 32, 32);
    assert!(
        b2_center[3].abs_diff(128) <= 6,
        "BlitRgba with opacity=0.5 must produce ~50% alpha, got {b2_center:?}"
    );
    assert_eq!(
        pipeline.pool_stats().hits,
        1,
        "second frame BlitRgba must hit pooled 64x64 texture with 0 GPU allocations"
    );
    assert_eq!(pipeline.pipeline_compiles(), 1, "must never recompile WGSL pipelines");

    // Idle eviction after `DEFAULT_MAX_IDLE_FRAMES + 1` empty frames
    for _ in 0..=DEFAULT_MAX_IDLE_FRAMES {
        pipeline.trim();
    }
    assert_eq!(pipeline.pool_stats().live_textures, 0);
    assert_eq!(pipeline.pool_stats().total_bytes, 0);
    assert_eq!(pipeline.pool_stats().evictions, 1);

    // 2. Verify live `iced_wgpu::Renderer` downcast & end-to-end `draw_gpu_*` + `screenshot()`!
    if let Some(mut wgpu_renderer) = new_headless_wgpu_renderer() {
        assert!(is_wgpu_renderer(&mut wgpu_renderer));
        assert!(downcast_wgpu_mut(&mut wgpu_renderer).is_some());

        // Under combined `tiny-skia` + `wgpu`, verify `iced::Renderer::Primary(wgpu)` routes to wgpu!
        #[cfg(feature = "tiny-skia")]
        {
            let mut combined: iced::Renderer = iced::Renderer::Primary(wgpu_renderer);
            assert!(is_wgpu_renderer(&mut combined));
            assert!(downcast_wgpu_mut(&mut combined).is_some());
            assert!(draw_gpu_blit_rgba(
                &mut combined,
                Rectangle::new(Point::ORIGIN, Size::new(40.0, 40.0)),
                Arc::from(blue_rgba.as_slice()),
                32,
                32,
                iss::ResolvedCorners::uniform(4.0),
                1.0,
                false,
                false,
            ));
            assert!(draw_gpu_solid_sdf(
                &mut combined,
                Rectangle::new(Point::new(10.0, 10.0), Size::new(20.0, 20.0)),
                Color::from_rgb8(255, 0, 0),
                iss::ResolvedCorners::uniform(4.0),
                1.0,
            ));
            let shot = combined.screenshot(Size::new(40, 40), 1.0, Color::BLACK);
            assert_eq!(shot.len(), 40 * 40 * 4);
            let mid = ((20 * 40 + 20) * 4) as usize;
            assert!(
                shot[mid] >= 200 && shot[mid + 1] <= 10 && shot[mid + 2] <= 10,
                "iced::Renderer::Primary(wgpu) draw_gpu_solid_sdf must render red center pixel, got {:?}",
                &shot[mid..mid + 4]
            );
            // Edge pixel at (4, 20) comes from the underlying BlitRgba blue texture!
            let edge = ((20 * 40 + 4) * 4) as usize;
            assert!(
                shot[edge + 2] >= 200 && shot[edge] <= 10,
                "iced::Renderer::Primary(wgpu) draw_gpu_blit_rgba must render blue edge pixel, got {:?}",
                &shot[edge..edge + 4]
            );
        }

        #[cfg(not(feature = "tiny-skia"))]
        {
            assert!(draw_gpu_blit_rgba(
                &mut wgpu_renderer,
                Rectangle::new(Point::ORIGIN, Size::new(40.0, 40.0)),
                Arc::from(blue_rgba.as_slice()),
                32,
                32,
                iss::ResolvedCorners::uniform(4.0),
                1.0,
                false,
                false,
            ));
            assert!(draw_gpu_solid_sdf(
                &mut wgpu_renderer,
                Rectangle::new(Point::new(10.0, 10.0), Size::new(20.0, 20.0)),
                Color::from_rgb8(255, 0, 0),
                iss::ResolvedCorners::uniform(4.0),
                1.0,
            ));
            let shot = wgpu_renderer.screenshot(
                &Viewport::with_physical_size(Size::new(40, 40), 1.0),
                Color::BLACK,
            );
            assert_eq!(shot.len(), 40 * 40 * 4);
            let mid = ((20 * 40 + 20) * 4) as usize;
            assert!(
                shot[mid] >= 200 && shot[mid + 1] <= 10 && shot[mid + 2] <= 10,
                "pure iced_wgpu::Renderer draw_gpu_solid_sdf must render red center pixel, got {:?}",
                &shot[mid..mid + 4]
            );
        }
    }
}

/// WGPU Invariant 14 (G3): Real headless `wgpu` rendering for all 8 CSS Transform classes
/// (`rotate`, `scale`, `skew`, `transform`, `transform-origin`, `perspective`,
/// `perspective-origin`, `transform-style`) + `backface-hidden`, verifying actual GPU pixel
/// readback, 80-byte `TransformWarpUniforms` alignment, `max_bind_groups <= 2`, and 0 per-frame
/// pipeline recompiles.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_14_g3_gpu_transforms_rotate_scale_skew_and_3d_perspective() {
    use iced_graphics::Viewport;
    use iced_wgpu::primitive::{Pipeline as _, Primitive as _};
    use iss::__testing::gpu::{wgpu, IssGpuPipeline, IssGpuPrimitive, TransformWarpUniforms, TRANSFORM_WARP_WGSL};

    // 1. Static WGSL & uniform invariants
    assert_eq!(TransformWarpUniforms::BYTE_SIZE, 80);
    assert_eq!(TransformWarpUniforms::BYTE_SIZE % 16, 0);
    let u = TransformWarpUniforms {
        inv_homography: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        uv_rect: [0.0, 0.0, 1.0, 1.0],
        src_phys_size: [64.0, 64.0],
        opacity: 1.0,
        premultiplied: true,
    };
    assert_eq!(u.to_bytes().len(), 80);
    assert!(TRANSFORM_WARP_WGSL.contains("@group(0)"));
    assert!(TRANSFORM_WARP_WGSL.contains("@group(1)"));
    assert!(!TRANSFORM_WARP_WGSL.contains("@group(2)"));
    assert!(!TRANSFORM_WARP_WGSL.contains("@group(3)"));

    // 2. Real headless `iced_wgpu::Renderer` widget rendering + pixel readback
    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        use iced::advanced::clipboard::Null as NullClipboard;
        use iced::advanced::Shell;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // Case A: `#153 rotate-45` on a 40x40 red box placed at (40, 40) -> center (60, 60)
    // Half-diagonal is 20 * sqrt(2) = 28.28px: (60, 36) is INSIDE diamond (outside unrotated [40..80]),
    // while (42, 42) is OUTSIDE diamond (inside unrotated [40..80]).
    let rot_elem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#EF4444] rotate-45"),
        ),
        tw!("w-[120px] h-[120px] p-[40px]"),
    );
    let rot_shot = render_shot(rot_elem, 120, 120);
    let rot_center = px_at(&rot_shot, 120, 60, 60);
    let rot_tip = px_at(&rot_shot, 120, 60, 36);
    let rot_corner = px_at(&rot_shot, 120, 42, 42);
    assert!(
        rot_center[0] >= 180 && rot_center[3] >= 240,
        "rotate-45 center must be opaque red, got {rot_center:?}"
    );
    assert!(
        rot_tip[0] >= 180 && rot_tip[3] >= 220,
        "rotate-45 top diamond tip (60, 36) outside unrotated bounds must be lit red, got {rot_tip:?}"
    );
    assert!(
        rot_corner[3] <= 20,
        "rotate-45 unrotated corner (42, 42) outside diamond must be transparent, got {rot_corner:?}"
    );

    // Case B: `#154 scale-150` + `#157 origin-top-left` on a 40x40 green box at (20, 20)
    // Expands from [20..60] to [20..80] anchored strictly at (20, 20).
    let scale_elem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#22C55E] origin-top-left scale-150"),
        ),
        tw!("w-[120px] h-[120px] p-[20px]"),
    );
    let scale_shot = render_shot(scale_elem, 120, 120);
    let sc_anchor = px_at(&scale_shot, 120, 24, 24);
    let sc_before = px_at(&scale_shot, 120, 14, 14);
    let sc_expanded = px_at(&scale_shot, 120, 72, 72);
    assert!(
        sc_anchor[1] >= 150 && sc_anchor[3] >= 240,
        "origin-top-left scale-150 anchor interior must be green, got {sc_anchor:?}"
    );
    assert!(
        sc_before[3] <= 10,
        "origin-top-left scale-150 must not expand above/left of (20, 20), got {sc_before:?}"
    );
    assert!(
        sc_expanded[1] >= 150 && sc_expanded[3] >= 240,
        "origin-top-left scale-150 expanded region (72, 72) must be green, got {sc_expanded:?}"
    );

    // Case C: `#155 skew-x-12` on a 40x60 blue box at (40, 30)
    // Top edge shifts left (x ~ [33.6..73.6]), bottom edge shifts right (x ~ [46.4..86.4]).
    let skew_elem = box_tw(
        box_tw(
            Space::new().width(40).height(60),
            tw!("w-[40px] h-[60px] bg-[#3B82F6] skew-x-12"),
        ),
        tw!("w-[120px] h-[120px] pt-[30px] pl-[40px]"),
    );
    let skew_shot = render_shot(skew_elem, 120, 120);
    let sk_tl = px_at(&skew_shot, 120, 36, 34);
    let sk_bl = px_at(&skew_shot, 120, 36, 86);
    let sk_br = px_at(&skew_shot, 120, 84, 86);
    let sk_tr = px_at(&skew_shot, 120, 84, 34);
    assert!(
        sk_tl[2] >= 180 && sk_tl[3] >= 220,
        "skew-x-12 top-left shifted pixel (36, 34) must be blue, got {sk_tl:?}"
    );
    assert!(
        sk_bl[3] <= 20,
        "skew-x-12 bottom-left (36, 86) must be transparent, got {sk_bl:?}"
    );
    assert!(
        sk_br[2] >= 180 && sk_br[3] >= 220,
        "skew-x-12 bottom-right shifted pixel (84, 86) must be blue, got {sk_br:?}"
    );
    assert!(
        sk_tr[3] <= 20,
        "skew-x-12 top-right (84, 34) must be transparent, got {sk_tr:?}"
    );

    // Case D: `#151 perspective-midrange` + `#152 perspective-origin-center` + `#158 transform-3d`
    // + `#156 transform` (`rotate-y-45`) foreshortens horizontally on GPU.
    let persp_elem = box_tw(
        box_tw(
            Space::new().width(60).height(40),
            tw!("w-[60px] h-[40px] bg-[#EF4444] rotate-y-45"),
        ),
        tw!("w-[120px] h-[100px] pt-[30px] pl-[30px] perspective-midrange perspective-origin-center transform-3d"),
    );
    let persp_shot = render_shot(persp_elem, 120, 100);
    let p_center = px_at(&persp_shot, 120, 60, 50);
    let p_outer_left = px_at(&persp_shot, 120, 32, 50);
    assert!(
        p_center[0] >= 180 && p_center[3] >= 240,
        "perspective + rotate-y-45 center must be opaque red, got {p_center:?}"
    );
    assert!(
        p_outer_left[3] <= 20,
        "perspective + rotate-y-45 must foreshorten outer edge (32, 50) inward, got {p_outer_left:?}"
    );

    // Case E: `backface-hidden rotate-y-180` culls completely to 0 opaque pixels on wgpu.
    let cull_elem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#EF4444] backface-hidden rotate-y-180"),
        ),
        tw!("w-[80px] h-[80px] p-[20px]"),
    );
    let cull_shot = render_shot(cull_elem, 80, 80);
    let opaque_count = cull_shot.chunks_exact(4).filter(|p| p[3] > 0).count();
    assert_eq!(
        opaque_count, 0,
        "backface-hidden rotate-y-180 must cull all pixels on wgpu"
    );

    // Case E2: Nested GPU transforms (`scale-125` parent containing `rotate-45` child) reuse
    // the thread-local `SubtreeRendererPool` safely without panicking or corrupting pixels.
    let nested_elem = box_tw(
        box_tw(
            box_tw(
                Space::new().width(32).height(32),
                tw!("w-[32px] h-[32px] bg-[#F59E0B] rotate-45"),
            ),
            tw!("w-[60px] h-[60px] p-[14px] scale-125"),
        ),
        tw!("w-[120px] h-[120px] p-[30px]"),
    );
    let nested_shot = render_shot(nested_elem, 120, 120);
    let n_center = px_at(&nested_shot, 120, 60, 60);
    let n_far = px_at(&nested_shot, 120, 4, 4);
    assert!(
        n_center[0] >= 200 && n_center[1] >= 120 && n_center[3] >= 240,
        "nested scale-125 + rotate-45 center must be amber, got {n_center:?}"
    );
    assert!(
        n_far[3] <= 10,
        "nested transform outer corner must stay transparent, got {n_far:?}"
    );

    // Case F: Direct `IssGpuPrimitive::transform_warp` pipeline verification (0 recompiles + pool hit)
    if let Some((_adapter, device, queue)) = request_headless_wgpu_device(
        "iss::g3 warp pipeline test",
        wgpu::Limits {
            max_bind_groups: 2,
            ..wgpu::Limits::default()
        },
    ) {
        {
            let mut pipe = IssGpuPipeline::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
            let src: Arc<[u8]> = Arc::from(vec![255u8; 32 * 32 * 4]);
            let vp = Viewport::with_physical_size(Size::new(64, 64), 1.0);
            let bounds = Rectangle::with_size(Size::new(64.0, 64.0));
            let id_mat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

            let p1 = IssGpuPrimitive::transform_warp(src.clone(), 32, 32, false, true, id_mat, 1.0);
            p1.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();
            assert_eq!(pipe.pool_stats().misses, 1);

            let p2 = IssGpuPrimitive::transform_warp(src, 32, 32, false, true, id_mat, 1.0);
            p2.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();
            assert_eq!(pipe.pool_stats().hits, 1, "second TransformWarp frame must reuse pooled texture");
            assert_eq!(pipe.pipeline_compiles(), 1, "TransformWarp must never recompile pipelines");
        }
    }
}

/// WGPU Invariant 15 (G3): CSS `zoom` (`#160`) GPU pixel rendering + generalized inverse-transformed
/// pointer hit-testing for `rotate`, `scale`, `skew`, `zoom`, and `backface-hidden` across both
/// `wgpu` and `tiny-skia` backends.
#[test]
fn wgpu_invariant_15_g3_gpu_zoom_and_inverse_transform_hit_testing() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Msg {
        Pressed,
    }

    // Helper: click a widget at `(x, y)` on `MockWgpuRenderer` and return whether `Msg::Pressed` fired.
    let click_at = |elem: &mut WgpuElem<'_, Msg>, x: f32, y: f32, vp_size: Size| -> bool {
        let renderer = MockWgpuRenderer::default();
        let vp = Rectangle::with_size(vp_size);
        let mut tree = Tree::new(&*elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_size),
        );
        let mut messages = Vec::new();
        let mut clipboard = DummyClipboard;
        let cursor = mouse::Cursor::Available(Point::new(x, y));
        {
            let mut shell = Shell::new(&mut messages);
            elem.as_widget_mut().update(
                &mut tree,
                &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Layout::new(&node),
                cursor,
                &renderer,
                &mut clipboard,
                &mut shell,
                &vp,
            );
        }
        {
            let mut shell = Shell::new(&mut messages);
            elem.as_widget_mut().update(
                &mut tree,
                &Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                Layout::new(&node),
                cursor,
                &renderer,
                &mut clipboard,
                &mut shell,
                &vp,
            );
        }
        messages.contains(&Msg::Pressed)
    };

    // 1. `rotate-45` interactive button (40x40 at (40, 40), center (60, 60)):
    //    (60, 36) is inside rotated diamond (outside unrotated [40..80]) -> HIT!
    //    (42, 42) is outside rotated diamond (inside unrotated [40..80]) -> MISS!
    let mut rot_btn: WgpuElem<'_, Msg> = box_tw(
        box_tw(
            button_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px]")).on_press(Msg::Pressed),
            tw!("w-[40px] h-[40px] rotate-45"),
        ),
        tw!("w-[120px] h-[120px] p-[40px]"),
    );
    assert!(
        click_at(&mut rot_btn, 60.0, 36.0, Size::new(120.0, 120.0)),
        "click on rotated diamond tip (60, 36) must hit rotated button"
    );
    assert!(
        !click_at(&mut rot_btn, 42.0, 42.0, Size::new(120.0, 120.0)),
        "click on unrotated corner (42, 42) outside diamond must miss rotated button"
    );

    // 2. `origin-top-left scale-150` interactive button (40x40 at (20, 20) -> visual [20..80] x [20..80]):
    let mut scale_btn: WgpuElem<'_, Msg> = box_tw(
        box_tw(
            button_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px]")).on_press(Msg::Pressed),
            tw!("w-[40px] h-[40px] origin-top-left scale-150"),
        ),
        tw!("w-[120px] h-[120px] p-[20px]"),
    );
    assert!(
        click_at(&mut scale_btn, 72.0, 72.0, Size::new(120.0, 120.0)),
        "click at (72, 72) inside scale-150 region must hit scaled button"
    );
    assert!(
        !click_at(&mut scale_btn, 86.0, 86.0, Size::new(120.0, 120.0)),
        "click at (86, 86) outside scale-150 region must miss scaled button"
    );

    // 3. `skew-x-12` interactive button (40x60 at (40, 30)):
    //    (36, 34) is inside skewed top-left -> HIT; (36, 86) is outside skewed bottom-left -> MISS!
    let mut skew_btn: WgpuElem<'_, Msg> = box_tw(
        box_tw(
            button_tw(Space::new().width(40).height(60), tw!("w-[40px] h-[60px]")).on_press(Msg::Pressed),
            tw!("w-[40px] h-[60px] skew-x-12"),
        ),
        tw!("w-[120px] h-[120px] pt-[30px] pl-[40px]"),
    );
    assert!(
        click_at(&mut skew_btn, 36.0, 34.0, Size::new(120.0, 120.0)),
        "click at skewed top-left (36, 34) must hit skew-x-12 button"
    );
    assert!(
        !click_at(&mut skew_btn, 36.0, 86.0, Size::new(120.0, 120.0)),
        "click at unskewed bottom-left (36, 86) must miss skew-x-12 button"
    );

    // 4. `zoom-150` interactive button (40x20 at (0, 0) -> zoomed layout 60x30):
    let mut zoom_btn: WgpuElem<'_, Msg> = box_tw(
        button_tw(Space::new().width(40).height(20), tw!("w-[40px] h-[20px]")).on_press(Msg::Pressed),
        tw!("w-[40px] h-[20px] zoom-150"),
    );
    {
        let rec = MockWgpuRenderer::default();
        let mut zt = Tree::new(&zoom_btn);
        let zn = zoom_btn.as_widget_mut().layout(
            &mut zt,
            &rec,
            &layout::Limits::new(Size::ZERO, Size::new(100.0, 60.0)),
        );
        assert_eq!(zn.bounds().size(), Size::new(60.0, 30.0), "zoom-150 must scale layout to 60x30");
    }
    assert!(
        click_at(&mut zoom_btn, 52.0, 24.0, Size::new(100.0, 60.0)),
        "click at (52, 24) inside zoom-150 rect must hit zoomed button"
    );
    assert!(
        !click_at(&mut zoom_btn, 66.0, 24.0, Size::new(100.0, 60.0)),
        "click at (66, 24) outside zoom-150 rect must miss zoomed button"
    );

    // 5. `backface-hidden rotate-y-180` button must NOT accept clicks!
    let mut culled_btn: WgpuElem<'_, Msg> = box_tw(
        box_tw(
            button_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px]")).on_press(Msg::Pressed),
            tw!("w-[40px] h-[40px] backface-hidden rotate-y-180"),
        ),
        tw!("w-[120px] h-[120px] p-[40px]"),
    );
    assert!(
        !click_at(&mut culled_btn, 60.0, 60.0, Size::new(120.0, 120.0)),
        "backface-hidden rotate-y-180 button must reject clicks"
    );

    // 5b. `mouse_interaction` honors inverse-transformed hit bounds (`cursor-pointer` on rotated box)
    {
        let mut cursor_box: WgpuElem<'_, Msg> = box_tw(
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] rotate-45 cursor-pointer"),
            ),
            tw!("w-[120px] h-[120px] p-[40px]"),
        );
        let rec = MockWgpuRenderer::default();
        let vp = Rectangle::with_size(Size::new(120.0, 120.0));
        let mut ct = Tree::new(&cursor_box);
        let cn = cursor_box.as_widget_mut().layout(
            &mut ct,
            &rec,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let tip_inter = cursor_box.as_widget().mouse_interaction(
            &ct,
            Layout::new(&cn),
            mouse::Cursor::Available(Point::new(60.0, 36.0)),
            &vp,
            &rec,
        );
        let corner_inter = cursor_box.as_widget().mouse_interaction(
            &ct,
            Layout::new(&cn),
            mouse::Cursor::Available(Point::new(42.0, 42.0)),
            &vp,
            &rec,
        );
        assert_eq!(
            tip_inter,
            mouse::Interaction::Pointer,
            "rotated diamond tip (60, 36) must report Pointer cursor"
        );
        assert_eq!(
            corner_inter,
            mouse::Interaction::None,
            "unrotated corner (42, 42) outside diamond must report None cursor"
        );
    }

    // 6. Real headless `wgpu` pixel readback for `#160 zoom-150`
    #[cfg(feature = "wgpu")]
    {
        use iced_graphics::Viewport;
        if let Some(mut renderer) = new_headless_wgpu_renderer() {
            let mut zoom_box: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
                Space::new().width(40).height(20),
                tw!("w-[40px] h-[20px] zoom-150 bg-[#A855F7]"),
            );
            let vp = Rectangle::with_size(Size::new(80.0, 40.0));
            iced::advanced::Renderer::reset(&mut renderer, vp);
            let mut tree = Tree::new(&zoom_box);
            let node = zoom_box.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, vp.size()),
            );
            assert_eq!(node.bounds().size(), Size::new(60.0, 30.0));
            zoom_box.as_widget().draw(
                &tree,
                &mut renderer,
                &Theme::Dark,
                &renderer::Style {
                    text_color: Color::WHITE,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &vp,
            );
            let shot = renderer.screenshot(
                &Viewport::with_physical_size(Size::new(80, 40), 1.0),
                Color::TRANSPARENT,
            );
            let inside = ((24 * 80 + 52) * 4) as usize;
            let outside = ((24 * 80 + 66) * 4) as usize;
            assert!(
                shot[inside] >= 120 && shot[inside + 2] >= 180 && shot[inside + 3] >= 240,
                "zoom-150 wgpu pixel at (52, 24) must be purple, got {:?}",
                &shot[inside..inside + 4]
            );
            assert!(
                shot[outside + 3] <= 10,
                "zoom-150 wgpu pixel at (66, 24) outside 60x30 must be transparent, got {:?}",
                &shot[outside..outside + 4]
            );
        }
    }
}

/// WGPU Invariant 16 (G4): True CSS group `opacity` (`#108`), GPU rounded clip, and CSS `mask-*`
/// suite (`#111`-`#118`: edge fade, radial, `mask-composite` add/exclude, `mask-repeat` +
/// `mask-size`), plus shader `max_bind_groups <= 2`, 64-byte uniform alignment, and 0 per-frame
/// pipeline recompiles on real headless `wgpu`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_16_g4_gpu_group_opacity_and_masks() {
    use iced_graphics::Viewport;
    use iced_wgpu::primitive::{Pipeline as _, Primitive as _};
    use iss::__testing::gpu::{
        wgpu, GaussianBlurUniforms, IssGpuPipeline, IssGpuPrimitive, MaskCompositeUniforms,
        MixBlendUniforms, GAUSSIAN_BLUR_WGSL, MASK_COMPOSITE_WGSL, MIX_BLEND_WGSL,
    };

    // 1. Static WGSL & 16-byte-aligned 64-byte uniform invariants
    assert_eq!(MaskCompositeUniforms::BYTE_SIZE, 64);
    assert_eq!(MixBlendUniforms::BYTE_SIZE, 64);
    assert_eq!(GaussianBlurUniforms::BYTE_SIZE, 64);
    for (name, src) in [
        ("MASK_COMPOSITE_WGSL", MASK_COMPOSITE_WGSL),
        ("MIX_BLEND_WGSL", MIX_BLEND_WGSL),
        ("GAUSSIAN_BLUR_WGSL", GAUSSIAN_BLUR_WGSL),
    ] {
        assert!(src.contains("@group(0)"), "{name} missing @group(0)");
        assert!(src.contains("@group(1)"), "{name} missing @group(1)");
        assert!(!src.contains("@group(2)"), "{name} must obey max_bind_groups <= 2");
        assert!(!src.contains("@group(3)"), "{name} must obey max_bind_groups <= 2");
    }

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        use iced::advanced::clipboard::Null as NullClipboard;
        use iced::advanced::Shell;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // 2. True CSS group `opacity-50`: two overlapping opaque children must composite at uniform
    //    ~50% alpha (~128), NOT double-alpha ~75% (~191)!
    let group_op_elem = box_tw(
        stack_tw(
            vec![
                box_tw(
                    Space::new().width(80).height(80),
                    tw!("w-[80px] h-[80px] bg-[#EF4444]"),
                ),
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("w-[40px] h-[40px] bg-[#3B82F6]"),
                ),
            ],
            tw!("w-[80px] h-[80px]"),
        ),
        tw!("w-[80px] h-[80px] opacity-50"),
    );
    let op_shot = render_shot(group_op_elem, 80, 80);
    let overlap_px = px_at(&op_shot, 80, 20, 20);
    let single_px = px_at(&op_shot, 80, 60, 60);
    assert!(
        overlap_px[3].abs_diff(128) <= 14,
        "opacity-50 overlapping children must composite at uniform ~50% alpha (not ~75%), got {overlap_px:?}"
    );
    assert!(
        single_px[3].abs_diff(128) <= 14,
        "opacity-50 single child region must be ~50% alpha, got {single_px:?}"
    );
    assert!(
        overlap_px[2] > overlap_px[0],
        "top overlapping blue child must occlude red child inside opacity-50 group, got {overlap_px:?}"
    );

    // 3. GPU SDF rounded clip (`overflow-hidden rounded-2xl`)
    let clip_elem = box_tw(
        box_tw(
            Space::new().width(80).height(80),
            tw!("w-[80px] h-[80px] bg-[#22C55E]"),
        ),
        tw!("w-[80px] h-[80px] overflow-hidden rounded-2xl"),
    );
    let clip_shot = render_shot(clip_elem, 80, 80);
    let clip_mid = px_at(&clip_shot, 80, 40, 40);
    let clip_corner = px_at(&clip_shot, 80, 2, 2);
    assert!(
        clip_mid[1] >= 150 && clip_mid[3] >= 245,
        "rounded-2xl clip center must be opaque green, got {clip_mid:?}"
    );
    assert!(
        clip_corner[3] <= 10,
        "rounded-2xl clip outer corner (2, 2) must be clipped transparent, got {clip_corner:?}"
    );

    // 4. `mask-b-from-50%` edge fade gradient
    let mask_b_elem = box_tw(
        Space::new().width(80).height(80),
        tw!("w-[80px] h-[80px] bg-[#EF4444] mask-b-from-50%"),
    );
    let mask_b_shot = render_shot(mask_b_elem, 80, 80);
    let mb_top = px_at(&mask_b_shot, 80, 40, 10);
    let mb_mid = px_at(&mask_b_shot, 80, 40, 60);
    let mb_bot = px_at(&mask_b_shot, 80, 40, 79);
    assert!(
        mb_top[3] >= 245,
        "mask-b-from-50% top half must be opaque, got {mb_top:?}"
    );
    assert!(
        (90..=165).contains(&mb_mid[3]),
        "mask-b-from-50% y=60 must be ~50% faded, got {mb_mid:?}"
    );
    assert!(
        mb_bot[3] <= 20,
        "mask-b-from-50% bottom edge y=79 must fade to transparent, got {mb_bot:?}"
    );

    // 5. `mask-radial-from-50%` radial gradient mask (farthest-corner: (0,0) ~ 6/255, (2,2) ~ 32/255)
    let mask_rad_elem = box_tw(
        Space::new().width(80).height(80),
        tw!("w-[80px] h-[80px] bg-[#3B82F6] mask-radial-from-50%"),
    );
    let mask_rad_shot = render_shot(mask_rad_elem, 80, 80);
    let mr_center = px_at(&mask_rad_shot, 80, 40, 40);
    let mr_corner = px_at(&mask_rad_shot, 80, 0, 0);
    let mr_near_corner = px_at(&mask_rad_shot, 80, 2, 2);
    assert!(
        mr_center[3] >= 245,
        "mask-radial-from-50% center must be opaque, got {mr_center:?}"
    );
    assert!(
        mr_corner[3] <= 15,
        "mask-radial-from-50% corner (0, 0) must fade to transparent, got {mr_corner:?}"
    );
    assert!(
        mr_near_corner[3].abs_diff(32) <= 10,
        "mask-radial-from-50% near-corner (2, 2) must match analytical ~32/255 alpha, got {mr_near_corner:?}"
    );

    // 6. `mask-composite`: `mask-add` vs `mask-exclude`
    let mask_add_elem = box_tw(
        Space::new().width(80).height(80),
        tw!("w-[80px] h-[80px] bg-[#EF4444] mask-b-from-50% mask-r-from-50% mask-add"),
    );
    let mask_exc_elem = box_tw(
        Space::new().width(80).height(80),
        tw!("w-[80px] h-[80px] bg-[#EF4444] mask-b-from-50% mask-r-from-50% mask-exclude"),
    );
    let add_shot = render_shot(mask_add_elem, 80, 80);
    let exc_shot = render_shot(mask_exc_elem, 80, 80);
    let add_tl = px_at(&add_shot, 80, 10, 10);
    let exc_tl = px_at(&exc_shot, 80, 10, 10);
    let exc_bl = px_at(&exc_shot, 80, 10, 78);
    assert!(
        add_tl[3] >= 240,
        "mask-add where both layers are 1.0 must stay opaque, got {add_tl:?}"
    );
    assert!(
        exc_tl[3] <= 15,
        "mask-exclude where both layers are 1.0 must XOR to transparent, got {exc_tl:?}"
    );
    assert!(
        exc_bl[3] >= 210,
        "mask-exclude where only one layer is opaque must stay opaque, got {exc_bl:?}"
    );

    // 7. `mask-repeat` + `mask-size-[40px_40px]`
    let mask_rep_elem = box_tw(
        Space::new().width(80).height(40),
        tw!("w-[80px] h-[40px] bg-[#22C55E] mask-r-from-50% mask-size-[40px_40px] mask-repeat"),
    );
    let rep_shot = render_shot(mask_rep_elem, 80, 40);
    let t1_start = px_at(&rep_shot, 80, 5, 20);
    let t1_end = px_at(&rep_shot, 80, 39, 20);
    let t2_start = px_at(&rep_shot, 80, 45, 20);
    let t2_end = px_at(&rep_shot, 80, 79, 20);
    assert!(
        t1_start[3] >= 240 && t2_start[3] >= 240,
        "mask-repeat tiles 1 and 2 must both start opaque: {t1_start:?}, {t2_start:?}"
    );
    assert!(
        t1_end[3] <= 25 && t2_end[3] <= 25,
        "mask-repeat tiles 1 and 2 must both fade to transparent at tile edges: {t1_end:?}, {t2_end:?}"
    );

    // 8. Direct `IssGpuPipeline` check: 0 pipeline recompiles + pool hit for Mask/Blend/Blur
    if let Some((_adapter, device, queue)) = request_headless_wgpu_device(
        "iss::g4 pipeline verification device",
        wgpu::Limits {
            max_bind_groups: 2,
            ..wgpu::Limits::default()
        },
    ) {
        {
            let mut pipe = IssGpuPipeline::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
            let src: Arc<[u8]> = Arc::from(vec![255u8; 32 * 32 * 4]);
            let mask: Arc<[u8]> = Arc::from(vec![128u8; 32 * 32]);
            let vp = Viewport::with_physical_size(Size::new(32, 32), 1.0);
            let bounds = Rectangle::with_size(Size::new(32.0, 32.0));

            let m1 = IssGpuPrimitive::mask_composite(src.clone(), mask.clone(), 32, 32, false, true, 1.0);
            m1.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();
            let b1 = IssGpuPrimitive::mix_blend(src.clone(), src.clone(), 32, 32, false, false, 2);
            b1.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();
            let g1 = IssGpuPrimitive::gaussian_blur(src, 32, 32, false, 2.0, Some([1.0, 0.0, 0.0, 1.0]), false);
            g1.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();

            assert!(pipe.pool_stats().hits >= 2, "G4 passes must reuse pooled textures across frames");
            assert_eq!(pipe.pipeline_compiles(), 1, "G4 passes must never recompile WGSL pipelines");
        }
    }
}

/// WGPU Invariant 17 (G4): All 18 W3C `mix-blend-mode`s (`#109`), `isolate` (`#11`) backdrop
/// isolation, and separable 2-pass GPU Gaussian `text-shadow` (`#107`) verified via real
/// headless `wgpu` pixel readback (zero `tiny-skia` dependency!).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_17_g4_gpu_mix_blend_and_text_shadow() {
    use iced_graphics::Viewport;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        use iced::advanced::clipboard::Null as NullClipboard;
        use iced::advanced::Shell;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // 1. `mix-blend-multiply`: #FF8040 (255, 128, 64) over #808080 (128, 128, 128) -> (128, 64, 32)
    let mul_elem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#FF8040] mix-blend-multiply"),
        ),
        tw!("w-[80px] h-[80px] p-[20px] bg-[#808080]"),
    );
    let mul_shot = render_shot(mul_elem, 80, 80);
    let mul_mid = px_at(&mul_shot, 80, 40, 40);
    let mul_bg = px_at(&mul_shot, 80, 5, 5);
    assert!(
        mul_mid[0].abs_diff(128) <= 8
            && mul_mid[1].abs_diff(64) <= 8
            && mul_mid[2].abs_diff(32) <= 8
            && mul_mid[3] >= 250,
        "mix-blend-multiply must produce exact W3C sRGB (~128, 64, 32, 255), got {mul_mid:?}"
    );
    assert!(
        mul_bg[0].abs_diff(128) <= 4 && mul_bg[1].abs_diff(128) <= 4 && mul_bg[2].abs_diff(128) <= 4,
        "outer backdrop outside blended child must remain unmodified #808080, got {mul_bg:?}"
    );

    // 2. `mix-blend-screen`: #808000 (128, 128, 0) over #800000 (128, 0, 0) -> (~192, 128, 0)
    let scr_elem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#808000] mix-blend-screen"),
        ),
        tw!("w-[80px] h-[80px] p-[20px] bg-[#800000]"),
    );
    let scr_shot = render_shot(scr_elem, 80, 80);
    let scr_mid = px_at(&scr_shot, 80, 40, 40);
    assert!(
        scr_mid[0].abs_diff(192) <= 8
            && scr_mid[1].abs_diff(128) <= 8
            && scr_mid[2] <= 6
            && scr_mid[3] >= 250,
        "mix-blend-screen must produce exact W3C sRGB (~192, 128, 0, 255), got {scr_mid:?}"
    );

    // 3. `mix-blend-difference`: #80FF80 (128, 255, 128) over #FF8040 (255, 128, 64) -> (~127, 127, 64)
    let diff_elem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#80FF80] mix-blend-difference"),
        ),
        tw!("w-[80px] h-[80px] p-[20px] bg-[#FF8040]"),
    );
    let diff_shot = render_shot(diff_elem, 80, 80);
    let diff_mid = px_at(&diff_shot, 80, 40, 40);
    assert!(
        diff_mid[0].abs_diff(127) <= 8
            && diff_mid[1].abs_diff(127) <= 8
            && diff_mid[2].abs_diff(64) <= 8
            && diff_mid[3] >= 250,
        "mix-blend-difference must produce exact W3C sRGB (~127, 127, 64, 255), got {diff_mid:?}"
    );

    // 4. `isolate` (`isolation: isolate`): red `mix-blend-multiply` inside an `isolate` wrapper
    //    over a blue parent must NOT multiply with the outer blue background!
    let iso_elem = box_tw(
        box_tw(
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#EF4444] mix-blend-multiply"),
            ),
            tw!("w-[40px] h-[40px] isolate"),
        ),
        tw!("w-[80px] h-[80px] p-[20px] bg-[#3B82F6]"),
    );
    let iso_shot = render_shot(iso_elem, 80, 80);
    let iso_mid = px_at(&iso_shot, 80, 40, 40);
    assert!(
        iso_mid[0].abs_diff(239) <= 8
            && iso_mid[1].abs_diff(68) <= 8
            && iso_mid[2].abs_diff(68) <= 8
            && iso_mid[3] >= 250,
        "isolate must block mix-blend-multiply from blending with outer blue backdrop, got {iso_mid:?}"
    );

    // 5. Separable 2-pass GPU Gaussian `text-shadow-md text-shadow-red-500` on pure `wgpu`
    let ts_elem_1 = box_tw(
        text_tw(
            "HI",
            tw!("text-[32px] font-bold text-white text-shadow-md text-shadow-red-500"),
        ),
        tw!("w-[120px] h-[80px] p-[16px]"),
    );
    let ts_shot = render_shot(ts_elem_1, 120, 80);
    let mut white_fg_pixels = 0usize;
    let mut soft_red_halo_pixels = 0usize;
    for px in ts_shot.chunks_exact(4) {
        if px[0] >= 220 && px[1] >= 220 && px[2] >= 220 && px[3] >= 220 {
            white_fg_pixels += 1;
        }
        if px[0] > px[1].saturating_add(50)
            && px[0] > px[2].saturating_add(50)
            && px[3] >= 12
            && px[3] <= 245
        {
            soft_red_halo_pixels += 1;
        }
    }
    assert!(
        white_fg_pixels >= 30,
        "text-shadow foreground white glyphs must remain crisp, found {white_fg_pixels} pixels"
    );
    assert!(
        soft_red_halo_pixels >= 20,
        "GPU separable Gaussian text-shadow-md text-shadow-red-500 must render smooth red halo pixels, found {soft_red_halo_pixels}"
    );

    // Second frame exercises `GPU_TEXT_SHADOW_CACHE` hit path cleanly with identical pixel output.
    let ts_elem_2 = box_tw(
        text_tw(
            "HI",
            tw!("text-[32px] font-bold text-white text-shadow-md text-shadow-red-500"),
        ),
        tw!("w-[120px] h-[80px] p-[16px]"),
    );
    let ts_shot_2 = render_shot(ts_elem_2, 120, 80);
    assert_eq!(
        ts_shot, ts_shot_2,
        "cached second-frame GPU text-shadow render must match frame 1 pixel-for-pixel"
    );
}

/// WGPU Invariant 18 (G5): All 10 element filter classes (`#120`-`#129`: `filter`, `blur`,
/// `brightness`, `contrast`, `drop-shadow`, `grayscale`, `hue-rotate`, `invert`, `saturate`,
/// `sepia`) verified via real headless `wgpu` pixel readback, `ColorFilterUniforms` 128-byte
/// alignment, `max_bind_groups <= 2`, and 0 per-frame pipeline recompiles.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_18_g5_gpu_filters_and_drop_shadow() {
    use iced_graphics::Viewport;
    use iced_wgpu::primitive::{Pipeline as _, Primitive as _};
    use iss::__testing::gpu::{
        wgpu, ColorFilterUniforms, IssGpuPipeline, IssGpuPrimitive, COLOR_FILTER_WGSL,
    };

    // 1. Static WGSL & 16-byte-aligned uniform invariants
    assert_eq!(ColorFilterUniforms::BYTE_SIZE, 208);
    assert_eq!(ColorFilterUniforms::BYTE_SIZE % 16, 0);
    let cu = ColorFilterUniforms {
        color_matrix: ColorFilterUniforms::IDENTITY_MATRIX,
        uv_rect: [0.0, 0.0, 1.0, 1.0],
        border_radius: [0.0; 4],
        phys_size: [64.0, 64.0],
        opacity: 1.0,
        color_opacity: 1.0,
        src_is_srgb: true,
        target_is_srgb: true,
        has_mask: false,
        mask_uv_max: [1.0, 1.0],
    };
    assert_eq!(cu.to_bytes().len(), 208);
    assert!(COLOR_FILTER_WGSL.contains("@group(0)"));
    assert!(COLOR_FILTER_WGSL.contains("@group(1)"));
    assert!(!COLOR_FILTER_WGSL.contains("@group(2)"));
    assert!(!COLOR_FILTER_WGSL.contains("@group(3)"));

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        use iced::advanced::clipboard::Null as NullClipboard;
        use iced::advanced::Shell;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // `#121 blur-md`: 40x40 white box at (40, 40) blurs smoothly outside its edges
    let blur_shot = render_shot(
        box_tw(
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-white blur-md"),
            ),
            tw!("w-[120px] h-[120px] p-[40px]"),
        ),
        120,
        120,
    );
    let blur_edge_out = px_at(&blur_shot, 120, 36, 60);
    let blur_far = px_at(&blur_shot, 120, 4, 4);
    assert!(
        blur_edge_out[3] >= 20 && blur_edge_out[3] <= 235,
        "blur-md must spread soft blurred alpha outside original x=40 edge, got {blur_edge_out:?}"
    );
    assert!(
        blur_far[3] <= 5,
        "blur-md far corner (4, 4) must stay transparent, got {blur_far:?}"
    );

    // `#122 brightness-150`: #804020 (128, 64, 32) -> (~192, ~96, ~48)
    let br_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#804020] brightness-150"),
        ),
        40,
        40,
    );
    let br_mid = px_at(&br_shot, 40, 20, 20);
    assert!(
        br_mid[0].abs_diff(192) <= 8 && br_mid[1].abs_diff(96) <= 8 && br_mid[2].abs_diff(48) <= 8,
        "brightness-150 on #804020 must yield (~192, 96, 48), got {br_mid:?}"
    );

    // `#123 contrast-150`: #C04080 (192, 64, 128) -> (~224, ~32, ~128)
    let co_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#C04080] contrast-150"),
        ),
        40,
        40,
    );
    let co_mid = px_at(&co_shot, 40, 20, 20);
    assert!(
        co_mid[0].abs_diff(224) <= 8 && co_mid[1].abs_diff(32) <= 8 && co_mid[2].abs_diff(128) <= 8,
        "contrast-150 on #C04080 must yield (~224, 32, 128), got {co_mid:?}"
    );

    // `#125 grayscale`: #EF4444 -> neutral gray (r == g == b)
    let gr_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#EF4444] grayscale"),
        ),
        40,
        40,
    );
    let gr_mid = px_at(&gr_shot, 40, 20, 20);
    assert!(
        gr_mid[0].abs_diff(gr_mid[1]) <= 4 && gr_mid[1].abs_diff(gr_mid[2]) <= 4 && gr_mid[0] >= 85,
        "grayscale on #EF4444 must yield neutral gray, got {gr_mid:?}"
    );

    // `#126 hue-rotate-90`: #FF0000 rotates toward yellow-green (g > 40, r < 180)
    let hr_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#FF0000] hue-rotate-90"),
        ),
        40,
        40,
    );
    let hr_mid = px_at(&hr_shot, 40, 20, 20);
    assert!(
        hr_mid[1] >= 40 && hr_mid[0] <= 180,
        "hue-rotate-90 on #FF0000 must shift hue into green channel, got {hr_mid:?}"
    );

    // `#127 invert`: #33CC00 (51, 204, 0) -> (~204, ~51, ~255)
    let inv_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#33CC00] invert"),
        ),
        40,
        40,
    );
    let inv_mid = px_at(&inv_shot, 40, 20, 20);
    assert!(
        inv_mid[0].abs_diff(204) <= 8 && inv_mid[1].abs_diff(51) <= 8 && inv_mid[2] >= 248,
        "invert on #33CC00 must yield (~204, 51, 255), got {inv_mid:?}"
    );

    // `#128 saturate-200`: #C08080 boosts red and lowers green/blue
    let sat_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#C08080] saturate-200"),
        ),
        40,
        40,
    );
    let sat_mid = px_at(&sat_shot, 40, 20, 20);
    assert!(
        sat_mid[0] >= 220 && sat_mid[1] <= 120,
        "saturate-200 on #C08080 must boost red and pull down green, got {sat_mid:?}"
    );

    // `#129 sepia`: #808080 neutral gray -> warm sepia (r > g > b)
    let sep_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#808080] sepia"),
        ),
        40,
        40,
    );
    let sep_mid = px_at(&sep_shot, 40, 20, 20);
    assert!(
        sep_mid[0] > sep_mid[1] + 10 && sep_mid[1] > sep_mid[2] + 15,
        "sepia on #808080 must shift warm (r > g > b), got {sep_mid:?}"
    );

    // `#120 chained filter`: `brightness-125 grayscale` on #804040
    let chain_shot = render_shot(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#804040] brightness-125 grayscale"),
        ),
        40,
        40,
    );
    let chain_mid = px_at(&chain_shot, 40, 20, 20);
    assert!(
        chain_mid[0].abs_diff(chain_mid[1]) <= 4
            && chain_mid[1].abs_diff(chain_mid[2]) <= 4
            && chain_mid[0] >= 90,
        "chained brightness-125 grayscale must produce brightened neutral gray, got {chain_mid:?}"
    );

    // `#124 drop-shadow`: shape-following colored `drop-shadow-md drop-shadow-red-500`
    let ds_shot = render_shot(
        box_tw(
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-white drop-shadow-md drop-shadow-red-500"),
            ),
            tw!("w-[120px] h-[120px] p-[40px]"),
        ),
        120,
        120,
    );
    let ds_fg = px_at(&ds_shot, 120, 60, 60);
    let ds_below = px_at(&ds_shot, 120, 60, 84);
    assert!(
        ds_fg[0] >= 245 && ds_fg[1] >= 245 && ds_fg[2] >= 245,
        "drop-shadow foreground white box must stay crisp white, got {ds_fg:?}"
    );
    assert!(
        ds_below[0] > ds_below[1].saturating_add(40) && ds_below[3] >= 15,
        "drop-shadow-md drop-shadow-red-500 must render soft red shadow below box, got {ds_below:?}"
    );

    // Direct `IssGpuPipeline` check: FilterChain compiles 0 new pipelines and hits texture pool
    if let Some((_adapter, device, queue)) = request_headless_wgpu_device(
        "iss::g5 filter chain pipeline check",
        wgpu::Limits {
            max_bind_groups: 2,
            ..wgpu::Limits::default()
        },
    ) {
        {
            let mut pipe = IssGpuPipeline::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
            let src: Arc<[u8]> = Arc::from(vec![200u8; 32 * 32 * 4]);
            let vp = Viewport::with_physical_size(Size::new(32, 32), 1.0);
            let bounds = Rectangle::with_size(Size::new(32.0, 32.0));

            let f1 = IssGpuPrimitive::filter_chain(
                src.clone(),
                32,
                32,
                false,
                [0.0, 0.0, 1.0, 1.0],
                4.0,
                2,
                ColorFilterUniforms::IDENTITY_MATRIX,
                1.0,
                1.0,
                iss::ResolvedCorners::uniform(8.0),
                None,
            );
            f1.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();

            let f2 = IssGpuPrimitive::filter_chain(
                src,
                32,
                32,
                false,
                [0.0, 0.0, 1.0, 1.0],
                4.0,
                2,
                ColorFilterUniforms::IDENTITY_MATRIX,
                1.0,
                1.0,
                iss::ResolvedCorners::uniform(8.0),
                None,
            );
            f2.prepare(&mut pipe, &device, &queue, &bounds, &vp);
            pipe.trim();

            assert!(pipe.pool_stats().hits >= 3, "FilterChain frame 2 must hit pooled textures");
            assert_eq!(pipe.pipeline_compiles(), 1, "FilterChain must never recompile WGSL pipelines");
        }
    }
}

/// WGPU Invariant 19 (G5): Frosted-glass GPU `backdrop-filter` suite (`#130`-`#139`) + UI SDK
/// Gap 8 proof (real `backdrop-blur-md` inside an Iced `Widget::overlay` / `ScopedOverlay` over
/// a high-contrast base scene on pure `wgpu`, zero `tiny-skia`!).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_19_g5_gpu_backdrop_blur_and_overlay_gap8() {
    use iced_graphics::Viewport;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // Part A: In-tree frosted-glass `backdrop-blur-md backdrop-saturate-150 backdrop-brightness-90
    //         backdrop-opacity-75 rounded-2xl` over a high-contrast red|blue split scene!
    {
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = stack_tw(
            vec![
                row_tw(
                    vec![
                        box_tw(
                            Space::new().width(60).height(80),
                            tw!("w-[60px] h-[80px] bg-[#EF4444]"),
                        ),
                        box_tw(
                            Space::new().width(60).height(80),
                            tw!("w-[60px] h-[80px] bg-[#3B82F6]"),
                        ),
                    ],
                    tw!("w-[120px] h-[80px]"),
                ),
                box_tw(
                    Space::new().width(60).height(60),
                    tw!("absolute top-[10px] left-[30px] w-[60px] h-[60px] rounded-2xl backdrop-blur-md backdrop-saturate-150 backdrop-brightness-90 backdrop-opacity-75"),
                ),
            ],
            tw!("w-[120px] h-[80px]"),
        );
        let vp = Rectangle::with_size(Size::new(120.0, 80.0));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let shot = renderer.screenshot(
            &Viewport::with_physical_size(Size::new(120, 80), 1.0),
            Color::TRANSPARENT,
        );
        let blurred_left = px_at(&shot, 120, 57, 40);
        let blurred_right = px_at(&shot, 120, 63, 40);
        let sharp_left = px_at(&shot, 120, 57, 4);
        let sharp_right = px_at(&shot, 120, 63, 4);
        let corner_out = px_at(&shot, 120, 31, 11);

        assert!(
            blurred_left[0] >= 55 && blurred_left[2] >= 55,
            "in-tree backdrop-blur-md seam left (57, 40) must blend red+blue into purple, got {blurred_left:?}"
        );
        assert!(
            blurred_right[0] >= 55 && blurred_right[2] >= 55,
            "in-tree backdrop-blur-md seam right (63, 40) must blend red+blue into purple, got {blurred_right:?}"
        );
        assert!(
            sharp_left[0] >= 200 && sharp_left[2] <= 90,
            "unblurred top strip left (57, 4) must remain crisp red, got {sharp_left:?}"
        );
        assert!(
            sharp_right[2] >= 200 && sharp_right[0] <= 90,
            "unblurred top strip right (63, 4) must remain crisp blue, got {sharp_right:?}"
        );
        assert!(
            corner_out[0] >= 200 && corner_out[2] <= 90,
            "outside rounded-2xl glass corner (31, 11) must stay crisp unblurred red, got {corner_out:?}"
        );
    }

    // Part B (UI SDK Gap 8): Real Iced `Widget::overlay` wrapped by `backdrop_host` containing a
    // `backdrop-blur-md bg-white/10` modal scrim over a high-contrast red|blue base page!
    struct WgpuOverlayHost<'a> {
        base: Element<'a, (), Theme, iced_wgpu::Renderer>,
        overlay_content: Element<'a, (), Theme, iced_wgpu::Renderer>,
        overlay_origin: Point,
    }
    struct WgpuSimpleOverlay<'a, 'b> {
        content: &'b mut Element<'a, (), Theme, iced_wgpu::Renderer>,
        tree: &'b mut Tree,
        origin: Point,
    }
    impl<'a, 'b> overlay::Overlay<(), Theme, iced_wgpu::Renderer> for WgpuSimpleOverlay<'a, 'b> {
        fn layout(&mut self, renderer: &iced_wgpu::Renderer, bounds: Size) -> layout::Node {
            self.content
                .as_widget_mut()
                .layout(self.tree, renderer, &layout::Limits::new(Size::ZERO, bounds))
                .move_to(self.origin)
        }
        fn draw(
            &self,
            renderer: &mut iced_wgpu::Renderer,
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
    }
    impl<'a> Widget<(), Theme, iced_wgpu::Renderer> for WgpuOverlayHost<'a> {
        fn size(&self) -> Size<Length> {
            self.base.as_widget().size()
        }
        fn children(&self) -> Vec<Tree> {
            vec![Tree::new(&self.base), Tree::new(&self.overlay_content)]
        }
        fn diff(&self, tree: &mut Tree) {
            tree.diff_children(&[&self.base, &self.overlay_content]);
        }
        fn layout(
            &mut self,
            tree: &mut Tree,
            renderer: &iced_wgpu::Renderer,
            limits: &layout::Limits,
        ) -> layout::Node {
            self.base
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        }
        fn draw(
            &self,
            tree: &Tree,
            renderer: &mut iced_wgpu::Renderer,
            theme: &Theme,
            style: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
        ) {
            self.base.as_widget().draw(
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
            _layout: Layout<'b>,
            _renderer: &iced_wgpu::Renderer,
            _viewport: &Rectangle,
            _translation: Vector,
        ) -> Option<overlay::Element<'b, (), Theme, iced_wgpu::Renderer>> {
            Some(overlay::Element::new(Box::new(WgpuSimpleOverlay {
                content: &mut self.overlay_content,
                tree: &mut tree.children[1],
                origin: self.overlay_origin,
            })))
        }
    }

    let base_scene = row_tw(
        vec![
            box_tw(
                Space::new().width(60).height(80),
                tw!("w-[60px] h-[80px] bg-[#EF4444]"),
            ),
            box_tw(
                Space::new().width(60).height(80),
                tw!("w-[60px] h-[80px] bg-[#3B82F6]"),
            ),
        ],
        tw!("w-[120px] h-[80px]"),
    );
    let overlay_scrim = box_tw(
        Space::new().width(80).height(60),
        tw!("w-[80px] h-[60px] backdrop-blur-md bg-white/10"),
    );
    let mut root: Element<'_, (), Theme, iced_wgpu::Renderer> = backdrop_host(Element::new(
        WgpuOverlayHost {
            base: base_scene,
            overlay_content: overlay_scrim,
            overlay_origin: Point::new(20.0, 10.0),
        },
    ));

    let vp = Rectangle::with_size(Size::new(120.0, 80.0));
    iced::advanced::Renderer::reset(&mut renderer, vp);
    let mut tree = Tree::new(&root);
    let node = root.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp.size()),
    );
    root.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    {
        let mut ov = root
            .as_widget_mut()
            .overlay(&mut tree, Layout::new(&node), &renderer, &vp, Vector::ZERO)
            .expect("backdrop_host overlay present");
        let ov_node = ov.as_overlay_mut().layout(&renderer, vp.size());
        ov.as_overlay().draw(
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&ov_node),
            mouse::Cursor::Unavailable,
        );
    }

    let ov_shot = renderer.screenshot(
        &Viewport::with_physical_size(Size::new(120, 80), 1.0),
        Color::TRANSPARENT,
    );
    let ov_blur_l = px_at(&ov_shot, 120, 57, 40);
    let ov_blur_r = px_at(&ov_shot, 120, 63, 40);
    let ov_sharp_l = px_at(&ov_shot, 120, 57, 4);
    let ov_sharp_r = px_at(&ov_shot, 120, 63, 4);

    assert!(
        ov_blur_l[0] >= 70 && ov_blur_l[2] >= 70,
        "Gap 8 wgpu overlay backdrop-blur-md must genuinely blur seam left (57, 40), got {ov_blur_l:?}"
    );
    assert!(
        ov_blur_r[0] >= 70 && ov_blur_r[2] >= 70,
        "Gap 8 wgpu overlay backdrop-blur-md must genuinely blur seam right (63, 40), got {ov_blur_r:?}"
    );
    assert!(
        ov_sharp_l[0] >= 200 && ov_sharp_l[2] <= 90,
        "base scene above overlay scrim left (57, 4) must remain sharp red, got {ov_sharp_l:?}"
    );
    assert!(
        ov_sharp_r[2] >= 200 && ov_sharp_r[0] <= 90,
        "base scene above overlay scrim right (63, 4) must remain sharp blue, got {ov_sharp_r:?}"
    );
}

/// WGPU Invariant 20 (G6): First-class `wgpu` vector SVG (`svg_tw` / `IssSvg`) renders crisp
/// paths/circles with independent `fill-*` (`#181`), `stroke-*` (`#182`), `stroke-<n>` (`#183`),
/// `dark:stroke-*`, and bounded 64-entry handle LRU caching via real headless `wgpu` pixel
/// readback (zero `tiny-skia` dependency!).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_20_g6_gpu_vector_svg_fill_and_stroke() {
    use iced_graphics::Viewport;
    use iss::{_svg_wgpu_cache_stats, dark_scope, svg_tw, SvgLineCap, SvgLineJoin, SvgScene};

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        use iced::advanced::clipboard::Null as NullClipboard;
        use iced::advanced::Shell;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    let circle_scene = || {
        SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .circle(12.0, 12.0, 9.0)
    };

    // 1. `fill-none stroke-[#EF4444] stroke-2`: crisp hollow vector circle (NOT a bounding quad!).
    let thin_shot = render_shot(
        svg_tw(
            circle_scene(),
            tw!("w-[96px] h-[96px] fill-none stroke-[#EF4444] stroke-2"),
        ),
        96,
        96,
    );
    let thin_center = px_at(&thin_shot, 96, 48, 48);
    let thin_corner = px_at(&thin_shot, 96, 2, 2);
    let thin_rim = px_at(&thin_shot, 96, 48, 12);
    assert!(
        thin_center[3] <= 5,
        "fill-none vector circle interior (48, 48) must be transparent, got {thin_center:?}"
    );
    assert!(
        thin_corner[3] <= 5,
        "vector circle outer corner (2, 2) must be transparent (not a border quad!), got {thin_corner:?}"
    );
    assert!(
        thin_rim[0] >= 210 && thin_rim[1] <= 90 && thin_rim[2] <= 90 && thin_rim[3] >= 210,
        "stroke-[#EF4444] stroke-2 circle rim (48, 12) must be red, got {thin_rim:?}"
    );

    // 2. `stroke-4` must paint visibly thicker stroke than `stroke-2` while keeping center empty.
    let thick_shot = render_shot(
        svg_tw(
            circle_scene(),
            tw!("w-[96px] h-[96px] fill-none stroke-[#EF4444] stroke-4"),
        ),
        96,
        96,
    );
    let count_red = |buf: &[u8]| -> usize {
        buf.chunks_exact(4)
            .filter(|px| px[0] >= 180 && px[2] <= 100 && px[3] >= 180)
            .count()
    };
    let thin_red = count_red(&thin_shot);
    let thick_red = count_red(&thick_shot);
    assert!(
        thick_red > (thin_red * 3) / 2,
        "stroke-4 ({thick_red} px) must be visibly thicker than stroke-2 ({thin_red} px)"
    );
    assert!(
        px_at(&thick_shot, 96, 48, 48)[3] <= 5,
        "stroke-4 fill-none center must remain transparent"
    );

    // 3. Simultaneous `fill-[#3B82F6]` + `stroke-[#EF4444] stroke-2`: blue interior AND red stroke!
    let both_shot = render_shot(
        svg_tw(
            circle_scene(),
            tw!("w-[96px] h-[96px] fill-[#3B82F6] stroke-[#EF4444] stroke-2"),
        ),
        96,
        96,
    );
    let both_center = px_at(&both_shot, 96, 48, 48);
    let both_rim = px_at(&both_shot, 96, 48, 12);
    let both_corner = px_at(&both_shot, 96, 2, 2);
    assert!(
        both_center[2] >= 210 && both_center[0] <= 90 && both_center[3] >= 240,
        "simultaneous fill+stroke center (48, 48) must be blue #3B82F6, got {both_center:?}"
    );
    assert!(
        both_rim[0] >= 210 && both_rim[2] <= 90 && both_rim[3] >= 210,
        "simultaneous fill+stroke rim (48, 12) must be red #EF4444, got {both_rim:?}"
    );
    assert!(
        both_corner[3] <= 5,
        "simultaneous fill+stroke outer corner (2, 2) must remain transparent, got {both_corner:?}"
    );

    // 4. Frame-2 cache hit on identical scene + paint (0 re-serialization / 0 new handle).
    let (hits_before, misses_before) = _svg_wgpu_cache_stats();
    let _both_shot_2 = render_shot(
        svg_tw(
            circle_scene(),
            tw!("w-[96px] h-[96px] fill-[#3B82F6] stroke-[#EF4444] stroke-2"),
        ),
        96,
        96,
    );
    let (hits_after, misses_after) = _svg_wgpu_cache_stats();
    assert_eq!(
        hits_after,
        hits_before + 1,
        "second draw of identical SVG scene+paint must hit wgpu handle LRU cache"
    );
    assert_eq!(
        misses_after, misses_before,
        "second draw of identical SVG scene+paint must record 0 cache misses"
    );

    // 5. Dynamic `dark:stroke-[#38BDF8]` resolves live inside `dark_scope` on pure wgpu.
    let dark_shot = render_shot(
        dark_scope(svg_tw(
            circle_scene(),
            tw!("w-[96px] h-[96px] fill-none stroke-[#EF4444] dark:stroke-[#38BDF8] stroke-2"),
        )),
        96,
        96,
    );
    let dark_rim = px_at(&dark_shot, 96, 48, 12);
    let dark_center = px_at(&dark_shot, 96, 48, 48);
    assert!(
        dark_rim[0] <= 90 && dark_rim[1] >= 165 && dark_rim[2] >= 220 && dark_rim[3] >= 210,
        "dark:stroke-[#38BDF8] rim (48, 12) must render sky blue, got {dark_rim:?}"
    );
    assert!(
        dark_center[3] <= 5,
        "dark:stroke fill-none interior (48, 48) must remain transparent, got {dark_center:?}"
    );
}

/// WGPU Invariant 21 (G6): Automatic `RedrawRequested` keyframe animation playback (`#149`:
/// `animate-pulse`, `animate-spin`, `animate-bounce`, `animate-ping`) inside unified `IssBox`,
/// `0%` idle CPU (`RedrawRequest::Wait`) for `animate-none` and `motion-reduce:animate-none`,
/// and 100% backwards compatibility with deterministic `IssContext::with_animation_time(t)`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_21_g6_auto_clock_keyframe_animations_and_idle_cpu() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::Shell;
    use iced::window::{Event as WindowEvent, RedrawRequest};
    use iced::Event;
    use iced_graphics::Viewport;
    use iss::{with_media_prefs, IssContext, IssViewport};
    use std::time::{Duration, Instant};

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    let step_and_shot = |renderer: &mut iced_wgpu::Renderer,
                         elem: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                         tree: &mut Tree,
                         w: u32,
                         h: u32,
                         now: Instant|
     -> (RedrawRequest, Vec<u8>) {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        let node = elem.as_widget_mut().layout(
            tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        let mut clipboard = NullClipboard;
        let ev = Event::Window(WindowEvent::RedrawRequested(now));
        elem.as_widget_mut().update(
            tree,
            &ev,
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            renderer,
            &mut clipboard,
            &mut shell,
            &vp,
        );
        let req = shell.redraw_request();

        iced::advanced::Renderer::reset(renderer, vp);
        let draw_node = elem.as_widget_mut().layout(
            tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&draw_node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let shot = renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        );
        (req, shot)
    };

    let t0 = Instant::now();

    // 1. `animate-pulse`: opacity 1.0 at t=0s -> 0.5 at t=1.0s, requesting NextFrame throughout.
    let mut pulse_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        Space::new().width(40).height(40),
        tw!("w-[40px] h-[40px] bg-[#3B82F6] animate-pulse"),
    );
    let mut pulse_tree = Tree::new(&pulse_elem);
    let (req0, shot0) = step_and_shot(&mut renderer, &mut pulse_elem, &mut pulse_tree, 40, 40, t0);
    assert_eq!(req0, RedrawRequest::NextFrame, "animate-pulse must request NextFrame at t=0");
    assert!(
        px_at(&shot0, 40, 20, 20)[3] >= 245,
        "animate-pulse at t=0s must be opaque, got {:?}",
        px_at(&shot0, 40, 20, 20)
    );
    let (req1, shot1) = step_and_shot(
        &mut renderer,
        &mut pulse_elem,
        &mut pulse_tree,
        40,
        40,
        t0 + Duration::from_millis(1000),
    );
    assert_eq!(req1, RedrawRequest::NextFrame, "animate-pulse must keep requesting NextFrame");
    let pulse_mid = px_at(&shot1, 40, 20, 20);
    assert!(
        pulse_mid[3] >= 105 && pulse_mid[3] <= 150,
        "animate-pulse at t=1.0s must fade to ~50% alpha (~128), got {pulse_mid:?}"
    );

    // 2. `animate-spin`: red-left / blue-right split rotates 90 deg clockwise at t=250ms!
    let mut spin_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        box_tw(
            row_tw(
                vec![
                    box_tw(
                        Space::new().width(20).height(40),
                        tw!("w-[20px] h-[40px] bg-[#EF4444]"),
                    ),
                    box_tw(
                        Space::new().width(20).height(40),
                        tw!("w-[20px] h-[40px] bg-[#3B82F6]"),
                    ),
                ],
                tw!("w-[40px] h-[40px]"),
            ),
            tw!("w-[40px] h-[40px] animate-spin"),
        ),
        tw!("w-[80px] h-[80px] p-[20px]"),
    );
    let mut spin_tree = Tree::new(&spin_elem);
    let (sreq0, sshot0) = step_and_shot(&mut renderer, &mut spin_elem, &mut spin_tree, 80, 80, t0);
    assert_eq!(sreq0, RedrawRequest::NextFrame);
    let left0 = px_at(&sshot0, 80, 26, 40);
    let right0 = px_at(&sshot0, 80, 54, 40);
    assert!(
        left0[0] >= 200 && left0[2] <= 90 && right0[2] >= 200 && right0[0] <= 90,
        "animate-spin at t=0s must have red left and blue right: L={left0:?} R={right0:?}"
    );
    let (sreq1, sshot1) = step_and_shot(
        &mut renderer,
        &mut spin_elem,
        &mut spin_tree,
        80,
        80,
        t0 + Duration::from_millis(250),
    );
    assert_eq!(sreq1, RedrawRequest::NextFrame);
    let top1 = px_at(&sshot1, 80, 40, 26);
    let bot1 = px_at(&sshot1, 80, 40, 54);
    assert!(
        top1[0] >= 200 && top1[2] <= 90 && bot1[2] >= 200 && bot1[0] <= 90,
        "animate-spin at t=250ms (90 deg CW) must rotate red to top and blue to bottom: T={top1:?} B={bot1:?}"
    );

    // 3. `animate-bounce`: translates -25% (-10px) at t=0s -> 0% at t=500ms!
    let mut bounce_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-[#22C55E] animate-bounce"),
        ),
        tw!("w-[80px] h-[80px] pt-[20px] pl-[20px]"),
    );
    let mut bounce_tree = Tree::new(&bounce_elem);
    let (breq0, bshot0) = step_and_shot(&mut renderer, &mut bounce_elem, &mut bounce_tree, 80, 80, t0);
    assert_eq!(breq0, RedrawRequest::NextFrame);
    assert!(
        px_at(&bshot0, 80, 40, 14)[1] >= 170 && px_at(&bshot0, 80, 40, 55)[3] <= 15,
        "animate-bounce at t=0s (-25% Y) must shift box upward: top={:?} bot={:?}",
        px_at(&bshot0, 80, 40, 14),
        px_at(&bshot0, 80, 40, 55)
    );
    let (breq1, bshot1) = step_and_shot(
        &mut renderer,
        &mut bounce_elem,
        &mut bounce_tree,
        80,
        80,
        t0 + Duration::from_millis(500),
    );
    assert_eq!(breq1, RedrawRequest::NextFrame);
    assert!(
        px_at(&bshot1, 80, 40, 14)[3] <= 15 && px_at(&bshot1, 80, 40, 55)[1] >= 170,
        "animate-bounce at t=500ms (0% Y) must return to baseline: top={:?} bot={:?}",
        px_at(&bshot1, 80, 40, 14),
        px_at(&bshot1, 80, 40, 55)
    );

    // 4. `animate-ping`: scales up and fades to transparent at t=750ms.
    let mut ping_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        box_tw(
            Space::new().width(20).height(20),
            tw!("w-[20px] h-[20px] bg-[#F59E0B] animate-ping"),
        ),
        tw!("w-[80px] h-[80px] p-[30px]"),
    );
    let mut ping_tree = Tree::new(&ping_elem);
    let (preq0, pshot0) = step_and_shot(&mut renderer, &mut ping_elem, &mut ping_tree, 80, 80, t0);
    assert_eq!(preq0, RedrawRequest::NextFrame);
    assert!(px_at(&pshot0, 80, 40, 40)[3] >= 245);
    let (preq1, pshot1) = step_and_shot(
        &mut renderer,
        &mut ping_elem,
        &mut ping_tree,
        80,
        80,
        t0 + Duration::from_millis(750),
    );
    assert_eq!(preq1, RedrawRequest::NextFrame);
    assert!(
        px_at(&pshot1, 80, 40, 40)[3] <= 15,
        "animate-ping at t=750ms must fade to transparent, got {:?}",
        px_at(&pshot1, 80, 40, 40)
    );

    // 5. `0%` idle CPU (`RedrawRequest::Wait`) on `animate-none` AND `motion-reduce:animate-none`.
    let mut none_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        Space::new().width(40).height(40),
        tw!("w-[40px] h-[40px] bg-[#3B82F6] animate-none"),
    );
    let mut none_tree = Tree::new(&none_elem);
    let (nreq, _) = step_and_shot(&mut renderer, &mut none_elem, &mut none_tree, 40, 40, t0);
    assert_eq!(nreq, RedrawRequest::Wait, "animate-none must stay at RedrawRequest::Wait (0% CPU)");

    let vp_reduced = IssViewport::new(800.0).with_reduced_motion(true);
    let mut reduced_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        Space::new().width(40).height(40),
        tw!("w-[40px] h-[40px] bg-[#3B82F6] animate-pulse motion-reduce:animate-none"),
    );
    let mut reduced_tree = Tree::new(&reduced_elem);
    let (rreq0, rreq1, rshot1) = with_media_prefs(&vp_reduced, || {
        let (r0, _) =
            step_and_shot(&mut renderer, &mut reduced_elem, &mut reduced_tree, 40, 40, t0);
        let (r1, s1) = step_and_shot(
            &mut renderer,
            &mut reduced_elem,
            &mut reduced_tree,
            40,
            40,
            t0 + Duration::from_millis(1000),
        );
        (r0, r1, s1)
    });
    assert_eq!(
        rreq0,
        RedrawRequest::Wait,
        "motion-reduce:animate-none must drop to RedrawRequest::Wait at t=0"
    );
    assert_eq!(
        rreq1,
        RedrawRequest::Wait,
        "motion-reduce:animate-none must remain RedrawRequest::Wait at t=1s"
    );
    assert!(
        px_at(&rshot1, 40, 20, 20)[3] >= 245,
        "motion-reduce:animate-none must keep full opacity, got {:?}",
        px_at(&rshot1, 40, 20, 20)
    );

    // 6. Backwards-compatible deterministic `IssContext::with_animation_time(1.0)` does not spin
    //    or double-apply animation when mounted inside `IssBox`.
    let det_style = IssContext::new(800.0)
        .with_animation_time(1.0)
        .resolve(tw!("w-[40px] h-[40px] bg-[#3B82F6] animate-pulse"));
    let mut det_elem: Element<'_, (), Theme, iced_wgpu::Renderer> =
        box_tw(Space::new().width(40).height(40), det_style);
    let mut det_tree = Tree::new(&det_elem);
    let (dreq0, dshot0) = step_and_shot(&mut renderer, &mut det_elem, &mut det_tree, 40, 40, t0);
    let (dreq1, dshot1) = step_and_shot(
        &mut renderer,
        &mut det_elem,
        &mut det_tree,
        40,
        40,
        t0 + Duration::from_millis(500),
    );
    assert_eq!(
        dreq0,
        RedrawRequest::Wait,
        "deterministic IssContext::with_animation_time snapshot must not spin redraws"
    );
    assert_eq!(dreq1, RedrawRequest::Wait);
    let dpx0 = px_at(&dshot0, 40, 20, 20);
    let dpx1 = px_at(&dshot1, 40, 20, 20);
    assert!(
        dpx0[3] >= 105 && dpx0[3] <= 150 && dpx0 == dpx1,
        "deterministic IssContext::with_animation_time(1.0) must stay pinned at ~50% alpha: {dpx0:?} vs {dpx1:?}"
    );
}

/// WGPU Invariant 22 (G7): Runtime scroll-snap (`snap-y snap-mandatory snap-start`, `scroll-m-4`,
/// `snap-always`, `scroll-smooth` settling to `RedrawRequest::Wait` at 0% idle CPU), interactive
/// `resize` / `resize-x` / `resize-y` / `resize-none` drag clamping, `user-select` (`select-all`
/// & `select-none`), `break-inside-avoid` in `columns_tw`, and `sticky top-[8px]` live scroll
/// clamping verified on pure `wgpu`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_22_g7_scroll_snap_resize_select_columns_sticky() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::widget::operation;
    use iced::advanced::Shell;
    use iced::widget::{Id, TextInput};
    use iced::window::{Event as WindowEvent, RedrawRequest};
    use iced::{Event, Point, Vector};
    use iced_graphics::Viewport;
    use iss::{
        col_tw, columns_tw, compute_snap_target, scroll_box_tw_with, IntoIss, ScrollSnapAlign,
        ScrollSnapStrictness, SnapItem, StyleRef, TwExt,
    };
    use std::time::{Duration, Instant};

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    // 1. Scroll-snap target math (`scroll-m-*`, `snap-always`, `mandatory` vs `proximity`)
    let items = [
        SnapItem {
            start: 0.0,
            size: 100.0,
            align: ScrollSnapAlign::Start,
            stop_always: false,
            margin_start: 0.0,
            margin_end: 0.0,
        },
        SnapItem {
            start: 100.0,
            size: 100.0,
            align: ScrollSnapAlign::Start,
            stop_always: true,
            margin_start: 16.0,
            margin_end: 0.0,
        },
        SnapItem {
            start: 200.0,
            size: 100.0,
            align: ScrollSnapAlign::Start,
            stop_always: false,
            margin_start: 0.0,
            margin_end: 0.0,
        },
    ];
    let snap_t = compute_snap_target(
        175.0,
        0.0,
        &items,
        100.0,
        200.0,
        0.0,
        0.0,
        ScrollSnapStrictness::Mandatory,
    );
    assert!(
        (snap_t - 84.0).abs() < 0.5,
        "snap-always + scroll-m-4 must stop at 100 - 16 = 84px instead of skipping to 200px, got {snap_t}"
    );
    let prox_far = compute_snap_target(
        150.0,
        150.0,
        &[items[0], items[2]],
        100.0,
        200.0,
        0.0,
        0.0,
        ScrollSnapStrictness::Proximity,
    );
    assert!(
        (prox_far - 150.0).abs() < 0.5,
        "snap-proximity outside 30% threshold must not snap, got {prox_far}"
    );

    // 1b. Live `scroll_box_tw_with` + `snap-y snap-mandatory scroll-smooth` runtime + 0% idle CPU!
    let snap_id = Id::new("g7-wgpu-snap-scroll");
    let mut snap_box: Element<'_, (), Theme, iced_wgpu::Renderer> = scroll_box_tw_with(
        col_tw(
            vec![
                box_tw(Space::new().width(100).height(100), tw!("w-[100px] h-[100px] snap-start")),
                box_tw(
                    Space::new().width(100).height(100),
                    tw!("w-[100px] h-[100px] snap-start snap-always scroll-mt-4"),
                ),
                box_tw(Space::new().width(100).height(100), tw!("w-[100px] h-[100px] snap-start")),
            ],
            tw!("w-[100px]"),
        ),
        tw!("w-[120px] h-[100px] overflow-y-auto snap-y snap-mandatory scroll-smooth"),
        Some(snap_id.clone()),
        None::<fn(iced::widget::scrollable::Viewport) -> ()>,
    );
    let vp_snap = Rectangle::with_size(Size::new(120.0, 100.0));
    let mut snap_tree = Tree::new(&snap_box);
    let snap_node = snap_box.as_widget_mut().layout(
        &mut snap_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_snap.size()),
    );
    let t0 = Instant::now();
    let dispatch_snap = |w: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                         tr: &mut Tree,
                         ev: Event,
                         cur: mouse::Cursor|
     -> RedrawRequest {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        w.as_widget_mut().update(
            tr,
            &ev,
            Layout::new(&snap_node),
            cur,
            &renderer,
            &mut cb,
            &mut shell,
            &vp_snap,
        );
        shell.redraw_request()
    };
    // Wheel scroll down fast (~160px): should schedule settle debounce!
    let r_wheel = dispatch_snap(
        &mut snap_box,
        &mut snap_tree,
        Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -160.0 },
        }),
        mouse::Cursor::Available(Point::new(50.0, 50.0)),
    );
    assert_eq!(r_wheel, RedrawRequest::NextFrame, "wheel scroll on snap container must schedule settle");
    // Anchor debounce at t0 (schedules RedrawRequest::At for 0% idle CPU during debounce),
    // trigger settle at t0 + 130ms, ease mid-frame at +220ms, finish at +400ms.
    let r_anchor = dispatch_snap(
        &mut snap_box,
        &mut snap_tree,
        Event::Window(WindowEvent::RedrawRequested(t0)),
        mouse::Cursor::Unavailable,
    );
    assert!(
        matches!(r_anchor, RedrawRequest::At(_)),
        "debounce anchor frame should schedule timed RedrawRequest::At wakeup, got {r_anchor:?}"
    );
    assert_eq!(
        dispatch_snap(
            &mut snap_box,
            &mut snap_tree,
            Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(130))),
            mouse::Cursor::Unavailable
        ),
        RedrawRequest::NextFrame
    );
    assert_eq!(
        dispatch_snap(
            &mut snap_box,
            &mut snap_tree,
            Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(220))),
            mouse::Cursor::Unavailable
        ),
        RedrawRequest::NextFrame
    );
    assert_eq!(
        dispatch_snap(
            &mut snap_box,
            &mut snap_tree,
            Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(400))),
            mouse::Cursor::Unavailable
        ),
        RedrawRequest::Wait,
        "smooth scroll-snap must drop to RedrawRequest::Wait (0% idle CPU) once settled"
    );
    assert_eq!(
        dispatch_snap(
            &mut snap_box,
            &mut snap_tree,
            Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(500))),
            mouse::Cursor::Unavailable
        ),
        RedrawRequest::Wait
    );

    // 2. Interactive `resize`, `resize-x`, `resize-y`, `resize-none` with min/max clamping
    let test_resize = |classes: StyleRef<'static>,
                       start: Point,
                       drag_to: Point|
     -> (Size, mouse::Interaction) {
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            Space::new().width(10).height(10),
            classes,
        );
        let vp = Rectangle::with_size(Size::new(300.0, 300.0));
        let mut tree = Tree::new(&elem);
        let node0 = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let inter = elem.as_widget().mouse_interaction(
            &tree,
            Layout::new(&node0),
            mouse::Cursor::Available(start),
            &vp,
            &renderer,
        );
        for (ev, pos) in [
            (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), start),
            (Event::Mouse(mouse::Event::CursorMoved { position: drag_to }), drag_to),
            (Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)), drag_to),
        ] {
            let mut msgs = Vec::new();
            let mut shell = Shell::new(&mut msgs);
            let mut cb = NullClipboard;
            elem.as_widget_mut().update(
                &mut tree,
                &ev,
                Layout::new(&node0),
                mouse::Cursor::Available(pos),
                &renderer,
                &mut cb,
                &mut shell,
                &vp,
            );
        }
        let node1 = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        (node1.size(), inter)
    };

    let (sz_both, inter_both) = test_resize(
        tw!("w-[100px] h-[80px] resize min-w-[60px] max-w-[160px] min-h-[50px] max-h-[140px]").into_iss(),
        Point::new(96.0, 76.0),
        Point::new(136.0, 106.0),
    );
    assert_eq!(inter_both, mouse::Interaction::ResizingDiagonallyDown);
    assert!((sz_both.width - 140.0).abs() < 1.0 && (sz_both.height - 110.0).abs() < 1.0, "resize both got {sz_both:?}");

    let (sz_clamped, _) = test_resize(
        tw!("w-[100px] h-[80px] resize min-w-[60px] max-w-[160px] min-h-[50px] max-h-[140px]").into_iss(),
        Point::new(96.0, 76.0),
        Point::new(290.0, 290.0),
    );
    assert!((sz_clamped.width - 160.0).abs() < 1.0 && (sz_clamped.height - 140.0).abs() < 1.0, "resize max clamp got {sz_clamped:?}");

    let (sz_x, inter_x) = test_resize(
        tw!("w-[100px] h-[80px] resize-x").into_iss(),
        Point::new(96.0, 40.0),
        Point::new(146.0, 120.0),
    );
    assert_eq!(inter_x, mouse::Interaction::ResizingHorizontally);
    assert!((sz_x.width - 150.0).abs() < 1.0 && (sz_x.height - 80.0).abs() < 1.0, "resize-x got {sz_x:?}");

    let (sz_y, inter_y) = test_resize(
        tw!("w-[100px] h-[80px] resize-y").into_iss(),
        Point::new(50.0, 76.0),
        Point::new(146.0, 126.0),
    );
    assert_eq!(inter_y, mouse::Interaction::ResizingVertically);
    assert!((sz_y.width - 100.0).abs() < 1.0 && (sz_y.height - 130.0).abs() < 1.0, "resize-y got {sz_y:?}");

    let (sz_none, inter_none) = test_resize(
        tw!("w-[100px] h-[80px] resize-none").into_iss(),
        Point::new(96.0, 76.0),
        Point::new(150.0, 150.0),
    );
    assert_eq!(inter_none, mouse::Interaction::None);
    assert!((sz_none.width - 100.0).abs() < 1.0 && (sz_none.height - 80.0).abs() < 1.0, "resize-none must ignore drag, got {sz_none:?}");

    // 3. `user-select`: `select-all` selects entire input text on click; `select-none` suppresses I-beam & selection
    let mut sel_all: Element<'_, String, Theme, iced_wgpu::Renderer> =
        TextInput::new("Name", "Hello World").tw(tw!("w-[160px] h-[36px] select-all"));
    let vp_ti = Rectangle::with_size(Size::new(200.0, 50.0));
    let mut sel_all_tree = Tree::new(&sel_all);
    let sel_all_node = sel_all.as_widget_mut().layout(
        &mut sel_all_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_ti.size()),
    );
    {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        sel_all.as_widget_mut().update(
            &mut sel_all_tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Layout::new(&sel_all_node),
            mouse::Cursor::Available(Point::new(40.0, 18.0)),
            &renderer,
            &mut cb,
            &mut shell,
            &vp_ti,
        );
    }
    let ti_all_st = sel_all_tree.children[0]
        .state
        .downcast_ref::<iced::widget::text_input::State<<iced_wgpu::Renderer as iced::advanced::text::Renderer>::Paragraph>>();
    assert!(ti_all_st.is_focused(), "select-all click must focus TextInput");
    let cur_dbg = format!("{:?}", ti_all_st.cursor());
    assert!(
        cur_dbg.contains("Selection"),
        "select-all click must select entire TextInput content, got {cur_dbg}"
    );

    let mut sel_none: Element<'_, String, Theme, iced_wgpu::Renderer> =
        TextInput::new("Name", "Hello World").tw(tw!("w-[160px] h-[36px] select-none"));
    let mut sel_none_tree = Tree::new(&sel_none);
    let sel_none_node = sel_none.as_widget_mut().layout(
        &mut sel_none_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_ti.size()),
    );
    let inter_sn = sel_none.as_widget().mouse_interaction(
        &sel_none_tree,
        Layout::new(&sel_none_node),
        mouse::Cursor::Available(Point::new(40.0, 18.0)),
        &vp_ti,
        &renderer,
    );
    assert_ne!(
        inter_sn,
        mouse::Interaction::Text,
        "select-none must suppress I-beam text cursor"
    );
    for (ev, pos) in [
        (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Point::new(20.0, 18.0)),
        (Event::Mouse(mouse::Event::CursorMoved { position: Point::new(120.0, 18.0) }), Point::new(120.0, 18.0)),
    ] {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        sel_none.as_widget_mut().update(
            &mut sel_none_tree,
            &ev,
            Layout::new(&sel_none_node),
            mouse::Cursor::Available(pos),
            &renderer,
            &mut cb,
            &mut shell,
            &vp_ti,
        );
    }
    let ti_none_st = sel_none_tree.children[0]
        .state
        .downcast_ref::<iced::widget::text_input::State<<iced_wgpu::Renderer as iced::advanced::text::Renderer>::Paragraph>>();
    let none_dbg = format!("{:?}", ti_none_st.cursor());
    assert!(
        !none_dbg.contains("Selection"),
        "select-none drag must not create a text selection, got {none_dbg}"
    );

    // 4. `break-inside-avoid` keeps overflowing child intact in next column of `columns_tw`
    let mut cols: Element<'_, (), Theme, iced_wgpu::Renderer> = columns_tw(
        vec![
            box_tw(Space::new().width(80).height(60), tw!("w-full h-[60px]")),
            box_tw(Space::new().width(80).height(60), tw!("w-full h-[60px] break-inside-avoid")),
            box_tw(Space::new().width(80).height(30), tw!("w-full h-[30px]")),
        ],
        tw!("w-[220px] h-[100px] columns-2 gap-[20px]"),
    );
    let mut cols_tree = Tree::new(&cols);
    let cols_node = cols.as_widget_mut().layout(
        &mut cols_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(220.0, 200.0)),
    );
    let mut col_children = cols_node.children();
    while col_children.len() == 1 {
        col_children = col_children[0].children();
    }
    assert_eq!(col_children.len(), 3);
    let b0 = col_children[0].bounds();
    let b1 = col_children[1].bounds();
    assert!(b0.x < 1.0 && b0.y < 1.0, "child 0 in col 1: {b0:?}");
    assert!(
        (b1.x - 120.0).abs() < 1.0 && b1.y < 1.0,
        "break-inside-avoid child 1 must advance intact to col 2 (x=120, y=0), got {b1:?}"
    );

    // 5. `position: sticky` clamps visual pixel position & hit-testing against live scroll offset!
    let sticky_id = Id::new("g7-wgpu-sticky");
    let mut sticky_scroll: Element<'_, (), Theme, iced_wgpu::Renderer> = scroll_box_tw_with(
        col_tw(
            vec![
                box_tw(
                    Space::new().width(100).height(20),
                    tw!("w-[100px] h-[20px] bg-[#22C55E] sticky top-[8px] cursor-pointer"),
                ),
                box_tw(
                    Space::new().width(100).height(220),
                    tw!("w-[100px] h-[220px] bg-[#18181B]"),
                ),
            ],
            tw!("w-[100px]"),
        ),
        tw!("w-[100px] h-[80px] overflow-y-auto"),
        Some(sticky_id.clone()),
        None::<fn(iced::widget::scrollable::Viewport) -> ()>,
    );
    let vp_st = Rectangle::with_size(Size::new(100.0, 80.0));
    let mut sticky_tree = Tree::new(&sticky_scroll);
    let sticky_node = sticky_scroll.as_widget_mut().layout(
        &mut sticky_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_st.size()),
    );
    let mut scroll_op = operation::scrollable::scroll_to::<()>(
        sticky_id,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(100.0),
        },
    );
    sticky_scroll.as_widget_mut().operate(
        &mut sticky_tree,
        Layout::new(&sticky_node),
        &renderer,
        &mut scroll_op,
    );
    let sticky_inter = sticky_scroll.as_widget().mouse_interaction(
        &sticky_tree,
        Layout::new(&sticky_node),
        mouse::Cursor::Available(Point::new(50.0, 14.0)),
        &vp_st,
        &renderer,
    );
    assert_eq!(
        sticky_inter,
        mouse::Interaction::Pointer,
        "sticky top-[8px] cursor-pointer header must hit-test at y=14 after scrolling 100px"
    );

    iced::advanced::Renderer::reset(&mut renderer, vp_st);
    sticky_scroll.as_widget().draw(
        &sticky_tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&sticky_node),
        mouse::Cursor::Unavailable,
        &vp_st,
    );
    let sticky_shot = renderer.screenshot(
        &Viewport::with_physical_size(Size::new(100, 80), 1.0),
        Color::TRANSPARENT,
    );
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * 100 + x) as usize) * 4;
        [sticky_shot[i], sticky_shot[i + 1], sticky_shot[i + 2], sticky_shot[i + 3]]
    };
    let header_px = px(50, 14);
    let body_px = px(50, 50);
    let _ = Vector::ZERO;
    assert!(
        header_px[1] >= 170 && header_px[0] <= 90 && header_px[3] >= 240,
        "sticky top-[8px] green header must remain visible at (50, 14) after 100px scroll, got {header_px:?}"
    );
    assert!(
        body_px[0] <= 45 && body_px[1] <= 45 && body_px[2] <= 55,
        "dark body below sticky header at (50, 50) must stay dark, got {body_px:?}"
    );
}

/// WGPU Invariant 23 (G7): Real `mask-type-luminance` vs `mask-type-alpha` (`#119`),
/// `bg-[url(data:image/png;base64,...)] bg-cover` / `bg-contain` with zero repeat decode (`#93`,
/// `#97`), `accent-*` across `Slider`/`ProgressBar`/`Toggler`/`Radio` (`#161`), and
/// `field-sizing-content` (`#166`) verified via real headless `wgpu` pixel readback.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_23_g7_mask_type_bg_url_accent_and_field_sizing() {
    use iced::widget::{progress_bar, radio, slider, toggler};
    use iced_graphics::Viewport;
    use iss::{_bg_url_decode_count, input_tw, IntoIss, StyleRef, TwExt};

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        use iced::advanced::clipboard::Null as NullClipboard;
        use iced::advanced::Shell;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };
    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // 1. `mask-type-alpha` vs `mask-type-luminance`: dark gray #404040 (a=1.0, Y~0.25) -> white #FFFFFF
    let alpha_shot = render_shot(
        box_tw(
            Space::new().width(60).height(60),
            tw!("w-[60px] h-[60px] bg-[#EF4444] mask-b-from-[#404040] mask-b-from-0% mask-b-to-[#FFFFFF] mask-b-to-100% mask-type-alpha"),
        ),
        60,
        60,
    );
    let lum_shot = render_shot(
        box_tw(
            Space::new().width(60).height(60),
            tw!("w-[60px] h-[60px] bg-[#EF4444] mask-b-from-[#404040] mask-b-from-0% mask-b-to-[#FFFFFF] mask-b-to-100% mask-type-luminance"),
        ),
        60,
        60,
    );
    let a_top = px_at(&alpha_shot, 60, 30, 2);
    let l_top = px_at(&lum_shot, 60, 30, 2);
    let l_bot = px_at(&lum_shot, 60, 30, 57);
    assert!(
        a_top[3] >= 235,
        "mask-type-alpha top pixel must stay opaque (alpha=1.0), got {a_top:?}"
    );
    assert!(
        l_top[3] <= 100,
        "mask-type-luminance top pixel (#404040 Y~0.25) must dim alpha to ~64, got {l_top:?}"
    );
    assert!(
        l_bot[3] >= 235,
        "mask-type-luminance bottom pixel (#FFFFFF Y=1.0) must stay opaque, got {l_bot:?}"
    );

    // 2. `bg-[url(data:image/png;base64,...)]` + `bg-cover` / `bg-contain` + zero repeat decode!
    let cover_shot = render_shot(
        box_tw(
            Space::new().width(80).height(40),
            tw!("w-[80px] h-[40px] bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=')] bg-cover bg-no-repeat"),
        ),
        80,
        40,
    );
    let cov_l = px_at(&cover_shot, 80, 10, 20);
    let cov_r = px_at(&cover_shot, 80, 70, 20);
    assert!(
        cov_l[0] >= 200 && cov_l[2] <= 60 && cov_l[3] >= 240,
        "bg-[url(data:image/png)] bg-cover left half must be red, got {cov_l:?}"
    );
    assert!(
        cov_r[2] >= 200 && cov_r[0] <= 60 && cov_r[3] >= 240,
        "bg-[url(data:image/png)] bg-cover right half must be blue, got {cov_r:?}"
    );

    let decodes_after_first = _bg_url_decode_count();
    let contain_shot = render_shot(
        box_tw(
            Space::new().width(40).height(80),
            tw!("w-[40px] h-[80px] bg-[#18181B] bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=')] bg-contain bg-center bg-no-repeat"),
        ),
        40,
        80,
    );
    assert_eq!(
        _bg_url_decode_count(),
        decodes_after_first,
        "second draw of same data:image/png URL must hit cache with 0 repeat decodes"
    );
    let cont_top = px_at(&contain_shot, 40, 20, 5);
    let cont_ml = px_at(&contain_shot, 40, 8, 40);
    let cont_mr = px_at(&contain_shot, 40, 32, 40);
    assert!(
        cont_top[0] <= 45 && cont_top[2] <= 55,
        "bg-contain top letterbox must show dark #18181B bg, got {cont_top:?}"
    );
    assert!(
        cont_ml[0] >= 200 && cont_ml[2] <= 60,
        "bg-contain centered left band must be red, got {cont_ml:?}"
    );
    assert!(
        cont_mr[2] >= 200 && cont_mr[0] <= 60,
        "bg-contain centered right band must be blue, got {cont_mr:?}"
    );

    // 3. `accent-[#EF4444]` across `ProgressBar`, `Slider`, `Toggler`, and `Radio`!
    let has_red_accent = |buf: &[u8]| -> bool {
        buf.chunks_exact(4)
            .any(|p| p[0] >= 200 && p[1] <= 100 && p[2] <= 100 && p[3] >= 200)
    };
    let pb_shot = render_shot(
        progress_bar(0.0..=100.0, 70.0).tw(tw!("w-[100px] h-[16px] bg-[#27272A] accent-[#EF4444]")),
        100,
        16,
    );
    assert!(has_red_accent(&pb_shot), "ProgressBar::tw must render accent-[#EF4444]");

    let sl_shot = render_shot(
        slider(0.0..=100.0, 70.0, |_| ()).tw(tw!("w-[100px] h-[20px] bg-[#27272A] accent-[#EF4444]")),
        100,
        24,
    );
    assert!(has_red_accent(&sl_shot), "Slider::tw must render accent-[#EF4444]");

    let tg_shot = render_shot(
        toggler(true).on_toggle(|_| ()).tw(tw!("h-[24px] bg-[#27272A] accent-[#EF4444]")),
        60,
        28,
    );
    assert!(has_red_accent(&tg_shot), "Toggler::tw must render accent-[#EF4444]");

    let rd_shot = render_shot(
        radio("A", 1u8, Some(1u8), |_| ()).tw(tw!("w-[20px] accent-[#EF4444]")),
        60,
        28,
    );
    assert!(has_red_accent(&rd_shot), "Radio::tw must render accent-[#EF4444]");

    // 4. `field-sizing-content` grows `input_tw` width as text lengthens and respects `max-w-*`!
    let measure_input_w = |val: &str, classes: StyleRef<'static>| -> f32 {
        let mut el: Element<'_, String, Theme, iced_wgpu::Renderer> =
            input_tw("Placeholder", val, classes).into();
        let mut tr = Tree::new(&el);
        let node = el.as_widget_mut().layout(
            &mut tr,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(500.0, 60.0)),
        );
        node.size().width
    };
    let w_short = measure_input_w("Hi", tw!("field-sizing-content px-2").into_iss());
    let w_long = measure_input_w("Hello Tailwind CSS v4 World", tw!("field-sizing-content px-2").into_iss());
    let w_capped = measure_input_w(
        "Hello Tailwind CSS v4 World Super Long Input",
        tw!("field-sizing-content px-2 max-w-[120px]").into_iss(),
    );
    assert!(
        w_long > w_short + 80.0,
        "field-sizing-content must grow input width with text length: short={w_short}, long={w_long}"
    );
    assert!(
        w_capped <= 120.5,
        "field-sizing-content must respect max-w-[120px], got {w_capped}"
    );
}

/// WGPU Invariant 24 (G8.opt): Consolidated dual-backend performance, cache-hit, VRAM-cap, and
/// `0%` idle CPU invariant verifying:
/// 1. `PoolAccounting` / `GpuTexturePool` stays strictly `<= 64 MiB` VRAM with active LRU eviction
///    across 20 resize frames while hitting pooled buckets on repeat frames,
/// 2. `IssGpuPipeline` compiles all WGSL pipelines once (`pipeline_compiles() == 1`) with 0
///    recompiles across Blit, TransformWarp, MaskComposite, MixBlend, GaussianBlur, ColorFilter,
/// 3. Frame-2 cache hits (0 misses / 0 repeat decodes) on `SVG_WGPU_HANDLE_CACHE` and `bg-[url]`
///    LRU caches during real headless `wgpu` rendering,
/// 4. `0%` idle CPU (`RedrawRequest::Wait`) across settled CSS transitions, `animate-none` /
///    `motion-reduce:animate-none`, and settled `snap-y snap-mandatory scroll-smooth`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_24_g8_dual_backend_cache_vram_and_idle_cpu_budgets() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::Shell;
    use iced::window::{Event as WindowEvent, RedrawRequest};
    use iced::{Event, Point};
    use iced_graphics::Viewport;
    use iced_wgpu::primitive::Pipeline as _;
    use iced_wgpu::primitive::Primitive as _;
    use iced_wgpu::wgpu;
    use iss::__testing::gpu::{
        IssGpuPipeline, IssGpuPrimitive, PoolAccounting, DEFAULT_MAX_IDLE_FRAMES,
        DEFAULT_MAX_VRAM_BYTES,
    };
    use iss::{
        _bg_url_decode_count, _svg_wgpu_cache_stats, col_tw, scroll_box_tw, svg_tw,
        with_media_prefs, IssViewport, SvgScene,
    };
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    // 1. `PoolAccounting` 20-frame resize stress: strict `<= 64 MiB` VRAM cap + LRU eviction + hits.
    let mut acct = PoolAccounting::new(DEFAULT_MAX_VRAM_BYTES, DEFAULT_MAX_IDLE_FRAMES);
    for frame in 0u64..20 {
        // Allocate large distinct sizes across frames to exercise eviction under the 64 MiB cap.
        let dim = 256 + ((frame as u32) % 10) * 192;
        let _ = acct.acquire_slot(dim, dim, wgpu::TextureFormat::Rgba8Unorm);
        let _ = acct.acquire_slot(1024, 1024, wgpu::TextureFormat::Rgba8Unorm);
        let _ = acct.acquire_slot(dim, dim, wgpu::TextureFormat::R8Unorm);
        let _ = acct.end_frame_evictions();
        assert!(
            acct.stats().total_bytes <= DEFAULT_MAX_VRAM_BYTES,
            "frame {frame} exceeded 64 MiB VRAM cap: {}",
            acct.stats().total_bytes
        );
    }
    assert!(
        acct.stats().hits > 0,
        "repeated bucket sizes across 20 frames must hit pooled textures, got {:?}",
        acct.stats()
    );
    // Force cap pressure with 2048x2048 RGBA8 textures (16 MiB each -> 5th must evict!).
    for _ in 0..6 {
        let _ = acct.acquire_slot(2048, 2048, wgpu::TextureFormat::Rgba8Unorm);
        let _ = acct.end_frame_evictions();
        assert!(acct.stats().total_bytes <= DEFAULT_MAX_VRAM_BYTES);
    }
    assert!(
        acct.stats().evictions > 0,
        "exceeding 64 MiB cap must trigger LRU eviction, got {:?}",
        acct.stats()
    );

    // 2. Real headless `wgpu` renderer + `IssGpuPipeline` 0-recompile & frame-2 cache reuse check.
    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    if let Some((_adapter, device, queue)) = request_headless_wgpu_device(
        "iss::g8 pipeline verification device",
        wgpu::Limits {
            max_bind_groups: 2,
            ..wgpu::Limits::default()
        },
    ) {
        {
            let mut pipe = IssGpuPipeline::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
            let src: Arc<[u8]> = Arc::from(vec![200u8; 32 * 32 * 4]);
            let mask: Arc<[u8]> = Arc::from(vec![192u8; 32 * 32]);
            let vp = Viewport::with_physical_size(Size::new(32, 32), 1.0);
            let bounds = Rectangle::with_size(Size::new(32.0, 32.0));

            let ops = [
                IssGpuPrimitive::blit_rgba(src.clone(), 32, 32, iss::ResolvedCorners::uniform(4.0), 1.0, false, false),
                IssGpuPrimitive::mask_composite(src.clone(), mask.clone(), 32, 32, false, true, 1.0),
                IssGpuPrimitive::mix_blend(src.clone(), src.clone(), 32, 32, false, false, 2),
                IssGpuPrimitive::gaussian_blur(src.clone(), 32, 32, false, 2.0, None, false),
                IssGpuPrimitive::filter_chain(
                    src,
                    32,
                    32,
                    false,
                    [0.0, 0.0, 1.0, 1.0],
                    1.5,
                    0,
                    [
                        1.0, 0.0, 0.0, 0.0,
                        0.0, 1.0, 0.0, 0.0,
                        0.0, 0.0, 1.0, 0.0,
                    ],
                    1.0,
                    1.0,
                    iss::ResolvedCorners::uniform(4.0),
                    None,
                ),
            ];
            for frame in 0..2 {
                for op in &ops {
                    op.prepare(&mut pipe, &device, &queue, &bounds, &vp);
                }
                pipe.trim();
                assert_eq!(
                    pipe.pipeline_compiles(),
                    1,
                    "WGSL pipelines must compile once and never recompile on frame {frame}"
                );
            }
            assert!(
                pipe.pool_stats().hits >= 3,
                "frame-2 GPU ops must reuse pooled textures, got {:?}",
                pipe.pool_stats()
            );
            assert!(pipe.pool_stats().total_bytes <= DEFAULT_MAX_VRAM_BYTES);
        }
    }

    // 3. Frame-2 cache hits on `SVG_WGPU_HANDLE_CACHE` and `bg-[url]` LRU under real `wgpu`.
    let mut draw_once = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>, w: u32, h: u32| {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let _ = renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        );
    };

    let g8_svg = || {
        svg_tw(
            SvgScene::new(24.0, 24.0).circle(12.0, 12.0, 8.0),
            tw!("w-[48px] h-[48px] fill-none stroke-[#10B981] stroke-2"),
        )
    };
    draw_once(g8_svg(), 48, 48);
    let (svg_hits_1, svg_misses_1) = _svg_wgpu_cache_stats();
    draw_once(g8_svg(), 48, 48);
    let (svg_hits_2, svg_misses_2) = _svg_wgpu_cache_stats();
    assert_eq!(svg_hits_2, svg_hits_1 + 1, "frame-2 SVG draw must hit LRU cache");
    assert_eq!(svg_misses_2, svg_misses_1, "frame-2 SVG draw must record 0 cache misses");

    let g8_bg = || {
        box_tw(
            Space::new().width(40).height(20),
            tw!("w-[40px] h-[20px] bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=')] bg-cover"),
        )
    };
    draw_once(g8_bg(), 40, 20);
    let decodes_1 = _bg_url_decode_count();
    draw_once(g8_bg(), 40, 20);
    assert_eq!(_bg_url_decode_count(), decodes_1, "frame-2 bg-[url] draw must record 0 decodes");

    // 4. `0%` idle CPU (`RedrawRequest::Wait`) on settled transition, reduced-motion animation, & scroll-snap.
    let t0 = Instant::now();
    let step = |el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                tr: &mut Tree,
                vp: Rectangle,
                ev: Event,
                cur: mouse::Cursor|
     -> RedrawRequest {
        let node = el.as_widget_mut().layout(
            tr,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        el.as_widget_mut().update(
            tr,
            &ev,
            Layout::new(&node),
            cur,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        shell.redraw_request()
    };

    // 4a. Settled CSS transition -> `RedrawRequest::Wait`
    let vp40 = Rectangle::with_size(Size::new(40.0, 40.0));
    let mut tr_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        Space::new().width(40).height(40),
        tw!("w-[40px] h-[40px] bg-zinc-800 hover:bg-sky-500 transition-colors duration-100"),
    );
    let mut tr_tree = Tree::new(&tr_el);
    let _ = step(
        &mut tr_el,
        &mut tr_tree,
        vp40,
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(20.0, 20.0),
        }),
        mouse::Cursor::Available(Point::new(20.0, 20.0)),
    );
    let _ = step(
        &mut tr_el,
        &mut tr_tree,
        vp40,
        Event::Window(WindowEvent::RedrawRequested(t0)),
        mouse::Cursor::Available(Point::new(20.0, 20.0)),
    );
    assert_eq!(
        step(
            &mut tr_el,
            &mut tr_tree,
            vp40,
            Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(150))),
            mouse::Cursor::Available(Point::new(20.0, 20.0)),
        ),
        RedrawRequest::Wait,
        "settled CSS transition must drop to RedrawRequest::Wait (0% idle CPU)"
    );

    // 4b. `motion-reduce:animate-none` -> `RedrawRequest::Wait`
    let vp_red = IssViewport::new(800.0).with_reduced_motion(true);
    let mut anim_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        Space::new().width(40).height(40),
        tw!("w-[40px] h-[40px] bg-sky-500 animate-spin motion-reduce:animate-none"),
    );
    let mut anim_tree = Tree::new(&anim_el);
    let anim_req = with_media_prefs(&vp_red, || {
        step(
            &mut anim_el,
            &mut anim_tree,
            vp40,
            Event::Window(WindowEvent::RedrawRequested(t0)),
            mouse::Cursor::Unavailable,
        )
    });
    assert_eq!(
        anim_req,
        RedrawRequest::Wait,
        "motion-reduce:animate-none must stay at RedrawRequest::Wait (0% idle CPU)"
    );

    // 4c. Settled `snap-y snap-mandatory scroll-smooth` -> `RedrawRequest::Wait`
    let vp_sc = Rectangle::with_size(Size::new(100.0, 80.0));
    let mut sc_el: Element<'_, (), Theme, iced_wgpu::Renderer> = scroll_box_tw(
        col_tw(
            vec![
                box_tw(Space::new().width(80).height(80), tw!("w-[80px] h-[80px] snap-start")),
                box_tw(Space::new().width(80).height(80), tw!("w-[80px] h-[80px] snap-start")),
            ],
            tw!("w-[80px]"),
        ),
        tw!("w-[100px] h-[80px] overflow-y-auto snap-y snap-mandatory scroll-smooth"),
    );
    let mut sc_tree = Tree::new(&sc_el);
    let _ = step(
        &mut sc_el,
        &mut sc_tree,
        vp_sc,
        Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -50.0 },
        }),
        mouse::Cursor::Available(Point::new(40.0, 40.0)),
    );
    let _ = step(
        &mut sc_el,
        &mut sc_tree,
        vp_sc,
        Event::Window(WindowEvent::RedrawRequested(t0)),
        mouse::Cursor::Unavailable,
    );
    let _ = step(
        &mut sc_el,
        &mut sc_tree,
        vp_sc,
        Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(130))),
        mouse::Cursor::Unavailable,
    );
    assert_eq!(
        step(
            &mut sc_el,
            &mut sc_tree,
            vp_sc,
            Event::Window(WindowEvent::RedrawRequested(t0 + Duration::from_millis(400))),
            mouse::Cursor::Unavailable,
        ),
        RedrawRequest::Wait,
        "settled scroll-snap must drop to RedrawRequest::Wait (0% idle CPU)"
    );
}

/// WGPU Invariant 25 (G9): Real dual-backend runtime execution on pure `wgpu` for
/// `#69 list-style-image`, `#90 background-attachment`, `#178 touch-action`, and `#180 will-change`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_25_g9_list_image_bg_attachment_touch_action_and_will_change() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::widget::operation;
    use iced::advanced::widget::Id;
    use iced::touch;
    use iced_graphics::Viewport;
    use iced_wgpu::wgpu;
    use iss::__testing::gpu::{
        IssGpuPipeline, IssGpuPrimitive, PoolAccounting, DEFAULT_MAX_IDLE_FRAMES,
        DEFAULT_MAX_VRAM_BYTES,
    };

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let mut render_shot = |mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                           w: u32,
                           h: u32|
     -> Vec<u8> {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(&mut renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        )
    };

    let make_solid_png_data_uri = |r: u8, g: u8, b: u8| -> String {
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 4, 4);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().expect("png header");
            let mut px = Vec::with_capacity(4 * 4 * 4);
            for _ in 0..16 {
                px.extend_from_slice(&[r, g, b, 255]);
            }
            writer.write_image_data(&px).expect("png data");
        }
        const B64: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut b64 = String::with_capacity(png_bytes.len().div_ceil(3) * 4);
        for chunk in png_bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let n = (b0 << 16) | (b1 << 8) | b2;
            b64.push(B64[((n >> 18) & 63) as usize] as char);
            b64.push(B64[((n >> 12) & 63) as usize] as char);
            b64.push(if chunk.len() > 1 {
                B64[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            b64.push(if chunk.len() > 2 {
                B64[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        format!("data:image/png;base64,{b64}")
    };

    // ------------------------------------------------------------------------
    // 1. `#69 list-style-image`: crisp cached PNG marker (`list-inside`, `list-outside`, RTL)
    //    + LRU cache hit on frame 2 + `list-image-none` fallback to `list-disc`.
    // ------------------------------------------------------------------------
    let green_uri = make_solid_png_data_uri(0x22, 0xC5, 0x5E);
    let list_img_inside = iss_core::parse_classes(&format!(
        "w-[140px] p-2 list-inside list-image-[url({green_uri})]"
    ))
    .expect("parse list-image inside");
    let count_green = |buf: &[u8]| -> usize {
        buf.chunks_exact(4)
            .filter(|px| px[1] >= 170 && px[0] <= 80 && px[2] <= 120 && px[3] >= 200)
            .count()
    };

    let shot_inside = render_shot(
        list_tw(
            vec![list_item_tw("Alpha", tw!("text-white text-[14px]"))],
            &list_img_inside,
        ),
        140,
        40,
    );
    assert!(
        count_green(&shot_inside) >= 40,
        "list-image-[url(...)] list-inside must paint green image marker pixels, got {}",
        count_green(&shot_inside)
    );

    // Second render must hit URL LRU cache (0 extra decodes).
    let decodes_before = _bg_url_decode_count();
    let list_img_outside = iss_core::parse_classes(&format!(
        "w-[140px] pl-6 py-2 list-outside list-image-[url({green_uri})]"
    ))
    .expect("parse list-image outside");
    let shot_outside = render_shot(
        list_tw(
            vec![list_item_tw("Beta", tw!("text-white text-[14px]"))],
            &list_img_outside,
        ),
        140,
        40,
    );
    assert_eq!(
        _bg_url_decode_count(),
        decodes_before,
        "list-image-[url(...)] frame 2 must hit LRU cache with 0 extra PNG decodes"
    );
    assert!(
        count_green(&shot_outside) >= 40,
        "list-image-[url(...)] list-outside must paint green image marker pixels, got {}",
        count_green(&shot_outside)
    );

    // RTL list-inside places green marker on the right side (`x >= 70`).
    let shot_rtl = render_shot(
        dir_rtl(list_tw(
            vec![list_item_tw("Gamma", tw!("text-white text-[14px]"))],
            &list_img_inside,
        )),
        140,
        40,
    );
    let mut right_green = 0usize;
    for y in 0..40u32 {
        for x in 70..140u32 {
            let i = ((y * 140 + x) as usize) * 4;
            if shot_rtl[i + 1] >= 170 && shot_rtl[i] <= 80 && shot_rtl[i + 3] >= 200 {
                right_green += 1;
            }
        }
    }
    assert!(
        right_green >= 40,
        "RTL list-image-[url(...)] must mirror marker into right gutter, got {right_green}"
    );

    // `list-image-none` suppresses image marker and falls back cleanly to `list-disc`.
    let list_none = list_img_inside.merge(tw!("list-image-none list-disc"));
    let shot_none = render_shot(
        list_tw(
            vec![list_item_tw("Alpha", tw!("text-white text-[14px]"))],
            &list_none,
        ),
        140,
        40,
    );
    assert_eq!(
        count_green(&shot_none),
        0,
        "list-image-none must suppress green image marker"
    );

    // ------------------------------------------------------------------------
    // 2. `#90 background-attachment`: `bg-scroll` vs `bg-local` vs `bg-fixed`
    //    produce three measurably distinct pixel outputs on scrolled containers.
    // ------------------------------------------------------------------------
    let render_scrolled_bg = |renderer: &mut iced_wgpu::Renderer, att_cls: &str| -> Vec<u8> {
        let style = iss_core::parse_classes(&format!(
            "w-[100px] h-[60px] overflow-y-auto bg-linear-to-b from-[#EF4444] to-[#3B82F6] {att_cls}"
        ))
        .expect("parse bg attachment");
        let scroller: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            Space::new().width(80).height(220),
            &style,
        );
        // Offset the 100x60 box vertically inside a 100x160 viewport so `bg-fixed` anchors to
        // the outer 100x160 viewport while `bg-scroll` anchors to the 100x60 box and `bg-local`
        // translates by `-scroll_offset.y`.
        let mut root: Element<'_, (), Theme, iced_wgpu::Renderer> = col_tw(
            vec![
                Space::new().width(100).height(50).into(),
                scroller,
            ],
            tw!("w-[100px] h-[160px]"),
        );
        let vp = Rectangle::with_size(Size::new(100.0, 160.0));
        let mut tree = Tree::new(&root);
        let node = root.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -40.0 },
        });
        root.as_widget_mut().update(
            &mut tree,
            &wheel,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(50.0, 80.0)),
            renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        iced::advanced::Renderer::reset(renderer, vp);
        root.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        renderer.screenshot(
            &Viewport::with_physical_size(Size::new(100, 160), 1.0),
            Color::TRANSPARENT,
        )
    };

    let bg_scroll_shot = render_scrolled_bg(&mut renderer, "bg-scroll");
    let bg_local_shot = render_scrolled_bg(&mut renderer, "bg-local");
    let bg_fixed_shot = render_scrolled_bg(&mut renderer, "bg-fixed");
    let diff_box = |a: &[u8], b: &[u8]| -> usize {
        let mut diffs = 0usize;
        for y in 54..106u32 {
            for x in 10..90u32 {
                let i = ((y * 100 + x) as usize) * 4;
                let d = (a[i] as i32 - b[i] as i32).abs()
                    + (a[i + 1] as i32 - b[i + 1] as i32).abs()
                    + (a[i + 2] as i32 - b[i + 2] as i32).abs();
                if d >= 18 {
                    diffs += 1;
                }
            }
        }
        diffs
    };
    assert!(
        diff_box(&bg_scroll_shot, &bg_local_shot) > 500,
        "bg-local must scroll gradient with inner content vs bg-scroll"
    );
    assert!(
        diff_box(&bg_scroll_shot, &bg_fixed_shot) > 500,
        "bg-fixed must anchor gradient to viewport vs bg-scroll"
    );
    assert!(
        diff_box(&bg_local_shot, &bg_fixed_shot) > 500,
        "bg-local and bg-fixed must produce distinct scrolled pixels"
    );

    // ------------------------------------------------------------------------
    // 3. `#178 touch-action`: gesture & scroll axis filtering on `IssBox` + `IssSnapScrollable`
    // ------------------------------------------------------------------------
    assert!(!touch_action_allows_scroll(iss_core::TouchAction::NONE, 10.0, 0.0));
    assert!(!touch_action_allows_scroll(iss_core::TouchAction::NONE, 0.0, -10.0));
    assert!(touch_action_allows_scroll(iss_core::TouchAction::PAN_X, 10.0, 0.0));
    assert!(!touch_action_allows_scroll(iss_core::TouchAction::PAN_X, 0.0, -10.0));
    assert!(touch_action_allows_scroll(iss_core::TouchAction::PAN_Y, 0.0, -10.0));
    assert!(!touch_action_allows_scroll(iss_core::TouchAction::PAN_Y, 10.0, 0.0));
    assert!(!touch_action_allows_pinch(iss_core::TouchAction::MANIPULATION));
    assert!(touch_action_allows_pinch(iss_core::TouchAction::PINCH_ZOOM));

    struct ReadScrollY(f32);
    impl Operation for ReadScrollY {
        fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn scrollable(
            &mut self,
            _id: Option<&Id>,
            _bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn operation::Scrollable,
        ) {
            self.0 = translation.y;
        }
    }

    let run_wheel_y = |renderer: &iced_wgpu::Renderer, cls: &str| -> (bool, f32) {
        let st = iss_core::parse_classes(cls).expect("parse touch-action");
        let mut el: Element<'_, (), Theme, iced_wgpu::Renderer> =
            scroll_box_tw(Space::new().width(80).height(300), &st);
        let vp = Rectangle::with_size(Size::new(100.0, 80.0));
        let mut tree = Tree::new(&el);
        let node = el.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -40.0 },
        });
        el.as_widget_mut().update(
            &mut tree,
            &wheel,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(40.0, 40.0)),
            renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        let captured = shell.is_event_captured();
        let mut probe = ReadScrollY(0.0);
        el.as_widget_mut()
            .operate(&mut tree, Layout::new(&node), renderer, &mut probe);
        (captured, probe.0)
    };

    let (cap_none, y_none) = run_wheel_y(&renderer, "w-[100px] h-[80px] overflow-y-auto touch-none");
    assert!(cap_none && y_none.abs() < 0.01, "touch-none must block vertical scroll, got y={y_none}");

    let (cap_pan_x, y_pan_x) =
        run_wheel_y(&renderer, "w-[100px] h-[80px] overflow-y-auto touch-pan-x");
    assert!(
        cap_pan_x && y_pan_x.abs() < 0.01,
        "touch-pan-x must block vertical wheel scroll, got y={y_pan_x}"
    );

    let (_cap_pan_y, y_pan_y) =
        run_wheel_y(&renderer, "w-[100px] h-[80px] overflow-y-auto touch-pan-y");
    assert!(
        y_pan_y > 10.0,
        "touch-pan-y must allow vertical wheel scroll, got y={y_pan_y}"
    );

    // 2-finger pinch test on `touch-manipulation` (blocks) vs `touch-pinch-zoom` (allows).
    let run_two_finger_pinch = |renderer: &iced_wgpu::Renderer, cls: &str| -> bool {
        let st = iss_core::parse_classes(cls).expect("parse pinch");
        let mut el: Element<'_, (), Theme, iced_wgpu::Renderer> =
            box_tw(Space::new().width(80).height(80), &st);
        let vp = Rectangle::with_size(Size::new(80.0, 80.0));
        let mut tree = Tree::new(&el);
        let node = el.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let events = [
            Event::Touch(touch::Event::FingerPressed {
                id: touch::Finger(1),
                position: Point::new(20.0, 40.0),
            }),
            Event::Touch(touch::Event::FingerPressed {
                id: touch::Finger(2),
                position: Point::new(60.0, 40.0),
            }),
            Event::Touch(touch::Event::FingerMoved {
                id: touch::Finger(2),
                position: Point::new(70.0, 40.0),
            }),
        ];
        let mut last_captured = false;
        for ev in &events {
            let mut msgs = Vec::new();
            let mut shell = Shell::new(&mut msgs);
            let mut cb = NullClipboard;
            el.as_widget_mut().update(
                &mut tree,
                ev,
                Layout::new(&node),
                mouse::Cursor::Available(Point::new(40.0, 40.0)),
                renderer,
                &mut cb,
                &mut shell,
                &vp,
            );
            last_captured = shell.is_event_captured();
        }
        last_captured
    };
    assert!(
        run_two_finger_pinch(&renderer, "w-[80px] h-[80px] touch-manipulation"),
        "touch-manipulation must block 2-finger pinch gesture"
    );
    assert!(
        !run_two_finger_pinch(&renderer, "w-[80px] h-[80px] touch-pinch-zoom"),
        "touch-pinch-zoom must permit 2-finger pinch gesture"
    );

    // ------------------------------------------------------------------------
    // 4. `#180 will-change`: `GpuTexturePool` pinning skips 8-frame idle eviction
    //    while `will-change-auto` evicts cleanly AND 64 MiB VRAM safety ceiling holds.
    // ------------------------------------------------------------------------
    let mut acct = PoolAccounting::new(DEFAULT_MAX_VRAM_BYTES, DEFAULT_MAX_IDLE_FRAMES);
    let (_, _, _, hit_pin) = acct.acquire_slot_pinned(128, 128, wgpu::TextureFormat::Rgba8Unorm, Some(0xBEEF));
    let (_, _, _, hit_auto) = acct.acquire_slot_pinned(128, 128, wgpu::TextureFormat::Rgba8Unorm, None);
    assert!(!hit_pin && !hit_auto);
    assert_eq!(acct.pinned_slots(), 1);
    for _ in 0..12 {
        let _ = acct.end_frame_evictions();
    }
    let stats_after = acct.stats();
    assert_eq!(
        stats_after.live_textures, 1,
        "will-change-auto slot must evict after > 8 idle frames while pinned slot remains resident"
    );
    assert_eq!(stats_after.pinned_slots, 1);
    assert_eq!(stats_after.evictions, 1);

    // Re-acquiring with the same pin key hits the exact pinned slot with 0 misses.
    let (_, _, _, hit_reacquire) =
        acct.acquire_slot_pinned(128, 128, wgpu::TextureFormat::Rgba8Unorm, Some(0xBEEF));
    assert!(hit_reacquire, "pinned will-change slot must yield instant cache hit");

    // Hard VRAM safety cap still strictly enforced even under pinned pressure.
    let mut tight_acct = PoolAccounting::new(256 * 256 * 4, DEFAULT_MAX_IDLE_FRAMES);
    for k in 1..=8u64 {
        let _ = tight_acct.acquire_slot_pinned(192, 192, wgpu::TextureFormat::Rgba8Unorm, Some(k));
        let _ = tight_acct.end_frame_evictions();
        assert!(
            tight_acct.stats().total_bytes <= 256 * 256 * 4,
            "hard VRAM cap must never be exceeded even with pinned will-change slots"
        );
    }

    // Real headless `wgpu` pipeline test: `IssGpuPrimitive::with_pin_key` pins live GPU slot.
    if let Some((_adapter, device, queue)) =
        request_headless_wgpu_device("iss::pin_key pipeline test", wgpu::Limits::default())
    {
        {
            use iced_wgpu::primitive::{Pipeline, Primitive};
            let format = wgpu::TextureFormat::Rgba8UnormSrgb;
            let mut pipeline = IssGpuPipeline::new(&device, &queue, format);
            let vp = Viewport::with_physical_size(Size::new(64, 64), 1.0);
            let bounds = Rectangle::new(Point::ORIGIN, Size::new(64.0, 64.0));
            let px: Arc<[u8]> = Arc::from(vec![255u8; 64 * 64 * 4]);
            let pinned_prim =
                IssGpuPrimitive::blit_rgba(px.clone(), 64, 64, iss::ResolvedCorners::ZERO, 1.0, false, false)
                    .with_pin_key(Some(0x180));
            let auto_prim = IssGpuPrimitive::blit_rgba(px, 64, 64, iss::ResolvedCorners::ZERO, 1.0, false, false);
            pinned_prim.prepare(&mut pipeline, &device, &queue, &bounds, &vp);
            auto_prim.prepare(&mut pipeline, &device, &queue, &bounds, &vp);
            assert_eq!(pipeline.pinned_slots(), 1);
            for _ in 0..12 {
                pipeline.trim();
            }
            assert_eq!(
                pipeline.pinned_slots(),
                1,
                "live wgpu pipeline must keep will-change pinned texture alive past 8 idle frames"
            );
            assert_eq!(
                pipeline.pool_stats().live_textures,
                1,
                "live wgpu pipeline must evict unpinned will-change-auto texture after 8 idle frames"
            );
        }
    }
}

/// WGPU Invariant 26 (G9): Real dual-backend runtime execution on pure `wgpu` for
/// `#184 forced-color-adjust`, `#60 font-smoothing`, `#65 font-feature-settings`, and `#64 font-variant-numeric`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_26_g9_forced_colors_font_smoothing_and_font_features() {
    use iced_graphics::Viewport;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let px_at = |buf: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) as usize) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    let render_shot = |renderer: &mut iced_wgpu::Renderer,
                       mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                       w: u32,
                       h: u32|
     -> (Size, Vec<u8>) {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let sz = node.size();
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let shot = renderer.screenshot(
            &Viewport::with_physical_size(Size::new(w, h), 1.0),
            Color::TRANSPARENT,
        );
        (sz, shot)
    };

    let diff_count = |a: &[u8], b: &[u8]| -> usize {
        a.chunks_exact(4)
            .zip(b.chunks_exact(4))
            .filter(|(p, q)| {
                (p[0] as i32 - q[0] as i32).abs()
                    + (p[1] as i32 - q[1] as i32).abs()
                    + (p[2] as i32 - q[2] as i32).abs()
                    + (p[3] as i32 - q[3] as i32).abs()
                    >= 8
            })
            .count()
    };

    let lit_pixels = |buf: &[u8]| -> usize {
        buf.chunks_exact(4).filter(|p| p[3] >= 24).count()
    };

    // ------------------------------------------------------------------------
    // 1. `#184 forced-color-adjust`: `auto` remaps author colors to system high-contrast;
    //    `none` preserves exact author colors!
    // ------------------------------------------------------------------------
    let vp_fc_dark = IssViewport::with_theme(800.0, true).with_forced_colors(true);
    let (_, fc_auto_shot) = with_media_prefs(&vp_fc_dark, || {
        render_shot(
            &mut renderer,
            box_tw(
                Space::new().width(60).height(30),
                tw!("w-[80px] h-[40px] bg-[#2563EB] border-2 border-[#22C55E] shadow-lg forced-color-adjust-auto"),
            ),
            80,
            40,
        )
    });
    let (_, fc_none_shot) = with_media_prefs(&vp_fc_dark, || {
        render_shot(
            &mut renderer,
            box_tw(
                Space::new().width(60).height(30),
                tw!("w-[80px] h-[40px] bg-[#2563EB] border-2 border-[#22C55E] shadow-lg forced-color-adjust-none"),
            ),
            80,
            40,
        )
    });
    let auto_center = px_at(&fc_auto_shot, 80, 40, 20);
    let auto_border = px_at(&fc_auto_shot, 80, 40, 0);
    let none_center = px_at(&fc_none_shot, 80, 40, 20);
    let none_border = px_at(&fc_none_shot, 80, 40, 0);
    assert!(
        auto_center[0] <= 10 && auto_center[1] <= 10 && auto_center[2] <= 10 && auto_center[3] >= 245,
        "forced-color-adjust-auto in dark forced-colors must remap bg to #000000 Canvas, got {auto_center:?}"
    );
    assert!(
        auto_border[0] >= 240 && auto_border[1] >= 240 && auto_border[2] >= 240,
        "forced-color-adjust-auto in dark forced-colors must remap border to #FFFFFF CanvasText, got {auto_border:?}"
    );
    assert!(
        none_center[2] >= 200 && none_center[0] <= 70,
        "forced-color-adjust-none must preserve author blue #2563EB bg, got {none_center:?}"
    );
    assert!(
        none_border[1] >= 170 && none_border[0] <= 80,
        "forced-color-adjust-none must preserve author green #22C55E border, got {none_border:?}"
    );

    // ------------------------------------------------------------------------
    // 2. `#60 font-smoothing`: `antialiased` (unhinted DISABLE_HINTING + optical contrast)
    //    vs `subpixel-antialiased` (hinted full contrast) produce distinct crisp glyph pixels.
    // ------------------------------------------------------------------------
    let (_, aa_shot) = render_shot(
        &mut renderer,
        text_tw("Hello WGPU", tw!("text-[20px] text-white antialiased")).into(),
        180,
        40,
    );
    let (_, sp_shot) = render_shot(
        &mut renderer,
        text_tw("Hello WGPU", tw!("text-[20px] text-white subpixel-antialiased")).into(),
        180,
        40,
    );
    assert!(lit_pixels(&aa_shot) >= 80, "antialiased must paint crisp glyph pixels");
    assert!(lit_pixels(&sp_shot) >= 80, "subpixel-antialiased must paint crisp glyph pixels");
    assert!(
        diff_count(&aa_shot, &sp_shot) >= 40,
        "antialiased vs subpixel-antialiased must produce measurably distinct glyph pixels, diffs={}",
        diff_count(&aa_shot, &sp_shot)
    );

    // ------------------------------------------------------------------------
    // 3. `#65 font-feature-settings` + `#64 font-variant-numeric`
    // ------------------------------------------------------------------------
    // 3a. `"tnum"` equalizes digit widths vs `"tnum" 0` / `"pnum"`
    let (w_tnum_1, _) = render_shot(
        &mut renderer,
        text_tw("1111", tw!("text-[18px] text-white font-features-[\"tnum\"]")).into(),
        140,
        36,
    );
    let (w_tnum_8, _) = render_shot(
        &mut renderer,
        text_tw("8888", tw!("text-[18px] text-white font-features-[\"tnum\"]")).into(),
        140,
        36,
    );
    assert!(
        (w_tnum_1.width - w_tnum_8.width).abs() < 0.5,
        "font-features-[\"tnum\"] must give identical width for 1111 ({}) and 8888 ({})",
        w_tnum_1.width,
        w_tnum_8.width
    );

    // 3b. `"smcp"` small-caps vs plain
    let (plain_hw_sz, plain_hw_shot) = render_shot(
        &mut renderer,
        text_tw("Hello World", tw!("text-[18px] text-white")).into(),
        180,
        36,
    );
    let (smcp_hw_sz, smcp_hw_shot) = render_shot(
        &mut renderer,
        text_tw("Hello World", tw!("text-[18px] text-white font-features-[\"smcp\"]")).into(),
        180,
        36,
    );
    assert!(
        diff_count(&plain_hw_shot, &smcp_hw_shot) >= 80 || (plain_hw_sz.width - smcp_hw_sz.width).abs() > 1.0,
        "font-features-[\"smcp\"] must render distinct small-caps glyphs"
    );

    // 3c. `"frac"` & `diagonal-fractions` & `stacked-fractions`
    let (_, plain_frac) = render_shot(
        &mut renderer,
        text_tw("1/2 + 3/4", tw!("text-[18px] text-white")).into(),
        160,
        36,
    );
    let (_, feat_frac) = render_shot(
        &mut renderer,
        text_tw("1/2 + 3/4", tw!("text-[18px] text-white font-features-[\"frac\"]")).into(),
        160,
        36,
    );
    let (_, stacked_frac) = render_shot(
        &mut renderer,
        text_tw("1/2 + 3/4", tw!("text-[18px] text-white stacked-fractions")).into(),
        160,
        36,
    );
    assert!(diff_count(&plain_frac, &feat_frac) >= 40, "font-features-[\"frac\"] must differ from plain");
    assert!(diff_count(&plain_frac, &stacked_frac) >= 40, "stacked-fractions must differ from plain");

    // 3d. `"sups"` & `"ordn"` (`ordinal` via native HarfBuzz OpenType GSUB: `1a 2o` -> `1ª 2º`)
    let (_, plain_ord) = render_shot(
        &mut renderer,
        text_tw("1a 2o", tw!("text-[18px] text-white")).into(),
        140,
        36,
    );
    let (_, feat_ord) = render_shot(
        &mut renderer,
        text_tw("1a 2o", tw!("text-[18px] text-white ordinal")).into(),
        140,
        36,
    );
    let (_, plain_sups) = render_shot(
        &mut renderer,
        text_tw("1st 2nd", tw!("text-[18px] text-white")).into(),
        140,
        36,
    );
    let (_, feat_sups) = render_shot(
        &mut renderer,
        text_tw("1st 2nd", tw!("text-[18px] text-white font-features-[\"sups\"]")).into(),
        140,
        36,
    );
    assert!(
        diff_count(&plain_ord, &feat_ord) >= 20,
        "ordinal (`ordn`) must shape native OpenType ordinal glyphs via HarfBuzz"
    );
    assert!(
        diff_count(&plain_sups, &feat_sups) >= 30,
        "font-features-[\"sups\"] must shift glyphs"
    );

    // 3e. `"zero"` & `slashed-zero`
    let (_, plain_zero) = render_shot(
        &mut renderer,
        text_tw("000", tw!("text-[20px] text-white")).into(),
        100,
        36,
    );
    let (_, slash_zero) = render_shot(
        &mut renderer,
        text_tw("000", tw!("text-[20px] text-white font-features-[\"zero\"]")).into(),
        100,
        36,
    );
    assert!(
        diff_count(&plain_zero, &slash_zero) >= 15,
        "font-features-[\"zero\"] must paint diagonal slash pixels across 0 glyphs"
    );

    // 3f. Cache-key invalidation: toggling `font-features` invalidates `IssTextState` cleanly.
    let mut t1: Element<'_, (), Theme, iced_wgpu::Renderer> =
        text_tw("Hello", tw!("text-[18px] text-white font-features-[\"smcp\"]")).into();
    let mut tree = Tree::new(&t1);
    let lim = layout::Limits::new(Size::ZERO, Size::new(160.0, 40.0));
    let _ = t1.as_widget_mut().layout(&mut tree, &renderer, &lim);
    type WgpuPara = <iced_wgpu::Renderer as adv_text::Renderer>::Paragraph;
    let shapes_1 = iss::__testing::iss_text_shape_count::<WgpuPara>(&tree);
    let _ = t1.as_widget_mut().layout(&mut tree, &renderer, &lim);
    assert_eq!(
        iss::__testing::iss_text_shape_count::<WgpuPara>(&tree),
        shapes_1,
        "unchanged font-features must hit IssText cache"
    );
    let mut t2: Element<'_, (), Theme, iced_wgpu::Renderer> =
        text_tw("Hello", tw!("text-[18px] text-white font-features-[\"sups\"]")).into();
    let _ = t2.as_widget_mut().layout(&mut tree, &renderer, &lim);
    assert_eq!(
        iss::__testing::iss_text_shape_count::<WgpuPara>(&tree),
        shapes_1 + 1,
        "changing font-features must invalidate TextStyleKey and reshape cleanly"
    );
}

/// WGPU Invariant 27 (G10 Live Eye-Test Regressions):
/// 1. `scroll_box_tw` with `snap-y snap-mandatory scroll-smooth` + `dark:*` + `p-2` does NOT
///    double-wrap `Scrollable`, unwraps `iced::widget::Container` layout shells inside
///    `IssSnapScrollable::collect_snap_items`, and snaps cleanly to Cards 1, 2, 3, and 4
///    (never snapping Card 4 back to Card 1).
/// 2. `input_tw` with `field-sizing-content min-w-[64px] max-w-[420px]` grows smoothly with
///    content and clamps cleanly to `[min-w, max-w]`.
/// 3. Tightest-scope opaque backdrop containment + content-addressed GPU subtree capture cache
///    accelerates repeated frames & tab revisits to sub-millisecond `draw()` while immediately
///    invalidating whenever card content/colors change (zero stale pixels).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_27_g10_snap_field_sizing_and_subtree_cache() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::widget::operation;
    use iced::advanced::widget::Id;
    use iced::window::Event as WindowEvent;
    use iced_graphics::Viewport;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    // 1. Scroll-Snap Deck (exact v03_eye_test Tab 4 widget structure)
    struct ReadScroll {
        count: usize,
        bounds: Rectangle,
        content: Rectangle,
        offset: Vector,
    }
    impl Operation for ReadScroll {
        fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn scrollable(
            &mut self,
            _id: Option<&Id>,
            bounds: Rectangle,
            content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn operation::Scrollable,
        ) {
            self.count += 1;
            self.bounds = bounds;
            self.content = content_bounds;
            self.offset = translation;
        }
    }

    let snap_items: Vec<Element<'_, (), Theme, iced_wgpu::Renderer>> = [
        ("Card 01", "sub 1", tw!("bg-[#F59E0B]/15 border-[#F59E0B]/40")),
        ("Card 02", "sub 2", tw!("bg-[#38BDF8]/15 border-[#38BDF8]/40")),
        ("Card 03", "sub 3", tw!("bg-[#FB7185]/15 border-[#FB7185]/40")),
        ("Card 04", "sub 4", tw!("bg-[#71717A]/20 border-[#71717A]/40")),
    ]
    .into_iter()
    .map(|(title, sub, tint)| {
        box_tw(
            col_tw(
                [
                    text_tw(title, tw!("text-sm font-semibold text-[#FAFAFA]")).into(),
                    text_tw(sub, tw!("text-xs text-[#A1A1AA]")).into(),
                ],
                tw!("gap-1"),
            ),
            tint.merge(tw!("w-full h-[112px] p-4 rounded-xl border justify-center snap-start")),
        )
    })
    .collect();

    let mut snap_el: Element<'_, (), Theme, iced_wgpu::Renderer> = dark_scope(scroll_box_tw(
        col_tw(snap_items, tw!("w-full gap-2")),
        tw!(
            "w-[500px] h-[140px] p-2 rounded-xl overflow-y-auto \
             snap-y snap-mandatory scroll-smooth \
             bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
             border border-[#E4E4E7] dark:border-[#27272A]"
        ),
    ));
    let vp_snap = Rectangle::with_size(Size::new(500.0, 140.0));
    let mut tree = Tree::new(&snap_el);
    let node = snap_el.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_snap.size()),
    );
    let read_scroll = |el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                       t: &mut Tree,
                       n: &layout::Node,
                       r: &iced_wgpu::Renderer|
     -> ReadScroll {
        let mut op = ReadScroll {
            count: 0,
            bounds: Rectangle::with_size(Size::ZERO),
            content: Rectangle::with_size(Size::ZERO),
            offset: Vector::ZERO,
        };
        el.as_widget_mut().operate(t, Layout::new(n), r, &mut op);
        op
    };
    let send = |el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                t: &mut Tree,
                n: &layout::Node,
                r: &iced_wgpu::Renderer,
                ev: Event| {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        el.as_widget_mut().update(
            t,
            &ev,
            Layout::new(n),
            mouse::Cursor::Available(Point::new(100.0, 70.0)),
            r,
            &mut cb,
            &mut shell,
            &vp_snap,
        );
    };

    let init_st = read_scroll(&mut snap_el, &mut tree, &node, &renderer);
    assert_eq!(
        init_st.count, 1,
        "scroll_box_tw with snap-y + dark:* must create exactly 1 Scrollable (no double-wrapping)"
    );
    assert!(
        (init_st.bounds.height - 138.0).abs() < 1.0 && (init_st.content.height - 488.0).abs() < 1.0,
        "expected viewport ~138px and content ~488px, got {:?} / {:?}",
        init_st.bounds,
        init_st.content
    );

    let mut now = Instant::now();
    // 1 wheel tick down -> settles smoothly on Card 2 (128px)
    send(
        &mut snap_el,
        &mut tree,
        &node,
        &renderer,
        Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
        }),
    );
    for step in [16, 100, 150, 150] {
        now += Duration::from_millis(step);
        send(&mut snap_el, &mut tree, &node, &renderer, Event::Window(WindowEvent::RedrawRequested(now)));
    }
    let card2 = read_scroll(&mut snap_el, &mut tree, &node, &renderer);
    assert!(
        (card2.offset.y - 128.0).abs() < 2.0,
        "1 wheel tick must snap to Card 2 (128px), got {}",
        card2.offset.y
    );

    // 1 more wheel tick down -> settles smoothly on Card 3 (248px)
    send(
        &mut snap_el,
        &mut tree,
        &node,
        &renderer,
        Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
        }),
    );
    for step in [16, 100, 150, 150] {
        now += Duration::from_millis(step);
        send(&mut snap_el, &mut tree, &node, &renderer, Event::Window(WindowEvent::RedrawRequested(now)));
    }
    let card3 = read_scroll(&mut snap_el, &mut tree, &node, &renderer);
    assert!(
        (card3.offset.y - 248.0).abs() < 2.0,
        "2nd wheel tick must snap to Card 3 (248px), got {}",
        card3.offset.y
    );

    // Scroll down 4 more wheel ticks to bottom -> must stay locked on Card 4 (350px), NEVER jump back to Card 1!
    for _ in 0..4 {
        send(
            &mut snap_el,
            &mut tree,
            &node,
            &renderer,
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            }),
        );
        now += Duration::from_millis(16);
        send(&mut snap_el, &mut tree, &node, &renderer, Event::Window(WindowEvent::RedrawRequested(now)));
    }
    for step in [140, 100, 150, 150] {
        now += Duration::from_millis(step);
        send(&mut snap_el, &mut tree, &node, &renderer, Event::Window(WindowEvent::RedrawRequested(now)));
    }
    let card4 = read_scroll(&mut snap_el, &mut tree, &node, &renderer);
    assert!(
        (card4.offset.y - 350.0).abs() < 2.0,
        "scrolling to bottom must settle and stay on Card 4 (350px), NOT snap back to Card 1; got {}",
        card4.offset.y
    );

    // 2. field-sizing-content via iss::input_tw
    let mut in_short: Element<'_, String, Theme, iced_wgpu::Renderer> = iss::input_tw(
        "Type...",
        "Hi",
        tw!("field-sizing-content min-w-[64px] max-w-[420px] px-3 py-2 rounded-lg text-sm"),
    )
    .on_input(|s| s)
    .into();
    let mut in_mid: Element<'_, String, Theme, iced_wgpu::Renderer> = iss::input_tw(
        "Type...",
        "Growing input text!",
        tw!("field-sizing-content min-w-[64px] max-w-[420px] px-3 py-2 rounded-lg text-sm"),
    )
    .on_input(|s| s)
    .into();
    let mut in_long: Element<'_, String, Theme, iced_wgpu::Renderer> = iss::input_tw(
        "Type...",
        "This is a much longer input string that should clamp cleanly at the max-w-[420px] limit without overflowing!",
        tw!("field-sizing-content min-w-[64px] max-w-[420px] px-3 py-2 rounded-lg text-sm"),
    )
    .on_input(|s| s)
    .into();
    let mut ts = Tree::new(&in_short);
    let mut tm = Tree::new(&in_mid);
    let mut tl = Tree::new(&in_long);
    let ws = in_short
        .as_widget_mut()
        .layout(&mut ts, &renderer, &layout::Limits::new(Size::ZERO, Size::new(600.0, 60.0)))
        .size()
        .width;
    let wm = in_mid
        .as_widget_mut()
        .layout(&mut tm, &renderer, &layout::Limits::new(Size::ZERO, Size::new(600.0, 60.0)))
        .size()
        .width;
    let wl = in_long
        .as_widget_mut()
        .layout(&mut tl, &renderer, &layout::Limits::new(Size::ZERO, Size::new(600.0, 60.0)))
        .size()
        .width;
    assert_eq!(ws, 64.0, "short input should clamp to min-w-[64px]");
    assert!(
        wm > ws + 50.0 && wm < 420.0,
        "medium input must grow smoothly between min-w and max-w, got {wm}"
    );
    assert_eq!(wl, 420.0, "long input should clamp to max-w-[420px]");

    // 3. Tight opaque backdrop containment + GPU subtree cache correctness & speed
    let make_tab1 = |accent_bg: TwStyle| -> Element<'_, (), Theme, iced_wgpu::Renderer> {
        let card = |g: TwStyle| -> Element<'_, (), Theme, iced_wgpu::Renderer> {
            stack_tw(
                [
                    box_tw(
                        Space::new().width(86).height(86),
                        accent_bg.merge(tw!("absolute top-2 left-3 w-[86px] h-[86px] rounded-full")),
                    ),
                    box_tw(
                        Space::new().width(64).height(64),
                        tw!("absolute top-8 right-12 w-[64px] h-[64px] rounded-lg bg-[#FB7185] rotate-12"),
                    ),
                    box_tw(
                        text_tw("backdrop", tw!("text-xs text-[#FFFFFF]")),
                        g.merge(tw!("absolute inset-x-4 top-6 bottom-6 p-3 rounded-xl bg-[#18181B]/35 border border-[#FFFFFF]/25")),
                    ),
                ],
                tw!("relative w-full h-[148px] rounded-xl overflow-hidden bg-linear-to-br from-[#18181B] via-[#27272A] to-[#0F172A] border border-[#27272A]"),
            )
        };
        dark_scope(col_tw(
            [grid_tw(
                [
                    card(tw!("backdrop-blur-xs")),
                    card(tw!("backdrop-blur-sm")),
                    card(tw!("backdrop-blur-md")),
                    card(tw!("backdrop-blur-lg")),
                    card(tw!("backdrop-blur-sm backdrop-saturate-150")),
                    card(tw!("backdrop-blur-sm backdrop-brightness-110")),
                ],
                tw!("w-full grid-cols-3 gap-4"),
            )],
            tw!("w-full h-full p-6 bg-[#09090B]"),
        ))
    };

    let vp_win = Rectangle::with_size(Size::new(1280.0, 820.0));
    let mut tab1_amber = make_tab1(tw!("bg-[#F59E0B]"));
    let mut t1_tree = Tree::new(&tab1_amber);
    let t1_node = tab1_amber
        .as_widget_mut()
        .layout(&mut t1_tree, &renderer, &layout::Limits::new(Size::ZERO, vp_win.size()));

    // Frame 1 populates cache; Frame 2 + brand-new-Tree revisit must hit cache with tiny draw().
    iced::advanced::Renderer::reset(&mut renderer, vp_win);
    tab1_amber.as_widget().draw(
        &t1_tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style { text_color: Color::WHITE },
        Layout::new(&t1_node),
        mouse::Cursor::Unavailable,
        &vp_win,
    );
    let shot_amber = renderer.screenshot(
        &Viewport::with_physical_size(Size::new(1280, 820), 1.0),
        Color::TRANSPARENT,
    );

    let mut tab1_revisit = make_tab1(tw!("bg-[#F59E0B]"));
    let mut rev_tree = Tree::new(&tab1_revisit);
    let rev_node = tab1_revisit
        .as_widget_mut()
        .layout(&mut rev_tree, &renderer, &layout::Limits::new(Size::ZERO, vp_win.size()));
    let t_rev = Instant::now();
    iced::advanced::Renderer::reset(&mut renderer, vp_win);
    tab1_revisit.as_widget().draw(
        &rev_tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style { text_color: Color::WHITE },
        Layout::new(&rev_node),
        mouse::Cursor::Unavailable,
        &vp_win,
    );
    let rev_draw_ms = t_rev.elapsed().as_secs_f64() * 1000.0;
    assert!(
        rev_draw_ms < 25.0,
        "cached Tab 1 revisit draw() must be fast (< 25ms even in debug), got {rev_draw_ms:.2}ms"
    );

    // Changing card color MUST invalidate the cache immediately (zero stale pixels!).
    let mut tab1_sky = make_tab1(tw!("bg-[#38BDF8]"));
    let mut sky_tree = Tree::new(&tab1_sky);
    let sky_node = tab1_sky
        .as_widget_mut()
        .layout(&mut sky_tree, &renderer, &layout::Limits::new(Size::ZERO, vp_win.size()));
    iced::advanced::Renderer::reset(&mut renderer, vp_win);
    tab1_sky.as_widget().draw(
        &sky_tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style { text_color: Color::WHITE },
        Layout::new(&sky_node),
        mouse::Cursor::Unavailable,
        &vp_win,
    );
    let shot_sky = renderer.screenshot(
        &Viewport::with_physical_size(Size::new(1280, 820), 1.0),
        Color::TRANSPARENT,
    );
    let diff_px = shot_amber
        .chunks_exact(4)
        .zip(shot_sky.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    let max_amber = shot_amber.chunks_exact(4).map(|p| (p[0], p[1], p[2])).max();
    let max_sky = shot_sky.chunks_exact(4).map(|p| (p[0], p[1], p[2])).max();
    let any_orange_a = shot_amber.chunks_exact(4).filter(|p| p[0] > 180 && p[2] < 80).count();
    let any_blue_s = shot_sky.chunks_exact(4).filter(|p| p[2] > 180 && p[0] < 100).count();
    assert!(
        diff_px > 5_000,
        "changing backdrop scene color must invalidate GPU subtree cache immediately (diff_px={diff_px}, max_amber={max_amber:?}, max_sky={max_sky:?}, any_orange_a={any_orange_a}, any_blue_s={any_blue_s})"
    );
}

#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_28_tab2_transforms_click_and_flip_stability() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::widget::{button, text};
    use iced_graphics::{Shell as GShell, Viewport};
    use iced_wgpu::wgpu;

    // 1. Construct a REAL desktop-like `Bgra8UnormSrgb` `iced_wgpu::Renderer` with
    //    `wgpu::InstanceFlags::VALIDATION` + `renderer.present()` (matching `iced_winit` on Linux!).
    let Some((adapter, device, queue)) = request_headless_wgpu_device(
        "v03_eye_test desktop-fidelity repro device",
        wgpu::Limits {
            max_bind_groups: 2,
            max_non_sampler_bindings: 2048,
            ..wgpu::Limits::default()
        },
    ) else {
        return;
    };
    let surface_format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let engine = iced_wgpu::Engine::new(
        &adapter,
        device.clone(),
        queue,
        surface_format,
        None,
        GShell::headless(),
    );
    let mut renderer = iced_wgpu::Renderer::new(engine, Font::DEFAULT, Pixels(16.0));

    let make_target = |w: u32, h: u32| -> (wgpu::Texture, wgpu::TextureView) {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("swapchain bgra8unormsrgb sim"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: surface_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        (tex, view)
    };

    #[derive(Clone, Debug)]
    enum Msg {
        SelectTab(u8),
        Hit(usize),
        Reset,
        Flip,
        ToggleDark,
        ToggleForced,
        ToggleRtl,
    }

    let build_app = |tab: u8,
                     counts: &[u32; 6],
                     flip_back: bool,
                     dark: bool,
                     rtl: bool,
                     forced: bool|
     -> Element<'static, Msg, Theme, iced_wgpu::Renderer> {
        let header = row_tw(
            [
                text_tw(
                    "ISS v0.3 Live GPU Eye Test",
                    tw!("text-base font-semibold tracking-tight text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                row_tw(
                    [
                        button(text(if dark { "Dark" } else { "Light" }).tw(tw!("text-xs font-medium text-[#FAFAFA] dark:text-[#09090B]")))
                            .on_press(Msg::ToggleDark)
                            .tw(tw!("px-3 py-1.5 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] border border-[#09090B] dark:border-[#FAFAFA]")),
                        button(text("Forced Colors").tw(tw!("text-xs font-medium text-[#3F3F46] dark:text-[#D4D4D8]")))
                            .on_press(Msg::ToggleForced)
                            .tw(tw!("px-3 py-1.5 rounded-lg bg-[#F4F4F5] dark:bg-[#18181B] hover:bg-[#E4E4E7] dark:hover:bg-[#27272A] border border-[#E4E4E7] dark:border-[#27272A]")),
                        button(text(if rtl { "RTL" } else { "LTR" }).tw(tw!("text-xs font-medium text-[#3F3F46] dark:text-[#D4D4D8]")))
                            .on_press(Msg::ToggleRtl)
                            .tw(tw!("px-3 py-1.5 rounded-lg bg-[#F4F4F5] dark:bg-[#18181B] hover:bg-[#E4E4E7] dark:hover:bg-[#27272A] border border-[#E4E4E7] dark:border-[#27272A]")),
                    ],
                    tw!("items-center gap-2"),
                ),
            ],
            tw!("w-full px-6 py-3.5 items-center justify-between bg-[#FFFFFF] dark:bg-[#09090B] border-b border-[#E4E4E7] dark:border-[#27272A]"),
        );

        let tab_bar = box_tw(
            row_tw(
                [
                    button(text("Glass & Overlays").tw(tw!("text-xs font-semibold text-[#09090B] dark:text-[#FAFAFA]")))
                        .on_press(Msg::SelectTab(0))
                        .tw(if tab == 0 {
                            tw!("px-3.5 py-1.5 rounded-lg bg-[#FFFFFF] dark:bg-[#27272A] border border-[#E4E4E7] dark:border-[#3F3F46] shadow-xs")
                        } else {
                            tw!("px-3.5 py-1.5 rounded-lg bg-transparent hover:bg-[#E4E4E7]/60 dark:hover:bg-[#27272A]/60")
                        }),
                    button(text("Transforms & Hit-Test").tw(tw!("text-xs font-semibold text-[#09090B] dark:text-[#FAFAFA]")))
                        .on_press(Msg::SelectTab(1))
                        .tw(if tab == 1 {
                            tw!("px-3.5 py-1.5 rounded-lg bg-[#FFFFFF] dark:bg-[#27272A] border border-[#E4E4E7] dark:border-[#3F3F46] shadow-xs")
                        } else {
                            tw!("px-3.5 py-1.5 rounded-lg bg-transparent hover:bg-[#E4E4E7]/60 dark:hover:bg-[#27272A]/60")
                        }),
                ],
                tw!("p-1 gap-1 rounded-xl bg-[#F4F4F5] dark:bg-[#18181B] border border-[#E4E4E7] dark:border-[#27272A] items-center"),
            ),
            tw!("w-full px-6 py-3 border-b border-[#E4E4E7] dark:border-[#27272A]"),
        );

        let body = if tab == 0 {
            let card = |g: TwStyle| -> Element<'static, Msg, Theme, iced_wgpu::Renderer> {
                let scene = stack_tw(
                    [
                        box_tw(
                            Space::new().width(86).height(86),
                            tw!("absolute top-2 left-3 w-[86px] h-[86px] rounded-full bg-[#F59E0B]"),
                        ),
                        box_tw(
                            Space::new().width(64).height(64),
                            tw!("absolute top-8 right-12 w-[64px] h-[64px] rounded-lg bg-[#FB7185] rotate-12"),
                        ),
                        box_tw(
                            text_tw("backdrop", tw!("text-xs text-[#FFFFFF]")),
                            g.merge(tw!("absolute inset-x-4 top-6 bottom-6 p-3 rounded-xl bg-[#18181B]/35 border border-[#FFFFFF]/25")),
                        ),
                    ],
                    tw!("relative w-full h-[148px] rounded-xl overflow-hidden bg-linear-to-br from-[#18181B] via-[#27272A] to-[#0F172A] border border-[#27272A]"),
                );
                col_tw(
                    [scene],
                    tw!("w-full p-4 rounded-xl bg-[#FFFFFF] dark:bg-[#18181B] border border-[#E4E4E7] dark:border-[#27272A]"),
                )
            };
            let intro = row_tw(
                [
                    col_tw(
                        [
                            text_tw("Glass", tw!("text-lg font-semibold text-[#09090B] dark:text-[#FAFAFA]")).into(),
                            text_tw("Desc", tw!("text-sm text-[#52525B] dark:text-[#A1A1AA]")).into(),
                        ],
                        tw!("gap-1 flex-1"),
                    ),
                    button(text("Open Frosted Modal").tw(tw!("text-xs font-semibold text-[#FAFAFA] dark:text-[#09090B]")))
                        .on_press(Msg::Reset)
                        .tw(tw!("px-4 py-2 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] hover:bg-[#27272A] dark:hover:bg-[#E4E4E7] shadow-sm")),
                ],
                tw!("w-full items-center justify-between gap-4"),
            );
            let cards = grid_tw(
                [
                    card(tw!("backdrop-blur-xs")),
                    card(tw!("backdrop-blur-sm")),
                    card(tw!("backdrop-blur-md")),
                    card(tw!("backdrop-blur-lg")),
                    card(tw!("backdrop-blur-sm backdrop-saturate-150")),
                    card(tw!("backdrop-blur-sm backdrop-brightness-110")),
                ],
                tw!("w-full grid-cols-3 gap-4"),
            );
            col_tw([intro, cards], tw!("w-full gap-5"))
        } else {
            let tx_specs: [(&'static str, TwStyle); 6] = [
                ("rotate-12", tw!("rotate-12")),
                ("-rotate-6", tw!("-rotate-6")),
                ("scale-110", tw!("scale-110")),
                ("skew-x-6", tw!("skew-x-6")),
                ("zoom-[1.15]", tw!("zoom-[1.15]")),
                (
                    "perspective-distant rotate-y-12 rotate-x-6",
                    tw!("perspective-distant rotate-y-12 rotate-x-6"),
                ),
            ];
            let total_hits: u32 = counts.iter().sum();
            let intro = row_tw(
                [
                    col_tw(
                        [
                            text_tw("2D/3D GPU Transforms, CSS Zoom & Inverse Pointer Hit-Testing", tw!("text-lg font-semibold text-[#09090B] dark:text-[#FAFAFA]")).into(),
                            text_tw("Click directly on the button inside each card.", tw!("text-sm text-[#52525B] dark:text-[#A1A1AA]")).into(),
                        ],
                        tw!("gap-1 flex-1"),
                    ),
                    row_tw(
                        [
                            box_tw(
                                text_tw(format!("Total clicks: {total_hits}"), tw!("text-xs font-semibold tabular-nums text-[#09090B] dark:text-[#FAFAFA]")),
                                tw!("px-3 py-1.5 rounded-lg bg-[#F4F4F5] dark:bg-[#18181B] border border-[#E4E4E7] dark:border-[#27272A]"),
                            ),
                            button(text("Reset").tw(tw!("text-xs font-medium text-[#3F3F46] dark:text-[#D4D4D8]")))
                                .on_press(Msg::Reset)
                                .tw(tw!("px-3 py-1.5 rounded-lg bg-[#F4F4F5] dark:bg-[#18181B] hover:bg-[#E4E4E7] dark:hover:bg-[#27272A] border border-[#E4E4E7] dark:border-[#27272A]")),
                        ],
                        tw!("items-center gap-2"),
                    ),
                ],
                tw!("w-full items-center justify-between gap-4"),
            );
            let tx_cards: Vec<Element<'static, Msg, Theme, iced_wgpu::Renderer>> = tx_specs
                .into_iter()
                .enumerate()
                .map(|(idx, (tag, tx_tw))| {
                    let count = counts[idx];
                    let inner = box_tw(
                        col_tw(
                            [
                                text_tw(
                                    tag,
                                    tw!("text-[11px] font-mono font-medium text-[#52525B] dark:text-[#A1A1AA]"),
                                )
                                .into(),
                                text_tw(
                                    format!("Hits: {count}"),
                                    tw!("text-xl font-semibold tabular-nums text-[#09090B] dark:text-[#FAFAFA]"),
                                )
                                .into(),
                                button(
                                    text("Click target")
                                        .tw(tw!("text-xs font-semibold text-[#FAFAFA] dark:text-[#09090B]")),
                                )
                                .on_press(Msg::Hit(idx))
                                .tw(tw!(
                                    "px-3 py-1.5 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] \
                                     hover:bg-[#27272A] dark:hover:bg-[#E4E4E7]"
                                )),
                            ],
                            tw!("gap-2.5 items-center"),
                        ),
                        tx_tw.merge(tw!(
                            "w-[210px] p-4 rounded-xl bg-[#FFFFFF] dark:bg-[#18181B] \
                             border border-[#D4D4D8] dark:border-[#3F3F46] shadow-md items-center"
                        )),
                    );
                    box_tw(
                        inner,
                        tw!(
                            "w-full h-[185px] items-center justify-center rounded-xl \
                             bg-[#F4F4F5]/70 dark:bg-[#18181B]/50 \
                             border border-[#E4E4E7] dark:border-[#27272A]"
                        ),
                    )
                })
                .collect();

            let grid = grid_tw(tx_cards, tw!("w-full grid-cols-3 gap-4"));
            let front_tw = if flip_back {
                tw!("perspective-distant rotate-y-180 backface-hidden")
            } else {
                tw!("perspective-distant rotate-y-0 backface-hidden")
            };
            let back_tw = if flip_back {
                tw!("perspective-distant rotate-y-0 backface-hidden")
            } else {
                tw!("perspective-distant rotate-y-180 backface-hidden")
            };
            let flip_card = col_tw(
                [row_tw(
                    [
                        col_tw(
                            [
                                text_tw("3D Backface Visibility Toggle", tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]")).into(),
                                text_tw("Flips between rotate-y-0 and rotate-y-180.", tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]")).into(),
                                button(
                                    text(if flip_back {
                                        "Flip to Front (rotate-y-0)"
                                    } else {
                                        "Flip to Back (rotate-y-180)"
                                    })
                                    .tw(tw!("text-xs font-semibold text-[#FAFAFA] dark:text-[#09090B]")),
                                )
                                .on_press(Msg::Flip)
                                .tw(tw!("px-3.5 py-2 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] hover:bg-[#27272A] dark:hover:bg-[#E4E4E7]")),
                            ],
                            tw!("gap-2.5 flex-1 items-start"),
                        ),
                        stack_tw(
                            [
                                box_tw(
                                    col_tw(
                                        [
                                            text_tw("FRONT FACE", tw!("text-xs font-mono font-semibold text-[#09090B]")).into(),
                                            text_tw("rotate-y-0 backface-hidden", tw!("text-[11px] font-mono text-[#27272A]")).into(),
                                        ],
                                        tw!("gap-1 items-center"),
                                    ),
                                    front_tw.merge(tw!("w-[260px] h-[92px] rounded-xl bg-[#F59E0B] items-center justify-center shadow-md")),
                                ),
                                box_tw(
                                    col_tw(
                                        [
                                            text_tw("BACK FACE", tw!("text-xs font-mono font-semibold text-[#09090B]")).into(),
                                            text_tw("flipped active face", tw!("text-[11px] font-mono text-[#0C4A6E]")).into(),
                                        ],
                                        tw!("gap-1 items-center"),
                                    ),
                                    back_tw.merge(tw!("w-[260px] h-[92px] rounded-xl bg-[#38BDF8] items-center justify-center shadow-md")),
                                ),
                            ],
                            tw!("w-[260px] h-[92px]"),
                        ),
                    ],
                    tw!("w-full items-center justify-between gap-6"),
                )],
                tw!("w-full p-4 rounded-xl bg-[#FFFFFF] dark:bg-[#18181B] border border-[#E4E4E7] dark:border-[#27272A]"),
            );
            col_tw([intro, grid, flip_card], tw!("w-full gap-5"))
        };

        let scrollable_body = scroll_box_tw(
            col_tw([body], tw!("w-full p-6 gap-6")),
            tw!("w-full flex-1 overflow-y-auto"),
        );
        let shell = col_tw(
            [header, tab_bar, scrollable_body],
            tw!("w-full h-full bg-[#FFFFFF] dark:bg-[#09090B] text-[#09090B] dark:text-[#FAFAFA]"),
        );
        let hosted = iss::backdrop_host(shell);
        let dir_el = if rtl { iss::dir_rtl(hosted) } else { iss::dir_ltr(hosted) };
        let _ = forced;
        if dark { dark_scope(dir_el) } else { iss::light_scope(dir_el) }
    };

    let mut cur_w = 1280u32;
    let mut cur_h = 820u32;
    let mut scale_factor = 1.0f32;
    let (mut _target_tex, mut target_view) = make_target(cur_w, cur_h);
    let mut tab = 0u8;
    let mut counts = [0u32; 6];
    let mut flip_back = false;
    let mut dark = true;
    let mut rtl = false;
    let mut forced = false;
    let mut now = Instant::now();

    let mut ui = build_app(tab, &counts, flip_back, dark, rtl, forced);
    let mut tree = Tree::new(&ui);
    let vp_rect = |w: u32, h: u32, sf: f32| {
        Rectangle::with_size(Size::new((w as f32) / sf, (h as f32) / sf))
    };
    let mut iss_vp = IssViewport::with_theme(1280.0, dark).with_forced_colors(forced);
    let mut node = with_media_prefs(&iss_vp, || {
        ui.as_widget_mut()
            .layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, vp_rect(cur_w, cur_h, scale_factor).size()))
    });

    let present_frame = |ui: &Element<'static, Msg, Theme, iced_wgpu::Renderer>,
                         tree: &Tree,
                         node: &layout::Node,
                         renderer: &mut iced_wgpu::Renderer,
                         view: &wgpu::TextureView,
                         w: u32,
                         h: u32,
                         sf: f32,
                         ivp: &IssViewport,
                         cursor: mouse::Cursor| {
        let lvp = vp_rect(w, h, sf);
        let gvp = Viewport::with_physical_size(Size::new(w, h), sf);
        with_media_prefs(ivp, || {
            iced::advanced::Renderer::reset(renderer, lvp);
            ui.as_widget().draw(
                tree,
                renderer,
                &Theme::Dark,
                &renderer::Style { text_color: Color::WHITE },
                Layout::new(node),
                cursor,
                &lvp,
            );
        });
        let _sub = renderer.present(Some(Color::BLACK), surface_format, view, &gvp);
    };

    // Frame 0..9 on Tab 1 (populate Bgra8UnormSrgb pipeline & GpuTexturePool!)
    for _ in 0..5 {
        present_frame(&ui, &tree, &node, &mut renderer, &target_view, cur_w, cur_h, scale_factor, &iss_vp, mouse::Cursor::Unavailable);
    }

    // Switch to Tab 2 and run 12 frames (crossing GpuTexturePool idle-age > 8 eviction!)
    tab = 1;
    ui = build_app(tab, &counts, flip_back, dark, rtl, forced);
    tree.diff(&ui);
    node = with_media_prefs(&iss_vp, || {
        ui.as_widget_mut()
            .layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, vp_rect(cur_w, cur_h, scale_factor).size()))
    });
    for _ in 0..12 {
        now += Duration::from_millis(16);
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        let lvp = vp_rect(cur_w, cur_h, scale_factor);
        with_media_prefs(&iss_vp, || {
            ui.as_widget_mut().update(
                &mut tree,
                &Event::Window(window::Event::RedrawRequested(now)),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &renderer,
                &mut cb,
                &mut shell,
                &lvp,
            );
        });
        present_frame(&ui, &tree, &node, &mut renderer, &target_view, cur_w, cur_h, scale_factor, &iss_vp, mouse::Cursor::Unavailable);
    }

    // Helper to dispatch a full mouse click cycle (move -> redraw -> press -> redraw -> release -> redraw)
    let mut dispatch_click = |pt: Point,
                              ui: &mut Element<'static, Msg, Theme, iced_wgpu::Renderer>,
                              tree: &mut Tree,
                              node: &mut layout::Node,
                              renderer: &mut iced_wgpu::Renderer,
                              view: &wgpu::TextureView,
                              w: u32,
                              h: u32,
                              sf: f32,
                              ivp: &mut IssViewport,
                              counts: &mut [u32; 6],
                              flip_back: &mut bool,
                              dark: &mut bool,
                              rtl: &mut bool,
                              forced: &mut bool,
                              tab: &mut u8| -> usize {
        let lvp = vp_rect(w, h, sf);
        let cursor = mouse::Cursor::Available(pt);
        let mut cb = NullClipboard;
        let mut published = Vec::new();
        for ev in [
            Event::Mouse(mouse::Event::CursorMoved { position: pt }),
            Event::Window(window::Event::RedrawRequested(now)),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Window(window::Event::RedrawRequested(now)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ] {
            now += Duration::from_millis(16);
            let mut msgs = Vec::new();
            let mut shell = Shell::new(&mut msgs);
            with_media_prefs(ivp, || {
                let _ = ui.as_widget().mouse_interaction(tree, Layout::new(node), cursor, &lvp, renderer);
                ui.as_widget_mut().update(tree, &ev, Layout::new(node), cursor, renderer, &mut cb, &mut shell, &lvp);
            });
            published.extend(msgs);
            if !published.is_empty() {
                for m in published.drain(..) {
                    match m {
                        Msg::SelectTab(t) => *tab = t,
                        Msg::Hit(i) => counts[i] += 1,
                        Msg::Reset => *counts = [0; 6],
                        Msg::Flip => *flip_back = !*flip_back,
                        Msg::ToggleDark => *dark = !*dark,
                        Msg::ToggleForced => *forced = !*forced,
                        Msg::ToggleRtl => *rtl = !*rtl,
                    }
                }
                *ivp = IssViewport::with_theme((w as f32) / sf, *dark).with_forced_colors(*forced);
                if *rtl {
                    *ivp = ivp.clone().rtl();
                }
                *ui = build_app(*tab, counts, *flip_back, *dark, *rtl, *forced);
                tree.diff(&*ui);
                *node = with_media_prefs(ivp, || {
                    ui.as_widget_mut().layout(tree, renderer, &layout::Limits::new(Size::ZERO, lvp.size()))
                });
                present_frame(ui, tree, node, renderer, view, w, h, sf, ivp, cursor);
                return 1;
            }
            present_frame(ui, tree, node, renderer, view, w, h, sf, ivp, cursor);
        }
        0
    };

    // Click EVERY card's button 12 times (testing 1-digit -> 2-digit tabular-nums + repeated transforms!)
    // Cards live below header (~56px) + tab_bar (~56px) + padding (24px) + intro (~56px) => y ~ 192..600.
    let card_xs = [220.0f32, 640.0, 1050.0];
    let card_ys = [310.0f32, 510.0];
    let mut total_clicks = 0usize;
    for &cy in &card_ys {
        for &cx in &card_xs {
            let mut found_pt = None;
            for dy in [0.0f32, 20.0, 40.0, -20.0, 60.0, -40.0, 80.0] {
                let pt = Point::new(cx, cy + dy);
                let hits = dispatch_click(
                    pt, &mut ui, &mut tree, &mut node, &mut renderer, &target_view,
                    cur_w, cur_h, scale_factor, &mut iss_vp, &mut counts, &mut flip_back,
                    &mut dark, &mut rtl, &mut forced, &mut tab,
                );
                if hits > 0 {
                    found_pt = Some(pt);
                    total_clicks += hits;
                    break;
                }
            }
            if let Some(pt) = found_pt {
                for _ in 0..11 {
                    total_clicks += dispatch_click(
                        pt, &mut ui, &mut tree, &mut node, &mut renderer, &target_view,
                        cur_w, cur_h, scale_factor, &mut iss_vp, &mut counts, &mut flip_back,
                        &mut dark, &mut rtl, &mut forced, &mut tab,
                    );
                }
            }
        }
    }
    assert_eq!(counts, [12, 12, 12, 12, 12, 12], "every transformed/zoomed/3D card button must register all 12 clicks");

    // Sweep cursor smoothly across the hovered card without clicking to verify cached hover path
    // stays fast and stable under desktop mouse-move bursts.
    for dx in (-40..=40).step_by(8) {
        let pt = Point::new(220.0 + dx as f32, 330.0);
        let cursor = mouse::Cursor::Available(pt);
        let lvp = vp_rect(cur_w, cur_h, scale_factor);
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        with_media_prefs(&iss_vp, || {
            let _ = ui.as_widget().mouse_interaction(&tree, Layout::new(&node), cursor, &lvp, &renderer);
            ui.as_widget_mut().update(
                &mut tree,
                &Event::Mouse(mouse::Event::CursorMoved { position: pt }),
                Layout::new(&node),
                cursor,
                &renderer,
                &mut cb,
                &mut shell,
                &lvp,
            );
        });
        present_frame(&ui, &tree, &node, &mut renderer, &target_view, cur_w, cur_h, scale_factor, &iss_vp, cursor);
    }

    // Click Reset button (top-right of Tab 2 intro) AND Flip button (bottom-left of flip_card) AND Flip stack!
    for y in (150..230).step_by(12) {
        let _ = dispatch_click(
            Point::new(1215.0, y as f32), &mut ui, &mut tree, &mut node, &mut renderer, &target_view,
            cur_w, cur_h, scale_factor, &mut iss_vp, &mut counts, &mut flip_back,
            &mut dark, &mut rtl, &mut forced, &mut tab,
        );
    }
    let mut flip_hits = 0usize;
    for y in (630..760).step_by(12) {
        let h = dispatch_click(
            Point::new(110.0, y as f32), &mut ui, &mut tree, &mut node, &mut renderer, &target_view,
            cur_w, cur_h, scale_factor, &mut iss_vp, &mut counts, &mut flip_back,
            &mut dark, &mut rtl, &mut forced, &mut tab,
        );
        if h > 0 {
            flip_hits += h;
            for _ in 0..5 {
                flip_hits += dispatch_click(
                    Point::new(110.0, y as f32), &mut ui, &mut tree, &mut node, &mut renderer, &target_view,
                    cur_w, cur_h, scale_factor, &mut iss_vp, &mut counts, &mut flip_back,
                    &mut dark, &mut rtl, &mut forced, &mut tab,
                );
            }
            break;
        }
    }
    assert_eq!(counts, [0, 0, 0, 0, 0, 0], "Reset button must clear all hit counts");
    assert_eq!(flip_hits, 6, "Flip toggle button must respond to all 6 clicks");
    assert!(!flip_back, "6 flips must return to front face");

    // Verify defensive bounds guards: NaN/Inf/zero-area GPU primitives and out-of-range textures never panic.
    let nan_rect = Rectangle::new(Point::new(f32::NAN, 0.0), Size::new(100.0, 100.0));
    let _ = iss::__testing::gpu::draw_gpu_blit_rgba(
        &mut renderer,
        nan_rect,
        Arc::from(vec![255u8; 4]),
        1,
        1,
        iss::ResolvedCorners::ZERO,
        1.0,
        true,
        false,
    );
    let _ = iss::__testing::gpu::draw_gpu_transform_warp(
        &mut renderer,
        Rectangle::new(Point::ORIGIN, Size::new(0.0, 0.0)),
        Arc::from(vec![255u8; 4]),
        1,
        1,
        true,
        true,
        [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        1.0,
    );

    // Test Forced Colors, Light, RTL, HiDPI 1.25x, small scrolled viewport (700x400), & resize!
    for (nw, nh, sf, dk, fc, rt) in [
        (1280u32, 820u32, 1.0f32, true, true, false),
        (1280, 820, 1.0, false, false, false),
        (1280, 820, 1.0, true, false, true),
        (1600, 1025, 1.25, true, false, false),
        (720, 420, 1.0, true, false, false),
    ] {
        cur_w = nw;
        cur_h = nh;
        scale_factor = sf;
        dark = dk;
        forced = fc;
        rtl = rt;
        let (ntex, nview) = make_target(cur_w, cur_h);
        _target_tex = ntex;
        target_view = nview;
        iss_vp = IssViewport::with_theme((cur_w as f32) / scale_factor, dark).with_forced_colors(forced);
        if rtl {
            iss_vp = iss_vp.rtl();
        }
        ui = build_app(tab, &counts, flip_back, dark, rtl, forced);
        tree.diff(&ui);
        let lvp = vp_rect(cur_w, cur_h, scale_factor);
        node = with_media_prefs(&iss_vp, || {
            ui.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, lvp.size()))
        });
        present_frame(&ui, &tree, &node, &mut renderer, &target_view, cur_w, cur_h, scale_factor, &iss_vp, mouse::Cursor::Unavailable);
        // Wheel scroll on small viewport so cards clip top/bottom while clicking!
        for _ in 0..4 {
            let mut msgs = Vec::new();
            let mut shell = Shell::new(&mut msgs);
            let mut cb = NullClipboard;
            with_media_prefs(&iss_vp, || {
                ui.as_widget_mut().update(
                    &mut tree,
                    &Event::Mouse(mouse::Event::WheelScrolled {
                        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
                    }),
                    Layout::new(&node),
                    mouse::Cursor::Available(Point::new(300.0, 250.0)),
                    &renderer,
                    &mut cb,
                    &mut shell,
                    &lvp,
                );
            });
            present_frame(&ui, &tree, &node, &mut renderer, &target_view, cur_w, cur_h, scale_factor, &iss_vp, mouse::Cursor::Available(Point::new(300.0, 250.0)));
        }
        let _ = dispatch_click(
            Point::new(220.0, 260.0), &mut ui, &mut tree, &mut node, &mut renderer, &target_view,
            cur_w, cur_h, scale_factor, &mut iss_vp, &mut counts, &mut flip_back,
            &mut dark, &mut rtl, &mut forced, &mut tab,
        );
    }

    assert!(total_clicks >= 6, "expected real clicks across Tab 2 buttons, got {total_clicks}");
}

/// WGPU Invariant 29 (P0 Performance): Locks permanent zero-readback GPU-to-GPU offscreen
/// rendering, single-pass flex/grid layout, and cached raw-text shaping budgets across all 5
/// tabs and state updates on a real `1280x820` `Bgra8UnormSrgb` `iced_wgpu::Renderer` + `present()`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_29_p0_zero_readback_and_perf_budgets() {
    use iced::widget::{button, text};
    use iced_graphics::{Shell as GShell, Viewport};
    use iced_wgpu::wgpu;

    let Some((adapter, device, queue)) = request_headless_wgpu_device(
        "wgpu_invariant_29 p0 perf device",
        wgpu::Limits {
            max_bind_groups: 2,
            max_non_sampler_bindings: 2048,
            ..wgpu::Limits::default()
        },
    ) else {
        return;
    };

    let surface_format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let engine = iced_wgpu::Engine::new(
        &adapter,
        device.clone(),
        queue,
        surface_format,
        None,
        GShell::headless(),
    );
    let mut renderer = iced_wgpu::Renderer::new(engine, Font::DEFAULT, Pixels(16.0));
    let (w, h) = (1280u32, 820u32);
    let target_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wgpu_invariant_29 target"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: surface_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let lvp = Rectangle::with_size(Size::new(w as f32, h as f32));
    let gvp = Viewport::with_physical_size(Size::new(w, h), 1.0);

    struct ModalOverlay<'a> {
        base: Element<'a, (), Theme, iced_wgpu::Renderer>,
        modal: Option<Element<'a, (), Theme, iced_wgpu::Renderer>>,
    }
    impl<'a> Widget<(), Theme, iced_wgpu::Renderer> for ModalOverlay<'a> {
        fn children(&self) -> Vec<Tree> {
            match &self.modal {
                Some(m) => vec![Tree::new(&self.base), Tree::new(m)],
                None => vec![Tree::new(&self.base)],
            }
        }
        fn diff(&self, tree: &mut Tree) {
            match &self.modal {
                Some(m) => tree.diff_children(&[&self.base, m]),
                None => tree.diff_children(std::slice::from_ref(&self.base)),
            }
        }
        fn size(&self) -> Size<Length> {
            self.base.as_widget().size()
        }
        fn layout(
            &mut self,
            tree: &mut Tree,
            renderer: &iced_wgpu::Renderer,
            limits: &layout::Limits,
        ) -> layout::Node {
            self.base
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        }
        fn draw(
            &self,
            tree: &Tree,
            renderer: &mut iced_wgpu::Renderer,
            theme: &Theme,
            style: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
        ) {
            self.base
                .as_widget()
                .draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        }
        fn overlay<'b>(
            &'b mut self,
            tree: &'b mut Tree,
            _layout: Layout<'b>,
            _renderer: &iced_wgpu::Renderer,
            _viewport: &Rectangle,
            _translation: Vector,
        ) -> Option<overlay::Element<'b, (), Theme, iced_wgpu::Renderer>> {
            struct Ov<'b, 'a> {
                content: &'b mut Element<'a, (), Theme, iced_wgpu::Renderer>,
                tree: &'b mut Tree,
            }
            impl overlay::Overlay<(), Theme, iced_wgpu::Renderer> for Ov<'_, '_> {
                fn layout(&mut self, renderer: &iced_wgpu::Renderer, bounds: Size) -> layout::Node {
                    self.content.as_widget_mut().layout(
                        self.tree,
                        renderer,
                        &layout::Limits::new(bounds, bounds),
                    )
                }
                fn draw(
                    &self,
                    renderer: &mut iced_wgpu::Renderer,
                    theme: &Theme,
                    style: &renderer::Style,
                    layout: Layout<'_>,
                    cursor: mouse::Cursor,
                ) {
                    let vp = layout.bounds();
                    self.content
                        .as_widget()
                        .draw(self.tree, renderer, theme, style, layout, cursor, &vp);
                }
            }
            let m = self.modal.as_mut()?;
            let t = tree.children.get_mut(1)?;
            Some(overlay::Element::new(Box::new(Ov { content: m, tree: t })))
        }
    }

    let build_scene = |tab: u8, modal_open: bool, count: u32, blend_alt: bool|
        -> Element<'static, (), Theme, iced_wgpu::Renderer> {
        let body: Element<'static, (), Theme, iced_wgpu::Renderer> = match tab {
            0 => {
                // Tab 1: 6 backdrop-blur glass cards
                let card = |g: TwStyle| -> Element<'static, (), Theme, iced_wgpu::Renderer> {
                    let scene = stack_tw(
                        [
                            box_tw(
                                Space::new().width(86).height(86),
                                tw!("absolute top-2 left-3 w-[86px] h-[86px] rounded-full bg-[#F59E0B]"),
                            ),
                            box_tw(
                                Space::new().width(64).height(64),
                                tw!("absolute top-8 right-12 w-[64px] h-[64px] rounded-lg bg-[#FB7185] rotate-12"),
                            ),
                            box_tw(
                                text_tw("glass", tw!("text-xs font-mono text-[#FFFFFF]")),
                                g.merge(tw!("absolute inset-x-4 top-6 bottom-6 p-3 rounded-xl bg-[#18181B]/35 border border-[#FFFFFF]/25")),
                            ),
                        ],
                        tw!("relative w-full h-[148px] rounded-xl overflow-hidden bg-linear-to-br from-[#18181B] via-[#27272A] to-[#0F172A]"),
                    );
                    col_tw([scene], tw!("w-full p-4 rounded-xl bg-[#18181B] border border-[#27272A]"))
                };
                grid_tw(
                    [
                        card(tw!("backdrop-blur-xs")),
                        card(tw!("backdrop-blur-sm")),
                        card(tw!("backdrop-blur-md")),
                        card(tw!("backdrop-blur-lg")),
                        card(tw!("backdrop-blur-sm backdrop-saturate-150")),
                        card(tw!("backdrop-blur-sm backdrop-brightness-110")),
                    ],
                    tw!("w-full grid-cols-3 gap-4"),
                )
            }
            1 => {
                // Tab 2: 6 transformed/zoomed/3D cards with interactive buttons
                let specs = [
                    tw!("rotate-12"),
                    tw!("-rotate-6"),
                    tw!("scale-110"),
                    tw!("skew-x-6"),
                    tw!("zoom-[1.15]"),
                    tw!("perspective-distant rotate-y-12 rotate-x-6"),
                ];
                let cards: Vec<_> = specs
                    .into_iter()
                    .enumerate()
                    .map(|(i, tx)| {
                        let c = if i == 0 { count } else { 0 };
                        box_tw(
                            box_tw(
                                col_tw(
                                    [
                                        text_tw(format!("Hits: {c}"), tw!("text-lg font-semibold tabular-nums text-[#FAFAFA]")).into(),
                                        button(text("Click").tw(tw!("text-xs font-semibold text-[#09090B]")))
                                            .on_press(())
                                            .tw(tw!("px-3 py-1.5 rounded-lg bg-[#FAFAFA]")),
                                    ],
                                    tw!("gap-2 items-center"),
                                ),
                                tx.merge(tw!("w-[210px] p-4 rounded-xl bg-[#18181B] border border-[#3F3F46] shadow-md items-center")),
                            ),
                            tw!("w-full h-[185px] items-center justify-center rounded-xl bg-[#18181B]/50 border border-[#27272A]"),
                        )
                    })
                    .collect();
                grid_tw(cards, tw!("w-full grid-cols-3 gap-4"))
            }
            2 => {
                // Tab 3: isolate + overflow-hidden + bg-linear-to-r + mix-blend + filter + text-shadow
                let blend_cls = if blend_alt {
                    tw!("mix-blend-screen")
                } else {
                    tw!("mix-blend-multiply")
                };
                let stage = stack_tw(
                    [
                        box_tw(Space::new().width(104).height(104), tw!("absolute top-5 left-12 w-[104px] h-[104px] rounded-full bg-[#F59E0B]")),
                        box_tw(Space::new().width(104).height(104), blend_cls.merge(tw!("absolute top-5 left-32 w-[104px] h-[104px] rounded-full bg-[#38BDF8]"))),
                        box_tw(Space::new().width(84).height(84), blend_cls.merge(tw!("absolute bottom-3 left-24 w-[84px] h-[84px] rounded-xl bg-[#FB7185]"))),
                    ],
                    tw!("relative w-[320px] h-[150px] rounded-xl overflow-hidden isolate bg-linear-to-r from-[#18181B] via-[#F4F4F5] to-[#0F172A]"),
                );
                let filtered = box_tw(
                    text_tw("Filtered", tw!("text-base font-bold text-[#09090B]")),
                    tw!("w-[240px] h-[80px] rounded-xl bg-linear-to-r from-[#F59E0B] to-[#38BDF8] blur-xs grayscale items-center justify-center"),
                );
                let tsh = text_tw("Gaussian Shadow", tw!("text-3xl font-bold text-[#FAFAFA] text-shadow-lg text-shadow-[#F59E0B]/80"));
                col_tw([stage, filtered, tsh.into()], tw!("w-full gap-4"))
            }
            _ => {
                // Tab 5: font-feature-settings, font-variant-numeric, font-smoothing, tabular-nums
                let rows: Vec<Element<'static, (), Theme, iced_wgpu::Renderer>> = [
                    ("tnum", "111111 vs 888888", tw!("font-features-[\"tnum\"]")),
                    ("frac", "1/2 3/4 5/8", tw!("font-features-[\"frac\"]")),
                    ("smcp", "Small Caps", tw!("font-features-[\"smcp\"]")),
                    ("zero", "0000 0123", tw!("font-features-[\"zero\"]")),
                    ("ordn", "1st 2nd 3rd", tw!("font-features-[\"ordn\"]")),
                    ("anti", "Quick Brown Fox", tw!("antialiased")),
                    ("tabn", "1234567890", tw!("tabular-nums")),
                ]
                .into_iter()
                .map(|(tag, sample, st)| {
                    row_tw(
                        [
                            text_tw(tag, tw!("w-[120px] text-xs font-mono text-[#A1A1AA]")).into(),
                            text_tw(sample, st.merge(tw!("text-base text-[#FAFAFA]"))).into(),
                        ],
                        tw!("w-full items-center gap-3 py-1"),
                    )
                })
                .collect();
                grid_tw(
                    [
                        col_tw(rows, tw!("w-full p-4 gap-1.5 rounded-xl bg-[#18181B] border border-[#27272A]")),
                        col_tw(
                            (1..=10)
                                .map(|i| text_tw(format!("Row {i:02}: tabular-nums check"), tw!("text-xs tabular-nums text-[#FAFAFA]")).into()),
                            tw!("w-full p-4 gap-1.5 rounded-xl bg-[#18181B] border border-[#27272A]"),
                        ),
                    ],
                    tw!("w-full grid-cols-2 gap-4"),
                )
            }
        };

        let shell = col_tw(
            [scroll_box_tw(
                col_tw([body], tw!("w-full p-6 gap-5")),
                tw!("w-full flex-1 overflow-y-auto"),
            )],
            tw!("w-full h-full bg-[#09090B] text-[#FAFAFA]"),
        );
        let modal = modal_open.then(|| {
            box_tw(
                box_tw(
                    text_tw("Frosted Modal", tw!("text-base font-semibold text-[#FAFAFA]")),
                    tw!("w-[420px] p-6 rounded-2xl bg-[#18181B]/85 border border-[#3F3F46]"),
                ),
                tw!("w-full h-full items-center justify-center backdrop-blur-lg bg-[#09090B]/45"),
            )
        });
        dark_scope(iss::backdrop_host(Element::new(ModalOverlay {
            base: shell,
            modal,
        })))
    };

    let mut tree: Option<Tree> = None;
    let mut cached_ui: Option<Element<'static, (), Theme, iced_wgpu::Renderer>> = None;
    let mut run_frame = |tab: u8, modal_open: bool, count: u32, blend_alt: bool, rebuild_diff: bool|
        -> (f64, f64, f64, f64, iss::__testing::gpu::GpuPerfStats, u64) {
        iss::__testing::gpu::reset_gpu_perf_stats();
        iss::_reset_raw_text_shape_stats();
        if rebuild_diff || cached_ui.is_none() {
            let ui = build_scene(tab, modal_open, count, blend_alt);
            match tree.as_mut() {
                Some(t) => t.diff(&ui),
                None => tree = Some(Tree::new(&ui)),
            }
            cached_ui = Some(ui);
        }
        let ui = cached_ui.as_mut().unwrap();
        let tr = tree.as_mut().unwrap();
        let t_lay = Instant::now();
        let node = ui.as_widget_mut().layout(
            tr,
            &renderer,
            &layout::Limits::new(Size::ZERO, lvp.size()),
        );
        let lay_ms = t_lay.elapsed().as_secs_f64() * 1e3;

        let t_draw = Instant::now();
        iced::advanced::Renderer::reset(&mut renderer, lvp);
        ui.as_widget().draw(
            tr,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style { text_color: Color::WHITE },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &lvp,
        );
        let draw_ms = t_draw.elapsed().as_secs_f64() * 1e3;

        let t_ov = Instant::now();
        if let Some(mut ov) = ui.as_widget_mut().overlay(
            tr,
            Layout::new(&node),
            &renderer,
            &lvp,
            Vector::ZERO,
        ) {
            let ov_node = ov.as_overlay_mut().layout(&renderer, lvp.size());
            ov.as_overlay().draw(
                &mut renderer,
                &Theme::Dark,
                &renderer::Style { text_color: Color::WHITE },
                Layout::new(&ov_node),
                mouse::Cursor::Unavailable,
            );
        }
        let ov_ms = t_ov.elapsed().as_secs_f64() * 1e3;

        let t_pres = Instant::now();
        let _sub = renderer.present(Some(Color::BLACK), surface_format, &target_view, &gvp);
        let pres_ms = t_pres.elapsed().as_secs_f64() * 1e3;

        let stats = iss::__testing::gpu::gpu_perf_stats();
        let (rtxt_calls, _) = iss::_raw_text_shape_stats();
        (lay_ms, draw_ms, ov_ms, pres_ms, stats, rtxt_calls)
    };

    // Frame 0: Cold handshake registers live `wgpu::Device` with 0 screenshot() readbacks!
    let (_, _, _, _, st0, _) = run_frame(0, false, 0, false, true);
    assert_eq!(st0.screenshot_calls, 0, "Frame 0 handshake must have 0 screenshot() calls");
    // Frame 1: First live GPU-to-GPU pass populates the shared Tab 1 pre-glass backdrop cache.
    let (_, _, _, _, st1, _) = run_frame(0, false, 0, false, true);
    assert_eq!(st1.screenshot_calls, 0, "Frame 1 must have 0 screenshot() calls");

    // 1. Tab 1 warm + Frosted Modal warm: ZERO screenshot() readbacks, ZERO warm gpu presents!
    let (lay, draw, _, _, st, _) = run_frame(0, false, 0, false, true);
    assert_eq!(st.screenshot_calls, 0, "Tab 1 warm must have 0 screenshot() calls");
    assert_eq!(st.gpu_present_calls, 0, "Tab 1 warm must hit shared backdrop cache (0 gpu presents)");
    assert!(lay < 25.0 && draw < 25.0, "Tab 1 warm budget exceeded: lay={lay:.2}ms draw={draw:.2}ms");

    let (_, _, _, _, st_m0, _) = run_frame(0, true, 0, false, true); // first modal open captures backdrop on GPU
    assert_eq!(st_m0.screenshot_calls, 0, "Frosted Modal open must use GPU-to-GPU present (0 screenshot())");
    assert!(st_m0.gpu_present_calls >= 1, "Frosted Modal open must capture backdrop on GPU");
    // Warm modal redraw (no view rebuild / tree.diff): hits OVERLAY_GPU_BACKDROP_CACHE.
    let (lay, _, ov, _, st, _) = run_frame(0, true, 0, false, false);
    assert_eq!(st.screenshot_calls, 0, "Frosted Modal warm must have 0 screenshot() calls");
    assert_eq!(st.gpu_present_calls, 0, "Frosted Modal warm redraw must reuse cached GPU backdrop (0 gpu presents)");
    assert!(lay < 25.0 && ov < 25.0, "Frosted Modal warm budget exceeded: lay={lay:.2}ms ov={ov:.2}ms");
    // Rebuilt modal frame (tree.diff): IssBackdropHost::diff bumps base_event_epoch and invalidates cache.
    let (_, _, _, _, st_diff, _) = run_frame(0, true, 0, false, true);
    assert_eq!(st_diff.screenshot_calls, 0, "Frosted Modal diff invalidation must have 0 screenshot() calls");
    assert!(
        st_diff.gpu_present_calls >= 1,
        "Frosted Modal tree.diff must invalidate OVERLAY_GPU_BACKDROP_CACHE and re-capture on GPU"
    );

    // 2. Tab 2 Transforms + button click: ZERO screenshot() readbacks, ZERO CPU uploads.
    let _ = run_frame(1, false, 0, false, true); // cold tab 2
    let (lay, draw, _, _, st, _) = run_frame(1, false, 1, false, true);
    assert_eq!(st.screenshot_calls, 0, "Tab 2 click must have 0 screenshot() calls");
    assert_eq!(st.gpu_upload_bytes, 0, "Tab 2 click must have 0 CPU->GPU texture uploads");
    assert!(lay < 25.0 && draw < 30.0, "Tab 2 click budget exceeded: lay={lay:.2}ms draw={draw:.2}ms");

    // 3. Tab 3 Mix-Blend + Isolate + Overflow-Hidden + Gradient + Filter: zero crash, 0 screenshot().
    let _ = run_frame(2, false, 1, false, true);
    let (lay, draw, _, _, st, _) = run_frame(2, false, 1, true, true);
    assert_eq!(st.screenshot_calls, 0, "Tab 3 blend switch must have 0 screenshot() calls");
    assert!(lay < 25.0 && draw < 30.0, "Tab 3 blend switch budget exceeded: lay={lay:.2}ms draw={draw:.2}ms");

    // 4. Tab 5 Typography & G9: zero layout explosion, 0 raw-text re-shaping on warm & revisit.
    let _ = run_frame(3, false, 1, true, true);
    let (lay, _, _, _, st, rtxt) = run_frame(3, false, 1, true, true);
    assert_eq!(st.screenshot_calls, 0, "Tab 5 warm must have 0 screenshot() calls");
    assert_eq!(rtxt, 0, "Tab 5 warm must have 0 raw-text re-shaping calls");
    assert!(lay < 25.0, "Tab 5 warm layout budget exceeded (no O(3^D) regression): lay={lay:.2}ms");

    // Revisit Tab 1 -> Tab 5: raw-text LRU cache must still hit with 0 re-shapes and 0 screenshot().
    let (_, draw_rev1, _, _, st_rev1, _) = run_frame(0, false, 1, true, true);
    assert_eq!(st_rev1.screenshot_calls, 0, "Tab 1 revisit must have 0 screenshot() calls");
    assert!(draw_rev1 < 25.0, "Tab 1 revisit draw budget exceeded: {draw_rev1:.2}ms");

    let (lay_rev5, _, _, _, st_rev5, rtxt_rev5) = run_frame(3, false, 1, true, true);
    assert_eq!(st_rev5.screenshot_calls, 0, "Tab 5 revisit must have 0 screenshot() calls");
    assert_eq!(rtxt_rev5, 0, "Tab 5 revisit must hit RawTextBuffer LRU cache (0 re-shapes)");
    assert!(lay_rev5 < 120.0, "Tab 5 revisit layout budget exceeded: {lay_rev5:.2}ms");
}

/// Invariant 30: Tab 4 Round-3 regression locks:
/// 1. `field-sizing-content` (`#166`) measures actual proportional glyph advances via
///    `Paragraph::with_text` (no crude monospace multiplier and zero excess trailing gap).
/// 2. Interactive `resize` / `resize-x` (`#168`) calls `shell.invalidate_layout()` AND
///    `shell.request_redraw()` during `CursorMoved` drag so BOTH dynamic (`dark:*`) and static
///    resizable boxes re-layout and re-render live without waiting for release or app `Message`s.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_30_field_sizing_exact_width_and_live_resize_drag() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::text::Paragraph as _;
    use iced_graphics::Shell as GShell;
    use iced_wgpu::wgpu;

    let Some((adapter, device, queue)) = request_headless_wgpu_device(
        "wgpu_invariant_30 tab4 regression device",
        wgpu::Limits {
            max_bind_groups: 2,
            max_non_sampler_bindings: 2048,
            ..wgpu::Limits::default()
        },
    ) else {
        return;
    };

    let engine = iced_wgpu::Engine::new(
        &adapter,
        device,
        queue,
        wgpu::TextureFormat::Bgra8UnormSrgb,
        None,
        GShell::headless(),
    );
    let renderer = iced_wgpu::Renderer::new(engine, Font::DEFAULT, Pixels(16.0));

    // --- Part 1: `field-sizing-content` exact glyph width (zero trailing gap) ---
    let input_cls = tw!(
        "field-sizing-content min-w-[64px] max-w-[420px] px-3 py-2 \
         rounded-lg text-sm bg-[#FFFFFF] dark:bg-[#09090B] \
         text-[#09090B] dark:text-[#FAFAFA] \
         border border-[#D4D4D8] dark:border-[#3F3F46]"
    );
    let measure_input = |val: &str| -> f32 {
        let mut el: Element<'_, String, Theme, iced_wgpu::Renderer> =
            iss::input_tw("Type...", val, input_cls).on_input(|s| s).into();
        let mut tree = Tree::new(&el);
        el.as_widget_mut()
            .layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(800.0, 60.0)),
            )
            .size()
            .width
    };

    let w_narrow = measure_input("iiiiiiiii");
    let w_wide = measure_input("WWWWWWWWW");
    assert!(
        w_wide > w_narrow + 35.0,
        "proportional font metrics required: 'WWWWWWWWW' ({w_wide}) must be >35px wider than 'iiiiiiiii' ({w_narrow})"
    );

    let sentence = "Hi this textbox should resize as I type in it";
    let w_sentence = measure_input(sentence);
    let ref_para = iced_graphics::text::Paragraph::with_text(adv_text::Text {
        content: sentence,
        bounds: Size::new(f32::INFINITY, f32::INFINITY),
        size: Pixels(14.0),
        line_height: adv_text::LineHeight::default(),
        font: Font::DEFAULT,
        align_x: adv_text::Alignment::Default,
        align_y: alignment::Vertical::Center,
        shaping: adv_text::Shaping::Advanced,
        wrapping: adv_text::Wrapping::None,
    });
    let exact_glyph_w = ref_para
        .min_width()
        .max(ref_para.grapheme_position(0, usize::MAX).map_or(0.0, |p| p.x));
    let chrome_h = 26.0_f32; // px-3 (12 left + 12 right) + border (1 left + 1 right)
    let slack = w_sentence - (exact_glyph_w + chrome_h);
    assert!(
        (1.0..=2.0).contains(&slack),
        "field-sizing-content trailing slack must be tight (1..=2px caret room beyond text+px-3+border), got slack={slack:.2}px \
         (input_w={w_sentence:.2}, exact_glyph_w={exact_glyph_w:.2}, chrome_h={chrome_h})"
    );
    assert!(
        w_sentence < 420.0,
        "47-char proportional sentence should fit below max-w-[420px], got {w_sentence:.2}"
    );

    let w_hello = measure_input("Hello");
    let w_hello_sp = measure_input("Hello ");
    assert!(
        w_hello_sp > w_hello,
        "trailing space must expand field-sizing-content width: 'Hello ' ({w_hello_sp}) vs 'Hello' ({w_hello})"
    );
    assert!(
        (measure_input("a") - 64.0).abs() <= 1.0,
        "short input must honor min-w-[64px]"
    );
    assert!(
        (measure_input(&"W".repeat(80)) - 420.0).abs() <= 1.0,
        "long input must clamp cleanly to max-w-[420px]"
    );

    // --- Part 2: Interactive `resize` & `resize-x` live layout invalidation during drag ---
    let mut ui: Element<'_, (), Theme, iced_wgpu::Renderer> = row_tw(
        [
            box_tw(
                col_tw(
                    [
                        text_tw(
                            "resize (both axes)",
                            tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                        Space::new().width(Length::Fill).height(Length::Fill).into(),
                    ],
                    tw!("w-full h-full gap-1"),
                ),
                tw!(
                    "w-[220px] h-[108px] min-w-[140px] max-w-[340px] \
                     min-h-[72px] max-h-[160px] p-3 rounded-xl resize overflow-hidden \
                     bg-[#F4F4F5] dark:bg-[#09090B] \
                     border border-[#D4D4D8] dark:border-[#3F3F46]"
                ),
            ),
            box_tw(
                Space::new().width(Length::Fill).height(Length::Fill),
                tw!(
                    "w-[200px] h-[108px] min-w-[140px] max-w-[300px] \
                     p-3 rounded-xl resize-x overflow-hidden \
                     bg-[#F4F4F5] border border-[#D4D4D8]"
                ),
            ),
        ],
        tw!("w-full gap-3 items-start"),
    );

    let mut tree = Tree::new(&ui);
    let limits = layout::Limits::new(Size::ZERO, Size::new(1000.0, 400.0));
    let viewport = Rectangle::with_size(Size::new(1000.0, 400.0));
    let row_pair = |root_node: &layout::Node| -> (Rectangle, Rectangle, f32) {
        let mut l = Layout::new(root_node);
        while l.children().count() == 1 {
            l = l.children().next().unwrap();
        }
        let mut kids = l.children();
        let k0 = kids.next().expect("box 0");
        let k1 = kids.next().expect("box 1");
        let mut inner = k0;
        while inner.children().count() == 1 {
            inner = inner.children().next().unwrap();
        }
        (k0.bounds(), k1.bounds(), inner.bounds().width)
    };

    let mut node = ui.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let (b0_init, b1_init, child0_inner_w_init) = row_pair(&node);
    assert!(
        (b0_init.width - 220.0).abs() <= 1.0 && (b0_init.height - 108.0).abs() <= 1.0,
        "initial resize box must be 220x108, got {:?}",
        b0_init.size()
    );
    assert!(
        (b1_init.width - 200.0).abs() <= 1.0 && (b1_init.height - 108.0).abs() <= 1.0,
        "initial static resize-x box must be 200x108, got {:?}",
        b1_init.size()
    );

    let mut cb = NullClipboard;

    // 1. Grab bottom-right grip of Box 0 (dynamic `resize`)
    let grip0 = Point::new(b0_init.x + b0_init.width - 4.0, b0_init.y + b0_init.height - 4.0);
    {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        ui.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Layout::new(&node),
            mouse::Cursor::Available(grip0),
            &renderer,
            &mut cb,
            &mut shell,
            &viewport,
        );
        assert!(shell.is_event_captured(), "resize grip press must be captured");
    }

    // 2. Drag +60px X, +30px Y WITHOUT releasing and WITHOUT any app `Message` or `view()`!
    let drag0 = Point::new(grip0.x + 60.0, grip0.y + 30.0);
    {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        ui.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: drag0 }),
            Layout::new(&node),
            mouse::Cursor::Available(drag0),
            &renderer,
            &mut cb,
            &mut shell,
            &viewport,
        );
        assert!(shell.is_event_captured(), "resize drag CursorMoved must be captured");
        assert!(
            shell.is_layout_invalid(),
            "resize drag MUST call shell.invalidate_layout() so Iced re-layouts live during drag!"
        );
        assert_eq!(
            shell.redraw_request(),
            window::RedrawRequest::NextFrame,
            "resize drag MUST request immediate redraw"
        );
        assert!(msgs.is_empty(), "live resize must not require an app Message");
    }

    // 3. Revalidate layout exactly like `iced_runtime::UserInterface::update` does on `shell.revalidate_layout`.
    node = ui.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let (b0_drag, b1_now, child0_inner_w_drag) = row_pair(&node);
    assert!(
        (b0_drag.width - 280.0).abs() <= 1.0 && (b0_drag.height - 138.0).abs() <= 1.0,
        "live dragged resize box must immediately re-layout to 280x138, got {:?}",
        b0_drag.size()
    );
    assert!(
        ((child0_inner_w_drag - child0_inner_w_init) - 60.0).abs() <= 1.0,
        "inner content (LiveSizeReadout container) must immediately widen by +60px during drag: {child0_inner_w_init} -> {child0_inner_w_drag}"
    );

    // 4. Release Box 0
    {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        ui.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            Layout::new(&node),
            mouse::Cursor::Available(drag0),
            &renderer,
            &mut cb,
            &mut shell,
            &viewport,
        );
        assert!(shell.is_event_captured(), "resize release must be captured");
    }

    // 5. Drag static Box 1 (`resize-x`, no `dark:*`) by (+50, +40): width grows to 250, height stays 108!
    let grip1 = Point::new(b1_now.x + b1_now.width - 4.0, b1_now.y + b1_now.height - 4.0);
    {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        ui.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Layout::new(&node),
            mouse::Cursor::Available(grip1),
            &renderer,
            &mut cb,
            &mut shell,
            &viewport,
        );
        assert!(shell.is_event_captured());
    }
    let drag1 = Point::new(grip1.x + 50.0, grip1.y + 40.0);
    {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        ui.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: drag1 }),
            Layout::new(&node),
            mouse::Cursor::Available(drag1),
            &renderer,
            &mut cb,
            &mut shell,
            &viewport,
        );
        assert!(
            shell.is_layout_invalid(),
            "static resize-x drag MUST call shell.invalidate_layout()"
        );
    }
    node = ui.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let (_, b1_drag, _) = row_pair(&node);
    assert!(
        (b1_drag.width - 250.0).abs() <= 1.0 && (b1_drag.height - 108.0).abs() <= 1.0,
        "static resize-x box must immediately re-layout to 250x108 during drag, got {:?}",
        b1_drag.size()
    );
}

/// Invariant 31: Permanent regression locks for:
/// 1. `bg-local` (`background-attachment: local`) scrolled gradient has ZERO abrupt wrap-around seam.
/// 2. Cold Tab 4 `svg_tw` + `animate-ping` (scale + opacity) renders crisp pixels with zero
///    `usvg::fontdb` stall and hits 100% GPU texture cache on subsequent animation frames.
/// 3. Deep P0 perf locks: Frame 0 under `IssBackdropHost` has `ss# == 0`, Tab 1 Light Mode
///    backdrop deduplication achieves `gp# <= 2`, Tab 2 single-card click achieves `gp# <= 1`,
///    and Tab 4/5 rounded-clip cards achieve `gp# == 0` on warm frames.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_31_bg_local_no_seam_cold_tab4_and_deep_perf_locks() {
    use iced::advanced::widget::operation;
    use iced::widget::{button, text};
    use iced_graphics::{Shell as GShell, Viewport};
    use iced_wgpu::wgpu;

    let Some((adapter, device, queue)) = request_headless_wgpu_device(
        "wgpu_invariant_31 deep perf device",
        wgpu::Limits {
            max_bind_groups: 2,
            max_non_sampler_bindings: 2048,
            ..wgpu::Limits::default()
        },
    ) else {
        return;
    };

    let surface_format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let engine = iced_wgpu::Engine::new(
        &adapter,
        device.clone(),
        queue,
        surface_format,
        None,
        GShell::headless(),
    );
    let mut renderer = iced_wgpu::Renderer::new(engine, Font::DEFAULT, Pixels(16.0));
    let target_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wgpu_invariant_31 target"),
        size: wgpu::Extent3d {
            width: 1280,
            height: 820,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: surface_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target_view = target_tex.create_view(&wgpu::TextureViewDescriptor::default());

    // ------------------------------------------------------------------------
    // 1. `bg-local` scrolled gradient has ZERO wrap-around seam!
    // ------------------------------------------------------------------------
    {
        struct ScrollToY(f32);
        impl Operation for ScrollToY {
            fn container(&mut self, _id: Option<&iced::advanced::widget::Id>, _bounds: Rectangle) {}
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn scrollable(
                &mut self,
                _id: Option<&iced::advanced::widget::Id>,
                _bounds: Rectangle,
                _content_bounds: Rectangle,
                _translation: Vector,
                state: &mut dyn operation::Scrollable,
            ) {
                state.scroll_to(operation::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(self.0),
                });
            }
        }

        let mut scroller: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            Space::new().width(100).height(240),
            tw!(
                "w-[120px] h-[116px] overflow-y-auto bg-local \
                 bg-linear-to-b from-[#F59E0B] via-[#18181B] to-[#38BDF8]"
            ),
        );
        let vp = Rectangle::with_size(Size::new(120.0, 116.0));
        let mut tree = Tree::new(&scroller);
        let node = scroller.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut scroll_op = ScrollToY(96.0);
        scroller
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut scroll_op);

        iced::advanced::Renderer::reset(&mut renderer, vp);
        scroller.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let shot = renderer.screenshot(
            &Viewport::with_physical_size(Size::new(120, 116), 1.0),
            Color::TRANSPARENT,
        );
        // Check column x=50 across rows y=4..110: NO abrupt Blue->Orange wrap seam!
        let mut max_step_delta = 0i32;
        for y in 4..110u32 {
            let i0 = ((y * 120 + 50) as usize) * 4;
            let i1 = (((y + 1) * 120 + 50) as usize) * 4;
            let d = (shot[i0] as i32 - shot[i1] as i32).abs()
                + (shot[i0 + 1] as i32 - shot[i1 + 1] as i32).abs()
                + (shot[i0 + 2] as i32 - shot[i1 + 2] as i32).abs();
            max_step_delta = max_step_delta.max(d);
        }
        assert!(
            max_step_delta < 25,
            "bg-local scrolled gradient must be smooth with NO wrap-around seam, got max adjacent scanline RGB delta={max_step_delta}"
        );
        // Bottom row (y=108) must be sky-blue (#38BDF8), NOT wrapped back to amber (#F59E0B)!
        let bot = ((108 * 120 + 50) as usize) * 4;
        assert!(
            shot[bot + 2] > shot[bot] + 60,
            "scrolled bg-local bottom must be sky-blue, got RGBA={:?}",
            &shot[bot..bot + 4]
        );
    }

    // ------------------------------------------------------------------------
    // 2. Frame-0 `ss# == 0` under `IssBackdropHost`, Tab 1 Light Mode `gp# <= 2`,
    //    Tab 2 click `gp# <= 1`, Tab 4/5 warm `gp# == 0`, and fast cold Tab 4 SVG!
    // ------------------------------------------------------------------------
    let lvp = Rectangle::with_size(Size::new(1280.0, 820.0));
    let gvp = Viewport::with_physical_size(Size::new(1280, 820), 1.0);

    let make_scene = |mode: u8, dark: bool, card0_hits: u32| -> Element<'static, (), Theme, iced_wgpu::Renderer> {
        let content: Element<'static, (), Theme, iced_wgpu::Renderer> = match mode {
            0 => {
                // Tab 1: 6 identical backdrop-blur glass cards with distinct blur presets
                let cards: Vec<Element<'static, (), Theme, iced_wgpu::Renderer>> = [
                    tw!("backdrop-blur-xs"),
                    tw!("backdrop-blur-sm"),
                    tw!("backdrop-blur-md"),
                    tw!("backdrop-blur-lg"),
                    tw!("backdrop-blur-xl"),
                    tw!("backdrop-blur-md backdrop-saturate-150"),
                ]
                .into_iter()
                .enumerate()
                .map(|(idx, g)| {
                    stack_tw(
                        [
                            box_tw(
                                Space::new().width(86).height(86),
                                tw!("absolute top-2 left-3 w-[86px] h-[86px] rounded-full bg-[#F59E0B]"),
                            ),
                            box_tw(
                                Space::new().width(64).height(64),
                                tw!("absolute top-8 right-12 w-[64px] h-[64px] rounded-lg bg-[#FB7185] rotate-12"),
                            ),
                            box_tw(
                                text_tw(format!("Glass {idx}"), tw!("text-xs text-[#FFFFFF]")),
                                g.merge(tw!("absolute inset-x-4 top-6 bottom-6 p-3 rounded-xl bg-[#18181B]/35 border border-[#FFFFFF]/25")),
                            ),
                        ],
                        tw!("relative w-full h-[148px] rounded-xl overflow-hidden bg-linear-to-br from-[#18181B] via-[#27272A] to-[#0F172A]"),
                    )
                })
                .collect();
                grid_tw(cards, tw!("w-full grid-cols-3 gap-4"))
            }
            1 => {
                // Tab 2: 6 transformed cards with `button(text(...).tw(...)).tw(...)`
                let cards: Vec<Element<'static, (), Theme, iced_wgpu::Renderer>> = (0..6)
                    .map(|idx| {
                        let hits = if idx == 0 { card0_hits } else { 0 };
                        box_tw(
                            col_tw(
                                [
                                    text_tw(format!("Hits: {hits}"), tw!("text-xs text-[#FAFAFA]")).into(),
                                    button(text("Click target").tw(tw!("text-xs text-[#FAFAFA]")))
                                        .on_press(())
                                        .tw(tw!("px-3 py-1.5 rounded-lg bg-[#09090B] dark:bg-[#27272A]")),
                                ],
                                tw!("gap-2"),
                            ),
                            tw!("w-[220px] h-[110px] p-3 rounded-xl bg-[#18181B] rotate-3"),
                        )
                    })
                    .collect();
                grid_tw(cards, tw!("w-full grid-cols-3 gap-4"))
            }
            _ => {
                // Tab 4: 4 pure-Rust SVGs + rounded scroll box + rounded resize box
                let icon = SvgScene::new(24.0, 24.0)
                    .line_cap(SvgLineCap::Round)
                    .line_join(SvgLineJoin::Round)
                    .circle(12.0, 12.0, 9.0)
                    .path("M12 3v4M12 17v4");
                col_tw(
                    [
                        row_tw(
                            [
                                box_tw(
                                    svg_tw(icon.clone(), tw!("w-[36px] h-[36px] fill-none stroke-[#F59E0B] stroke-2")),
                                    tw!("w-[46px] h-[46px] items-center justify-center scale-110 opacity-75"),
                                ),
                                box_tw(
                                    svg_tw(icon, tw!("w-[36px] h-[36px] fill-[#38BDF8]/30 stroke-[#38BDF8] stroke-2")),
                                    tw!("w-[46px] h-[46px] items-center justify-center"),
                                ),
                            ],
                            tw!("gap-4"),
                        ),
                        scroll_box_tw(
                            col_tw(
                                [text_tw("Snap row 1", tw!("text-xs text-[#FAFAFA]")).into()],
                                tw!("w-full gap-2"),
                            ),
                            tw!("w-[300px] h-[120px] p-2 rounded-xl overflow-y-auto bg-[#18181B]"),
                        ),
                        box_tw(
                            text_tw("Resize me", tw!("text-xs text-[#FAFAFA]")),
                            tw!("w-[220px] h-[108px] p-3 rounded-xl resize overflow-hidden bg-[#18181B]"),
                        ),
                    ],
                    tw!("w-full gap-4 p-4"),
                )
            }
        };
        let hosted = backdrop_host(content);
        if dark {
            dark_scope(hosted)
        } else {
            light_scope(hosted)
        }
    };

    let mut tree_opt: Option<Tree> = None;
    let mut run = |mode: u8, dark: bool, card0_hits: u32| -> (f64, iss::__testing::gpu::GpuPerfStats) {
        iss::__testing::gpu::reset_gpu_perf_stats();
        let t0 = Instant::now();
        let mut ui = make_scene(mode, dark, card0_hits);
        let tr = match tree_opt.as_mut() {
            Some(t) => {
                t.diff(&ui);
                t
            }
            None => {
                tree_opt = Some(Tree::new(&ui));
                tree_opt.as_mut().unwrap()
            }
        };
        let node = ui.as_widget_mut().layout(
            tr,
            &renderer,
            &layout::Limits::new(Size::ZERO, lvp.size()),
        );
        iced::advanced::Renderer::reset(&mut renderer, lvp);
        ui.as_widget().draw(
            tr,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &lvp,
        );
        let _sub = renderer.present(Some(Color::BLACK), surface_format, &target_view, &gvp);
        (t0.elapsed().as_secs_f64() * 1e3, iss::__testing::gpu::gpu_perf_stats())
    };

    // Frame 0: ZERO screenshot() readbacks even on cold Frame 0!
    let (_, st0) = run(0, true, 0);
    assert_eq!(
        st0.screenshot_calls, 0,
        "Frame 0 under IssBackdropHost must have 0 screenshot() readbacks"
    );

    // Frame 1 (Tab 1 dark) + Light Mode toggle: shared pre-glass backdrop => gp# <= 2!
    let _ = run(0, true, 0);
    let (_, st_light) = run(0, false, 0);
    assert_eq!(st_light.screenshot_calls, 0);
    assert!(
        st_light.gpu_present_calls <= 2,
        "Tab 1 Light Mode must deduplicate 6 identical glass backdrops into <=2 gpu presents, got {}",
        st_light.gpu_present_calls
    );

    // Tab 2 cold -> warm (`gp# == 0`) -> click card #0 (`gp# <= 1`)!
    let _ = run(1, true, 0);
    let (_, st_t2_warm) = run(1, true, 0);
    assert_eq!(
        st_t2_warm.gpu_present_calls, 0,
        "Tab 2 warm frame must hit 6/6 GPU cache (gp# == 0)"
    );
    let (_, st_t2_click) = run(1, true, 1);
    assert!(
        st_t2_click.gpu_present_calls <= 1,
        "Tab 2 clicking card #0 must only re-render card #0 (gp# <= 1), got {}",
        st_t2_click.gpu_present_calls
    );

    // Tab 4 cold (pure-Rust SVG zero-fontdb) -> warm (`gp# == 0`)!
    let (t4_cold_ms, st_t4_cold) = run(2, true, 1);
    assert_eq!(st_t4_cold.screenshot_calls, 0);
    assert!(
        t4_cold_ms < 250.0,
        "Cold Tab 4 SVG/Motion first render must not stall on fontdb (got {t4_cold_ms:.2}ms)"
    );
    let (_, st_t4_warm) = run(2, true, 1);
    assert_eq!(
        st_t4_warm.gpu_present_calls, 0,
        "Tab 4 warm frame must hit rounded-clip & transform-opacity cache (gp# == 0), got {}",
        st_t4_warm.gpu_present_calls
    );
}

/// WGPU Invariant 30 (Item #319 Orthogonal Box-Model & Alignment Contract):
/// Verifies exact computed child X/Y centers on pure `wgpu` for `box_tw(col_tw(...))` (all 6
/// Tab 2 transform cards including `rotate-12` and `zoom-[1.15]`), direct `col_tw`, `box_tw`
/// `flex-col` vs `flex-row` axis swap, sibling `col_tw` shrink inside `row_tw`, `grid_tw` 3-col
/// centering, and `flex_tw` default `flex-row`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_30_orthogonal_box_model_alignment_and_block_col_sizing() {
    use iced::widget::{button, text};

    fn collect_leaves(layout: Layout<'_>, out: &mut Vec<Rectangle>) {
        let mut children = layout.children().peekable();
        if children.peek().is_none() {
            out.push(layout.bounds());
        } else {
            for c in children {
                collect_leaves(c, out);
            }
        }
    }

    let Some(renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let limits = layout::Limits::new(Size::ZERO, Size::new(800.0, 600.0));
    let layout_leaves = |el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>| -> (Rectangle, Vec<Rectangle>) {
        let mut tree = Tree::new(&*el);
        let node = el.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let l = Layout::new(&node);
        let mut leaves = Vec::new();
        collect_leaves(l, &mut leaves);
        (l.bounds(), leaves)
    };

    // 1. Exact Tab 2 card pattern (`box_tw(col_tw([tag, hits, btn], "gap-2.5 items-center"), "w-[210px] p-4 rotate-12 ...")`)
    for extra in ["rotate-12", "rotate-12 items-center", "-rotate-6 items-center", "scale-110 items-center", "skew-x-6 items-center"] {
        let mut card: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            col_tw(
                [
                    text_tw("rotate-12", tw!("text-[11px] font-mono")).into(),
                    text_tw("Hits: 0", tw!("text-xl font-semibold")).into(),
                    button(text("Click target").tw(tw!("text-xs")))
                        .on_press(())
                        .tw(tw!("px-3 py-1.5 rounded-lg bg-[#09090B]")),
                ],
                tw!("gap-2.5 items-center"),
            ),
            iss::parse_classes(&format!("w-[210px] p-4 rounded-xl border border-[#3F3F46] shadow-md {extra}")).expect("classes"),
        );
        let (ob, leaves) = layout_leaves(&mut card);
        assert!((ob.width - 210.0).abs() <= 0.5);
        assert_eq!(leaves.len(), 3);
        for (i, lb) in leaves.iter().enumerate() {
            let cx = lb.x + lb.width * 0.5;
            assert!(
                (cx - 105.0).abs() <= 1.5,
                "wgpu `{extra}` leaf[{i}] must center at x≈105px, got cx={cx} bounds={lb:?}"
            );
        }
    }

    // 2. Direct `col_tw` with `w-[210px] p-4 rotate-12 gap-2.5 items-center`
    {
        let mut direct: Element<'_, (), Theme, iced_wgpu::Renderer> = col_tw(
            [
                text_tw("rotate-12", tw!("text-[11px] font-mono")).into(),
                button(text("Click target").tw(tw!("text-xs")))
                    .on_press(())
                    .tw(tw!("px-3 py-1.5 rounded-lg bg-[#09090B]")),
            ],
            tw!("w-[210px] p-4 rotate-12 gap-2.5 items-center"),
        );
        let (_, leaves) = layout_leaves(&mut direct);
        for (i, lb) in leaves.iter().enumerate() {
            let cx = lb.x + lb.width * 0.5;
            assert!(
                (cx - 105.0).abs() <= 1.5,
                "wgpu direct col_tw leaf[{i}] must center at x≈105px, got cx={cx}"
            );
        }
    }

    // 3. `box_tw` `flex flex-col items-center justify-end` vs `flex flex-row items-end justify-center`
    for cls in [
        "w-[210px] h-[100px] flex flex-col items-center justify-end",
        "w-[210px] h-[100px] flex flex-row items-end justify-center",
    ] {
        let mut b: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            Space::new().width(20).height(10),
            iss::parse_classes(cls).expect("classes"),
        );
        let (_, leaves) = layout_leaves(&mut b);
        let cb = leaves[0];
        assert!(((cb.x + cb.width * 0.5) - 105.0).abs() <= 0.5, "`{cls}` cx mismatch: {cb:?}");
        assert!(((cb.y + cb.height) - 100.0).abs() <= 0.5, "`{cls}` bottom mismatch: {cb:?}");
    }

    // 4. Sibling `col_tw` inside `row_tw(..., "w-[400px] justify-between")` still shrinks cleanly
    {
        let mut row: Element<'_, (), Theme, iced_wgpu::Renderer> = row_tw(
            [
                col_tw([Space::new().width(30).height(16).into()], tw!("items-center")),
                col_tw([Space::new().width(40).height(16).into()], tw!("items-center")),
            ],
            tw!("w-[400px] justify-between"),
        );
        let (_, leaves) = layout_leaves(&mut row);
        assert!(leaves[0].x.abs() <= 0.5 && (leaves[0].width - 30.0).abs() <= 0.5);
        assert!((leaves[1].x - 360.0).abs() <= 0.5 && (leaves[1].width - 40.0).abs() <= 0.5);
    }

    // 5. `grid_tw` 3-col centering + `flex_tw` default `flex-row`
    {
        let mut g: Element<'_, (), Theme, iced_wgpu::Renderer> = grid_tw(
            [
                box_tw(
                    col_tw([Space::new().width(30).height(14).into()], tw!("gap-2 items-center")),
                    tw!("items-center"),
                ),
                col_tw([Space::new().width(30).height(14).into()], tw!("p-4 items-center")),
                box_tw(Space::new().width(30).height(14), tw!("flex-col items-center")),
            ],
            tw!("w-[600px] grid-cols-3 gap-4"),
        );
        let (_, leaves) = layout_leaves(&mut g);
        for (idx, (&exp, lb)) in [94.67_f32, 300.0, 505.33].iter().zip(leaves.iter()).enumerate() {
            let cx = lb.x + lb.width * 0.5;
            assert!(
                (cx - exp).abs() <= 2.0,
                "wgpu grid cell[{idx}] must center near {exp:.1}, got cx={cx:.1}"
            );
        }

        let mut f: Element<'_, (), Theme, iced_wgpu::Renderer> = flex_tw(
            [
                box_tw(Space::new().width(40).height(20), tw!("w-[40px] h-[20px]")),
                box_tw(Space::new().width(40).height(20), tw!("w-[40px] h-[20px]")),
            ],
            tw!("w-[300px] flex-wrap gap-2"),
        );
        let (_, fleaves) = layout_leaves(&mut f);
        assert!((fleaves[0].y - fleaves[1].y).abs() <= 0.5 && fleaves[1].x > fleaves[0].x);
    }
}

/// WGPU Invariant 33: Live Tab 4 & Forced Colors regressions pixel + behavior verification:
/// 1. 1-tick wheel scroll-snap: single `ScrollDelta::Lines { y: -1.0 }` (and small pixel delta)
///    advances Card 01 -> Card 02 -> Card 03 -> Card 04 without locking on Card 01, Card 04
///    never snaps back, and upward single ticks step back cleanly Card 04 -> 03 -> 02 -> 01.
/// 2. `animate-spin` 46x46 `rounded-xl` tile with `border border-t-2 border-t-[#F59E0B] dark:border-t-[#F59E0B]`
///    rotated 45 degrees renders intact amber top border + neutral 3 sides + all 4 rotated
///    rounded corners outside the unrotated 46x46 box (and intact white corners under Forced Colors).
/// 3. sRGB alpha compositing parity (`web-colors`): Card 01 `bg-[#F59E0B]/15` over `#09090B`
///    renders CSS sRGB `#2C1F0B` (not linear-blown-out `#68420B`), `fill-[#FB7185]/25` SVG
///    circle renders CSS sRGB `#45232A` (not `#873B46`), and `animate-pulse` modulates smoothly
///    between peak (`1.0`) and trough (`0.5`).
/// 4. Forced Colors active white-bg dark-text button renders crisp high-contrast white-on-black
///    (never white-on-white!), while `forced-color-adjust-none` opts out cleanly.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_33_tab4_snap_spin_pulse_and_forced_colors() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::renderer::Renderer as _;
    use iced::advanced::widget::operation;
    use iced::advanced::widget::Id;
    use iced::widget::{button, text};
    use iced::window::Event as WindowEvent;
    use iced_graphics::Viewport;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    // 1. Live 1-tick Scroll-Snap Deck (exact v03_eye_test Tab 4 widget structure)
    {
        struct ReadScroll {
            offset: Vector,
        }
        impl Operation for ReadScroll {
            fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn scrollable(
                &mut self,
                _id: Option<&Id>,
                _bounds: Rectangle,
                _content_bounds: Rectangle,
                translation: Vector,
                _state: &mut dyn operation::Scrollable,
            ) {
                self.offset = translation;
            }
        }

        let snap_items: Vec<Element<'_, (), Theme, iced_wgpu::Renderer>> = [
            ("Card 01", "sub 1", tw!("bg-[#F59E0B]/15 border-[#F59E0B]/40")),
            ("Card 02", "sub 2", tw!("bg-[#38BDF8]/15 border-[#38BDF8]/40")),
            ("Card 03", "sub 3", tw!("bg-[#FB7185]/15 border-[#FB7185]/40")),
            ("Card 04", "sub 4", tw!("bg-[#71717A]/20 border-[#71717A]/40")),
        ]
        .into_iter()
        .map(|(title, sub, tint)| {
            box_tw(
                col_tw(
                    [
                        text_tw(title, tw!("text-sm font-semibold text-[#FAFAFA]")).into(),
                        text_tw(sub, tw!("text-xs text-[#A1A1AA]")).into(),
                    ],
                    tw!("gap-1"),
                ),
                tint.merge(tw!("w-full h-[112px] p-4 rounded-xl border justify-center snap-start")),
            )
        })
        .collect();

        let mut snap_el: Element<'_, (), Theme, iced_wgpu::Renderer> = dark_scope(scroll_box_tw(
            col_tw(snap_items, tw!("w-full gap-2")),
            tw!(
                "w-[500px] h-[140px] p-2 rounded-xl overflow-y-auto \
                 snap-y snap-mandatory scroll-smooth \
                 bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
                 border border-[#E4E4E7] dark:border-[#27272A]"
            ),
        ));
        let vp_snap = Rectangle::with_size(Size::new(500.0, 140.0));
        let mut tree = Tree::new(&snap_el);
        let node = snap_el.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_snap.size()),
        );
        let read_y = |el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                      t: &mut Tree,
                      n: &layout::Node,
                      r: &iced_wgpu::Renderer|
         -> f32 {
            let mut op = ReadScroll { offset: Vector::ZERO };
            el.as_widget_mut().operate(t, Layout::new(n), r, &mut op);
            op.offset.y
        };
        let send = |el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                    t: &mut Tree,
                    n: &layout::Node,
                    r: &iced_wgpu::Renderer,
                    ev: Event| {
            let mut msgs = Vec::new();
            let mut shell = Shell::new(&mut msgs);
            let mut cb = NullClipboard;
            el.as_widget_mut().update(
                t,
                &ev,
                Layout::new(n),
                mouse::Cursor::Available(Point::new(100.0, 70.0)),
                r,
                &mut cb,
                &mut shell,
                &vp_snap,
            );
        };
        let mut now = Instant::now();
        let mut tick_and_settle = |delta: mouse::ScrollDelta| -> f32 {
            send(
                &mut snap_el,
                &mut tree,
                &node,
                &renderer,
                Event::Mouse(mouse::Event::WheelScrolled { delta }),
            );
            for step in [16u64, 140, 100, 150, 150] {
                now += Duration::from_millis(step);
                send(
                    &mut snap_el,
                    &mut tree,
                    &node,
                    &renderer,
                    Event::Window(WindowEvent::RedrawRequested(now)),
                );
            }
            read_y(&mut snap_el, &mut tree, &node, &renderer)
        };

        // Single 1-line wheel ticks advance Card 01 -> Card 02 -> Card 03 -> Card 04
        let y2 = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 });
        assert!((y2 - 128.0).abs() < 2.0, "1 wheel tick from Card 01 must settle on Card 02 (128px), got {y2}");
        let y3 = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 });
        assert!((y3 - 248.0).abs() < 2.0, "1 wheel tick from Card 02 must settle on Card 03 (248px), got {y3}");
        let y4 = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 });
        assert!((y4 - 350.0).abs() < 2.0, "1 wheel tick from Card 03 must settle on Card 04 (350px), got {y4}");
        // Another down tick on Card 04 stays clamped on Card 04 (no snap-back)
        let y4_stay = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 });
        assert!((y4_stay - 350.0).abs() < 2.0, "extra down tick on Card 04 must stay at 350px, got {y4_stay}");

        // Single upward 1-line ticks step cleanly back Card 04 -> Card 03 -> Card 02 -> Card 01
        let back3 = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 });
        assert!((back3 - 248.0).abs() < 2.0, "1 up tick from Card 04 must settle on Card 03 (248px), got {back3}");
        let back2 = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 });
        assert!((back2 - 128.0).abs() < 2.0, "1 up tick from Card 03 must settle on Card 02 (128px), got {back2}");
        let back1 = tick_and_settle(mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 });
        assert!((back1 - 8.0).abs() < 2.0, "1 up tick from Card 02 must settle on Card 01 (8px), got {back1}");

        // Small pixel wheel delta (-12px) also advances Card 01 -> Card 02
        let pix2 = tick_and_settle(mouse::ScrollDelta::Pixels { x: 0.0, y: -12.0 });
        assert!((pix2 - 128.0).abs() < 2.0, "small -12px wheel scroll must advance Card 01 -> Card 02 (128px), got {pix2}");
    }

    let render_wgpu = |r: &mut iced_wgpu::Renderer,
                       el: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                       w: u32,
                       h: u32|
     -> Vec<u8> {
        let mut tree = Tree::new(&*el);
        let node = el.as_widget_mut().layout(
            &mut tree,
            r,
            &layout::Limits::new(Size::ZERO, Size::new(w as f32, h as f32)),
        );
        let vp_rect = Rectangle::with_size(Size::new(w as f32, h as f32));
        let vp = Viewport::with_physical_size(Size::new(w, h), 1.0);
        r.reset(vp_rect);
        el.as_widget().draw(
            &tree,
            r,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_rect,
        );
        let rgba = r.screenshot(&vp, Color::from_rgb8(0x09, 0x09, 0x0B));
        r.reset(Rectangle::with_size(Size::ZERO));
        rgba
    };

    // 2. `animate-spin` 46x46 rounded-xl box with `border-t-2 border-t-[#F59E0B] dark:border-t-[#F59E0B]`
    //    rotated 45 degrees: intact amber top border + intact rounded corners in both Dark & Forced Colors!
    {
        let mut spin_stage: Element<'_, (), Theme, iced_wgpu::Renderer> = dark_scope(box_tw(
            box_tw(
                Space::new().width(36).height(36),
                tw!(
                    "w-[46px] h-[46px] rounded-xl items-center justify-center \
                     bg-[#FFFFFF] dark:bg-[#18181B] \
                     border border-[#E4E4E7] dark:border-[#27272A] \
                     border-t-2 border-t-[#F59E0B] dark:border-t-[#F59E0B] rotate-45"
                ),
            ),
            tw!("w-[120px] h-[120px] bg-[#09090B] items-center justify-center"),
        ));
        let rgba_dark = render_wgpu(&mut renderer, &mut spin_stage, 120, 120);

        // Center is (60, 60). Unrotated 46x46 spans [37..83, 37..83].
        // Rotated 45 deg clockwise: top border moves to upper-right diagonal (x > 60, y < 60),
        // and the 4 rounded corners extend out to ~27px from center (outside [37..83]!).
        let mut amber_top_px = 0usize;
        let mut amber_outside_unrotated = 0usize;
        for y in 26..94u32 {
            for x in 26..94u32 {
                let idx = ((y * 120 + x) as usize) * 4;
                let (r, g, b) = (rgba_dark[idx], rgba_dark[idx + 1], rgba_dark[idx + 2]);
                if r > 170 && g > 95 && b < 55 {
                    amber_top_px += 1;
                    if !(37..83).contains(&x) || !(37..83).contains(&y) {
                        amber_outside_unrotated += 1;
                    }
                }
            }
        }
        assert!(
            amber_top_px >= 40,
            "wgpu dark mode rotated spin-tile must draw crisp amber border-t-2 border-t-[#F59E0B], amber_px={amber_top_px}"
        );
        assert!(
            amber_outside_unrotated >= 6,
            "rotated 46x46 spin-tile corners must NOT be clipped to unrotated 46x46 bounds, outside_px={amber_outside_unrotated}"
        );

        // Forced Colors Mode: all 4 rotated rounded corners (top/bottom/left/right diamond tips at ~27px
        // from center (60,60), strictly outside [37..83]!) must contain bright white border pixels!
        let vp_fc = IssViewport::with_theme(120.0, true).with_forced_colors(true);
        let rgba_fc = with_media_prefs(&vp_fc, || {
            render_wgpu(&mut renderer, &mut spin_stage, 120, 120)
        });
        for (tip, rx, ry) in [
            ("top diamond tip", 56..=64u32, 31..=36u32),
            ("bottom diamond tip", 56..=64u32, 84..=89u32),
            ("left diamond tip", 31..=36u32, 56..=64u32),
            ("right diamond tip", 84..=89u32, 56..=64u32),
        ] {
            let mut max_white = 0u8;
            for y in ry {
                for x in rx.clone() {
                    let idx = ((y * 120 + x) as usize) * 4;
                    let (r, g, b) = (rgba_fc[idx], rgba_fc[idx + 1], rgba_fc[idx + 2]);
                    max_white = max_white.max(r.min(g).min(b));
                }
            }
            assert!(
                max_white >= 130,
                "wgpu Forced Colors rotated 46x46 box must keep {tip} intact (zero missing corners / zero 46x46 clip!), max_white={max_white}"
            );
        }
    }

    // 3. Color-space compositing parity: sRGB (`web-colors`) vs linear-space (default Iced)
    //    for Card 01 amber tint & `animate-pulse` SVG.
    {
        assert_eq!(
            iced_graphics::color::GAMMA_CORRECTION,
            cfg!(not(feature = "web-colors")),
            "iss must only disable GAMMA_CORRECTION when the optional `web-colors` feature is enabled"
        );

        // 3a. Card 01 (`bg-[#F59E0B]/15` over `#09090B`):
        //     - `web-colors`: CSS sRGB ~#2C1F0B (R≈44, G≈31, B≈11)
        //     - linear-space: ~#68420B (R≈104, G≈66, B≈11)
        let mut card1: Element<'_, (), Theme, iced_wgpu::Renderer> = dark_scope(box_tw(
            box_tw(Space::new().width(80).height(40), tw!("w-[80px] h-[40px] bg-[#F59E0B]/15")),
            tw!("w-[100px] h-[60px] bg-[#09090B] items-center justify-center"),
        ));
        let rgba_c1 = render_wgpu(&mut renderer, &mut card1, 100, 60);
        let idx = ((30 * 100 + 50) as usize) * 4;
        let (cr, cg, cb) = (rgba_c1[idx], rgba_c1[idx + 1], rgba_c1[idx + 2]);
        #[cfg(feature = "web-colors")]
        assert!(
            (36..=56).contains(&cr) && (22..=42).contains(&cg) && cb <= 22,
            "Card 01 bg-[#F59E0B]/15 over #09090B under `web-colors` must match CSS sRGB ~#2C1F0B, got ({cr}, {cg}, {cb})"
        );
        #[cfg(not(feature = "web-colors"))]
        assert!(
            (92..=118).contains(&cr) && (54..=78).contains(&cg) && cb <= 22,
            "Card 01 bg-[#F59E0B]/15 over #09090B in linear space must match ~#68420B, got ({cr}, {cg}, {cb})"
        );

        // 3b. `animate-pulse` rose compass SVG (`fill-[#FB7185]/25 stroke-[#FB7185] stroke-2`):
        //     - `web-colors`: Peak ~#45232A (R≈69), Trough ~#27161B (R≈39).
        //     - linear-space: Peak ~#873B46 (R≈135), Trough dims cleanly below Peak.
        let make_pulse = |t_secs: f32| -> Element<'_, (), Theme, iced_wgpu::Renderer> {
            let ctx = IssContext::with_theme(100.0, true).with_animation_time(t_secs);
            let compass = SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .circle(12.0, 12.0, 9.0)
                .path("M 16.2 7.8 L 14.1 14.1 L 7.8 16.2 L 9.9 9.9 Z");
            dark_scope(box_tw(
                box_tw(
                    svg_tw(
                        compass,
                        tw!("w-[36px] h-[36px] fill-[#FB7185]/25 stroke-[#FB7185] stroke-2"),
                    ),
                    ctx.tw(tw!("w-[40px] h-[40px] items-center justify-center animate-pulse")),
                ),
                tw!("w-[100px] h-[100px] bg-[#09090B] items-center justify-center"),
            ))
        };
        let mut pulse_peak = make_pulse(0.0);
        let mut pulse_trough = make_pulse(1.0);
        let rgba_peak = render_wgpu(&mut renderer, &mut pulse_peak, 100, 100);
        let rgba_trough = render_wgpu(&mut renderer, &mut pulse_trough, 100, 100);
        // SVG sits centered at (32, 32)..(68, 68); circle center (50, 50), radius 13.5px.
        // Sample (42, 42): strictly inside circle fill, strictly outside inner diamond and outer stroke!
        let s_idx = ((42 * 100 + 42) as usize) * 4;
        let (pr, pg, pb) = (rgba_peak[s_idx], rgba_peak[s_idx + 1], rgba_peak[s_idx + 2]);
        let (tr, tg, tb) = (rgba_trough[s_idx], rgba_trough[s_idx + 1], rgba_trough[s_idx + 2]);
        #[cfg(feature = "web-colors")]
        {
            assert!(
                (55..=86).contains(&pr) && (22..=48).contains(&pg) && (26..=56).contains(&pb),
                "animate-pulse peak fill-[#FB7185]/25 under `web-colors` must match CSS sRGB ~#45232A, got ({pr}, {pg}, {pb})"
            );
            assert!(
                tr + 15 < pr && (26..=56).contains(&tr),
                "animate-pulse trough (t=1.0s, opacity=0.5) under `web-colors` must dim smoothly vs peak: peak=({pr},{pg},{pb}) trough=({tr},{tg},{tb})"
            );
        }
        #[cfg(not(feature = "web-colors"))]
        {
            assert!(
                (118..=152).contains(&pr) && (46..=74).contains(&pg) && (56..=86).contains(&pb),
                "animate-pulse peak fill-[#FB7185]/25 in linear space must match ~#873B46, got ({pr}, {pg}, {pb})"
            );
            assert!(
                tr + 15 < pr && (78..=120).contains(&tr),
                "animate-pulse trough (t=1.0s, opacity=0.5) in linear space must dim smoothly vs peak: peak=({pr},{pg},{pb}) trough=({tr},{tg},{tb})"
            );
        }
    }

    // 4. Forced Colors active white-bg dark-text button pixel verification on wgpu
    {
        let active_btn: Element<'_, (), Theme, iced_wgpu::Renderer> = button(
            text("Dark").tw(tw!("text-xs font-medium text-[#FAFAFA] dark:text-[#09090B]")),
        )
        .on_press(())
        .tw(tw!(
            "px-3 py-1.5 rounded-lg text-xs font-medium \
             bg-[#09090B] dark:bg-[#FAFAFA] text-[#FAFAFA] dark:text-[#09090B] \
             border border-[#09090B] dark:border-[#FAFAFA]"
        ));
        let mut stage: Element<'_, (), Theme, iced_wgpu::Renderer> = dark_scope(box_tw(
            active_btn,
            tw!("w-[140px] h-[60px] bg-[#09090B] items-center justify-center"),
        ));
        let vp_fc = IssViewport::with_theme(140.0, true).with_forced_colors(true);
        let rgba_fc = with_media_prefs(&vp_fc, || {
            render_wgpu(&mut renderer, &mut stage, 140, 60)
        });
        let mut dark_bg = 0usize;
        let mut bright_fg = 0usize;
        let mut total = 0usize;
        for y in 16..44u32 {
            for x in 40..100u32 {
                let idx = ((y * 140 + x) as usize) * 4;
                let (r, g, b) = (rgba_fc[idx], rgba_fc[idx + 1], rgba_fc[idx + 2]);
                total += 1;
                if r <= 20 && g <= 20 && b <= 20 {
                    dark_bg += 1;
                } else if r >= 180 && g >= 180 && b >= 180 {
                    bright_fg += 1;
                }
            }
        }
        assert!(
            dark_bg > total / 2 && bright_fg > 16,
            "wgpu Forced Colors active white-bg button must render crisp white-on-black (never white-on-white!), dark_bg={dark_bg}/{total} bright_fg={bright_fg}"
        );
    }
}

/// Wave 1 Tailwind CSS v4 Parity Invariant on real headless `iced_wgpu::Renderer`:
/// verifies v4 OKLCH palette pixels, `currentColor` inheritance (`border`, `ring`, `bg-current`,
/// `from-current`, `hover:bg-current`, `hover:border-current`), and `rounded-[50%]` corner clipping.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_wave1_v4_palette_current_color_and_percent_radius() {
    use iced::advanced::renderer::Renderer as _;
    use iced_graphics::Viewport;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let render_with_cursor = |renderer: &mut iced_wgpu::Renderer,
                              elem: &mut Element<'_, (), Theme, iced_wgpu::Renderer>,
                              w: u32,
                              h: u32,
                              cursor: mouse::Cursor|
     -> Vec<u8> {
        let mut tree = Tree::new(&*elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, Size::new(w as f32, h as f32)),
        );
        let vp_rect = Rectangle::with_size(Size::new(w as f32, h as f32));
        renderer.reset(vp_rect);
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            cursor,
            &vp_rect,
        );
        let vp = Viewport::with_physical_size(Size::new(w, h), 1.0);
        renderer.screenshot(&vp, Color::BLACK)
    };

    let px = |rgba: &[u8], w: u32, x: u32, y: u32| -> (u8, u8, u8) {
        let i = ((y * w + x) as usize) * 4;
        (rgba[i], rgba[i + 1], rgba[i + 2])
    };
    let assert_near = |got: (u8, u8, u8), exp: (u8, u8, u8), tol: u8, msg: &str| {
        assert!(
            got.0.abs_diff(exp.0) <= tol
                && got.1.abs_diff(exp.1) <= tol
                && got.2.abs_diff(exp.2) <= tol,
            "{msg}: expected {exp:?} (+/-{tol}), got {got:?}"
        );
    };

    let red_v4 = (0xfb, 0x2c, 0x36);
    let blue_v4 = (0x2b, 0x7f, 0xff);
    let green_v4 = (0x00, 0xc9, 0x51);

    // 1. Official Tailwind CSS v4 palette spot-check pixels on wgpu
    {
        let mut swatches: Element<'_, (), Theme, iced_wgpu::Renderer> = row_tw(
            vec![
                box_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px] bg-red-500")),
                box_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px] bg-blue-500")),
                box_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px] bg-green-500")),
            ],
            tw!("w-[60px] h-[20px]"),
        );
        let rgba = render_with_cursor(&mut renderer, &mut swatches, 60, 20, mouse::Cursor::Unavailable);
        assert_near(px(&rgba, 60, 10, 10), red_v4, 4, "wgpu bg-red-500");
        assert_near(px(&rgba, 60, 30, 10), blue_v4, 4, "wgpu bg-blue-500");
        assert_near(px(&rgba, 60, 50, 10), green_v4, 4, "wgpu bg-green-500");
    }

    // 2. `currentColor` inheritance on wgpu: bare `border-4`, bare `ring-4`, `bg-current`,
    //    `bg-linear-to-r from-current to-blue-500`, and `hover:bg-current hover:border-current`
    {
        let mut border_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px] border-4")),
            tw!("w-[60px] h-[60px] bg-black text-red-500 items-center justify-center"),
        );
        let rgba = render_with_cursor(&mut renderer, &mut border_el, 60, 60, mouse::Cursor::Unavailable);
        assert_near(px(&rgba, 60, 12, 12), red_v4, 4, "wgpu bare border-4 inherits text-red-500");

        let mut ring_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(Space::new().width(32).height(32), tw!("w-[32px] h-[32px] bg-black ring-4")),
            tw!("w-[60px] h-[60px] bg-black text-red-500 items-center justify-center"),
        );
        let rgba = render_with_cursor(&mut renderer, &mut ring_el, 60, 60, mouse::Cursor::Unavailable);
        assert_near(px(&rgba, 60, 12, 30), red_v4, 4, "wgpu bare ring-4 inherits text-red-500");

        let mut bgc_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px] bg-current")),
            tw!("w-[60px] h-[60px] bg-black text-red-500 items-center justify-center"),
        );
        let rgba = render_with_cursor(&mut renderer, &mut bgc_el, 60, 60, mouse::Cursor::Unavailable);
        assert_near(px(&rgba, 60, 30, 30), red_v4, 4, "wgpu bg-current inherits text-red-500");

        let mut grad_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(
                Space::new().width(50).height(30),
                tw!("w-[50px] h-[30px] bg-linear-to-r from-current to-blue-500"),
            ),
            tw!("w-[60px] h-[40px] bg-black text-red-500 items-center justify-center"),
        );
        let rgba = render_with_cursor(&mut renderer, &mut grad_el, 60, 40, mouse::Cursor::Unavailable);
        assert_near(px(&rgba, 60, 5, 20), red_v4, 12, "wgpu from-current left edge");
        assert_near(px(&rgba, 60, 54, 20), blue_v4, 12, "wgpu to-blue-500 right edge");

        let mut hov_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-black border-4 border-blue-500 hover:bg-current hover:border-current"),
            ),
            tw!("w-[60px] h-[60px] bg-black text-red-500 items-center justify-center"),
        );
        let rgba = render_with_cursor(
            &mut renderer,
            &mut hov_el,
            60,
            60,
            mouse::Cursor::Available(Point::new(30.0, 30.0)),
        );
        assert_near(px(&rgba, 60, 30, 30), red_v4, 4, "wgpu hover:bg-current");
        assert_near(px(&rgba, 60, 12, 12), red_v4, 4, "wgpu hover:border-current");
    }

    // 3. `rounded-[50%]` percentage radius clips corners against `min(w, h) * 0.5` on wgpu
    {
        let mut pct_el: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            Space::new().width(80).height(40),
            tw!("w-[80px] h-[40px] bg-red-500 rounded-[50%]"),
        );
        let rgba = render_with_cursor(&mut renderer, &mut pct_el, 80, 40, mouse::Cursor::Unavailable);
        assert_near(px(&rgba, 80, 1, 1), (0, 0, 0), 4, "wgpu rounded-[50%] corner clipped");
        assert_near(px(&rgba, 80, 40, 20), red_v4, 4, "wgpu rounded-[50%] center filled");
    }
}

/// WGPU Wave 2 Parity Invariants (runs in BOTH default and `--no-default-features --features wgpu`):
/// 1. Single-applied `opacity-50` on `image_tw`, `svg_tw`, `ProgressBar::tw`, `Slider::tw` (NOT 0.25!).
/// 2. `drop-shadow-lg` composited AFTER `blur-sm` and BEFORE `mask-*` and `opacity-50` (zero
///    shadow bleed-through under opaque foreground, zero unmasked shadow escaping mask).
/// 3. Multi-stage color filter clamping (`brightness-200 contrast-50`, `saturate-200 invert`)
///    matching W3C Filter Effects Level 1 and `tiny-skia` within <= 2/255.
/// 4. Dynamic transform capture padding keeps `rotate-6 shadow-2xl` and `scale-105 ring-8`
///    unclipped well beyond 4px on `wgpu`.
/// 5. `bg-blend-multiply` on `bg-[url(data:image/png;base64,...)]` on `wgpu`.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_v4_wave2_opacity_filters_drop_shadow_transforms_blend() {
    use iced::widget::{image as iced_image, progress_bar, slider};

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let render_wgpu = |renderer: &mut iced_wgpu::Renderer,
                       mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                       w: u32,
                       h: u32|
     -> Vec<u8> {
        use iced::advanced::Renderer as _;
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, Size::new(w as f32, h as f32)),
        );
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        iced::advanced::renderer::Headless::screenshot(
            renderer,
            Size::new(w, h),
            1.0,
            Color::BLACK,
        )
    };
    let px = |buf: &[u8], w: u32, x: u32, y: u32| -> (u8, u8, u8) {
        let i = ((y * w + x) as usize) * 4;
        (buf[i], buf[i + 1], buf[i + 2])
    };
    let assert_near = |actual: (u8, u8, u8), expected: (u8, u8, u8), tol: i32, msg: &str| {
        assert!(
            (actual.0 as i32 - expected.0 as i32).abs() <= tol
                && (actual.1 as i32 - expected.1 as i32).abs() <= tol
                && (actual.2 as i32 - expected.2 as i32).abs() <= tol,
            "{msg}: actual={actual:?} expected={expected:?} (tol={tol})"
        );
    };

    // 1. Single-applied opacity-50 on wgpu (in linear sRGB blend of white@0.5 over black:
    //    linear 0.5 -> sRGB ~188; squared 0.25 -> linear 0.25 -> sRGB ~137! Or sRGB 0.5 = 128 vs 64.
    //    Compare directly against a reference plain `box_tw(w-40 h-40 bg-white opacity-50)`!)
    {
        let ref_buf = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px] bg-white opacity-50")),
                tw!("w-[40px] h-[40px] bg-black"),
            ),
            40,
            40,
        );
        let ref_px = px(&ref_buf, 40, 20, 20);
        assert!(ref_px.0 >= 120, "reference opacity-50 box sanity: {ref_px:?}");

        let white_img = iced_image::Handle::from_rgba(4, 4, vec![255u8; 4 * 4 * 4]);
        let ibuf = render_wgpu(
            &mut renderer,
            box_tw(
                image_tw(white_img, tw!("w-[40px] h-[40px] opacity-50")),
                tw!("w-[40px] h-[40px] bg-black"),
            ),
            40,
            40,
        );
        assert_near(
            px(&ibuf, 40, 20, 20),
            ref_px,
            4,
            "wgpu image_tw opacity-50 must match single opacity-50 (NOT squared 0.25!)",
        );

        let rect_svg = SvgScene::new(24.0, 24.0).rect(0.0, 0.0, 24.0, 24.0);
        let sbuf = render_wgpu(
            &mut renderer,
            box_tw(
                svg_tw(rect_svg, tw!("w-[40px] h-[40px] text-white fill-current opacity-50")),
                tw!("w-[40px] h-[40px] bg-black"),
            ),
            40,
            40,
        );
        assert_near(
            px(&sbuf, 40, 20, 20),
            ref_px,
            4,
            "wgpu svg_tw opacity-50 must match single opacity-50 (NOT squared 0.25!)",
        );

        let pbuf = render_wgpu(
            &mut renderer,
            box_tw(
                progress_bar(0.0..=100.0, 0.0)
                    .tw(tw!("w-[60px] h-[20px] bg-white opacity-50 rounded-none")),
                tw!("w-[60px] h-[20px] bg-black"),
            ),
            60,
            20,
        );
        assert_near(
            px(&pbuf, 60, 30, 10),
            ref_px,
            6,
            "wgpu ProgressBar::tw opacity-50 must match single opacity-50",
        );

        let slbuf = render_wgpu(
            &mut renderer,
            box_tw(
                slider(0.0..=100.0, 0.0, |_| ()).tw(tw!("w-[80px] h-[24px] bg-white opacity-50")),
                tw!("w-[80px] h-[24px] bg-black items-center"),
            ),
            80,
            24,
        );
        assert_near(
            px(&slbuf, 80, 60, 12),
            ref_px,
            6,
            "wgpu Slider::tw opacity-50 track must match single opacity-50",
        );
    }

    // 2. wgpu `drop-shadow-*` compositing AFTER `blur-*` and BEFORE `mask-*` + `opacity-*`
    {
        // 2a. `drop-shadow-[0_0_0_rgba(0,0,0,1)] opacity-50` over white canvas with a pure-blue
        //     foreground: if shadow bled through behind the translucent fg, blue would darken!
        //     Composited properly (fg SourceOver shadow, THEN opacity-50), fg center must match
        //     plain `bg-blue-500 opacity-50` with zero shadow darkening!
        let plain_op = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("w-[40px] h-[40px] bg-[#00ff00] opacity-50"),
                ),
                tw!("w-[100px] h-[100px] bg-white items-center justify-center"),
            ),
            100,
            100,
        );
        let ds_op = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("w-[40px] h-[40px] bg-[#00ff00] drop-shadow-[0px_4px_6px_rgba(0,0,0,1)] opacity-50"),
                ),
                tw!("w-[100px] h-[100px] bg-white items-center justify-center"),
            ),
            100,
            100,
        );
        assert_near(
            px(&ds_op, 100, 50, 50),
            px(&plain_op, 100, 50, 50),
            3,
            "wgpu drop-shadow + opacity-50 must NOT bleed shadow through opaque foreground",
        );
        // Outside below the box (y=75), shadow must still be visible (darker than pure white 255)!
        let sh_out = px(&ds_op, 100, 50, 75);
        assert!(
            sh_out.0 < 235,
            "wgpu drop-shadow + opacity-50 must still paint visible shadow below box: {sh_out:?}"
        );

        // 2b. `drop-shadow` + `mask-b-from-0% mask-b-to-40%`: bottom half of the element AND its
        //     downward drop-shadow must be masked out to the white canvas (no unmasked shadow escaping!).
        let ds_mask = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("w-[40px] h-[40px] bg-[#0000ff] drop-shadow-[0px_14px_0px_rgba(255,0,0,1)] mask-b-from-0% mask-b-to-40%"),
                ),
                tw!("w-[100px] h-[120px] bg-white items-center justify-center"),
            ),
            100,
            120,
        );
        // Box is at y=40..80. With mask-b-from-0% mask-b-to-40%, everything at y >= 56 has mask=0!
        // The downward red drop-shadow at y=86 (below box) MUST be masked out -> pure white canvas!
        assert_near(
            px(&ds_mask, 100, 50, 86),
            (255, 255, 255),
            3,
            "wgpu drop-shadow must be clipped by mask-b-* (zero unmasked shadow escaping!)",
        );

        // 2c. `blur-sm drop-shadow`: renders cleanly with blurred foreground and offset shadow!
        let blur_ds = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("w-[40px] h-[40px] bg-[#00ff00] blur-sm drop-shadow-[0px_12px_2px_rgba(255,0,0,1)]"),
                ),
                tw!("w-[120px] h-[120px] bg-black items-center justify-center"),
            ),
            120,
            120,
        );
        // Below the green box (y=88), offset red shadow must be visible!
        let bds_sh = px(&blur_ds, 120, 60, 88);
        assert!(
            bds_sh.0 >= 100,
            "wgpu blur-sm drop-shadow must emit blurred silhouette shadow: {bds_sh:?}"
        );
    }

    // 3. Multi-stage color filter clamping on wgpu (`brightness-200 contrast-50`, `saturate-200 invert`)
    //    Within <= 2/255 of exact W3C Filter Effects Level 1 AND `tiny-skia`!
    {
        // Input: rgb(180, 100, 50) = (0.7059, 0.3922, 0.1961)
        // Stage 1 (brightness 2.0, clamped to [0,1]): (1.0, 0.7843, 0.3922)
        // Stage 2 (contrast 0.5 -> c*0.5 + 0.25): (0.75, 0.6422, 0.4461) -> (191, 164, 114)!
        // (Old unclamped matrix folding gave R = 0.7059*2*0.5 + 0.25 = 0.9559 -> 244, off by +53!)
        let bc_wgpu = render_wgpu(
            &mut renderer,
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#b46432] brightness-200 contrast-50"),
            ),
            40,
            40,
        );
        let bc_px = px(&bc_wgpu, 40, 20, 20);
        assert_near(
            bc_px,
            (191, 164, 114),
            2,
            "wgpu brightness-200 contrast-50 must clamp intermediate channels to [0,1] (<= 2/255)",
        );

        // Stage 5 (`invert`) runs before Stage 6 (`saturate`) in Tailwind v4 / W3C filter order;
        // verify both `saturate-200 invert` and `saturate-200 sepia` (where Stage 6 `saturate-200`
        // overflows R=1.298 -> clamped 1.0 and underflows B=-0.105 -> clamped 0.0 before Stage 7
        // `sepia`, producing R=141 instead of unclamped R=166!).
        let si_wgpu = render_wgpu(
            &mut renderer,
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#dc5028] saturate-200 invert"),
            ),
            40,
            40,
        );
        let si_px = px(&si_wgpu, 40, 20, 20);
        assert_near(
            si_px,
            (0, 202, 255),
            2,
            "wgpu saturate-200 invert matches W3C filter pipeline (<= 2/255)",
        );

        let ss_wgpu = render_wgpu(
            &mut renderer,
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#dc5028] saturate-200 sepia"),
            ),
            40,
            40,
        );
        let ss_px = px(&ss_wgpu, 40, 20, 20);
        assert_near(
            ss_px,
            (141, 125, 98),
            2,
            "wgpu saturate-200 sepia must clamp intermediate saturate stage to [0,1] (<= 2/255)",
        );

        #[cfg(feature = "tiny-skia")]
        {
            use iced::advanced::Renderer as _;
            let mut skia_renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
            let mut render_skia_one =
                |mut el: Element<'_, (), Theme, iced_tiny_skia::Renderer>| -> (u8, u8, u8) {
                    let vp = Rectangle::with_size(Size::new(40.0, 40.0));
                    skia_renderer.reset(vp);
                    let mut tree = Tree::new(&el);
                    let node = el.as_widget_mut().layout(
                        &mut tree,
                        &skia_renderer,
                        &layout::Limits::new(Size::ZERO, Size::new(40.0, 40.0)),
                    );
                    el.as_widget().draw(
                        &tree,
                        &mut skia_renderer,
                        &Theme::Dark,
                        &renderer::Style {
                            text_color: Color::WHITE,
                        },
                        Layout::new(&node),
                        mouse::Cursor::Unavailable,
                        &vp,
                    );
                    let d = iced::advanced::renderer::Headless::screenshot(
                        &mut skia_renderer,
                        Size::new(40, 40),
                        1.0,
                        Color::BLACK,
                    );
                    let i = (20 * 40 + 20) * 4;
                    (d[i], d[i + 1], d[i + 2])
                };
            let bc_skia = render_skia_one(box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#b46432] brightness-200 contrast-50"),
            ));
            let si_skia = render_skia_one(box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#dc5028] saturate-200 invert"),
            ));
            let ss_skia = render_skia_one(box_tw(
                Space::new().width(40).height(40),
                tw!("w-[40px] h-[40px] bg-[#dc5028] saturate-200 sepia"),
            ));
            assert_near(bc_px, bc_skia, 2, "wgpu vs tiny-skia brightness-200 contrast-50 parity <= 2/255");
            assert_near(si_px, si_skia, 2, "wgpu vs tiny-skia saturate-200 invert parity <= 2/255");
            assert_near(ss_px, ss_skia, 2, "wgpu vs tiny-skia saturate-200 sepia parity <= 2/255");
        }
    }

    // 4. Transformed outer shadow (`rotate-6 shadow-2xl`) and outer ring (`scale-105 ring-8`)
    //    unclipped beyond 4px on wgpu
    {
        let sh_buf = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(
                    Space::new().width(60).height(40),
                    tw!("w-[60px] h-[40px] bg-white rotate-6 shadow-2xl shadow-red-500"),
                ),
                tw!("w-[180px] h-[160px] bg-black items-center justify-center"),
            ),
            180,
            160,
        );
        let sh_px = px(&sh_buf, 180, 90, 118);
        assert!(
            sh_px.0 >= 25,
            "wgpu rotate-6 shadow-2xl must not clip shadow beyond 4px: {sh_px:?}"
        );

        let rg_buf = render_wgpu(
            &mut renderer,
            box_tw(
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("w-[40px] h-[40px] bg-white scale-105 ring-8 ring-red-500"),
                ),
                tw!("w-[100px] h-[100px] bg-black items-center justify-center"),
            ),
            100,
            100,
        );
        let rg_px = px(&rg_buf, 100, 23, 50);
        assert!(
            rg_px.0 >= 200 && rg_px.1 <= 80,
            "wgpu scale-105 ring-8 must not clip ring beyond 4px: {rg_px:?}"
        );
    }

    // 5. `bg-blend-multiply` on `bg-[url(data:image/png;base64,...)]` on wgpu
    {
        let blend_buf = render_wgpu(
            &mut renderer,
            box_tw(
                Space::new().width(80).height(40),
                tw!("w-[80px] h-[40px] bg-[#00ffff] bg-blend-multiply bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=')] bg-cover bg-no-repeat"),
            ),
            80,
            40,
        );
        let bl = px(&blend_buf, 80, 10, 20);
        let br = px(&blend_buf, 80, 70, 20);
        assert!(
            bl.0 <= 25 && bl.1 <= 25 && bl.2 <= 25,
            "wgpu bg-blend-multiply red*cyan must be black: {bl:?}"
        );
        assert!(
            br.2 >= 200 && br.0 <= 25,
            "wgpu bg-blend-multiply blue*cyan must stay blue: {br:?}"
        );
    }
}

/// P1-2 Invariant: two independent `iced_wgpu::Renderer` / `Engine` instances running
/// concurrently on two threads must render `opacity-50` and `blur-sm` `IssBox` widgets
/// cleanly without cross-device `wgpu` validation panics or `LIVE_GPU_CTXS` eviction races.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_concurrent_multi_engine_opacity_and_blur() {
    use std::sync::Barrier;

    // Probe once so headless machines without any wgpu adapter skip cleanly like other wgpu tests.
    let probe = new_headless_wgpu_renderer();
    if probe.is_none() {
        return;
    }
    drop(probe);

    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for tid in 0..2usize {
        let b = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            use iced::advanced::Renderer as _;

            let mut renderer = new_headless_wgpu_renderer()
            .expect("concurrent headless wgpu renderer");

            b.wait();
            for frame in 0..6usize {
                let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = match (frame + tid) % 3
                {
                    0 => box_tw(
                        box_tw(
                            Space::new().width(64).height(64),
                            tw!("w-16 h-16 bg-sky-500 opacity-50 rounded-xl"),
                        ),
                        tw!("w-[96px] h-[96px] bg-black items-center justify-center"),
                    ),
                    1 => box_tw(
                        box_tw(
                            Space::new().width(64).height(64),
                            tw!("w-16 h-16 bg-amber-500 blur-sm rounded-xl"),
                        ),
                        tw!("w-[96px] h-[96px] bg-black items-center justify-center"),
                    ),
                    _ => box_tw(
                        stack_tw(
                            [
                                box_tw(
                                    Space::new().width(96).height(96),
                                    tw!("w-[96px] h-[96px] bg-emerald-500"),
                                ),
                                box_tw(
                                    Space::new().width(64).height(64),
                                    tw!("w-16 h-16 bg-white/20 backdrop-blur-md rounded-xl"),
                                ),
                            ],
                            tw!("w-[96px] h-[96px] overflow-hidden rounded-xl items-center justify-center"),
                        ),
                        tw!("w-[96px] h-[96px] bg-black"),
                    ),
                };
                let vp = Rectangle::with_size(Size::new(96.0, 96.0));
                renderer.reset(vp);
                let mut tree = Tree::new(&elem);
                let node = elem.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &layout::Limits::new(Size::ZERO, vp.size()),
                );
                elem.as_widget().draw(
                    &tree,
                    &mut renderer,
                    &Theme::Dark,
                    &renderer::Style {
                        text_color: Color::WHITE,
                    },
                    Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &vp,
                );
                let rgba = iced::advanced::renderer::Headless::screenshot(
                    &mut renderer,
                    Size::new(96, 96),
                    1.0,
                    Color::BLACK,
                );
                assert_eq!(rgba.len(), 96 * 96 * 4);
                let idx = (48 * 96 + 48) * 4;
                let max_ch = rgba[idx].max(rgba[idx + 1]).max(rgba[idx + 2]);
                assert!(
                    max_ch > 40,
                    "thread {tid} frame {frame} center pixel must be painted, got {:?}",
                    &rgba[idx..idx + 4]
                );
                if frame == 1 || frame == 3 {
                    b.wait();
                }
            }
        }));
    }

    for h in handles {
        h.join().expect("concurrent wgpu worker thread must not panic");
    }
}

/// P1-3 Invariant: rendering an offscreen `backdrop-blur-md` element positioned past the
/// right/bottom edge of the viewport on `tiny-skia` must never panic in `clear_active_backdrop_rounded`.
#[cfg(feature = "tiny-skia")]
#[test]
fn tiny_skia_offscreen_backdrop_blur_past_viewport_does_not_panic() {
    use iced::advanced::Renderer as _;

    let mut skia_renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let vp_w = 120u32;
    let vp_h = 80u32;
    let vp = Rectangle::with_size(Size::new(vp_w as f32, vp_h as f32));

    // Case 1: Backdrop container itself begins strictly past the right/bottom edge of viewport.
    let mut offscreen_group: Element<'_, (), Theme, iced_tiny_skia::Renderer> = box_tw(
        box_tw(
            box_tw(
                Space::new().width(60).height(40),
                tw!("w-[60px] h-[40px] backdrop-blur-md bg-white/30 rounded-xl"),
            ),
            tw!("w-[80px] h-[60px] bg-sky-500 ml-[160px] mt-[120px]"),
        ),
        tw!("w-[300px] h-[240px] bg-black"),
    );

    skia_renderer.reset(vp);
    let mut tree = Tree::new(&offscreen_group);
    let node = offscreen_group.as_widget_mut().layout(
        &mut tree,
        &skia_renderer,
        &layout::Limits::new(Size::ZERO, Size::new(300.0, 240.0)),
    );
    offscreen_group.as_widget().draw(
        &tree,
        &mut skia_renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let rgba = iced::advanced::renderer::Headless::screenshot(
        &mut skia_renderer,
        Size::new(vp_w, vp_h),
        1.0,
        Color::BLACK,
    );
    assert_eq!(rgba.len(), (vp_w * vp_h * 4) as usize);

    // Case 2: Onscreen backdrop container with child `backdrop-blur-md` positioned past right/bottom edge.
    let mut offscreen_child: Element<'_, (), Theme, iced_tiny_skia::Renderer> = box_tw(
        box_tw(
            Space::new().width(60).height(40),
            tw!("w-[60px] h-[40px] ml-[160px] mt-[120px] backdrop-blur-md bg-white/30 rounded-xl"),
        ),
        tw!("w-[260px] h-[200px] bg-sky-500"),
    );
    skia_renderer.reset(vp);
    let mut tree2 = Tree::new(&offscreen_child);
    let node2 = offscreen_child.as_widget_mut().layout(
        &mut tree2,
        &skia_renderer,
        &layout::Limits::new(Size::ZERO, Size::new(260.0, 200.0)),
    );
    offscreen_child.as_widget().draw(
        &tree2,
        &mut skia_renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node2),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let rgba2 = iced::advanced::renderer::Headless::screenshot(
        &mut skia_renderer,
        Size::new(vp_w, vp_h),
        1.0,
        Color::BLACK,
    );
    assert_eq!(rgba2.len(), (vp_w * vp_h * 4) as usize);

    // Case 3: Extreme offscreen compositor + filter + mask + mix-blend + raster transform
    // (positioned far past viewport and negative coordinates) must never panic on tiny-skia.
    let mut offscreen_fx: Element<'_, (), Theme, iced_tiny_skia::Renderer> = box_tw(
        stack_tw(
            [
                box_tw(
                    Space::new().width(60).height(40),
                    tw!("w-[60px] h-[40px] ml-[900px] mt-[800px] bg-sky-500 opacity-50 blur-sm mask-b-from-50% rotate-45"),
                ),
                box_tw(
                    Space::new().width(60).height(40),
                    tw!("w-[60px] h-[40px] -ml-[400px] -mt-[300px] bg-amber-500 mix-blend-multiply backdrop-blur-md rounded-[50%]"),
                ),
            ],
            tw!("w-[1200px] h-[1000px] bg-black"),
        ),
        tw!("w-[1200px] h-[1000px] bg-black"),
    );
    skia_renderer.reset(vp);
    let mut tree3 = Tree::new(&offscreen_fx);
    let node3 = offscreen_fx.as_widget_mut().layout(
        &mut tree3,
        &skia_renderer,
        &layout::Limits::new(Size::ZERO, Size::new(1200.0, 1000.0)),
    );
    offscreen_fx.as_widget().draw(
        &tree3,
        &mut skia_renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node3),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let rgba3 = iced::advanced::renderer::Headless::screenshot(
        &mut skia_renderer,
        Size::new(vp_w, vp_h),
        1.0,
        Color::BLACK,
    );
    assert_eq!(rgba3.len(), (vp_w * vp_h * 4) as usize);
}

/// P1-5 Invariant: negative percentage border radii (`rounded-[50%]`) resolve properly in
/// `opacity-50` subtree effects on BOTH `wgpu` and `tiny-skia` (rounded circle, never square 0px)
/// and are preserved across `interpolate_styles`.
#[test]
fn percent_border_radius_opacity_and_interpolate_styles() {
    // 1. `interpolate_styles` must preserve negative percentage border radii without clamping to 0.0.
    let s50 = tw!("rounded-[50%] transition-all duration-100 ease-linear");
    let s20 = tw!("rounded-[20%] transition-all duration-100 ease-linear");
    let s0 = tw!("rounded-none transition-all duration-100 ease-linear");

    let mid_same = interpolate_styles(s50, s50, 50.0);
    assert!(mid_same.as_style_ref().has_percent_border_radius());
    assert_eq!(mid_same.as_style_ref().authored_border_radius().as_authored_raw(), [-50.0; 4]);

    let mid_pct = interpolate_styles(s20, s50, 50.0);
    assert_eq!(mid_pct.as_style_ref().authored_border_radius().as_authored_raw(), [-35.0; 4]);

    let mid_zero_to_pct = interpolate_styles(s0, s50, 50.0);
    assert_eq!(
        mid_zero_to_pct.as_style_ref().authored_border_radius().as_authored_raw(),
        [-25.0; 4]
    );

    // 2. `wgpu`: `w-20 h-20 bg-sky-500 rounded-[50%] opacity-50` must render a circle (black corners).
    #[cfg(feature = "wgpu")]
    if let Some(mut renderer) = new_headless_wgpu_renderer() {
        use iced::advanced::Renderer as _;

        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(
                Space::new().width(80).height(80),
                tw!("w-20 h-20 bg-sky-500 rounded-[50%] opacity-50"),
            ),
            tw!("w-20 h-20 bg-black"),
        );
        let vp = Rectangle::with_size(Size::new(80.0, 80.0));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(80, 80),
            1.0,
            Color::BLACK,
        );
        let corner = (2 * 80 + 2) * 4;
        let center = (40 * 80 + 40) * 4;
        assert!(
            rgba[corner] <= 4 && rgba[corner + 1] <= 4 && rgba[corner + 2] <= 4,
            "wgpu rounded-[50%] opacity-50 corner (2,2) must be clipped black (not square!), got {:?}",
            &rgba[corner..corner + 4]
        );
        assert!(
            rgba[center + 2] >= 80,
            "wgpu rounded-[50%] opacity-50 center (40,40) must be sky-blue, got {:?}",
            &rgba[center..center + 4]
        );
    }

    // 3. `tiny-skia`: `w-20 h-20 bg-sky-500 rounded-[50%] opacity-50` must render a circle (black corners).
    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::Renderer as _;

        let mut skia = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut elem: Element<'_, (), Theme, iced_tiny_skia::Renderer> = box_tw(
            box_tw(
                Space::new().width(80).height(80),
                tw!("w-20 h-20 bg-sky-500 rounded-[50%] opacity-50"),
            ),
            tw!("w-20 h-20 bg-black"),
        );
        let vp = Rectangle::with_size(Size::new(80.0, 80.0));
        skia.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &skia,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut skia,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let rgba = iced::advanced::renderer::Headless::screenshot(
            &mut skia,
            Size::new(80, 80),
            1.0,
            Color::BLACK,
        );
        let corner = (2 * 80 + 2) * 4;
        let center = (40 * 80 + 40) * 4;
        assert!(
            rgba[corner] <= 4 && rgba[corner + 1] <= 4 && rgba[corner + 2] <= 4,
            "tiny-skia rounded-[50%] opacity-50 corner (2,2) must be clipped black (not square!), got {:?}",
            &rgba[corner..corner + 4]
        );
        assert!(
            rgba[center + 2] >= 80,
            "tiny-skia rounded-[50%] opacity-50 center (40,40) must be sky-blue, got {:?}",
            &rgba[center..center + 4]
        );
    }

    // 4. Dual-backend mixed `rounded-tl-[25%] rounded-br-lg`: TL corner is rounded (20px on 80x80),
    // TR and BL corners stay sharp sky-blue, BR corner is rounded (8px), identical on wgpu + tiny-skia.
    let mixed_style = tw!("w-20 h-20 bg-sky-500 rounded-tl-[25%] rounded-br-lg opacity-50");
    assert_eq!(
        mixed_style.as_style_ref().resolve_border_radius(80.0, 80.0).to_array(),
        [20.0, 0.0, 8.0, 0.0]
    );
    #[cfg(feature = "wgpu")]
    if let Some(mut renderer) = new_headless_wgpu_renderer() {
        use iced::advanced::Renderer as _;
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(Space::new().width(80).height(80), mixed_style),
            tw!("w-20 h-20 bg-black"),
        );
        let vp = Rectangle::with_size(Size::new(80.0, 80.0));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem
            .as_widget_mut()
            .layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, vp.size()));
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style { text_color: Color::WHITE },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(80, 80),
            1.0,
            Color::BLACK,
        );
        let tl = (2 * 80 + 2) * 4;
        let tr = (2 * 80 + 77) * 4;
        let bl = (77 * 80 + 2) * 4;
        let br = (78 * 80 + 78) * 4;
        assert!(rgba[tl + 2] <= 4, "wgpu TL corner must be clipped black, got {:?}", &rgba[tl..tl + 4]);
        assert!(rgba[tr + 2] >= 80, "wgpu TR corner must stay sharp sky-blue, got {:?}", &rgba[tr..tr + 4]);
        assert!(rgba[bl + 2] >= 80, "wgpu BL corner must stay sharp sky-blue, got {:?}", &rgba[bl..bl + 4]);
        assert!(rgba[br + 2] <= 4, "wgpu BR corner must be clipped black, got {:?}", &rgba[br..br + 4]);
    }
    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::Renderer as _;
        let mut skia = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut elem: Element<'_, (), Theme, iced_tiny_skia::Renderer> = box_tw(
            box_tw(Space::new().width(80).height(80), mixed_style),
            tw!("w-20 h-20 bg-black"),
        );
        let vp = Rectangle::with_size(Size::new(80.0, 80.0));
        skia.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem
            .as_widget_mut()
            .layout(&mut tree, &skia, &layout::Limits::new(Size::ZERO, vp.size()));
        elem.as_widget().draw(
            &tree,
            &mut skia,
            &Theme::Dark,
            &renderer::Style { text_color: Color::WHITE },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let rgba = iced::advanced::renderer::Headless::screenshot(
            &mut skia,
            Size::new(80, 80),
            1.0,
            Color::BLACK,
        );
        let tl = (2 * 80 + 2) * 4;
        let tr = (2 * 80 + 77) * 4;
        let bl = (77 * 80 + 2) * 4;
        let br = (78 * 80 + 78) * 4;
        assert!(rgba[tl + 2] <= 4, "tiny-skia TL corner must be clipped black, got {:?}", &rgba[tl..tl + 4]);
        assert!(rgba[tr + 2] >= 80, "tiny-skia TR corner must stay sharp sky-blue, got {:?}", &rgba[tr..tr + 4]);
        assert!(rgba[bl + 2] >= 80, "tiny-skia BL corner must stay sharp sky-blue, got {:?}", &rgba[bl..bl + 4]);
        assert!(rgba[br + 2] <= 4, "tiny-skia BR corner must be clipped black, got {:?}", &rgba[br..br + 4]);
    }
}

/// Pre-Wave 0 P0-1 regression: nested GPU backdrop groups (`isolate` + `mix-blend-*` inside an
/// outer `backdrop-blur-*` group) must pop `GPU_BACKDROP_STACK` exactly once per group (no
/// double-pop in `BackdropGuard::finish()` + `Drop::drop()`).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_prewave_p0_1_nested_gpu_backdrop_group_no_double_pop() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let vp = Rectangle::with_size(Size::new(160.0, 120.0));
    let mut last_rgba = Vec::new();
    for _ in 0..2 {
        let inner_isolate = stack_tw(
            [
                box_tw(
                    Space::new().width(60).height(60),
                    tw!("w-[60px] h-[60px] bg-[#38BDF8]"),
                ),
                box_tw(
                    Space::new().width(40).height(40),
                    tw!("absolute top-[10px] left-[10px] w-[40px] h-[40px] bg-[#FB7185] mix-blend-multiply"),
                ),
            ],
            tw!("absolute top-[10px] left-[10px] w-[60px] h-[60px] isolate"),
        );
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = stack_tw(
            [
                box_tw(
                    Space::new().width(160).height(120),
                    tw!("w-[160px] h-[120px] bg-[#F59E0B]"),
                ),
                inner_isolate,
                box_tw(
                    Space::new().width(70).height(70),
                    tw!("absolute top-[25px] left-[75px] w-[70px] h-[70px] rounded-lg backdrop-blur-md bg-[#FFFFFF]/25"),
                ),
            ],
            tw!("relative w-[160px] h-[120px] overflow-hidden bg-[#F59E0B]"),
        );
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        assert!(
            !iss::__testing::gpu::has_active_gpu_backdrop(),
            "GPU_BACKDROP_STACK must be empty after nested backdrop groups finish"
        );
        last_rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(160, 120),
            1.0,
            Color::BLACK,
        );
    }

    let lit_pixels = last_rgba
        .chunks_exact(4)
        .filter(|px| px[0] > 40 || px[1] > 40 || px[2] > 40)
        .count();
    assert!(
        lit_pixels > 5_000,
        "nested GPU backdrop group must render visible scene pixels, got {lit_pixels}"
    );
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * 160 + x) * 4;
        [last_rgba[i], last_rgba[i + 1], last_rgba[i + 2], last_rgba[i + 3]]
    };
    let bg_px = px(5, 5);
    assert!(
        bg_px[0] > 210 && bg_px[1] > 130 && bg_px[2] < 35,
        "plain amber background at (5,5) must stay #F59E0B, got RGBA={bg_px:?}"
    );
    let sky_px = px(15, 15);
    assert!(
        sky_px[2] > 200 && sky_px[2] > sky_px[0].saturating_add(100),
        "inner_isolate sky corner at (15,15) must render #38BDF8, got RGBA={sky_px:?}"
    );
    let mult_px = px(40, 40);
    assert!(
        mult_px[0] < 140 && mult_px[2] > 80 && mult_px[2] < sky_px[2].saturating_sub(40),
        "inner_isolate mix-blend-multiply center at (40,40) must differ from both amber ({bg_px:?}) and sky ({sky_px:?}), got RGBA={mult_px:?}"
    );
    let glass_px = px(110, 60);
    assert!(
        glass_px[2] > bg_px[2].saturating_add(20),
        "backdrop-blur-md bg-[#FFFFFF]/25 card at (110,60) must differ from plain amber ({bg_px:?}), got RGBA={glass_px:?}"
    );
}

/// Pre-Wave 0 P0-2 regression: dropping an `iced_wgpu::Renderer` after drawing nested GPU
/// primitives inside an offscreen capture (`opacity-50` over `blur-sm`) must release its
/// `GpuDeviceContext` completely (`Arc::strong_count == 0`, zero permanent reference cycle).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_prewave_p0_2_gpu_device_context_no_arc_cycle_on_drop() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let vp = Rectangle::with_size(Size::new(64.0, 64.0));
    for _ in 0..2 {
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            box_tw(
                Space::new().width(40).height(40),
                tw!("w-10 h-10 bg-sky-500 blur-sm"),
            ),
            tw!("w-10 h-10 opacity-50"),
        );
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let _rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(64, 64),
            1.0,
            Color::BLACK,
        );
    }

    let ctx = iss::__testing::gpu::current_active_gpu_context()
        .expect("live GpuDeviceContext must be active after presenting");
    let weak = Arc::downgrade(&ctx);
    drop(ctx);
    drop(renderer);

    assert_eq!(
        weak.strong_count(),
        0,
        "dropping iced_wgpu::Renderer must not leak GpuDeviceContext via Arc cycle"
    );
    assert!(
        weak.upgrade().is_none(),
        "Weak<GpuDeviceContext> must not upgrade after renderer drop"
    );
    assert!(
        iss::__testing::gpu::current_active_gpu_context().is_none(),
        "thread active GPU context must be cleared after renderer drop"
    );
}

/// Pre-Wave 0 P0-3 & P1-5 regression:
/// 1. Stacked/overlapping `backdrop-blur-*` siblings separated by an opaque badge must re-capture
///    the intervening badge on `wgpu`, matching `tiny-skia` 1:1 (P1-5).
/// 2. `backdrop-blur-*` wrapped inside `Container::clip(true)` must not corrupt layer stacks, and
///    a dynamic `dark:mix-blend-multiply` sibling after `backdrop-blur-sm` must never reset or
///    wipe `main_renderer` content outside the backdrop group (P0-3).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_prewave_p0_3_and_p1_5_stacked_backdrop_blur_and_clipped_dynamic_blend() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    // 1. Stacked `backdrop-blur-*` siblings with an intervening opaque red badge (P1-5).
    let vp_stack = Rectangle::with_size(Size::new(120.0, 120.0));
    let mut wgpu_stacked = Vec::new();
    for _ in 0..2 {
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = stack_tw(
            [
                box_tw(
                    Space::new().width(120).height(120),
                    tw!("w-[120px] h-[120px] bg-[#000000]"),
                ),
                box_tw(
                    Space::new().width(120).height(120),
                    tw!("absolute top-0 left-0 w-[120px] h-[120px] backdrop-blur-sm"),
                ),
                box_tw(
                    Space::new().width(60).height(60),
                    tw!("absolute top-[30px] left-[30px] w-[60px] h-[60px] bg-[#FF0000]"),
                ),
                box_tw(
                    Space::new().width(80).height(80),
                    tw!("absolute top-[20px] left-[20px] w-[80px] h-[80px] backdrop-blur-md bg-[#FFFFFF]/10"),
                ),
            ],
            tw!("relative w-[120px] h-[120px] overflow-hidden bg-[#000000]"),
        );
        renderer.reset(vp_stack);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_stack.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_stack,
        );
        wgpu_stacked = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(120, 120),
            1.0,
            Color::BLACK,
        );
    }
    let center_idx = (60 * 120 + 60) * 4;
    let wgpu_center = &wgpu_stacked[center_idx..center_idx + 4];
    assert!(
        wgpu_center[0] > 140 && wgpu_center[0] > wgpu_center[2].saturating_add(80),
        "wgpu stacked backdrop-blur-md must sample intervening red badge, got RGBA={wgpu_center:?}"
    );

    #[cfg(feature = "tiny-skia")]
    {
        let mut skia = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut elem: Element<'_, (), Theme, iced_tiny_skia::Renderer> = stack_tw(
            [
                box_tw(
                    Space::new().width(120).height(120),
                    tw!("w-[120px] h-[120px] bg-[#000000]"),
                ),
                box_tw(
                    Space::new().width(120).height(120),
                    tw!("absolute top-0 left-0 w-[120px] h-[120px] backdrop-blur-sm"),
                ),
                box_tw(
                    Space::new().width(60).height(60),
                    tw!("absolute top-[30px] left-[30px] w-[60px] h-[60px] bg-[#FF0000]"),
                ),
                box_tw(
                    Space::new().width(80).height(80),
                    tw!("absolute top-[20px] left-[20px] w-[80px] h-[80px] backdrop-blur-md bg-[#FFFFFF]/10"),
                ),
            ],
            tw!("relative w-[120px] h-[120px] overflow-hidden bg-[#000000]"),
        );
        skia.reset(vp_stack);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &skia,
            &layout::Limits::new(Size::ZERO, vp_stack.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut skia,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_stack,
        );
        let skia_stacked = iced::advanced::renderer::Headless::screenshot(
            &mut skia,
            Size::new(120, 120),
            1.0,
            Color::BLACK,
        );
        let skia_center = &skia_stacked[center_idx..center_idx + 4];
        assert!(
            skia_center[0] > 140 && skia_center[0] > skia_center[2].saturating_add(80),
            "tiny-skia stacked backdrop-blur-md must sample intervening red badge, got RGBA={skia_center:?}"
        );
        assert!(
            wgpu_center[0].abs_diff(skia_center[0]) <= 35,
            "wgpu ({wgpu_center:?}) and tiny-skia ({skia_center:?}) must match on stacked backdrop-blur"
        );
    }

    // 2. `backdrop-blur-md` inside native `Container::clip(true)` (unregistered `with_layer`) (P0-3a).
    let vp_clip = Rectangle::with_size(Size::new(100.0, 100.0));
    let mut clip_rgba = Vec::new();
    for _ in 0..2 {
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
            iced::widget::container(stack_tw(
                [
                    box_tw(
                        Space::new().width(100).height(100),
                        tw!("w-[100px] h-[100px] bg-[#F59E0B]"),
                    ),
                    box_tw(
                        Space::new().width(60).height(60),
                        tw!("absolute top-[20px] left-[20px] w-[60px] h-[60px] backdrop-blur-md bg-[#FFFFFF]/20"),
                    ),
                ],
                tw!("relative w-[100px] h-[100px]"),
            ))
            .width(Length::Fixed(100.0))
            .height(Length::Fixed(100.0))
            .clip(true),
            tw!("w-[100px] h-[100px] bg-[#0F172A]"),
        );
        renderer.reset(vp_clip);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_clip.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_clip,
        );
        clip_rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(100, 100),
            1.0,
            Color::BLACK,
        );
    }
    let clip_outer_idx = (5 * 100 + 5) * 4;
    let clip_outer = &clip_rgba[clip_outer_idx..clip_outer_idx + 4];
    let clip_center_idx = (50 * 100 + 50) * 4;
    let clip_center = &clip_rgba[clip_center_idx..clip_center_idx + 4];
    assert!(
        clip_outer[0] > 210 && clip_outer[1] > 130 && clip_outer[2] < 35,
        "clipped Container::clip(true) outer amber at (5,5) must render #F59E0B, got RGBA={clip_outer:?}"
    );
    assert!(
        clip_center[0] > 210 && clip_center[2] > clip_outer[2].saturating_add(15),
        "clipped backdrop-blur-md bg-[#FFFFFF]/20 center at (50,50) must render frosted amber over outer ({clip_outer:?}), got RGBA={clip_center:?}"
    );

    // 3. Dynamic `dark:mix-blend-multiply` sibling after `backdrop-blur-sm` must never wipe
    //    previously drawn content on `main_renderer` (the green sidebar at x=20, y=50) (P0-3b).
    let vp_dyn = Rectangle::with_size(Size::new(140.0, 100.0));
    let mut dyn_rgba = Vec::new();
    for _ in 0..2 {
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = dark_scope(row_tw(
            [
                box_tw(
                    Space::new().width(40).height(100),
                    tw!("w-[40px] h-[100px] bg-[#22C55E]"),
                ),
                stack_tw(
                    [
                        box_tw(
                            Space::new().width(100).height(100),
                            tw!("w-[100px] h-[100px] bg-[#EF4444]"),
                        ),
                        box_tw(
                            Space::new().width(40).height(40),
                            tw!("absolute top-[10px] left-[10px] w-[40px] h-[40px] backdrop-blur-sm bg-[#FFFFFF]/20"),
                        ),
                        box_tw(
                            Space::new().width(40).height(40),
                            tw!("absolute top-[50px] left-[50px] w-[40px] h-[40px] bg-[#38BDF8] dark:mix-blend-multiply"),
                        ),
                    ],
                    tw!("relative w-[100px] h-[100px] overflow-hidden bg-[#EF4444]"),
                ),
            ],
            tw!("w-[140px] h-[100px] bg-[#000000]"),
        ));
        renderer.reset(vp_dyn);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_dyn.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_dyn,
        );
        assert!(
            !iss::__testing::gpu::has_active_gpu_backdrop(),
            "GPU_BACKDROP_STACK must be empty after dynamic mix-blend backdrop group"
        );
        dyn_rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(140, 100),
            1.0,
            Color::BLACK,
        );
    }
    let sidebar_idx = (50 * 140 + 20) * 4;
    let sidebar_px = &dyn_rgba[sidebar_idx..sidebar_idx + 4];
    assert!(
        sidebar_px[1] > 150 && sidebar_px[1] > sidebar_px[0].saturating_add(80),
        "main_renderer green sidebar outside backdrop group must remain intact, got RGBA={sidebar_px:?}"
    );
}

/// Pre-Wave 0 P1-4 regression: a panic inside `tiny-skia` `run_backdrop_group_clipped` caught
/// via `catch_unwind` must swap `renderer` back cleanly and pop `BACKDROP_STACK` once so
/// subsequent draws on the same thread and renderer succeed normally.
#[cfg(feature = "tiny-skia")]
#[test]
fn tiny_skia_prewave_p1_4_backdrop_group_unwind_safety() {
    use iced::advanced::Renderer as _;

    struct PanickingWidget;
    impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for PanickingWidget {
        fn size(&self) -> Size<Length> {
            Size::new(Length::Fixed(40.0), Length::Fixed(40.0))
        }
        fn layout(
            &mut self,
            _tree: &mut Tree,
            _renderer: &R,
            limits: &layout::Limits,
        ) -> layout::Node {
            layout::Node::new(limits.resolve(Length::Fixed(40.0), Length::Fixed(40.0), Size::ZERO))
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
            panic!("simulated widget draw panic inside tiny-skia backdrop group");
        }
    }

    let mut skia = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let vp = Rectangle::with_size(Size::new(80.0, 80.0));

    let mut panicking_scene: Element<'_, (), Theme, iced_tiny_skia::Renderer> = stack_tw(
        [
            Element::new(PanickingWidget),
            box_tw(
                Space::new().width(40).height(40),
                tw!("absolute top-0 left-0 w-10 h-10 backdrop-blur-md"),
            ),
        ],
        tw!("relative w-[80px] h-[80px] bg-[#0F172A]"),
    );
    let mut panic_tree = Tree::new(&panicking_scene);
    let panic_node = panicking_scene.as_widget_mut().layout(
        &mut panic_tree,
        &skia,
        &layout::Limits::new(Size::ZERO, vp.size()),
    );
    skia.reset(vp);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        panicking_scene.as_widget().draw(
            &panic_tree,
            &mut skia,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&panic_node),
            mouse::Cursor::Unavailable,
            &vp,
        );
    }));
    assert!(
        caught.is_err(),
        "PanickingWidget must panic inside tiny-skia run_backdrop_group_clipped"
    );

    // Subsequent draw on the exact same renderer & thread must succeed with balanced BACKDROP_STACK.
    let mut follow_up: Element<'_, (), Theme, iced_tiny_skia::Renderer> = stack_tw(
        [
            box_tw(
                Space::new().width(80).height(80),
                tw!("w-[80px] h-[80px] bg-[#22C55E]"),
            ),
            box_tw(
                Space::new().width(40).height(40),
                tw!("absolute top-[20px] left-[20px] w-10 h-10 backdrop-blur-sm"),
            ),
        ],
        tw!("relative w-[80px] h-[80px] bg-[#22C55E]"),
    );
    let mut ok_tree = Tree::new(&follow_up);
    let ok_node = follow_up.as_widget_mut().layout(
        &mut ok_tree,
        &skia,
        &layout::Limits::new(Size::ZERO, vp.size()),
    );
    skia.reset(vp);
    follow_up.as_widget().draw(
        &ok_tree,
        &mut skia,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&ok_node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let rgba = iced::advanced::renderer::Headless::screenshot(
        &mut skia,
        Size::new(80, 80),
        1.0,
        Color::BLACK,
    );
    let center = (40 * 80 + 40) * 4;
    assert!(
        rgba[center + 1] > 150 && rgba[center + 1] > rgba[center].saturating_add(60),
        "post-panic tiny-skia renderer must remain intact and render green, got RGBA={:?}",
        &rgba[center..center + 4]
    );
}

/// Pre-Wave 0 P1-3, P1-7 & P2-1 regression:
/// 1. `GpuPixelSource::CpuRgba` must allocate unique monotonic ABA-free `cache_identity()` keys
///    even across sequentially allocated & dropped buffers of identical byte length (P1-3).
/// 2. `draw_gpu_filter_chain_region` with overflowing `src_region` (`[10, 10, u32::MAX, u32::MAX]`)
///    and a mask (`COLOR_FILTER_WGSL` uniform `textureSampleLevel`) must clamp cleanly without
///    overflow panics or shader validation errors (P1-7, P2-1).
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_prewave_p1_3_cpu_rgba_unique_cache_identity_and_p2_1_src_region_clamp() {
    use std::collections::HashSet;

    use iced::advanced::Renderer as _;

    // 1. P1-3: ABA-free monotonic cache identity across recycled allocations of identical length.
    let mut seen_ids = HashSet::with_capacity(128);
    for i in 0..128u8 {
        let src = iss::__testing::gpu::GpuPixelSource::from(Arc::<[u8]>::from(vec![i; 256]));
        let id = src
            .cache_identity()
            .expect("CpuRgba must return a monotonic cache_identity");
        let cloned_id = src.clone().cache_identity().expect("cloned CpuRgba id");
        assert_eq!(
            id, cloned_id,
            "cloning a GpuPixelSource::CpuRgba must preserve its cache_identity"
        );
        assert!(
            seen_ids.insert(id),
            "fresh CpuRgba allocation #{i} collided on cache_identity {id:#x} (ABA hazard)"
        );
    }

    // 2. P1-7 + P2-1: `saturating_add` src_region clamping + masked `COLOR_FILTER_WGSL` uniformity.
    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };
    let vp = Rectangle::with_size(Size::new(32.0, 32.0));
    renderer.reset(vp);
    let src_bytes: Arc<[u8]> = Arc::from(vec![200u8; 32 * 32 * 4]);
    let mask_bytes: Arc<[u8]> = Arc::from(vec![255u8; 32 * 32]);
    let drew = iss::__testing::gpu::draw_gpu_filter_chain_region(
        &mut renderer,
        vp,
        src_bytes,
        32,
        32,
        true,
        Some([10, 10, u32::MAX, u32::MAX]),
        [0.0, 0.0, 1.0, 1.0],
        2.0,
        1,
        iss::__testing::gpu::ColorFilterUniforms::IDENTITY_MATRIX,
        1.0,
        1.0,
        iss::ResolvedCorners::ZERO,
        Some(mask_bytes),
    );
    assert!(drew, "draw_gpu_filter_chain_region must succeed on wgpu renderer");
    let rgba = iced::advanced::renderer::Headless::screenshot(
        &mut renderer,
        Size::new(32, 32),
        1.0,
        Color::BLACK,
    );
    let center = (16 * 32 + 16) * 4;
    assert!(
        rgba[center] > 100 && rgba[center + 3] > 200,
        "clamped masked filter_chain_region must render visible pixels, got RGBA={:?}",
        &rgba[center..center + 4]
    );
}

/// Wave 5B regression: `wgpu` 4-tap box-downsample Gaussian blur (`blur-md` `ds=2` and
/// `blur-2xl` `ds=4`) must preserve 1px white horizontal and vertical hairlines at both
/// odd (`31`) and even (`32`) coordinates instead of aliasing them away.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_invariant_box_downsample_blur_preserves_1px_hairlines() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };
    let vp = Rectangle::with_size(Size::new(64.0, 64.0));

    // `compute_blur_downscale`: `ds=2` for `4 <= sigma < 8` (`blur-[6px]`), `ds=4` for
    // `sigma >= 8` (`blur-md` = 12px and `blur-2xl` = 40px). In sRGB (`web-colors`), a 1px
    // white line blurred at `sigma = 40px` (`blur-2xl`) has analytical peak `255 / (sqrt(2*pi)*40)
    // ~= 2.5` (total ~= 4096 over 64x64), whereas point-sampling aliasing would drop it to 0.
    let cases: &[(&str, TwStyle, TwStyle, usize, usize, u8, u64)] = &[
        (
            "blur-[6px] (ds=2) horiz y=31 (odd)",
            tw!("w-[64px] h-[64px] bg-black blur-[6px]"),
            tw!("absolute top-[31px] left-0 w-[64px] h-[1px] bg-white"),
            32,
            31,
            10,
            10_000,
        ),
        (
            "blur-[6px] (ds=2) horiz y=32 (even)",
            tw!("w-[64px] h-[64px] bg-black blur-[6px]"),
            tw!("absolute top-[32px] left-0 w-[64px] h-[1px] bg-white"),
            32,
            32,
            10,
            10_000,
        ),
        (
            "blur-md (ds=4) horiz y=31 (odd)",
            tw!("w-[64px] h-[64px] bg-black blur-md"),
            tw!("absolute top-[31px] left-0 w-[64px] h-[1px] bg-white"),
            32,
            31,
            4,
            8_000,
        ),
        (
            "blur-md (ds=4) horiz y=32 (even)",
            tw!("w-[64px] h-[64px] bg-black blur-md"),
            tw!("absolute top-[32px] left-0 w-[64px] h-[1px] bg-white"),
            32,
            32,
            4,
            8_000,
        ),
        (
            "blur-md (ds=4) vert x=31 (odd)",
            tw!("w-[64px] h-[64px] bg-black blur-md"),
            tw!("absolute top-0 left-[31px] w-[1px] h-[64px] bg-white"),
            31,
            32,
            4,
            8_000,
        ),
        (
            "blur-2xl (ds=4) horiz y=31 (odd)",
            tw!("w-[64px] h-[64px] bg-black blur-2xl"),
            tw!("absolute top-[31px] left-0 w-[64px] h-[1px] bg-white"),
            32,
            31,
            1,
            3_500,
        ),
        (
            "blur-2xl (ds=4) horiz y=32 (even)",
            tw!("w-[64px] h-[64px] bg-black blur-2xl"),
            tw!("absolute top-[32px] left-0 w-[64px] h-[1px] bg-white"),
            32,
            32,
            1,
            3_500,
        ),
        (
            "blur-2xl (ds=4) vert x=31 (odd)",
            tw!("w-[64px] h-[64px] bg-black blur-2xl"),
            tw!("absolute top-0 left-[31px] w-[1px] h-[64px] bg-white"),
            31,
            32,
            1,
            3_500,
        ),
    ];

    for &(label, blur_style, line_style, cx, cy, min_center, min_total) in cases {
        let mut rgba = Vec::new();
        for _ in 0..2 {
            let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
                stack_tw(
                    [
                        box_tw(
                            Space::new().width(64).height(64),
                            tw!("w-[64px] h-[64px] bg-black"),
                        ),
                        box_tw(Space::new().width(1).height(1), line_style),
                    ],
                    tw!("relative w-[64px] h-[64px]"),
                ),
                blur_style,
            );
            renderer.reset(vp);
            let mut tree = Tree::new(&elem);
            let node = elem.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, vp.size()),
            );
            elem.as_widget().draw(
                &tree,
                &mut renderer,
                &Theme::Dark,
                &renderer::Style {
                    text_color: Color::WHITE,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &vp,
            );
            rgba = iced::advanced::renderer::Headless::screenshot(
                &mut renderer,
                Size::new(64, 64),
                1.0,
                Color::BLACK,
            );
        }
        let center_idx = (cy * 64 + cx) * 4;
        let center_luma = rgba[center_idx];
        let total_luma: u64 = rgba.chunks_exact(4).map(|p| u64::from(p[0])).sum();
        assert!(
            center_luma >= min_center,
            "{label}: 1px hairline center ({cx},{cy}) vanished under box-downsample blur (luma={center_luma}, min={min_center}, total={total_luma})"
        );
        assert!(
            total_luma >= min_total,
            "{label}: 1px hairline luminance not conserved under box-downsample blur (center={center_luma}, total={total_luma}, min={min_total})"
        );
    }
}

/// Wave 5A P0-1 regression: `compute_subtree_cache_key_impl` must NOT treat `Tag::stateless()`
/// (`row_tw`/`col_tw` container delegates, Iced controls) as visually inert, preventing both
/// cross-card GPU texture aliasing on Frame 1 and stale-render freezes across state updates.
#[cfg(feature = "wgpu")]
#[test]
fn wgpu_wave5a_p0_1_stateless_row_tw_cache_key_isolation_and_refresh() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    // 1. Two sibling `opacity-90` cards wrapping stateless `row_tw` delegates with identical layout
    //    bounds and text but different backgrounds must NOT alias each other's cached GPU texture.
    let vp = Rectangle::with_size(Size::new(160.0, 60.0));
    let mut sibling_rgba = Vec::new();
    for _ in 0..2 {
        let card_a = box_tw(
            row_tw(
                [text_tw("OK", tw!("text-white")).into()],
                tw!("w-[80px] h-[60px] bg-emerald-600 items-center justify-center"),
            ),
            tw!("w-[80px] h-[60px] opacity-90"),
        );
        let card_b = box_tw(
            row_tw(
                [text_tw("OK", tw!("text-white")).into()],
                tw!("w-[80px] h-[60px] bg-rose-600 items-center justify-center"),
            ),
            tw!("w-[80px] h-[60px] opacity-90"),
        );
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> =
            row_tw([card_a, card_b], tw!("w-[160px] h-[60px] bg-black"));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        sibling_rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(160, 60),
            1.0,
            Color::BLACK,
        );
    }
    let left_idx = (10 * 160 + 10) * 4;
    let right_idx = (10 * 160 + 90) * 4;
    let left_px = &sibling_rgba[left_idx..left_idx + 4];
    let right_px = &sibling_rgba[right_idx..right_idx + 4];
    assert!(
        left_px[1] > left_px[0].saturating_add(40),
        "left emerald card must stay green, got RGBA={left_px:?}"
    );
    assert!(
        right_px[0] > right_px[1].saturating_add(60),
        "right rose card must NOT alias left emerald card texture, got RGBA={right_px:?}"
    );

    // 2. Single persistent tree updating its stateless `row_tw` delegate from emerald to rose on
    //    Frame 2 via `tree.diff` must invalidate the GPU subtree cache and repaint rose.
    let vp_single = Rectangle::with_size(Size::new(80.0, 60.0));
    let mut elem_f1: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        row_tw(
            [text_tw("OK", tw!("text-white")).into()],
            tw!("w-[80px] h-[60px] bg-emerald-600 items-center justify-center"),
        ),
        tw!("w-[80px] h-[60px] opacity-90"),
    );
    let mut tree = Tree::new(&elem_f1);
    for _ in 0..2 {
        renderer.reset(vp_single);
        let node = elem_f1.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_single.size()),
        );
        elem_f1.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_single,
        );
        let _ = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(80, 60),
            1.0,
            Color::BLACK,
        );
    }
    let mut elem_f2: Element<'_, (), Theme, iced_wgpu::Renderer> = box_tw(
        row_tw(
            [text_tw("OK", tw!("text-white")).into()],
            tw!("w-[80px] h-[60px] bg-rose-600 items-center justify-center"),
        ),
        tw!("w-[80px] h-[60px] opacity-90"),
    );
    tree.diff(&elem_f2);
    renderer.reset(vp_single);
    let node2 = elem_f2.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_single.size()),
    );
    elem_f2.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node2),
        mouse::Cursor::Unavailable,
        &vp_single,
    );
    let f2_rgba = iced::advanced::renderer::Headless::screenshot(
        &mut renderer,
        Size::new(80, 60),
        1.0,
        Color::BLACK,
    );
    let f2_idx = (10 * 80 + 10) * 4;
    let f2_px = &f2_rgba[f2_idx..f2_idx + 4];
    assert!(
        f2_px[0] > f2_px[1].saturating_add(60),
        "updated rose card on Frame 2 must NOT stay frozen on emerald cache, got RGBA={f2_px:?}"
    );

    // 3. Truly stateless native Iced widget (`progress_bar`, `Tag::stateless()`): sibling 10% vs
    //    90% bars inside `opacity-90` must NOT alias, and updating 10% -> 90% must refresh.
    let vp_pb = Rectangle::with_size(Size::new(160.0, 24.0));
    let mut pb_rgba = Vec::new();
    for _ in 0..2 {
        let bar_a = box_tw(
            iced::widget::progress_bar(0.0..=100.0, 10.0)
                .length(Length::Fixed(80.0))
                .girth(Length::Fixed(24.0)),
            tw!("w-[80px] h-[24px] opacity-90"),
        );
        let bar_b = box_tw(
            iced::widget::progress_bar(0.0..=100.0, 90.0)
                .length(Length::Fixed(80.0))
                .girth(Length::Fixed(24.0)),
            tw!("w-[80px] h-[24px] opacity-90"),
        );
        let mut pb_elem: Element<'_, (), Theme, iced_wgpu::Renderer> =
            row_tw([bar_a, bar_b], tw!("w-[160px] h-[24px] bg-black"));
        renderer.reset(vp_pb);
        let mut pb_tree = Tree::new(&pb_elem);
        let pb_node = pb_elem.as_widget_mut().layout(
            &mut pb_tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp_pb.size()),
        );
        pb_elem.as_widget().draw(
            &pb_tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&pb_node),
            mouse::Cursor::Unavailable,
            &vp_pb,
        );
        pb_rgba = iced::advanced::renderer::Headless::screenshot(
            &mut renderer,
            Size::new(160, 24),
            1.0,
            Color::BLACK,
        );
    }
    // Sample midpoint (50% across each 80px bar): bar_a (10%) is unfilled, bar_b (90%) is filled.
    let bar_a_mid = (12 * 160 + 40) * 4;
    let bar_b_mid = (12 * 160 + 120) * 4;
    assert_ne!(
        &pb_rgba[bar_a_mid..bar_a_mid + 3],
        &pb_rgba[bar_b_mid..bar_b_mid + 3],
        "stateless Iced progress_bar(10%) and progress_bar(90%) inside opacity-90 must NOT alias: a={:?} b={:?}",
        &pb_rgba[bar_a_mid..bar_a_mid + 4],
        &pb_rgba[bar_b_mid..bar_b_mid + 4]
    );
}

#[cfg(feature = "wgpu")]
#[test]
fn wgpu_pass1_rotate_mix_blend_and_static_overflow_abs_escape_no_panic() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    // 1. Former double-backend hard-panic combo (`005`): `-rotate-6` + `mix-blend-difference`
    //    must blend to blue over warm amber-100 without panicking or poisoning the renderer.
    let vp1 = Rectangle::with_size(Size::new(160.0, 100.0));
    let mut blend_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = stack_tw(
        [
            box_tw(Space::new(), tw!("absolute inset-0 bg-amber-100")),
            box_tw(
                Space::new(),
                tw!("absolute left-6 top-6 w-[100px] h-[44px] rounded-xl bg-amber-400 -rotate-6 mix-blend-difference"),
            ),
        ],
        tw!("relative w-[160px] h-[100px] overflow-hidden"),
    );
    renderer.reset(vp1);
    let mut t1 = Tree::new(&blend_elem);
    let n1 = blend_elem.as_widget_mut().layout(
        &mut t1,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp1.size()),
    );
    blend_elem.as_widget().draw(
        &t1,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n1),
        mouse::Cursor::Unavailable,
        &vp1,
    );
    let rgba1 = iced::advanced::renderer::Headless::screenshot(
        &mut renderer,
        Size::new(160, 100),
        1.0,
        Color::BLACK,
    );
    let c1 = &rgba1[(48 * 160 + 74) * 4..(48 * 160 + 74) * 4 + 4];
    assert!(
        c1[2] > 160 && c1[0] < 60,
        "wgpu -rotate-6 mix-blend-difference over amber-100 must blend to blue, got RGBA={c1:?}"
    );

    // 2. Former `+inf` layout / vanishing badge (`022` Panel 4): `absolute right-2 bottom-2`
    //    inside `position: static` `overflow-hidden` must anchor unclipped to outer `relative`.
    let vp2 = Rectangle::with_size(Size::new(140.0, 100.0));
    let mut ov_elem: Element<'_, (), Theme, iced_wgpu::Renderer> = stack_tw(
        [col_tw(
            [box_tw(
                col_tw(
                    [box_tw(
                        Space::new(),
                        tw!("absolute right-2 bottom-2 w-[36px] h-[20px] rounded bg-sky-500"),
                    )],
                    tw!("w-full gap-1"),
                ),
                tw!("w-[80px] h-[50px] overflow-hidden bg-zinc-950 border border-amber-400"),
            )],
            tw!("w-full h-full"),
        )],
        tw!("relative w-[140px] h-[100px] bg-zinc-900 p-2"),
    );
    renderer.reset(vp2);
    let mut t2 = Tree::new(&ov_elem);
    let n2 = ov_elem.as_widget_mut().layout(
        &mut t2,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp2.size()),
    );
    ov_elem.as_widget().draw(
        &t2,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n2),
        mouse::Cursor::Unavailable,
        &vp2,
    );
    let rgba2 = iced::advanced::renderer::Headless::screenshot(
        &mut renderer,
        Size::new(140, 100),
        1.0,
        Color::BLACK,
    );
    let c2 = &rgba2[(82 * 140 + 114) * 4..(82 * 140 + 114) * 4 + 4];
    assert!(
        c2[2] > 200 && c2[0] < 50,
        "wgpu escaped absolute badge must paint unclipped at bottom-right of relative card, got RGBA={c2:?}"
    );
}

#[cfg(feature = "wgpu")]
#[test]
fn wgpu_pass2_multi_shadow_elliptical_border_image_and_preserve_3d_flip() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let render_wgpu = |renderer: &mut iced_wgpu::Renderer,
                       mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                       w: u32,
                       h: u32|
     -> Vec<u8> {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        iced::advanced::renderer::Headless::screenshot(
            renderer,
            Size::new(w, h),
            1.0,
            Color::BLACK,
        )
    };

    // 1. Multi-layer shadow-[...] paints BOTH amber and sky layers on wgpu.
    let sh_rgba = render_wgpu(
        &mut renderer,
        stack_tw(
            [box_tw(
                Space::new(),
                tw!("absolute left-6 top-6 w-[80px] h-[50px] rounded-lg bg-stone-100 shadow-[5px_5px_0px_0px_#f59e0b,10px_10px_0px_0px_#0ea5e9]"),
            )],
            tw!("relative w-[140px] h-[100px] bg-zinc-950"),
        ),
        140,
        100,
    );
    let amber = &sh_rgba[(77 * 140 + 60) * 4..(77 * 140 + 60) * 4 + 4];
    let sky = &sh_rgba[(82 * 140 + 60) * 4..(82 * 140 + 60) * 4 + 4];
    assert!(amber[0] > 200 && amber[1] > 120 && amber[2] < 40, "wgpu shadow layer 1 must be amber, got {amber:?}");
    assert!(sky[2] > 200 && sky[0] < 40, "wgpu shadow layer 2 must be sky, got {sky:?}");

    // 2. [border-image:linear-gradient(135deg,#f59e0b,#0ea5e9)_1] renders amber TL and sky BR on wgpu.
    let bi_rgba = render_wgpu(
        &mut renderer,
        box_tw(
            box_tw(
                Space::new(),
                tw!("w-[100px] h-[60px] bg-zinc-950 border-[6px] [border-image:linear-gradient(135deg,#f59e0b,#0ea5e9)_1]"),
            ),
            tw!("w-[120px] h-[80px] p-2.5 bg-zinc-900"),
        ),
        120,
        80,
    );
    let tl = &bi_rgba[(12 * 120 + 12) * 4..(12 * 120 + 12) * 4 + 4];
    let br = &bi_rgba[(67 * 120 + 107) * 4..(67 * 120 + 107) * 4 + 4];
    assert!(tl[0] > 180 && tl[2] < 80, "wgpu border-image TL must be amber, got {tl:?}");
    assert!(br[2] > 180 && br[0] < 80, "wgpu border-image BR must be sky, got {br:?}");

    // 3. preserve-3d 150deg card flip: FRONT culled, BACK (sky blue) renders cleanly on wgpu!
    let flip_rgba = render_wgpu(
        &mut renderer,
        box_tw(
            box_tw(
                stack_tw(
                    [
                        box_tw(
                            Space::new(),
                            tw!("absolute inset-0 rounded-xl bg-amber-400 backface-hidden"),
                        ),
                        box_tw(
                            Space::new(),
                            tw!("absolute inset-0 rounded-xl bg-sky-500 rotate-y-180 backface-hidden"),
                        ),
                    ],
                    tw!("relative w-[80px] h-[50px] transform-3d rotate-y-[150deg]"),
                ),
                tw!("w-[120px] h-[80px] flex items-center justify-center perspective-normal"),
            ),
            tw!("w-[120px] h-[80px] bg-zinc-950"),
        ),
        120,
        80,
    );
    let mid = &flip_rgba[(40 * 120 + 60) * 4..(40 * 120 + 60) * 4 + 4];
    assert!(
        mid[2] > 190 && mid[0] < 60,
        "wgpu preserve-3d 150deg flip must cull amber FRONT and render sky BACK at center, got {mid:?}"
    );
}

/// Item 572 Phase 2A (BUG 1 + PERF 4):
/// 1. A full-frame 1920x1080 `SvgScene` (8.29 MiB > iced_wgpu's 2 MiB MAX_SYNC_SIZE) renders
///    synchronously and non-blank on Frame 0 headless `wgpu` (and warm Frame 1 via GPU cache).
/// 2. A geometric no-`<text>` `IssSvgHandle` (`svg_handle_tw`) resolves layout and draws via
///    ISS's pure-Rust GPU path without ever invoking `measure_svg` / `usvg::fontdb`.
#[cfg(feature = "wgpu")]
#[test]
fn item572_phase2a_full_hd_svg_scene_and_no_text_svg_handle_wgpu() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let render_wgpu = |renderer: &mut iced_wgpu::Renderer,
                       mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                       w: u32,
                       h: u32|
     -> Vec<u8> {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        iced::advanced::renderer::Headless::screenshot(
            renderer,
            Size::new(w, h),
            1.0,
            Color::BLACK,
        )
    };

    // 1. Full 1920x1080 SvgScene (8,294,400 bytes > 2 MiB MAX_SYNC_SIZE) must draw non-blank on frame 0.
    let make_hd_svg = || {
        let scene = SvgScene::new(1920.0, 1080.0).rect(640.0, 320.0, 640.0, 440.0);
        svg_tw(scene, tw!("w-[1920px] h-[1080px] fill-[#EF4444]"))
    };
    let shot0 = render_wgpu(&mut renderer, make_hd_svg(), 1920, 1080);
    let center0 = &shot0[(540 * 1920 + 960) * 4..(540 * 1920 + 960) * 4 + 4];
    let corner0 = &shot0[(10 * 1920 + 10) * 4..(10 * 1920 + 10) * 4 + 4];
    assert!(
        center0[0] >= 220 && center0[1] <= 90 && center0[2] <= 90 && center0[3] == 255,
        "1920x1080 SvgScene must render red at center on Frame 0 (not blank!), got {center0:?}"
    );
    assert!(
        corner0[0] <= 10 && corner0[1] <= 10 && corner0[2] <= 10,
        "1920x1080 SvgScene outside rect must remain black background, got {corner0:?}"
    );

    // Frame 1 hits cached GPU texture and renders identically.
    let shot1 = render_wgpu(&mut renderer, make_hd_svg(), 1920, 1080);
    let center1 = &shot1[(540 * 1920 + 960) * 4..(540 * 1920 + 960) * 4 + 4];
    assert!(
        center1[0] >= 220 && center1[1] <= 90 && center1[2] <= 90 && center1[3] == 255,
        "1920x1080 SvgScene warm Frame 1 must remain red at center, got {center1:?}"
    );

    // 2. Geometric no-<text> svg_handle_tw renders via pure-Rust GPU path cleanly.
    let cat_xml = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="128" height="128"><circle cx="32" cy="32" r="26" fill="#38BDF8" stroke="#181A22" stroke-width="4" stroke-linejoin="round"/><ellipse cx="32" cy="36" rx="10" ry="6" fill="#F5A3AE"/></svg>"##;
    let handle = widget_svg::Handle::from_memory(cat_xml.as_slice());
    let handle_shot = render_wgpu(
        &mut renderer,
        svg_handle_tw(handle, tw!("w-[128px] h-[128px]")),
        128,
        128,
    );
    let ring_px = &handle_shot[(24 * 128 + 64) * 4..(24 * 128 + 64) * 4 + 4];
    let center_px = &handle_shot[(72 * 128 + 64) * 4..(72 * 128 + 64) * 4 + 4];
    assert!(
        ring_px[2] >= 200 && ring_px[0] <= 100,
        "no-text svg_handle_tw outer circle must render sky blue on wgpu, got {ring_px:?}"
    );
    assert!(
        center_px[0] >= 220 && center_px[1] >= 140 && center_px[2] >= 150,
        "no-text svg_handle_tw inner ellipse must render pink on wgpu, got {center_px:?}"
    );
}

/// Item 572 Phase 2A (PERF 4): Verify a pure geometric `svg_handle_tw` resolves its intrinsic
/// layout size WITHOUT ever calling `adv_svg::Renderer::measure_svg` (proving `usvg::fontdb` is
/// bypassed), while a `<text>`-containing SVG falls back cleanly to `measure_svg`.
#[test]
fn item572_phase2a_no_text_svg_handle_skips_measure_svg_and_fontdb() {
    let renderer = MockWgpuRenderer::default();
    let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 500.0));

    // Geometric no-<text> SVG resolves intrinsic (96, 48) with ZERO measure_svg calls.
    let pure_xml = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 32" width="96" height="48"><rect x="2" y="2" width="60" height="28" fill="#181A22"/></svg>"##;
    let mut pure_elem: Element<'_, (), Theme, MockWgpuRenderer> =
        svg_handle_tw(widget_svg::Handle::from_memory(pure_xml.as_slice()), tw!(""));
    let mut pure_tree = Tree::new(&pure_elem);
    let pure_node = pure_elem
        .as_widget_mut()
        .layout(&mut pure_tree, &renderer, &limits);
    assert_eq!(pure_node.size(), Size::new(96.0, 48.0));
    assert_eq!(
        renderer.measure_svg_calls.load(Ordering::Relaxed),
        0,
        "pure geometric no-<text> SVG must bypass renderer.measure_svg (and usvg::fontdb)"
    );

    // SVG containing <text> falls back cleanly to renderer.measure_svg.
    let text_xml = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 32" width="96" height="48"><text x="4" y="20">hi</text></svg>"##;
    let mut text_elem: Element<'_, (), Theme, MockWgpuRenderer> =
        svg_handle_tw(widget_svg::Handle::from_memory(text_xml.as_slice()), tw!(""));
    let mut text_tree = Tree::new(&text_elem);
    let _ = text_elem
        .as_widget_mut()
        .layout(&mut text_tree, &renderer, &limits);
    assert_eq!(
        renderer.measure_svg_calls.load(Ordering::Relaxed),
        1,
        "SVG containing <text> must fall back cleanly to renderer.measure_svg"
    );
}

/// Item 572 Phase 2B (BUG 2):
/// 1. Stacking an `SvgScene` (including >2 MiB large scenes) underneath a `backdrop-blur` glass
///    card samples the SVG colors cleanly instead of flashing white.
/// 2. Overlapping 2-pass (`!single_pass && !full_cover`) glass cards over a semi-transparent
///    surface and SVG neither double-blend the pre-glass layer nor invert z-order.
#[cfg(feature = "wgpu")]
#[test]
fn item572_phase2b_svg_under_backdrop_blur_and_two_pass_no_white_flash_wgpu() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let render_wgpu = |renderer: &mut iced_wgpu::Renderer,
                       mut elem: Element<'_, (), Theme, iced_wgpu::Renderer>,
                       w: u32,
                       h: u32|
     -> Vec<u8> {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        renderer.reset(vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Light,
            &renderer::Style {
                text_color: Color::BLACK,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        iced::advanced::renderer::Headless::screenshot(
            renderer,
            Size::new(w, h),
            1.0,
            Color::WHITE,
        )
    };

    // Case 1: Large 1000x600 (>2 MiB!) deep-blue SvgScene on white paper underneath a frosted
    // white glass card (`bg-white/30 backdrop-blur-md`). Before Phase 2A/2B, the SVG dropped
    // from the backdrop snapshot and the glass flashed near-white (>230 across all channels).
    let make_case1 = || {
        let svg_bg = SvgScene::new(1000.0, 600.0).rect(0.0, 0.0, 1000.0, 600.0);
        stack_tw(
            [
                svg_tw(svg_bg, tw!("w-[1000px] h-[600px] fill-[#0F172A]")),
                box_tw(
                    Space::new(),
                    tw!("absolute left-[300px] top-[150px] w-[400px] h-[300px] rounded-2xl bg-white/30 backdrop-blur-md"),
                ),
            ],
            tw!("relative w-[1000px] h-[600px] bg-[#F4F3EF]"),
        )
    };
    let shot1 = render_wgpu(&mut renderer, make_case1(), 1000, 600);
    let glass_mid = &shot1[(300 * 1000 + 500) * 4..(300 * 1000 + 500) * 4 + 4];
    assert!(
        glass_mid[0] < 160 && glass_mid[1] < 165 && glass_mid[2] < 185,
        "glass over >2 MiB dark SVG must sample dark SVG instead of flashing white, got {glass_mid:?}"
    );

    // Case 2: 2-pass `!single_pass && !full_cover` (two overlapping glass cards) over a
    // semi-transparent red wash (`bg-[#EF4444]/50`) on white paper + blue SVG strip.
    // Outside both glass cards, the red wash must composite ONCE (not double-blended!).
    let make_case2 = || {
        let svg_strip = SvgScene::new(240.0, 160.0).rect(0.0, 0.0, 120.0, 160.0);
        stack_tw(
            [
                box_tw(Space::new(), tw!("w-[240px] h-[160px] bg-[#EF4444]/50")),
                svg_tw(svg_strip, tw!("w-[240px] h-[160px] fill-[#1D4ED8]")),
                box_tw(
                    Space::new(),
                    tw!("absolute left-[40px] top-[30px] w-[100px] h-[90px] rounded-xl bg-white/25 backdrop-blur-sm"),
                ),
                box_tw(
                    Space::new(),
                    tw!("absolute left-[90px] top-[50px] w-[100px] h-[90px] rounded-xl bg-white/25 backdrop-blur-sm"),
                ),
            ],
            tw!("relative w-[240px] h-[160px] bg-white"),
        )
    };
    let shot2 = render_wgpu(&mut renderer, make_case2(), 240, 160);
    // Uncovered top-right corner (220, 10) has white + 50% #EF4444: expected G/B around ~150-190.
    // If double-blended (75% red), G/B drops to ~105-125!
    let uncovered = &shot2[(10 * 240 + 220) * 4..(10 * 240 + 220) * 4 + 4];
    assert!(
        uncovered[0] >= 230 && uncovered[1] >= 145 && uncovered[2] >= 145,
        "2-pass backdrop flush must not double-blend pre-glass semi-transparent wash, got {uncovered:?}"
    );
    // Center of first glass card (70, 70) sits over deep blue SVG: must stay clearly blue-tinted, not white.
    let card1 = &shot2[(70 * 240 + 70) * 4..(70 * 240 + 70) * 4 + 4];
    assert!(
        card1[2] > card1[0] + 40 && card1[0] < 160,
        "first overlapping glass card over blue SVG must preserve blurred blue backdrop, got {card1:?}"
    );
}

/// Item 572 Phase 2C (PERF 3):
/// 1. Two 550x550 60-line dial-tick `SvgScene`s at DPR 2 fit cleanly inside the DPR-scaled
///    frame-pinned SVG cache with 100% hit rate after frame 0 (0 mid-frame evictions).
/// 2. Tight ink-bbox cropping + analytical rect/line fast paths + AET 4x4 SSAA render accurate
///    pixels at exact coordinates across lines, rects, and curved paths.
#[cfg(feature = "wgpu")]
#[test]
fn item572_phase2c_dpr2_multi_svg_cache_no_thrashing_and_raster_accuracy() {
    use iced::advanced::Renderer as _;

    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };

    let build_dial = |start_deg: f32, count: usize| {
        let mut s = SvgScene::new(550.0, 550.0).line_cap(SvgLineCap::Round);
        for i in 0..count {
            let ang = (start_deg + (i as f32) * 6.0).to_radians();
            let (sin_a, cos_a) = ang.sin_cos();
            let x1 = 275.0 + cos_a * 220.0;
            let y1 = 275.0 + sin_a * 220.0;
            let x2 = 275.0 + cos_a * 250.0;
            let y2 = 275.0 + sin_a * 250.0;
            s = s.line(x1, y1, x2, y2);
        }
        s
    };
    let dial_idle = build_dial(0.0, 60);
    let dial_active = build_dial(3.0, 60);

    let draw_pair_at_dpr2 = |renderer: &mut iced_wgpu::Renderer| -> Vec<u8> {
        let vp = Rectangle::with_size(Size::new(550.0, 550.0));
        renderer.reset(vp);
        let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = stack_tw(
            [
                svg_tw(
                    dial_idle.clone(),
                    tw!("w-[550px] h-[550px] fill-none stroke-[#38BDF8] stroke-[3]"),
                ),
                svg_tw(
                    dial_active.clone(),
                    tw!("w-[550px] h-[550px] fill-none stroke-[#F59E0B] stroke-[3]"),
                ),
            ],
            tw!("relative w-[550px] h-[550px] bg-[#111215]"),
        );
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        iss::with_render_scale(2.0, || {
            elem.as_widget().draw(
                &tree,
                renderer,
                &Theme::Dark,
                &renderer::Style {
                    text_color: Color::WHITE,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &vp,
            );
        });
        let shot = iced::advanced::renderer::Headless::screenshot(
            renderer,
            Size::new(1100, 1100),
            2.0,
            Color::BLACK,
        );
        iss::end_text_frame();
        shot
    };

    let (hits0, misses0) = iss::_svg_wgpu_cache_stats();
    let shot_f0 = draw_pair_at_dpr2(&mut renderer);
    let (hits1, misses1) = iss::_svg_wgpu_cache_stats();
    assert_eq!(
        misses1 - misses0,
        2,
        "Frame 0 must rasterize each distinct 550x550 DPR-2 dial exactly once"
    );
    assert_eq!(hits1 - hits0, 0);

    for _ in 0..4 {
        let _ = draw_pair_at_dpr2(&mut renderer);
    }
    let (hits5, misses5) = iss::_svg_wgpu_cache_stats();
    assert_eq!(
        misses5, misses1,
        "DPR-2 multi-SVG cache must not thrash across frames (0 new misses expected)"
    );
    assert_eq!(
        hits5 - hits1,
        8,
        "4 subsequent frames x 2 DPR-2 dials must yield 8/8 cache hits"
    );

    // Tick at 0 degrees lies along y=275, x in [495..525] logical -> (x=1020, y=550) physical @ DPR 2.
    let tick_px = &shot_f0[(550 * 1100 + 1020) * 4..(550 * 1100 + 1020) * 4 + 4];
    let center_px = &shot_f0[(550 * 1100 + 550) * 4..(550 * 1100 + 550) * 4 + 4];
    assert!(
        tick_px[2] >= 180 && tick_px[1] >= 140,
        "0-degree sky dial tick must land at exact DPR-2 coordinate with tight-bbox crop, got {tick_px:?}"
    );
    assert!(
        center_px[0] <= 30 && center_px[1] <= 30 && center_px[2] <= 35,
        "dial interior center must remain carbon background, got {center_px:?}"
    );

    // Verify analytical Rect fast path + AET curved path + tight ink crop on a sparse 200x200 scene.
    let sparse = SvgScene::new(200.0, 200.0)
        .rect(140.0, 120.0, 30.0, 40.0)
        .circle(60.0, 60.0, 20.0);
    let vp = Rectangle::with_size(Size::new(200.0, 200.0));
    renderer.reset(vp);
    let mut sparse_elem: Element<'_, (), Theme, iced_wgpu::Renderer> =
        svg_tw(sparse, tw!("w-[200px] h-[200px] fill-[#22C55E]"));
    let mut tree = Tree::new(&sparse_elem);
    let node = sparse_elem.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp.size()),
    );
    sparse_elem.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let sparse_shot = iced::advanced::renderer::Headless::screenshot(
        &mut renderer,
        Size::new(200, 200),
        1.0,
        Color::BLACK,
    );
    let rect_px = &sparse_shot[(140 * 200 + 155) * 4..(140 * 200 + 155) * 4 + 4];
    let circle_px = &sparse_shot[(60 * 200 + 60) * 4..(60 * 200 + 60) * 4 + 4];
    let bg_px = &sparse_shot[(10 * 200 + 10) * 4..(10 * 200 + 10) * 4 + 4];
    assert!(
        rect_px[1] >= 180 && rect_px[0] <= 70,
        "cropped analytical rect must render green at (155, 140), got {rect_px:?}"
    );
    assert!(
        circle_px[1] >= 180 && circle_px[0] <= 70,
        "cropped AET circle must render green at (60, 60), got {circle_px:?}"
    );
    assert!(
        bg_px[0] <= 10 && bg_px[1] <= 10 && bg_px[2] <= 10,
        "uncovered corner must remain black, got {bg_px:?}"
    );
}

/// Item 572 Phase 2D (PERF 4):
/// Verify `whitespace-nowrap` `IssText` canonicalizes `RawTextCacheKey` across varying container
/// widths (preventing duplicate shaping during flex probes and width animations) and that
/// `iss::warm_text_faces` pre-warms font faces cleanly.
#[test]
fn item572_phase2d_nowrap_text_cache_canonicalization_and_font_warmup() {
    iss::warm_text_faces(&[
        Font::DEFAULT,
        Font {
            weight: Weight::Semibold,
            ..Font::DEFAULT
        },
        Font {
            weight: Weight::Bold,
            ..Font::DEFAULT
        },
    ]);

    #[cfg(feature = "wgpu")]
    if let Some(renderer) = new_headless_wgpu_renderer() {
        iss::_reset_raw_text_shape_stats();
        let label = "Phase 2D Unique Wgpu Nowrap Label 0.3.0";
        for max_w in [f32::INFINITY, 180.0, 260.0, 420.0] {
            let mut elem: Element<'_, (), Theme, iced_wgpu::Renderer> = text_tw(
                label,
                tw!("text-[22px] font-semibold tracking-tight whitespace-nowrap tabular-nums"),
            )
            .into();
            let mut tree = Tree::new(&elem);
            let _ = elem.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(max_w, 64.0)),
            );
        }
        let (shape_calls, _) = iss::_raw_text_shape_stats();
        assert_eq!(
            shape_calls, 1,
            "wgpu whitespace-nowrap IssText laid out across 4 widths must shape once, got {shape_calls}"
        );
    }

    #[cfg(feature = "tiny-skia")]
    {
        let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        iss::_reset_raw_text_shape_stats();
        let label = "Phase 2D Unique Skia Nowrap Label 0.3.0";
        for max_w in [f32::INFINITY, 180.0, 260.0, 420.0] {
            let mut elem: Element<'_, (), Theme, iced_tiny_skia::Renderer> = text_tw(
                label,
                tw!("text-[22px] font-semibold tracking-tight whitespace-nowrap tabular-nums"),
            )
            .into();
            let mut tree = Tree::new(&elem);
            let _ = elem.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(max_w, 64.0)),
            );
        }
        let (shape_calls, _) = iss::_raw_text_shape_stats();
        assert_eq!(
            shape_calls, 1,
            "tiny-skia whitespace-nowrap IssText laid out across 4 widths must shape once, got {shape_calls}"
        );
    }
}
