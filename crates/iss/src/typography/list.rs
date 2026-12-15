//! CSS list layout and marker rendering ([`IssList`]).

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
    ContentValue, IssStyle, ListStylePosition, ListStyleType, NodeStateFlags, PseudoElement,
};

use crate::backgrounds::CachedUrlImage;
use crate::to_iced_color;
use super::resolve_iced_font;
use super::wrap::measure_str_plain;
use super::ListInsideIndentGuard;

/// CSS list container supporting `list-disc`, `list-decimal`, `list-[...]`, `list-image-[url(...)]`,
/// `list-image-none`, `list-outside`, `list-inside`, and RTL marker mirroring on both `wgpu` and `tiny-skia`.
pub struct IssList<'a, Message, Theme, Renderer> {
    items: Vec<Element<'a, Message, Theme, Renderer>>,
    list_type: ListStyleType,
    custom_marker: String,
    list_image_source: Option<iss_core::values::ResolvedImageSource>,
    position: ListStylePosition,
    font: Font,
    font_size: f32,
    line_height: f32,
    marker_color: Option<Color>,
    marker_style_src: Option<Box<IssStyle>>,
    gap_y: f32,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> IssList<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        items: Vec<Element<'a, Message, Theme, Renderer>>,
        list_type: ListStyleType,
        custom_marker: String,
        list_image_source: Option<iss_core::values::ResolvedImageSource>,
        position: ListStylePosition,
        font: Font,
        font_size: f32,
        line_height: f32,
        marker_color: Option<Color>,
        marker_style_src: Option<Box<IssStyle>>,
        gap_y: f32,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            items,
            list_type,
            custom_marker,
            list_image_source,
            position,
            font,
            font_size,
            line_height,
            marker_color,
            marker_style_src,
            gap_y,
            width,
            height,
        }
    }

    fn resolve_live_marker(&self) -> (ListStyleType, String, Font, f32, Option<Color>) {
        let mut lt = self.list_type;
        let mut cm = self.custom_marker.clone();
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
                if msr.content_value() == Some(ContentValue::Text) {
                    if let Some(cs) = msr.content_str() {
                        lt = ListStyleType::Custom;
                        cm = cs.to_owned();
                    }
                }
            }
        }
        (lt, cm, font, fsz, col)
    }

    fn marker_text_for(list_type: ListStyleType, custom_marker: &str, idx: usize) -> Option<String> {
        match list_type {
            ListStyleType::None => None,
            ListStyleType::Disc => None, // Drawn as crisp vector disc circle
            ListStyleType::Decimal => Some(format!("{}.", idx + 1)),
            ListStyleType::Custom => {
                let s = custom_marker.trim();
                let unquoted = s
                    .strip_prefix('\'')
                    .and_then(|x| x.strip_suffix('\''))
                    .or_else(|| s.strip_prefix('"').and_then(|x| x.strip_suffix('"')))
                    .unwrap_or(s);
                match unquoted {
                    "none" => None,
                    "square" => Some(String::from("\u{25AA}")),
                    "circle" => Some(String::from("\u{25E6}")),
                    "upper-roman" => Some(format!("{}.", to_roman(idx + 1).to_uppercase())),
                    "lower-roman" => Some(format!("{}.", to_roman(idx + 1))),
                    other => Some(other.to_owned()),
                }
            }
        }
    }
}

fn to_roman(mut n: usize) -> String {
    let table = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for &(val, sym) in &table {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    out
}

struct IssListState<P: Paragraph> {
    markers: Vec<Option<(f32, P)>>,
    marker_image: Option<CachedUrlImage>,
    marker_image_size: (f32, f32),
    live_list_type: ListStyleType,
    live_font_size: f32,
    live_marker_color: Option<Color>,
}

impl<P: Paragraph> Default for IssListState<P> {
    fn default() -> Self {
        Self {
            markers: Vec::new(),
            marker_image: None,
            marker_image_size: (0.0, 0.0),
            live_list_type: ListStyleType::Disc,
            live_font_size: 14.0,
            live_marker_color: None,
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
        let limits = limits.width(self.width).height(self.height);
        let max_w = limits.max().width;
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(max_w, f32::INFINITY));
        let lh = adv_text::LineHeight::Absolute(Pixels(self.line_height));

        let (eff_list_type, eff_custom_marker, eff_font, eff_font_size, eff_marker_color) =
            self.resolve_live_marker();

        // Pre-shape and cache decimal/custom list marker paragraphs and `list-image-[url(...)]`
        // handles once in layout so `draw()` performs zero allocations, zero disk I/O, and zero
        // `font_system` locks.
        let list_state = tree
            .state
            .downcast_mut::<IssListState<Renderer::Paragraph>>();
        list_state.live_list_type = eff_list_type;
        list_state.live_font_size = eff_font_size;
        list_state.live_marker_color = eff_marker_color;
        list_state.markers.clear();
        list_state.markers.reserve(self.items.len());
        list_state.marker_image = self
            .list_image_source
            .as_ref()
            .and_then(crate::backgrounds::load_resolved_image_cached);
        list_state.marker_image_size = if let Some(ref img) = list_state.marker_image {
            let side = (eff_font_size * 0.85).clamp(6.0, self.line_height.max(6.0)).round();
            let iw = (img.width as f32).max(1.0);
            let ih = (img.height as f32).max(1.0);
            let scale = (side / iw).min(side / ih);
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
        let peer_snaps = crate::selector_ctx::collect_preceding_peers(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        for i in 0..n {
            let _sel_guard = need_sel.then(|| {
                let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peers,
                )
            });
            let shaped_marker = if has_img_marker {
                None
            } else {
                match eff_list_type {
                    ListStyleType::Decimal | ListStyleType::Custom => {
                        Self::marker_text_for(eff_list_type, &eff_custom_marker, i).map(|m| {
                            measure_str_plain::<Renderer::Paragraph>(&m, eff_font, eff_font_size, lh)
                        })
                    }
                    _ => None,
                }
            };
            let inside_ind = if self.position == ListStylePosition::Inside {
                if has_img_marker {
                    (img_marker_w + eff_font_size * 0.35).ceil()
                } else {
                    match eff_list_type {
                        ListStyleType::None => 0.0,
                        ListStyleType::Disc => (eff_font_size * 1.45).round(),
                        ListStyleType::Decimal | ListStyleType::Custom => shaped_marker
                            .as_ref()
                            .map_or(0.0, |(mw, _)| (*mw + eff_font_size * 0.35).ceil()),
                    }
                }
            } else {
                0.0
            };
            list_state.markers.push(shaped_marker);

            let _guard = if inside_ind > 0.0 {
                Some(ListInsideIndentGuard::push(inside_ind))
            } else {
                None
            };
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
        let list_state = tree
            .state
            .downcast_ref::<IssListState<Renderer::Paragraph>>();
        let eff_list_type = list_state.live_list_type;
        let eff_font_size = list_state.live_font_size;
        let marker_col = list_state
            .live_marker_color
            .or(self.marker_color)
            .unwrap_or(style.text_color);

        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers(&tree.children);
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
                let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peers,
                )
            });
            let cb = child_layout.bounds();
            let is_rtl = crate::selector_ctx::is_current_direction_rtl();

            // Draw list marker (`list-image-[url(...)]` takes CSS precedence over `list-style-type`,
            // while `list-image-none` falls back cleanly to `disc`/`decimal`/custom).
            if let Some(ref img) = list_state.marker_image {
                let (mw, mh) = list_state.marker_image_size;
                let my = cb.y + ((self.line_height - mh) * 0.5).round();
                let mx = match (self.position, is_rtl) {
                    (ListStylePosition::Outside, false) => {
                        (cb.x - mw - eff_font_size * 0.35).round()
                    }
                    (ListStylePosition::Inside, false) => cb.x.round(),
                    (ListStylePosition::Outside, true) => {
                        (cb.x + cb.width + eff_font_size * 0.35).round()
                    }
                    (ListStylePosition::Inside, true) => (cb.x + cb.width - mw).round(),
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
            } else {
                match eff_list_type {
                    ListStyleType::None => {}
                    ListStyleType::Disc => {
                        let d = (eff_font_size * 0.30).clamp(3.0, 6.0).round();
                        let cy = cb.y + (self.line_height * 0.5).round() - (d * 0.5).floor();
                        let mx = match (self.position, is_rtl) {
                            (ListStylePosition::Outside, false) => {
                                (cb.x - eff_font_size * 1.25).round()
                            }
                            (ListStylePosition::Inside, false) => {
                                (cb.x + eff_font_size * 0.15).round()
                            }
                            (ListStylePosition::Outside, true) => {
                                (cb.x + cb.width + eff_font_size * 0.95).round()
                            }
                            (ListStylePosition::Inside, true) => {
                                (cb.x + cb.width - eff_font_size * 0.15 - d).round()
                            }
                        };
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: mx,
                                    y: cy,
                                    width: d,
                                    height: d,
                                },
                                border: Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: Radius::from(d * 0.5),
                                },
                                shadow: Shadow::default(),
                                snap: false,
                            },
                            Background::Color(marker_col),
                        );
                    }
                    ListStyleType::Decimal | ListStyleType::Custom => {
                        if let Some(Some((mw, ref para))) = list_state.markers.get(i) {
                            let mx = match (self.position, is_rtl) {
                                (ListStylePosition::Outside, false) => {
                                    (cb.x - *mw - eff_font_size * 0.30).round()
                                }
                                (ListStylePosition::Inside, false) => cb.x,
                                (ListStylePosition::Outside, true) => {
                                    (cb.x + cb.width + eff_font_size * 0.30).round()
                                }
                                (ListStylePosition::Inside, true) => (cb.x + cb.width - *mw).round(),
                            };
                            renderer.fill_paragraph(
                                para,
                                Point::new(mx, cb.y),
                                marker_col,
                                *viewport,
                            );
                        }
                    }
                }
            }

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

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers(&tree.children);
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
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peers,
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
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let count = n.min(tree.children.len()).min(layout.children().len());
        for i in (0..count).rev() {
            let _sel_guard = need_sel.then(|| {
                let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peers,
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
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let count = n.min(tree.children.len()).min(layout.children().len());
        for i in (0..count).rev() {
            let _sel_guard = need_sel.then(|| {
                let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peers,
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
        let n = self.items.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers(&tree.children);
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
                    peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice()),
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
