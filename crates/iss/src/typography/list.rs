//! CSS list layout and marker rendering ([`IssList`]).

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::Widget;
use iced::border::{Border, Radius};
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, Background, Color, Element, Length, Pixels, Point, Rectangle, Shadow, Size};

use iss_core::{ListStylePosition, ListStyleType};

use crate::backgrounds::{load_url_image_cached, CachedUrlImage};
use super::wrap::measure_str_plain;
use super::ListInsideIndentGuard;

/// CSS list container supporting `list-disc`, `list-decimal`, `list-[...]`, `list-image-[url(...)]`,
/// `list-image-none`, `list-outside`, `list-inside`, and RTL marker mirroring on both `wgpu` and `tiny-skia`.
pub struct IssList<'a, Message, Theme, Renderer> {
    items: Vec<Element<'a, Message, Theme, Renderer>>,
    list_type: ListStyleType,
    custom_marker: String,
    list_image_url: Option<String>,
    position: ListStylePosition,
    font: Font,
    font_size: f32,
    line_height: f32,
    marker_color: Option<Color>,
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
        list_image_url: Option<String>,
        position: ListStylePosition,
        font: Font,
        font_size: f32,
        line_height: f32,
        marker_color: Option<Color>,
        gap_y: f32,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            items,
            list_type,
            custom_marker,
            list_image_url,
            position,
            font,
            font_size,
            line_height,
            marker_color,
            gap_y,
            width,
            height,
        }
    }

    fn marker_text(&self, idx: usize) -> Option<String> {
        match self.list_type {
            ListStyleType::None => None,
            ListStyleType::Disc => None, // Drawn as crisp vector disc circle
            ListStyleType::Decimal => Some(format!("{}.", idx + 1)),
            ListStyleType::Custom => {
                let s = self.custom_marker.trim();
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
        let limits = limits.width(self.width).height(self.height);
        let max_w = limits.max().width;
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(max_w, f32::INFINITY));
        let lh = adv_text::LineHeight::Absolute(Pixels(self.line_height));

        // Pre-shape and cache decimal/custom list marker paragraphs and `list-image-[url(...)]`
        // handles once in layout so `draw()` performs zero allocations, zero disk I/O, and zero
        // `font_system` locks.
        let list_state = tree
            .state
            .downcast_mut::<IssListState<Renderer::Paragraph>>();
        list_state.markers.clear();
        list_state.markers.reserve(self.items.len());
        list_state.marker_image = self
            .list_image_url
            .as_deref()
            .and_then(load_url_image_cached);
        list_state.marker_image_size = if let Some(ref img) = list_state.marker_image {
            let side = (self.font_size * 0.85).clamp(6.0, self.line_height.max(6.0)).round();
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
                match self.list_type {
                    ListStyleType::Decimal | ListStyleType::Custom => self.marker_text(i).map(|m| {
                        measure_str_plain::<Renderer::Paragraph>(&m, self.font, self.font_size, lh)
                    }),
                    _ => None,
                }
            };
            let inside_ind = if self.position == ListStylePosition::Inside {
                if has_img_marker {
                    (img_marker_w + self.font_size * 0.35).ceil()
                } else {
                    match self.list_type {
                        ListStyleType::None => 0.0,
                        ListStyleType::Disc => (self.font_size * 1.45).round(),
                        ListStyleType::Decimal | ListStyleType::Custom => shaped_marker
                            .as_ref()
                            .map_or(0.0, |(mw, _)| (*mw + self.font_size * 0.35).ceil()),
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
        let marker_col = self.marker_color.unwrap_or(style.text_color);
        let list_state = tree
            .state
            .downcast_ref::<IssListState<Renderer::Paragraph>>();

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
                        (cb.x - mw - self.font_size * 0.35).round()
                    }
                    (ListStylePosition::Inside, false) => cb.x.round(),
                    (ListStylePosition::Outside, true) => {
                        (cb.x + cb.width + self.font_size * 0.35).round()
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
                match self.list_type {
                    ListStyleType::None => {}
                    ListStyleType::Disc => {
                        let d = (self.font_size * 0.30).clamp(3.0, 6.0).round();
                        let cy = cb.y + (self.line_height * 0.5).round() - (d * 0.5).floor();
                        let mx = match (self.position, is_rtl) {
                            (ListStylePosition::Outside, false) => {
                                (cb.x - self.font_size * 1.25).round()
                            }
                            (ListStylePosition::Inside, false) => {
                                (cb.x + self.font_size * 0.15).round()
                            }
                            (ListStylePosition::Outside, true) => {
                                (cb.x + cb.width + self.font_size * 0.95).round()
                            }
                            (ListStylePosition::Inside, true) => {
                                (cb.x + cb.width - self.font_size * 0.15 - d).round()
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
                                    (cb.x - *mw - self.font_size * 0.30).round()
                                }
                                (ListStylePosition::Inside, false) => cb.x,
                                (ListStylePosition::Outside, true) => {
                                    (cb.x + cb.width + self.font_size * 0.30).round()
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
