//! Multi-line inline box decoration widget ([`IssBoxDecoration`]) and shared
//! [`InlineDecorationStyle`] fragment surface painter for `box-decoration-clone` / `box-decoration-slice`.

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{
    mouse, Background, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow, Size,
    Vector,
};

use iss_core::values::{BackgroundStack, BoxShadowList};
use iss_core::{
    AuthoredCorners, BgClip, BorderStyle, BoxDecorationBreak, ResolvedEllipticalCorners, StyleRef,
    TextAlign,
};

use crate::decorators::corners_to_radius;
use crate::{to_iced_color, to_iced_shadow};

/// Shared per-fragment surface decoration style used by both [`IssBoxDecoration`]
/// (`inline_box_tw`) and inline-decorated [`crate::IssText`] (`text_tw` with
/// `inline` / `box-decoration-clone` / `box-decoration-slice`).
#[derive(Debug, Clone)]
pub(crate) struct InlineDecorationStyle {
    pub mode: BoxDecorationBreak,
    pub padding: [f32; 4],       // [top, right, bottom, left]
    pub border_widths: [f32; 4], // [top, right, bottom, left]
    pub border_colors: [Color; 4],
    pub border_style: BorderStyle,
    pub border_radius: AuthoredCorners, // [tl, tr, br, bl]
    pub background: Option<Color>,
    pub bg_layers: BackgroundStack,
    pub bg_clip: BgClip,
    pub box_shadows: BoxShadowList,
    pub shadow: Shadow,
    pub opacity: f32,
}

impl InlineDecorationStyle {
    /// Extracts complete inline box decoration styling from a resolved [`StyleRef`], preserving
    /// gradients (`bg-linear-*` / `bg-[...]`), border styles (`border-dashed` / `dotted` / `double`),
    /// per-side widths/colors, corner radii, and multi-layer box shadows.
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        // Resolve against the live viewport/container/scheme env (not 1280x720 defaults).
        let computed = crate::frame_context::compute_style_live(style, None);
        let mode = style
            .box_decoration_break()
            .unwrap_or(BoxDecorationBreak::Slice);
        let opacity = style.opacity().unwrap_or(1.0);
        let background = style.resolved_bg(None).map(to_iced_color);
        let bg_layers = computed.surface.background_layers.clone();
        let bg_clip = computed.surface.background_clip;
        let border_widths = style.resolved_border_widths();
        let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
        let border_colors = [
            computed.surface.border_colors.top,
            computed.surface.border_colors.right,
            computed.surface.border_colors.bottom,
            computed.surface.border_colors.left,
        ]
        .map(|c| {
            let eff = if (opacity - 1.0).abs() > 1e-4 {
                c.with_opacity(opacity)
            } else {
                c
            };
            to_iced_color(eff)
        });
        let border_radius = style.authored_border_radius();
        let box_shadows = computed.surface.box_shadows.clone();
        let shadow = style
            .shadow()
            .map(|sh| to_iced_shadow(sh, style.opacity()))
            .unwrap_or_default();

        Self {
            mode,
            padding: style.resolved_padding(),
            border_widths,
            border_colors,
            border_style,
            border_radius,
            background,
            bg_layers,
            bg_clip,
            box_shadows,
            shadow,
            opacity,
        }
    }

    /// Computes `(pad_left, pad_right, bw_left, bw_right, corner_radii)` for fragment `idx` of `total`.
    pub(crate) fn fragment_edges(
        &self,
        idx: usize,
        total: usize,
    ) -> (f32, f32, f32, f32, AuthoredCorners) {
        let [_pt, pr, _pb, pl] = self.padding;
        let [_bt, br, _bb, bl] = self.border_widths;
        let [tl, tr, br_r, bl_r] = self.border_radius.as_authored_raw();

        if self.mode == BoxDecorationBreak::Clone || total <= 1 {
            return (pl, pr, bl, br, self.border_radius);
        }

        let is_first = idx == 0;
        let is_last = idx + 1 == total;
        let eff_pl = if is_first { pl } else { 0.0 };
        let eff_pr = if is_last { pr } else { 0.0 };
        let eff_bl = if is_first { bl } else { 0.0 };
        let eff_br = if is_last { br } else { 0.0 };
        let eff_rad = AuthoredCorners::from_raw_authored([
            if is_first { tl } else { 0.0 },
            if is_last { tr } else { 0.0 },
            if is_last { br_r } else { 0.0 },
            if is_first { bl_r } else { 0.0 },
        ]);
        (eff_pl, eff_pr, eff_bl, eff_br, eff_rad)
    }

    /// Paints all line fragment boxes (Pass 1, strictly behind text glyphs) via ISS's unified
    /// shadow, background/gradient, and border painters on both `wgpu` and `tiny-skia`.
    pub(crate) fn draw_fragments<Renderer>(
        &self,
        renderer: &mut Renderer,
        fragments: &[(Rectangle, [f32; 4], AuthoredCorners)],
        viewport: &Rectangle,
    ) where
        Renderer: iced::advanced::Renderer + 'static,
    {
        if fragments.is_empty() {
            return;
        }
        #[cfg(feature = "wgpu")]
        if let Some(wgpu_r) = crate::backend::downcast_wgpu_mut(renderer) {
            self.draw_fragments_image_renderer(wgpu_r, fragments, viewport);
            return;
        }
        #[cfg(feature = "tiny-skia")]
        if let Some(skia_r) = crate::backend::downcast_skia_mut(renderer) {
            self.draw_fragments_image_renderer(skia_r, fragments, viewport);
            return;
        }
        self.draw_fragments_fallback(renderer, fragments);
    }

    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    fn draw_fragments_image_renderer<R>(
        &self,
        renderer: &mut R,
        fragments: &[(Rectangle, [f32; 4], AuthoredCorners)],
        viewport: &Rectangle,
    ) where
        R: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let total = fragments.len();
        let is_slice = self.mode == BoxDecorationBreak::Slice && total > 1;
        let total_strip_w: f32 = if is_slice {
            fragments.iter().map(|(b, _, _)| b.width.max(0.0)).sum()
        } else {
            0.0
        };
        let outer_shadows = if crate::effects::needs_custom_outer_shadow(&self.box_shadows) {
            crate::effects::shadows::resolve_outer_shadow_layers(&self.box_shadows, self.opacity)
        } else {
            Vec::new()
        };
        let fallback_shadow = if outer_shadows.is_empty() {
            self.shadow
        } else {
            Shadow::default()
        };
        let [pt, pr, pb, pl] = self.padding;
        let mut slice_offset_x = 0.0_f32;

        for (idx, &(bounds, bw, rad)) in fragments.iter().enumerate() {
            if bounds.width <= 0.0 || bounds.height <= 0.0 {
                continue;
            }
            let circular = rad.resolve(bounds.width, bounds.height);
            let ellip = ResolvedEllipticalCorners::from_circular(circular)
                .clamp_for_size(bounds.width, bounds.height);

            if !outer_shadows.is_empty() {
                crate::effects::shadows::draw_outer_shadows(
                    renderer,
                    bounds,
                    ellip,
                    &outer_shadows,
                );
            }

            let origin_override = if is_slice && !self.bg_layers.is_empty() && total_strip_w > 0.0 {
                Some(Rectangle {
                    x: bounds.x - slice_offset_x,
                    y: bounds.y,
                    width: total_strip_w,
                    height: bounds.height,
                })
            } else {
                None
            };

            let frag_pad = Padding {
                top: pt,
                right: if !is_slice || idx + 1 == total { pr } else { 0.0 },
                bottom: pb,
                left: if !is_slice || idx == 0 { pl } else { 0.0 },
            };

            if self.background.is_some()
                || !self.bg_layers.is_empty()
                || fallback_shadow.color.a > 0.0
            {
                crate::backgrounds::draw_background_with_origin(
                    renderer,
                    bounds,
                    *viewport,
                    None,
                    bw,
                    frag_pad,
                    ellip,
                    self.background,
                    self.bg_clip,
                    fallback_shadow,
                    &self.bg_layers,
                    self.opacity,
                    origin_override,
                );
            }

            if bw.iter().any(|&w| w > 0.0) {
                crate::borders::draw_borders(
                    renderer,
                    bounds,
                    bw,
                    self.border_colors,
                    ellip,
                    iss_core::BorderStyles::uniform(self.border_style),
                    viewport,
                );
            }

            slice_offset_x += bounds.width.max(0.0);
        }
    }

    fn draw_fragments_fallback<Renderer>(
        &self,
        renderer: &mut Renderer,
        fragments: &[(Rectangle, [f32; 4], AuthoredCorners)],
    ) where
        Renderer: iced::advanced::Renderer,
    {
        for &(bounds, bw, rad) in fragments {
            if bounds.width <= 0.0 || bounds.height <= 0.0 {
                continue;
            }
            let radius = rad.resolve(bounds.width, bounds.height);
            let max_bw = bw[0].max(bw[1]).max(bw[2]).max(bw[3]);
            if self.background.is_some()
                || (max_bw > 0.0 && self.border_colors[0].a > 0.0)
                || self.shadow.color.a > 0.0
            {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: if max_bw > 0.0 {
                                self.border_colors[0]
                            } else {
                                Color::TRANSPARENT
                            },
                            width: max_bw,
                            radius: corners_to_radius(radius),
                        },
                        shadow: self.shadow,
                        snap: false,
                    },
                    self.background
                        .map(Background::Color)
                        .unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }
        }
    }
}

/// Widget tree tag for [`IssBoxDecoration`] so parent containers route through [`crate::iss_box::IssBox`].
pub(crate) struct IssBoxDecorationTag;

/// Multi-line inline box decoration widget implementing CSS `box-decoration-break: clone | slice`
/// (`box-decoration-clone` / `box-decoration-slice`).
///
/// Renders each wrapped/explicit line fragment with per-fragment padding, solid/gradient
/// background, solid/dashed/dotted/double borders, shadows, and corner radii matching CSS inline
/// fragment box decoration rules.
pub struct IssBoxDecoration<'a, Message, Theme, Renderer> {
    lines: Vec<Element<'a, Message, Theme, Renderer>>,
    deco: InlineDecorationStyle,
    line_height: f32,
    content_height: f32,
    text_align: TextAlign,
    width: Length,
}

impl<'a, Message, Theme, Renderer> IssBoxDecoration<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        lines: Vec<Element<'a, Message, Theme, Renderer>>,
        mode: BoxDecorationBreak,
        padding: [f32; 4],
        border_widths: [f32; 4],
        border_color: Color,
        border_radius: AuthoredCorners,
        background: Option<Color>,
        shadow: Shadow,
        line_height: f32,
        content_height: f32,
        text_align: TextAlign,
        width: Length,
    ) -> Self {
        Self {
            lines,
            deco: InlineDecorationStyle {
                mode,
                padding,
                border_widths,
                border_colors: [border_color; 4],
                border_style: BorderStyle::Solid,
                border_radius,
                background,
                bg_layers: BackgroundStack::EMPTY,
                bg_clip: BgClip::Border,
                box_shadows: BoxShadowList::EMPTY,
                shadow,
                opacity: 1.0,
            },
            line_height: line_height.max(1.0),
            content_height: content_height.max(1.0),
            text_align,
            width,
        }
    }

    pub(crate) fn from_decoration(
        lines: Vec<Element<'a, Message, Theme, Renderer>>,
        deco: InlineDecorationStyle,
        line_height: f32,
        content_height: f32,
        text_align: TextAlign,
        width: Length,
    ) -> Self {
        Self {
            lines,
            deco,
            line_height: line_height.max(1.0),
            content_height: content_height.max(1.0),
            text_align,
            width,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBoxDecoration<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssBoxDecorationTag>()
    }

    fn children(&self) -> Vec<Tree> {
        self.lines.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.lines);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let total = self.lines.len();
        if total == 0 {
            let size = limits.resolve(self.width, Length::Shrink, Size::ZERO);
            return layout::Node::new(size);
        }

        let mut raw_nodes: Vec<layout::Node> = Vec::with_capacity(total);
        let mut frag_widths: Vec<f32> = Vec::with_capacity(total);
        let mut max_w: f32 = 0.0;

        for i in 0..total {
            let (pl, pr, bl, br, _) = self.deco.fragment_edges(i, total);
            // The fragment's padding + border occupy the line box horizontally, so its content
            // may only use the remaining inline space.
            let avail_w = (limits.max().width - (pl + pr + bl + br)).max(0.0);
            let loose = layout::Limits::new(Size::ZERO, Size::new(avail_w, self.line_height));
            let node = self.lines[i]
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &loose);
            let (pl, pr, bl, br, _) = self.deco.fragment_edges(i, total);
            let fw = bl + pl + node.size().width + pr + br;
            max_w = max_w.max(fw);
            frag_widths.push(fw);
            raw_nodes.push(node);
        }

        let total_h = (total as f32) * self.line_height;
        let resolved_w = limits
            .resolve(self.width, Length::Shrink, Size::new(max_w, total_h))
            .width;
        // Preserve unclamped intrinsic multi-line height so flex/grid alignment (`items-center`)
        // centers overflowing multi-line inline blocks symmetrically rather than pinning to y=0.
        let resolved = Size::new(resolved_w, total_h);

        let mut positioned: Vec<layout::Node> = Vec::with_capacity(total);
        for (i, node) in raw_nodes.into_iter().enumerate() {
            let (pl, _pr, bl, _br, _) = self.deco.fragment_edges(i, total);
            let fw = frag_widths[i];
            // `start` / `end` follow the writing direction: they flip in RTL.
            let rtl = crate::selector_ctx::is_current_direction_rtl();
            let box_x = match self.text_align {
                TextAlign::Left | TextAlign::Justify => 0.0,
                TextAlign::Start if !rtl => 0.0,
                TextAlign::End if rtl => 0.0,
                TextAlign::Center => ((resolved.width - fw) * 0.5).round().max(0.0),
                TextAlign::Right | TextAlign::Start | TextAlign::End => {
                    (resolved.width - fw).round().max(0.0)
                }
            };
            let y = (i as f32) * self.line_height;
            positioned.push(node.move_to(Point::new(box_x + bl + pl, y)));
        }

        layout::Node::with_children(resolved, positioned)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((child, child_tree), child_layout) in self
                .lines
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        for ((child, child_tree), child_layout) in self
            .lines
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                child_tree,
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let total = self.lines.len();
        let [pt, _pr, pb, _pl] = self.deco.padding;
        let [bt, _br, bb, _bl] = self.deco.border_widths;
        let deco_h = self.content_height + pt + pb + bt + bb;
        let content_offset_y = ((self.line_height - self.content_height) * 0.5).floor();
        let deco_offset_y = content_offset_y - pt - bt;

        // Pass 1: Paint all fragment backgrounds, gradients, shadows, and borders strictly behind
        // text glyphs so tight vertical padding never clips adjacent lines' descenders.
        let mut fragments: Vec<(Rectangle, [f32; 4], AuthoredCorners)> = Vec::with_capacity(total);
        for (i, child_layout) in layout.children().enumerate() {
            let (pl, pr, bl, br, rad) = self.deco.fragment_edges(i, total);
            let tb = child_layout.bounds();
            let frag_bounds = Rectangle {
                x: (tb.x - bl - pl).round(),
                y: (tb.y + deco_offset_y).round(),
                width: (bl + pl + tb.width + pr + br).round(),
                height: deco_h.round(),
            };
            fragments.push((frag_bounds, [bt, br, bb, bl], rad));
        }
        self.deco.draw_fragments(renderer, &fragments, viewport);

        // Pass 2: Paint all text glyphs on top.
        for ((child, child_tree), child_layout) in self
            .lines
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            child.as_widget().draw(
                child_tree,
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        for ((child, child_tree), child_layout) in self
            .lines
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            let interaction = child.as_widget().mouse_interaction(
                child_tree,
                child_layout,
                cursor,
                viewport,
                renderer,
            );
            if interaction != mouse::Interaction::None {
                return interaction;
            }
        }
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.lines, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssBoxDecoration<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'static,
{
    fn from(deco: IssBoxDecoration<'a, Message, Theme, Renderer>) -> Self {
        Element::new(deco)
    }
}
