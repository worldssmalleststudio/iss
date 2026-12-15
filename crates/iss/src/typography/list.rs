//! CSS list layout, per-item marker overrides, and CSS Counter Styles L3 rendering
//! ([`IssList`] and [`IssListItem`]).

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::{Border, Radius};
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{
    mouse, Background, Color, Element, Event, Length, Pixels, Point, Rectangle, Shadow, Size,
    Vector,
};

use iss_core::{
    ContentValue, CounterStyle, IssStyle, ListStylePosition, NodeStateFlags, PseudoElement,
};

use crate::backgrounds::CachedUrlImage;
use crate::frame_context::{ListScope, ListScopeGuard};
use crate::to_iced_color;
use super::resolve_iced_font;
use super::wrap::measure_str_plain;
use super::ListInsideIndentGuard;

/// Per-`<li>` marker and content-box override metadata inspected by [`IssList`].
#[derive(Debug, Clone, Default)]
pub(crate) struct ListItemOverride {
    pub(crate) counter_style: Option<CounterStyle>,
    pub(crate) list_position: Option<ListStylePosition>,
    pub(crate) marker_color: Option<Color>,
    pub(crate) marker_font: Option<Font>,
    pub(crate) marker_font_size: Option<f32>,
    pub(crate) marker_content: Option<String>,
    /// `[top, right, bottom, left]` border + padding insets on boxed `<li>` elements so
    /// `list-inside` markers paint cleanly inside the item's content box.
    pub(crate) content_insets: [f32; 4],
    pub(crate) has_explicit_width: bool,
}

struct IssListItemState {
    meta: ListItemOverride,
}

/// Transparent list-item wrapper created by [`crate::list_item_tw`] that carries per-`<li>`
/// `list-*` / `marker:*` overrides and content-box insets without bloating `IssBox` or `IssText`.
pub struct IssListItem<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    meta: ListItemOverride,
}

impl<'a, Message, Theme, Renderer> IssListItem<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        child: Element<'a, Message, Theme, Renderer>,
        meta: ListItemOverride,
    ) -> Self {
        Self { child, meta }
    }
}

fn read_list_item_override(tree: &Tree) -> Option<&ListItemOverride> {
    if tree.tag == tree::Tag::of::<IssListItemState>() {
        return Some(&tree.state.downcast_ref::<IssListItemState>().meta);
    }
    if tree.children.len() == 1
        && tree.children[0].tag == tree::Tag::of::<IssListItemState>()
    {
        return Some(&tree.children[0].state.downcast_ref::<IssListItemState>().meta);
    }
    None
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssListItem<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssListItemState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssListItemState {
            meta: self.meta.clone(),
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        if tree.tag == tree::Tag::of::<IssListItemState>() {
            tree.state.downcast_mut::<IssListItemState>().meta = self.meta.clone();
        }
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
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
        self.child.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssListItem<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(item: IssListItem<'a, Message, Theme, Renderer>) -> Self {
        Element::new(item)
    }
}

/// CSS list container supporting CSS Counter Styles L3 (`disc`, `circle`, `square`, `decimal`,
/// `decimal-leading-zero`, `lower-alpha`, `upper-alpha`, `lower-roman`, `upper-roman`,
/// `lower-greek`, `disclosure-open`, `disclosure-closed`, quoted custom strings),
/// `list-image-[url(...)]`, `list-outside`, `list-inside`, per-`<li>` overrides, inherited
/// [`ListScope`] typography, and RTL marker mirroring on both `wgpu` and `tiny-skia`.
pub struct IssList<'a, Message, Theme, Renderer> {
    items: Vec<Element<'a, Message, Theme, Renderer>>,
    counter_style: CounterStyle,
    list_image_source: Option<iss_core::values::ResolvedImageSource>,
    position: ListStylePosition,
    font: Font,
    font_size: f32,
    line_height: f32,
    marker_color: Option<Color>,
    marker_style_src: Option<Box<IssStyle>>,
    list_scope: ListScope,
    gap_y: f32,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> IssList<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        items: Vec<Element<'a, Message, Theme, Renderer>>,
        counter_style: CounterStyle,
        list_image_source: Option<iss_core::values::ResolvedImageSource>,
        position: ListStylePosition,
        font: Font,
        font_size: f32,
        line_height: f32,
        marker_color: Option<Color>,
        marker_style_src: Option<Box<IssStyle>>,
        list_scope: ListScope,
        gap_y: f32,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            items,
            counter_style,
            list_image_source,
            position,
            font,
            font_size,
            line_height,
            marker_color,
            marker_style_src,
            list_scope,
            gap_y,
            width,
            height,
        }
    }

    fn resolve_live_marker(&self) -> (CounterStyle, Font, f32, Option<Color>) {
        let mut cs = self.counter_style.clone();
        let mut font = self.font;
        let mut fsz = self.font_size;
        let mut col = self.marker_color;
        if let Some(ref src) = self.marker_style_src {
            let (ctx, _, _) = crate::selector_ctx::snapshot_current_selector_env_with_theme(
                NodeStateFlags::NONE,
                &[],
                NodeStateFlags::NONE,
                &[],
                false,
                0,
            );
            let vp_w = ctx.viewport_width.unwrap_or(1280.0);
            let vp_h = ctx.viewport_height.unwrap_or(720.0);
            let resolved =
                crate::theme_scope::with_active_theme_and_tokens(vp_w, vp_h, |tokens, themes| {
                    let mut eval_ctx = iss_core::EvalCtx::from_selector_ctx(&ctx)
                        .with_pseudo(PseudoElement::Marker);
                    if !themes.is_empty() {
                        eval_ctx.themes = themes;
                    }
                    if let Some(t) = tokens {
                        eval_ctx = eval_ctx.with_token_table(t);
                    }
                    iss_core::evaluate_pseudo(&src.as_style_ref(), &eval_ctx)
                });
            if let Some(ms) = resolved {
                let msr = ms.as_style_ref();
                if let Some(mc) = msr.resolved_text_color(None) {
                    col = Some(to_iced_color(mc));
                }
                if let Some(mf) = resolve_iced_font(&msr) {
                    font = mf;
                }
                if let Some(msz) = msr.font_size() {
                    fsz = msz;
                }
                if msr.content_value() == Some(ContentValue::Text)
                    && let Some(content) = msr.content_str()
                {
                    cs = CounterStyle::CustomString(iss_core::storage::CowStr::from_owned(
                        content.to_owned(),
                    ));
                }
            }
        }
        (cs, font, fsz, col)
    }
}

struct PerItemMarker<P: Paragraph> {
    counter: CounterStyle,
    suppress_image: bool,
    position: ListStylePosition,
    font_size: f32,
    color: Option<Color>,
    content_insets: [f32; 4],
    shaped: Option<(f32, P)>,
    is_flush_string: bool,
}

struct IssListState<P: Paragraph> {
    markers: Vec<PerItemMarker<P>>,
    marker_image: Option<CachedUrlImage>,
    marker_image_size: (f32, f32),
}

impl<P: Paragraph> Default for IssListState<P> {
    fn default() -> Self {
        Self {
            markers: Vec::new(),
            marker_image: None,
            marker_image_size: (0.0, 0.0),
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssList<'a, Message, Theme, Renderer>
where
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssListState<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssListState::<Renderer::Paragraph>::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.items);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _scope_guard = ListScopeGuard::push(self.list_scope);
        let limits = limits.width(self.width).height(self.height);
        let max_w = limits.max().width;
        let is_rtl = crate::selector_ctx::is_current_direction_rtl();
        let lh = adv_text::LineHeight::Absolute(Pixels(self.line_height));

        let (base_counter, base_font, base_font_size, base_marker_color) =
            self.resolve_live_marker();

        let list_state = tree
            .state
            .downcast_mut::<IssListState<Renderer::Paragraph>>();
        list_state.markers.clear();
        list_state.markers.reserve(self.items.len());
        list_state.marker_image = self
            .list_image_source
            .as_ref()
            .and_then(crate::backgrounds::load_resolved_image_cached);
        list_state.marker_image_size = if let Some(ref img) = list_state.marker_image {
            // Preserve intrinsic pixel dimensions for standard icon markers (>= 8px, e.g. 8x8 SVG),
            // downscaling oversized images to fit line height while scaling tiny (< 8px) tile markers
            // up to ~0.85em for legibility.
            let max_side = self.line_height.max(base_font_size).max(8.0);
            let iw = (img.width as f32).max(1.0);
            let ih = (img.height as f32).max(1.0);
            let scale = if iw < 8.0 && ih < 8.0 {
                let target = (base_font_size * 0.85)
                    .clamp(6.0, self.line_height.max(6.0))
                    .round();
                (target / iw).min(target / ih)
            } else {
                (max_side / iw).min(max_side / ih).min(1.0)
            };
            ((iw * scale).max(1.0).round(), (ih * scale).max(1.0).round())
        } else {
            (0.0, 0.0)
        };
        let has_img_marker = list_state.marker_image.is_some();
        let img_marker_w = list_state.marker_image_size.0;

        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.items.len());
        let mut cur_y: f32 = 0.0;
        let mut max_child_w: f32 = 0.0;

        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        for i in 0..n {
            let _sel_guard = need_sel.then(|| {
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, i)),
                )
            });
            let item_ov = read_list_item_override(&tree.children[i]).cloned();
            let eff_counter = if let Some(ref ov) = item_ov {
                if let Some(ref content) = ov.marker_content {
                    CounterStyle::CustomString(iss_core::storage::CowStr::from_owned(
                        content.clone(),
                    ))
                } else if let Some(ref cs) = ov.counter_style {
                    cs.clone()
                } else {
                    base_counter.clone()
                }
            } else {
                base_counter.clone()
            };
            let eff_pos = item_ov
                .as_ref()
                .and_then(|ov| ov.list_position)
                .unwrap_or(self.position);
            let eff_font = item_ov
                .as_ref()
                .and_then(|ov| ov.marker_font)
                .unwrap_or(base_font);
            let eff_font_size = item_ov
                .as_ref()
                .and_then(|ov| ov.marker_font_size)
                .unwrap_or(base_font_size);
            let eff_color = item_ov
                .as_ref()
                .and_then(|ov| ov.marker_color)
                .or(base_marker_color);
            let content_insets = item_ov.as_ref().map_or([0.0; 4], |ov| ov.content_insets);
            let has_explicit_w = item_ov.as_ref().is_some_and(|ov| ov.has_explicit_width);

            let is_flush_string = matches!(eff_counter, CounterStyle::CustomString(_));
            let suppress_img = item_ov
                .as_ref()
                .is_some_and(|ov| matches!(ov.counter_style, Some(CounterStyle::None)));
            let shaped_marker = if (has_img_marker && !suppress_img)
                || eff_counter.is_symbolic_shape()
                || matches!(eff_counter, CounterStyle::None)
            {
                None
            } else {
                eff_counter.format_marker(i, is_rtl).map(|m| {
                    measure_str_plain::<Renderer::Paragraph>(&m, eff_font, eff_font_size, lh)
                })
            };

            let inside_ind = if eff_pos == ListStylePosition::Inside {
                if has_img_marker && !suppress_img {
                    (img_marker_w + eff_font_size * 0.35).ceil()
                } else {
                    match eff_counter {
                        CounterStyle::None => 0.0,
                        CounterStyle::Disc | CounterStyle::Circle | CounterStyle::Square => {
                            let d = (eff_font_size * 0.36).max(3.0).round();
                            (d + eff_font_size * 0.95).round()
                        }
                        _ => shaped_marker.as_ref().map_or(0.0, |(mw, _)| {
                            let gap = if is_flush_string {
                                0.0
                            } else {
                                eff_font_size * 0.32
                            };
                            (*mw + gap).ceil()
                        }),
                    }
                }
            } else {
                0.0
            };

            list_state.markers.push(PerItemMarker {
                counter: eff_counter,
                suppress_image: suppress_img,
                position: eff_pos,
                font_size: eff_font_size,
                color: eff_color,
                content_insets,
                shaped: shaped_marker,
                is_flush_string,
            });

            let _guard = if inside_ind > 0.0 {
                Some(ListInsideIndentGuard::push(inside_ind))
            } else {
                None
            };
            // CSS `display: list-item` is a block-level box: auto-width items fill the list's
            // finite available width cleanly (so boxed `<li>` badges and RTL items span 100%).
            let min_w = if max_w.is_finite() && !has_explicit_w {
                max_w
            } else {
                0.0
            };
            let child_limits =
                layout::Limits::new(Size::new(min_w, 0.0), Size::new(max_w, f32::INFINITY));
            let node = self.items[i]
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &child_limits);
            let sz = node.size();
            max_child_w = max_child_w.max(sz.width);
            nodes.push(node.move_to(Point::new(0.0, cur_y)));
            cur_y += sz.height;
            if i + 1 < n {
                cur_y += self.gap_y;
            }
        }

        let resolved = limits.resolve(self.width, self.height, Size::new(max_child_w, cur_y));
        layout::Node::with_children(resolved, nodes)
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
        let _scope_guard = ListScopeGuard::push(self.list_scope);
        let list_state = tree
            .state
            .downcast_ref::<IssListState<Renderer::Paragraph>>();
        let item_defaults = if let Some(c) = self.list_scope.text_color {
            renderer::Style { text_color: c }
        } else {
            *style
        };

        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        for (i, ((child, child_tree), child_layout)) in self
            .items
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
        {
            let _sel_guard = need_sel.then(|| {
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, i)),
                )
            });
            let cb = child_layout.bounds();
            let is_rtl = crate::selector_ctx::is_current_direction_rtl();
            let marker = list_state.markers.get(i);
            let is_inside = marker.is_some_and(|m| m.position == ListStylePosition::Inside);

            let draw_marker = |renderer: &mut Renderer| {
                let Some(m) = marker else {
                    return;
                };
                let marker_col = m.color.unwrap_or(item_defaults.text_color);
                let eff_font_size = m.font_size;
                // For `list-inside`, offset into `<li>`'s content box (past border + padding).
                let [in_t, in_r, _, in_l] = if is_inside {
                    m.content_insets
                } else {
                    [0.0; 4]
                };
                let content_x = cb.x + in_l;
                let content_y = cb.y + in_t;
                let content_right = cb.x + cb.width - in_r;

                if !m.suppress_image
                    && let Some(ref img) = list_state.marker_image
                {
                    let (mw, mh) = list_state.marker_image_size;
                    let item_lh = cb.height.min(self.line_height).max(mh);
                    let my = content_y + ((item_lh - mh) * 0.5).round();
                    let mx = match (m.position, is_rtl) {
                        (ListStylePosition::Outside, false) => {
                            (content_x - mw - eff_font_size * 0.35).round()
                        }
                        (ListStylePosition::Inside, false) => content_x.round(),
                        (ListStylePosition::Outside, true) => {
                            (content_right + eff_font_size * 0.35).round()
                        }
                        (ListStylePosition::Inside, true) => (content_right - mw).round(),
                    };
                    renderer.draw_image(
                        adv_image::Image::new(img.handle.clone())
                            .filter_method(adv_image::FilterMethod::Linear)
                            .snap(true),
                        Rectangle {
                            x: mx,
                            y: my,
                            width: mw,
                            height: mh,
                        },
                        *viewport,
                    );
                    return;
                }
                if matches!(m.counter, CounterStyle::None) {
                    return;
                }

                match m.counter {
                    CounterStyle::None => {}
                    CounterStyle::Disc | CounterStyle::Circle | CounterStyle::Square => {
                        let d = (eff_font_size * 0.36).max(3.0).round();
                        let cy = content_y + (self.line_height * 0.5).round() - (d * 0.5).floor();
                        let mx = match (m.position, is_rtl) {
                            (ListStylePosition::Outside, false) => {
                                (content_x - d - eff_font_size * 0.55).round()
                            }
                            (ListStylePosition::Inside, false) => {
                                (content_x + eff_font_size * 0.20).round()
                            }
                            (ListStylePosition::Outside, true) => {
                                (content_right + eff_font_size * 0.55).round()
                            }
                            (ListStylePosition::Inside, true) => {
                                (content_right - eff_font_size * 0.20 - d).round()
                            }
                        };
                        let (bg, border) = match m.counter {
                            CounterStyle::Disc => (
                                Background::Color(marker_col),
                                Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: Radius::from(d * 0.5),
                                },
                            ),
                            CounterStyle::Circle => (
                                Background::Color(Color::TRANSPARENT),
                                Border {
                                    color: marker_col,
                                    width: 1.0,
                                    radius: Radius::from(d * 0.5),
                                },
                            ),
                            CounterStyle::Square => (
                                Background::Color(marker_col),
                                Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: Radius::from(0.0),
                                },
                            ),
                            _ => unreachable!(),
                        };
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: mx,
                                    y: cy,
                                    width: d,
                                    height: d,
                                },
                                border,
                                shadow: Shadow::default(),
                                snap: false,
                            },
                            bg,
                        );
                    }
                    _ => {
                        if let Some((mw, ref para)) = m.shaped {
                            let gap = if m.is_flush_string {
                                0.0
                            } else {
                                eff_font_size * 0.30
                            };
                            let mx = match (m.position, is_rtl) {
                                (ListStylePosition::Outside, false) => {
                                    (content_x - mw - gap).round()
                                }
                                (ListStylePosition::Inside, false) => content_x.round(),
                                (ListStylePosition::Outside, true) => {
                                    (content_right + gap).round()
                                }
                                (ListStylePosition::Inside, true) => (content_right - mw).round(),
                            };
                            renderer.fill_paragraph(
                                para,
                                Point::new(mx, content_y),
                                marker_col,
                                *viewport,
                            );
                        }
                    }
                }
            };

            if !is_inside {
                draw_marker(renderer);
            }
            child.as_widget().draw(
                child_tree,
                renderer,
                theme,
                &item_defaults,
                child_layout,
                cursor,
                viewport,
            );
            if is_inside {
                // Paint inside markers in their own layer above `<li>`'s background box so boxed
                // `list-inside` items never cover their own bullet/counter marker.
                renderer.with_layer(*viewport, |r| {
                    draw_marker(r);
                });
            }
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _scope_guard = ListScopeGuard::push(self.list_scope);
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        operation.traverse(&mut |operation| {
            for (i, ((child, child_tree), child_layout)) in self
                .items
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, i)),
                    )
                });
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
        let _scope_guard = ListScopeGuard::push(self.list_scope);
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let count = n.min(tree.children.len()).min(layout.children().len());
        for i in (0..count).rev() {
            let _sel_guard = need_sel.then(|| {
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, i)),
                )
            });
            self.items[i].as_widget_mut().update(
                &mut tree.children[i],
                event,
                layout.child(i),
                cursor,
                renderer,
                clipboard,
                shell,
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
        let _scope_guard = ListScopeGuard::push(self.list_scope);
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let count = n.min(tree.children.len()).min(layout.children().len());
        for i in (0..count).rev() {
            let _sel_guard = need_sel.then(|| {
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, i)),
                )
            });
            let inter = self.items[i].as_widget().mouse_interaction(
                &tree.children[i],
                layout.child(i),
                cursor,
                viewport,
                renderer,
            );
            if inter != mouse::Interaction::None {
                return inter;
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
        let _scope_guard = ListScopeGuard::push(self.list_scope);
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        if !need_sel {
            return overlay::from_children(
                &mut self.items,
                tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        let overlays: Vec<overlay::Element<'b, Message, Theme, Renderer>> = self
            .items
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
            .filter_map(|(i, ((child, child_tree), child_layout))| {
                let _sel_guard = crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, i)),
                );
                child.as_widget_mut().overlay(
                    child_tree,
                    child_layout,
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect();
        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssList<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'a,
{
    fn from(list: IssList<'a, Message, Theme, Renderer>) -> Self {
        Element::new(list)
    }
}
