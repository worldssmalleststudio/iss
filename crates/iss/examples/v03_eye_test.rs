//! ISS v0.3 Live Native `wgpu` Human-Eye Visual Test App.
//!
//! Run on desktop with:
//! `cargo run -p iss --no-default-features --features wgpu --example v03_eye_test`

#![forbid(unsafe_code)]

use std::sync::OnceLock;

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::widget::{button, radio, slider, text, toggler, Space};
use iced::{
    mouse, Element, Event, Font, Length, Pixels, Point, Rectangle, Size, Task, Theme, Vector,
};

use iss::{
    backdrop_host, box_tw, col_tw, dark_scope, dir_ltr, dir_rtl, flex_tw, grid_tw, input_tw,
    light_scope, list_item_tw, list_tw, parse_classes, row_tw, scroll_box_tw, stack_tw, svg_tw,
    text_tw, tw, with_media_prefs, IssStyle, IssViewport, SvgLineCap, SvgLineJoin, SvgScene,
    TwExt, TwStyle,
};

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("ISS v0.3 Live GPU Eye Test")
        .window_size((1280.0, 820.0))
        .theme(App::iced_theme)
        .run()
}

// ============================================================================
// Application State & Messages
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    GlassOverlays,
    TransformsHitTest,
    BlendMasksFilters,
    SvgMotionInteractive,
    TypographyG9,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::GlassOverlays,
        Tab::TransformsHitTest,
        Tab::BlendMasksFilters,
        Tab::SvgMotionInteractive,
        Tab::TypographyG9,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::GlassOverlays => "Glass & Overlays",
            Tab::TransformsHitTest => "Transforms & Hit-Test",
            Tab::BlendMasksFilters => "Blend, Masks & Filters",
            Tab::SvgMotionInteractive => "SVG, Motion & Interactive",
            Tab::TypographyG9 => "Typography & G9",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlendChoice {
    Multiply,
    Screen,
    Overlay,
    Difference,
    Exclusion,
    HardLight,
    ColorDodge,
}

impl BlendChoice {
    const ALL: [BlendChoice; 7] = [
        BlendChoice::Multiply,
        BlendChoice::Screen,
        BlendChoice::Overlay,
        BlendChoice::Difference,
        BlendChoice::Exclusion,
        BlendChoice::HardLight,
        BlendChoice::ColorDodge,
    ];

    fn label(self) -> &'static str {
        match self {
            BlendChoice::Multiply => "multiply",
            BlendChoice::Screen => "screen",
            BlendChoice::Overlay => "overlay",
            BlendChoice::Difference => "difference",
            BlendChoice::Exclusion => "exclusion",
            BlendChoice::HardLight => "hard-light",
            BlendChoice::ColorDodge => "color-dodge",
        }
    }

    fn style(self) -> TwStyle {
        match self {
            BlendChoice::Multiply => tw!("mix-blend-multiply"),
            BlendChoice::Screen => tw!("mix-blend-screen"),
            BlendChoice::Overlay => tw!("mix-blend-overlay"),
            BlendChoice::Difference => tw!("mix-blend-difference"),
            BlendChoice::Exclusion => tw!("mix-blend-exclusion"),
            BlendChoice::HardLight => tw!("mix-blend-hard-light"),
            BlendChoice::ColorDodge => tw!("mix-blend-color-dodge"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterToggle {
    BlurXs,
    Grayscale,
    Sepia,
    Invert,
    Contrast150,
    Saturate200,
    DropShadowLg,
}

impl FilterToggle {
    const ALL: [FilterToggle; 7] = [
        FilterToggle::BlurXs,
        FilterToggle::Grayscale,
        FilterToggle::Sepia,
        FilterToggle::Invert,
        FilterToggle::Contrast150,
        FilterToggle::Saturate200,
        FilterToggle::DropShadowLg,
    ];

    fn label(self) -> &'static str {
        match self {
            FilterToggle::BlurXs => "blur-xs",
            FilterToggle::Grayscale => "grayscale",
            FilterToggle::Sepia => "sepia",
            FilterToggle::Invert => "invert",
            FilterToggle::Contrast150 => "contrast-150",
            FilterToggle::Saturate200 => "saturate-200",
            FilterToggle::DropShadowLg => "drop-shadow-lg",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn style(self) -> TwStyle {
        match self {
            FilterToggle::BlurXs => tw!("blur-xs"),
            FilterToggle::Grayscale => tw!("grayscale"),
            FilterToggle::Sepia => tw!("sepia"),
            FilterToggle::Invert => tw!("invert"),
            FilterToggle::Contrast150 => tw!("contrast-150"),
            FilterToggle::Saturate200 => tw!("saturate-200"),
            FilterToggle::DropShadowLg => tw!("drop-shadow-lg"),
        }
    }
}

struct App {
    tab: Tab,
    dark_mode: bool,
    forced_colors: bool,
    rtl: bool,
    modal_open: bool,

    // Tab 2: Transforms & Hit-Test
    hit_counts: [u32; 6],
    flip_back: bool,

    // Tab 3: Blend, Masks & Filters
    blend: BlendChoice,
    isolate_blend: bool,
    filter_active: [bool; 7],

    // Tab 4: SVG, Motion & Interactive
    motion_reduce: bool,
    field_text: String,
    accent_slider: f32,
    accent_toggled: bool,
    accent_radio: u8,
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(Tab),
    ToggleDark,
    ToggleForcedColors,
    ToggleRtl,
    OpenModal,
    CloseModal,
    HitTransformCard(usize),
    ResetHitCounts,
    ToggleFlip,
    SelectBlend(BlendChoice),
    ToggleIsolate,
    ToggleFilter(FilterToggle),
    ClearFilters,
    ToggleMotionReduce,
    FieldTextChanged(String),
    SliderChanged(f32),
    TogglerChanged(bool),
    RadioChanged(u8),
}

impl App {
    fn new() -> Self {
        Self {
            tab: Tab::GlassOverlays,
            dark_mode: true,
            forced_colors: false,
            rtl: false,
            modal_open: false,
            hit_counts: [0; 6],
            flip_back: false,
            blend: BlendChoice::Multiply,
            isolate_blend: true,
            filter_active: [false; 7],
            motion_reduce: false,
            field_text: String::from("Hi"),
            accent_slider: 64.0,
            accent_toggled: true,
            accent_radio: 1,
        }
    }

    fn iced_theme(&self) -> Theme {
        if self.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::SelectTab(t) => self.tab = t,
            Message::ToggleDark => self.dark_mode = !self.dark_mode,
            Message::ToggleForcedColors => self.forced_colors = !self.forced_colors,
            Message::ToggleRtl => self.rtl = !self.rtl,
            Message::OpenModal => self.modal_open = true,
            Message::CloseModal => self.modal_open = false,
            Message::HitTransformCard(i) => {
                if let Some(c) = self.hit_counts.get_mut(i) {
                    *c = c.saturating_add(1);
                }
            }
            Message::ResetHitCounts => self.hit_counts = [0; 6],
            Message::ToggleFlip => self.flip_back = !self.flip_back,
            Message::SelectBlend(b) => self.blend = b,
            Message::ToggleIsolate => self.isolate_blend = !self.isolate_blend,
            Message::ToggleFilter(f) => {
                let idx = f.index();
                self.filter_active[idx] = !self.filter_active[idx];
            }
            Message::ClearFilters => self.filter_active = [false; 7],
            Message::ToggleMotionReduce => self.motion_reduce = !self.motion_reduce,
            Message::FieldTextChanged(s) => self.field_text = s,
            Message::SliderChanged(v) => self.accent_slider = v,
            Message::TogglerChanged(v) => self.accent_toggled = v,
            Message::RadioChanged(v) => self.accent_radio = v,
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let mut vp = IssViewport::with_theme(1280.0, self.dark_mode)
            .with_forced_colors(self.forced_colors)
            .with_reduced_motion(self.motion_reduce);
        if self.rtl {
            vp = vp.rtl();
        }

        let header = self.view_header();
        let tab_bar = self.view_tab_bar();
        let body = match self.tab {
            Tab::GlassOverlays => self.view_tab_glass(),
            Tab::TransformsHitTest => self.view_tab_transforms(),
            Tab::BlendMasksFilters => self.view_tab_blend_masks_filters(),
            Tab::SvgMotionInteractive => self.view_tab_svg_motion_interactive(),
            Tab::TypographyG9 => self.view_tab_typography_g9(),
        };

        let scrollable_body = scroll_box_tw(
            col_tw([body], tw!("w-full p-6 gap-6")),
            tw!("w-full flex-1 overflow-y-auto"),
        );

        let shell = col_tw(
            [header, tab_bar, scrollable_body],
            tw!(
                "w-full h-full bg-[#FFFFFF] dark:bg-[#09090B] \
                 text-[#09090B] dark:text-[#FAFAFA]"
            ),
        );

        let modal = self.modal_open.then(|| self.view_frosted_modal());
        let with_modal = backdrop_host(Element::new(ModalHost::new(
            shell,
            modal,
            Message::CloseModal,
        )));

        let dir_wrapped = if self.rtl {
            dir_rtl(with_modal)
        } else {
            dir_ltr(with_modal)
        };
        let theme_wrapped = if self.dark_mode {
            dark_scope(dir_wrapped)
        } else {
            light_scope(dir_wrapped)
        };

        Element::new(MediaPrefsScope::new(vp, theme_wrapped))
    }

    // ------------------------------------------------------------------------
    // Header & 5-Tab Navigation Bar
    // ------------------------------------------------------------------------

    fn view_header(&self) -> Element<'_, Message> {
        let title_group = row_tw(
            [
                text_tw(
                    "ISS v0.3 Live GPU Eye Test",
                    tw!("text-base font-semibold tracking-tight text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                box_tw(
                    text_tw(
                        "wgpu (Vulkan)",
                        tw!("text-[11px] font-mono font-medium text-[#52525B] dark:text-[#A1A1AA]"),
                    ),
                    tw!(
                        "px-2.5 py-0.5 rounded-full bg-[#F4F4F5] dark:bg-[#18181B] \
                         border border-[#E4E4E7] dark:border-[#27272A]"
                    ),
                ),
            ],
            tw!("items-center gap-3"),
        );

        let toggle_btn = |label: &'static str, active: bool, msg: Message| -> Element<'_, Message> {
            let cls = if active {
                tw!(
                    "px-3 py-1.5 rounded-lg text-xs font-medium \
                     bg-[#09090B] dark:bg-[#FAFAFA] text-[#FAFAFA] dark:text-[#09090B] \
                     border border-[#09090B] dark:border-[#FAFAFA]"
                )
            } else {
                tw!(
                    "px-3 py-1.5 rounded-lg text-xs font-medium \
                     bg-[#F4F4F5] dark:bg-[#18181B] text-[#3F3F46] dark:text-[#D4D4D8] \
                     hover:bg-[#E4E4E7] dark:hover:bg-[#27272A] \
                     border border-[#E4E4E7] dark:border-[#27272A]"
                )
            };
            let txt_cls = if active {
                tw!("text-xs font-medium text-[#FAFAFA] dark:text-[#09090B]")
            } else {
                tw!("text-xs font-medium text-[#3F3F46] dark:text-[#D4D4D8]")
            };
            button(text(label).tw(txt_cls)).on_press(msg).tw(cls)
        };

        let toggles = row_tw(
            [
                toggle_btn(
                    if self.dark_mode { "Dark" } else { "Light" },
                    self.dark_mode,
                    Message::ToggleDark,
                ),
                toggle_btn("Forced Colors", self.forced_colors, Message::ToggleForcedColors),
                toggle_btn(
                    if self.rtl { "RTL" } else { "LTR" },
                    self.rtl,
                    Message::ToggleRtl,
                ),
            ],
            tw!("items-center gap-2"),
        );

        row_tw(
            [title_group, toggles],
            tw!(
                "w-full px-6 py-3.5 items-center justify-between \
                 bg-[#FFFFFF] dark:bg-[#09090B] \
                 border-b border-[#E4E4E7] dark:border-[#27272A]"
            ),
        )
    }

    fn view_tab_bar(&self) -> Element<'_, Message> {
        let pills: Vec<Element<'_, Message>> = Tab::ALL
            .into_iter()
            .map(|t| {
                let active = self.tab == t;
                let btn_cls = if active {
                    tw!(
                        "px-3.5 py-1.5 rounded-lg bg-[#FFFFFF] dark:bg-[#27272A] \
                         border border-[#E4E4E7] dark:border-[#3F3F46] shadow-xs"
                    )
                } else {
                    tw!(
                        "px-3.5 py-1.5 rounded-lg bg-transparent \
                         hover:bg-[#E4E4E7]/60 dark:hover:bg-[#27272A]/60"
                    )
                };
                let label_cls = if active {
                    tw!("text-xs font-semibold text-[#09090B] dark:text-[#FAFAFA]")
                } else {
                    tw!("text-xs font-medium text-[#52525B] dark:text-[#A1A1AA]")
                };
                button(text(t.label()).tw(label_cls))
                    .on_press(Message::SelectTab(t))
                    .tw(btn_cls)
            })
            .collect();

        box_tw(
            row_tw(
                pills,
                tw!(
                    "p-1 gap-1 rounded-xl bg-[#F4F4F5] dark:bg-[#18181B] \
                     border border-[#E4E4E7] dark:border-[#27272A] items-center"
                ),
            ),
            tw!("w-full px-6 py-3 border-b border-[#E4E4E7] dark:border-[#27272A]"),
        )
    }

    // ------------------------------------------------------------------------
    // Tab 1: Glass & Overlays
    // ------------------------------------------------------------------------

    fn view_tab_glass(&self) -> Element<'_, Message> {
        let intro = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "Backdrop Filters & Cross-Overlay Frosted Modal",
                            tw!("text-lg font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                        text_tw(
                            "Each frosted panel blurs live high-contrast geometry directly behind it on wgpu. Open the modal to verify cross-overlay backdrop_host capture.",
                            tw!("text-sm text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("gap-1 flex-1"),
                ),
                button(
                    text("Open Frosted Modal")
                        .tw(tw!("text-xs font-semibold text-[#FAFAFA] dark:text-[#09090B]")),
                )
                .on_press(Message::OpenModal)
                .tw(tw!(
                    "px-4 py-2 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] \
                     hover:bg-[#27272A] dark:hover:bg-[#E4E4E7] shadow-sm"
                )),
            ],
            tw!("w-full items-center justify-between gap-4"),
        );

        let glass_card = |tag: &'static str, desc: &'static str, glass_tw: TwStyle| -> Element<'_, Message> {
            // Bold amber / coral / sky / slate geometric shapes directly behind the frosted pane
            let scene = stack_tw(
                [
                    box_tw(
                        Space::new().width(86).height(86),
                        tw!("absolute top-2 left-3 w-[86px] h-[86px] rounded-full bg-[#F59E0B]"),
                    ),
                    box_tw(
                        Space::new().width(92).height(54),
                        tw!("absolute bottom-3 right-3 w-[92px] h-[54px] rounded-xl bg-[#38BDF8]"),
                    ),
                    box_tw(
                        Space::new().width(64).height(64),
                        tw!("absolute top-8 right-12 w-[64px] h-[64px] rounded-lg bg-[#FB7185] rotate-12"),
                    ),
                    box_tw(
                        col_tw(
                            [
                                text_tw(
                                    tag,
                                    tw!("text-xs font-mono font-semibold text-[#FFFFFF]"),
                                )
                                .into(),
                                text_tw(
                                    desc,
                                    tw!("text-xs text-[#E4E4E7]"),
                                )
                                .into(),
                            ],
                            tw!("gap-1"),
                        ),
                        glass_tw.merge(tw!(
                            "absolute inset-x-4 top-6 bottom-6 p-3.5 rounded-xl \
                             bg-[#18181B]/35 border border-[#FFFFFF]/25"
                        )),
                    ),
                ],
                tw!(
                    "relative w-full h-[148px] rounded-xl overflow-hidden \
                     bg-linear-to-br from-[#18181B] via-[#27272A] to-[#0F172A] \
                     border border-[#E4E4E7] dark:border-[#27272A]"
                ),
            );

            surface_card([scene])
        };

        let cards = grid_tw(
            [
                glass_card("backdrop-blur-xs", "4px Gaussian blur", tw!("backdrop-blur-xs")),
                glass_card("backdrop-blur-sm", "8px Gaussian blur", tw!("backdrop-blur-sm")),
                glass_card("backdrop-blur-md", "12px Gaussian blur", tw!("backdrop-blur-md")),
                glass_card("backdrop-blur-lg", "16px Gaussian blur", tw!("backdrop-blur-lg")),
                glass_card(
                    "backdrop-blur-sm backdrop-saturate-150",
                    "Blur + 1.5x saturation boost",
                    tw!("backdrop-blur-sm backdrop-saturate-150"),
                ),
                glass_card(
                    "backdrop-blur-sm backdrop-brightness-110",
                    "Blur + 1.1x brightness lift",
                    tw!("backdrop-blur-sm backdrop-brightness-110"),
                ),
            ],
            tw!("w-full grid-cols-3 gap-4"),
        );

        col_tw([intro, cards], tw!("w-full gap-5"))
    }

    fn view_frosted_modal(&self) -> Element<'_, Message> {
        let dialog = box_tw(
            col_tw(
                [
                    row_tw(
                        [
                            text_tw(
                                "Cross-Overlay Frosted Modal",
                                tw!("text-base font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                            )
                            .into(),
                            box_tw(
                                text_tw(
                                    "backdrop_host + backdrop-blur-lg",
                                    tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                                ),
                                tw!(
                                    "px-2 py-0.5 rounded-md bg-[#F4F4F5] dark:bg-[#27272A] \
                                     border border-[#E4E4E7] dark:border-[#3F3F46]"
                                ),
                            ),
                        ],
                        tw!("w-full items-center justify-between gap-2"),
                    ),
                    text_tw(
                        "This Iced Overlay floats above the live base window while its backdrop-blur-lg scrim samples live rendered content underneath. Click Close or anywhere on the blurred backdrop to dismiss.",
                        tw!("text-sm leading-relaxed text-[#52525B] dark:text-[#D4D4D8]"),
                    )
                    .into(),
                    row_tw(
                        [button(
                            text("Close Modal")
                                .tw(tw!("text-xs font-semibold text-[#FAFAFA] dark:text-[#09090B]")),
                        )
                        .on_press(Message::CloseModal)
                        .tw(tw!(
                            "px-4 py-2 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] \
                             hover:bg-[#27272A] dark:hover:bg-[#E4E4E7]"
                        ))],
                        tw!("w-full justify-end"),
                    ),
                ],
                tw!("gap-4"),
            ),
            tw!(
                "w-[480px] p-6 rounded-2xl bg-[#FFFFFF]/85 dark:bg-[#18181B]/85 \
                 border border-[#E4E4E7] dark:border-[#3F3F46] shadow-2xl"
            ),
        );

        box_tw(
            dialog,
            tw!(
                "w-full h-full items-center justify-center \
                 backdrop-blur-lg bg-[#09090B]/45"
            ),
        )
    }

    // ------------------------------------------------------------------------
    // Tab 2: Transforms & Hit-Test
    // ------------------------------------------------------------------------

    fn view_tab_transforms(&self) -> Element<'_, Message> {
        let total_hits: u32 = self.hit_counts.iter().sum();
        let intro = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "2D/3D GPU Transforms, CSS Zoom & Inverse Pointer Hit-Testing",
                            tw!("text-lg font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                        text_tw(
                            "Click directly on the button inside each rotated, scaled, skewed, zoomed, or 3D-tilted card to verify inverse pointer mapping.",
                            tw!("text-sm text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("gap-1 flex-1"),
                ),
                row_tw(
                    [
                        box_tw(
                            text_tw(
                                format!("Total clicks: {total_hits}"),
                                tw!("text-xs font-semibold tabular-nums text-[#09090B] dark:text-[#FAFAFA]"),
                            ),
                            tw!(
                                "px-3 py-1.5 rounded-lg bg-[#F4F4F5] dark:bg-[#18181B] \
                                 border border-[#E4E4E7] dark:border-[#27272A]"
                            ),
                        ),
                        button(
                            text("Reset")
                                .tw(tw!("text-xs font-medium text-[#3F3F46] dark:text-[#D4D4D8]")),
                        )
                        .on_press(Message::ResetHitCounts)
                        .tw(tw!(
                            "px-3 py-1.5 rounded-lg bg-[#F4F4F5] dark:bg-[#18181B] \
                             hover:bg-[#E4E4E7] dark:hover:bg-[#27272A] \
                             border border-[#E4E4E7] dark:border-[#27272A]"
                        )),
                    ],
                    tw!("items-center gap-2"),
                ),
            ],
            tw!("w-full items-center justify-between gap-4"),
        );

        let tx_specs: [(&str, TwStyle); 6] = [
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

        let tx_cards: Vec<Element<'_, Message>> = tx_specs
            .into_iter()
            .enumerate()
            .map(|(idx, (tag, tx_tw))| {
                let count = self.hit_counts[idx];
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
                            .on_press(Message::HitTransformCard(idx))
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

        // Backface-visibility 3D flip toggle card
        let front_tw = if self.flip_back {
            tw!("perspective-distant rotate-y-180 backface-hidden")
        } else {
            tw!("perspective-distant rotate-y-0 backface-hidden")
        };
        let back_tw = if self.flip_back {
            tw!("perspective-distant rotate-y-0 backface-hidden")
        } else {
            tw!("perspective-distant rotate-y-180 backface-hidden")
        };

        let flip_card = surface_card([row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "3D Backface Visibility Toggle",
                            tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                        text_tw(
                            "Flips between rotate-y-0 and rotate-y-180 with backface-hidden culling the reverse face.",
                            tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                        button(
                            text(if self.flip_back {
                                "Flip to Front (rotate-y-0)"
                            } else {
                                "Flip to Back (rotate-y-180)"
                            })
                            .tw(tw!("text-xs font-semibold text-[#FAFAFA] dark:text-[#09090B]")),
                        )
                        .on_press(Message::ToggleFlip)
                        .tw(tw!(
                            "px-3.5 py-2 rounded-lg bg-[#09090B] dark:bg-[#FAFAFA] \
                             hover:bg-[#27272A] dark:hover:bg-[#E4E4E7]"
                        )),
                    ],
                    tw!("gap-2.5 flex-1 items-start"),
                ),
                stack_tw(
                    [
                        box_tw(
                            col_tw(
                                [
                                    text_tw(
                                        "FRONT FACE",
                                        tw!("text-xs font-mono font-semibold text-[#09090B]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "rotate-y-0 backface-hidden",
                                        tw!("text-[11px] font-mono text-[#27272A]"),
                                    )
                                    .into(),
                                ],
                                tw!("gap-1 items-center"),
                            ),
                            front_tw.merge(tw!(
                                "w-[260px] h-[92px] rounded-xl bg-[#F59E0B] \
                                 items-center justify-center shadow-md"
                            )),
                        ),
                        box_tw(
                            col_tw(
                                [
                                    text_tw(
                                        "BACK FACE",
                                        tw!("text-xs font-mono font-semibold text-[#09090B]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "flipped active face",
                                        tw!("text-[11px] font-mono text-[#0C4A6E]"),
                                    )
                                    .into(),
                                ],
                                tw!("gap-1 items-center"),
                            ),
                            back_tw.merge(tw!(
                                "w-[260px] h-[92px] rounded-xl bg-[#38BDF8] \
                                 items-center justify-center shadow-md"
                            )),
                        ),
                    ],
                    tw!("w-[260px] h-[92px]"),
                ),
            ],
            tw!("w-full items-center justify-between gap-6"),
        )]);

        col_tw([intro, grid, flip_card], tw!("w-full gap-5"))
    }

    // ------------------------------------------------------------------------
    // Tab 3: Blend, Masks & Filters
    // ------------------------------------------------------------------------

    fn view_tab_blend_masks_filters(&self) -> Element<'_, Message> {
        // 1. Mix-blend-mode + isolate
        let blend_pills: Vec<Element<'_, Message>> = BlendChoice::ALL
            .into_iter()
            .map(|b| {
                let active = self.blend == b;
                pill_button(b.label(), active, Message::SelectBlend(b))
            })
            .collect();

        let isolate_btn = pill_button(
            if self.isolate_blend {
                "isolate: ON"
            } else {
                "isolation-auto"
            },
            self.isolate_blend,
            Message::ToggleIsolate,
        );

        let blend_stage_cls = if self.isolate_blend {
            tw!(
                "relative w-[320px] h-[150px] rounded-xl overflow-hidden isolate \
                 bg-linear-to-r from-[#18181B] via-[#F4F4F5] to-[#0F172A] \
                 border border-[#E4E4E7] dark:border-[#3F3F46]"
            )
        } else {
            tw!(
                "relative w-[320px] h-[150px] rounded-xl overflow-hidden isolation-auto \
                 bg-linear-to-r from-[#18181B] via-[#F4F4F5] to-[#0F172A] \
                 border border-[#E4E4E7] dark:border-[#3F3F46]"
            )
        };

        let blend_stage = stack_tw(
            [
                box_tw(
                    Space::new().width(104).height(104),
                    tw!("absolute top-5 left-12 w-[104px] h-[104px] rounded-full bg-[#F59E0B]"),
                ),
                box_tw(
                    Space::new().width(104).height(104),
                    self.blend.style().merge(tw!(
                        "absolute top-5 left-32 w-[104px] h-[104px] rounded-full bg-[#38BDF8]"
                    )),
                ),
                box_tw(
                    Space::new().width(84).height(84),
                    self.blend.style().merge(tw!(
                        "absolute bottom-3 left-24 w-[84px] h-[84px] rounded-xl bg-[#FB7185]"
                    )),
                ),
            ],
            blend_stage_cls,
        );

        let blend_section = surface_card([col_tw(
            [
                row_tw(
                    [
                        text_tw(
                            "Mix-Blend Modes & Isolation",
                            tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                        isolate_btn,
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                flex_tw(blend_pills, tw!("w-full flex-wrap gap-1.5")),
                row_tw(
                    [
                        blend_stage,
                        col_tw(
                            [
                                text_tw(
                                    format!("mix-blend-{}", self.blend.label()),
                                    tw!("text-xs font-mono font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                                )
                                .into(),
                                text_tw(
                                    "Overlapping amber, sky, and coral shapes blend against charcoal and white strips in a GPU shader pass.",
                                    tw!("text-xs leading-relaxed text-[#52525B] dark:text-[#A1A1AA]"),
                                )
                                .into(),
                            ],
                            tw!("gap-1.5 flex-1"),
                        ),
                    ],
                    tw!("w-full items-center gap-5"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        // 2. CSS Masks & Group Opacity
        let mask_box = |tag: &'static str, mask_tw: TwStyle| -> Element<'_, Message> {
            col_tw(
                [
                    box_tw(
                        Space::new().width(120).height(64),
                        mask_tw.merge(tw!(
                            "w-full h-[64px] rounded-lg \
                             bg-linear-to-r from-[#F59E0B] via-[#FB7185] to-[#38BDF8]"
                        )),
                    ),
                    text_tw(
                        tag,
                        tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                    )
                    .into(),
                ],
                tw!("gap-1.5"),
            )
        };

        let masks_card = surface_card([col_tw(
            [
                text_tw(
                    "CSS Masks (Radial, Linear, Luminance vs Alpha)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                grid_tw(
                    [
                        mask_box("mask-radial-from-40%", tw!("mask-radial-from-40%")),
                        mask_box("mask-r-from-20% mask-r-to-100%", tw!("mask-r-from-20% mask-r-to-100%")),
                        mask_box(
                            "mask-b-from-[#505050] mask-type-luminance",
                            tw!("mask-b-from-[#505050] mask-b-from-0% mask-b-to-[#FFFFFF] mask-b-to-100% mask-type-luminance"),
                        ),
                        mask_box(
                            "mask-b-from-[#505050] mask-type-alpha",
                            tw!("mask-b-from-[#505050] mask-b-from-0% mask-b-to-[#FFFFFF] mask-b-to-100% mask-type-alpha"),
                        ),
                    ],
                    tw!("w-full grid-cols-2 gap-3"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let group_opacity_card = surface_card([col_tw(
            [
                text_tw(
                    "True Group Opacity (opacity-50)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                text_tw(
                    "Overlapping amber and sky discs composite offscreen first, then fade together at 50% with no dark seam.",
                    tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]"),
                )
                .into(),
                box_tw(
                    stack_tw(
                        [
                            box_tw(
                                Space::new().width(80).height(80),
                                tw!("absolute top-2 left-8 w-[80px] h-[80px] rounded-full bg-[#F59E0B]"),
                            ),
                            box_tw(
                                Space::new().width(80).height(80),
                                tw!("absolute top-2 left-20 w-[80px] h-[80px] rounded-full bg-[#38BDF8]"),
                            ),
                        ],
                        tw!("relative w-[200px] h-[96px]"),
                    ),
                    tw!(
                        "w-full h-[108px] items-center justify-center rounded-lg \
                         bg-[#F4F4F5] dark:bg-[#09090B] opacity-50"
                    ),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let mid_row = grid_tw([masks_card, group_opacity_card], tw!("w-full grid-cols-2 gap-4"));

        // 3. Live CSS Filter Toggle Pills + 2-Pass Gaussian text-shadow-lg
        let mut filter_pills: Vec<Element<'_, Message>> = FilterToggle::ALL
            .into_iter()
            .map(|f| {
                let active = self.filter_active[f.index()];
                pill_button(f.label(), active, Message::ToggleFilter(f))
            })
            .collect();
        filter_pills.push(pill_button("Clear", false, Message::ClearFilters));

        let mut combined_filter: IssStyle = IssStyle::new().merge(tw!(
            "w-[320px] h-[112px] p-4 rounded-xl \
             bg-linear-to-r from-[#F59E0B] via-[#FB7185] to-[#38BDF8] \
             items-center justify-center"
        ));
        for f in FilterToggle::ALL {
            if self.filter_active[f.index()] {
                combined_filter = combined_filter.merge(f.style());
            }
        }

        let filter_target = box_tw(
            col_tw(
                [
                    text_tw(
                        "Live GPU Filter Chain",
                        tw!("text-base font-bold text-[#09090B]"),
                    )
                    .into(),
                    text_tw(
                        "Toggle any combination of filter pills above",
                        tw!("text-xs font-medium text-[#18181B]"),
                    )
                    .into(),
                ],
                tw!("gap-1 items-center"),
            ),
            &combined_filter,
        );

        let text_shadow_headline = col_tw(
            [
                text_tw(
                    "Gaussian Text Shadow",
                    tw!(
                        "text-3xl font-bold tracking-tight text-[#09090B] dark:text-[#FAFAFA] \
                         text-shadow-lg text-shadow-[#F59E0B]/80"
                    ),
                )
                .into(),
                text_tw(
                    "text-shadow-lg text-shadow-[#F59E0B]/80 (2-pass separable WGSL Gaussian blur)",
                    tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                )
                .into(),
            ],
            tw!("gap-1.5 flex-1"),
        );

        let filter_section = surface_card([col_tw(
            [
                text_tw(
                    "Live Filter Pipeline & Gaussian Text Shadow",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                flex_tw(filter_pills, tw!("w-full flex-wrap gap-1.5")),
                row_tw(
                    [filter_target, text_shadow_headline],
                    tw!("w-full items-center gap-6 pt-1"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        col_tw([blend_section, mid_row, filter_section], tw!("w-full gap-5"))
    }

    // ------------------------------------------------------------------------
    // Tab 4: SVG, Motion & Interactive
    // ------------------------------------------------------------------------

    fn view_tab_svg_motion_interactive(&self) -> Element<'_, Message> {
        // 1. Vector SVG icons + live keyframe animations with motion-reduce toggle
        // Crisp 270-degree open arc + directional radar arrow (unmistakably asymmetric while spinning).
        let spinner_icon = || -> SvgScene {
            SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .path("M 12 3 A 9 9 0 1 1 3 12")
                .path("M 12 12 L 12 4")
                .path("M 9.2 6.8 L 12 4 L 14.8 6.8")
        };
        let bolt_icon = || -> SvgScene {
            SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .path("M 13 2 L 4 14 L 11 14 L 10 22 L 20 10 L 13 10 Z")
        };
        let compass_icon = || -> SvgScene {
            SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .circle(12.0, 12.0, 9.0)
                .path("M 16.2 7.8 L 14.1 14.1 L 7.8 16.2 L 9.9 9.9 Z")
        };
        let layers_icon = || -> SvgScene {
            SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .path("M 12 3 L 21 8 L 12 13 L 3 8 Z")
                .path("M 3 13 L 12 18 L 21 13")
                .path("M 3 17 L 12 22 L 21 17")
        };

        fn anim_card<'a>(
            label: &'static str,
            icon: Element<'a, Message>,
        ) -> Element<'a, Message> {
            box_tw(
                col_tw(
                    [
                        icon,
                        text_tw(
                            label,
                            tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("gap-2.5 items-center"),
                ),
                tw!(
                    "w-full p-4 rounded-xl bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
                     border border-[#E4E4E7] dark:border-[#27272A] items-center"
                ),
            )
        }

        let motion_header = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "Vector SVG Strokes & Auto-Clock Keyframe Animations",
                            tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                        text_tw(
                            "Hardware vector svg_tw strokes + live RedrawRequested playback. Toggle Pause to activate motion-reduce:animate-none (0% idle CPU).",
                            tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("gap-0.5 flex-1"),
                ),
                pill_button(
                    if self.motion_reduce {
                        "Resume animations"
                    } else {
                        "Pause (motion-reduce)"
                    },
                    self.motion_reduce,
                    Message::ToggleMotionReduce,
                ),
            ],
            tw!("w-full items-center justify-between gap-4"),
        );

        let anim_grid = grid_tw(
            [
                anim_card(
                    "animate-spin",
                    box_tw(
                        svg_tw(
                            spinner_icon(),
                            tw!("w-[36px] h-[36px] fill-none stroke-[#F59E0B] stroke-2"),
                        ),
                        tw!(
                            "w-[46px] h-[46px] rounded-xl items-center justify-center \
                             bg-[#FFFFFF] dark:bg-[#18181B] \
                             border border-[#E4E4E7] dark:border-[#27272A] \
                             border-t-2 border-t-[#F59E0B] dark:border-t-[#F59E0B] \
                             animate-spin motion-reduce:animate-none"
                        ),
                    ),
                ),
                anim_card(
                    "animate-ping",
                    box_tw(
                        svg_tw(
                            bolt_icon(),
                            tw!("w-[36px] h-[36px] fill-[#38BDF8]/30 stroke-[#38BDF8] stroke-2"),
                        ),
                        tw!("w-[40px] h-[40px] items-center justify-center animate-ping motion-reduce:animate-none"),
                    ),
                ),
                anim_card(
                    "animate-pulse",
                    box_tw(
                        svg_tw(
                            compass_icon(),
                            tw!("w-[36px] h-[36px] fill-[#FB7185]/25 stroke-[#FB7185] stroke-2"),
                        ),
                        tw!("w-[40px] h-[40px] items-center justify-center animate-pulse motion-reduce:animate-none"),
                    ),
                ),
                anim_card(
                    "animate-bounce",
                    box_tw(
                        svg_tw(
                            layers_icon(),
                            tw!("w-[36px] h-[36px] fill-none stroke-[#09090B] dark:stroke-[#FAFAFA] stroke-2"),
                        ),
                        tw!("w-[40px] h-[40px] items-center justify-center animate-bounce motion-reduce:animate-none"),
                    ),
                ),
            ],
            tw!("w-full grid-cols-4 gap-3"),
        );

        let motion_section = surface_card([col_tw([motion_header, anim_grid], tw!("w-full gap-4"))]);

        // 2. Scroll-snap deck + Interactive resize handles
        let snap_items: Vec<Element<'_, Message>> = [
            ("Card 01", "Wheel-scroll vertically, then pause", tw!("bg-[#F59E0B]/15 border-[#F59E0B]/40")),
            ("Card 02", "Smooth snap settles to 0% idle CPU", tw!("bg-[#38BDF8]/15 border-[#38BDF8]/40")),
            ("Card 03", "snap-y snap-mandatory scroll-smooth", tw!("bg-[#FB7185]/15 border-[#FB7185]/40")),
            ("Card 04", "Each card uses snap-start alignment", tw!("bg-[#71717A]/20 border-[#71717A]/40")),
        ]
        .into_iter()
        .map(|(title, sub, tint)| {
            box_tw(
                col_tw(
                    [
                        text_tw(
                            title,
                            tw!("text-sm font-semibold tabular-nums text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                        text_tw(sub, tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]")).into(),
                    ],
                    tw!("gap-1"),
                ),
                tint.merge(tw!(
                    "w-full h-[112px] p-4 rounded-xl border flex-col justify-center snap-start"
                )),
            )
        })
        .collect();

        let snap_card = surface_card([col_tw(
            [
                text_tw(
                    "Scroll-Snap Deck (snap-y snap-mandatory scroll-smooth)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                scroll_box_tw(
                    col_tw(snap_items, tw!("w-full gap-2")),
                    tw!(
                        "w-full h-[140px] p-2 rounded-xl overflow-y-auto \
                         snap-y snap-mandatory scroll-smooth \
                         bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
                         border border-[#E4E4E7] dark:border-[#27272A]"
                    ),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let resize_card = surface_card([col_tw(
            [
                text_tw(
                    "Interactive Drag-Resize Boxes (resize & resize-x)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                text_tw(
                    "Drag the bottom-right corner grip to resize live; dimensions update in real time.",
                    tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]"),
                )
                .into(),
                flex_tw(
                    [
                        box_tw(
                            Element::new(LiveSizeReadout::new("resize (both axes)")),
                            tw!(
                                "w-[220px] h-[108px] min-w-[140px] max-w-[340px] \
                                 min-h-[72px] max-h-[160px] p-3 rounded-xl resize overflow-hidden \
                                 bg-[#F4F4F5] dark:bg-[#09090B] \
                                 border border-[#D4D4D8] dark:border-[#3F3F46]"
                            ),
                        ),
                        box_tw(
                            Element::new(LiveSizeReadout::new("resize-x (horizontal)")),
                            tw!(
                                "w-[200px] h-[108px] min-w-[140px] max-w-[300px] \
                                 p-3 rounded-xl resize-x overflow-hidden \
                                 bg-[#F4F4F5] dark:bg-[#09090B] \
                                 border border-[#D4D4D8] dark:border-[#3F3F46]"
                            ),
                        ),
                    ],
                    tw!("w-full flex-wrap gap-3 items-start"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let mid_row = grid_tw([snap_card, resize_card], tw!("w-full grid-cols-2 gap-4"));

        // 3. field-sizing-content, select-all/select-none, and accent-* native controls
        let field_and_select = surface_card([col_tw(
            [
                text_tw(
                    "field-sizing-content & user-select",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                row_tw(
                    [
                        input_tw(
                            "Type...",
                            &self.field_text,
                            tw!(
                                "field-sizing-content min-w-[64px] max-w-[420px] px-3 py-2 \
                                 rounded-lg text-sm bg-[#FFFFFF] dark:bg-[#09090B] \
                                 text-[#09090B] dark:text-[#FAFAFA] \
                                 border border-[#D4D4D8] dark:border-[#3F3F46]"
                            ),
                        )
                        .on_input(Message::FieldTextChanged)
                        .into(),
                        text_tw(
                            format!("{} chars", self.field_text.chars().count()),
                            tw!("text-xs tabular-nums text-[#52525B] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("items-center gap-3"),
                ),
                row_tw(
                    [
                        box_tw(
                            text_tw(
                                "select-all: click or drag inside",
                                tw!("text-xs text-[#09090B] dark:text-[#FAFAFA]"),
                            ),
                            tw!(
                                "px-3 py-2 rounded-lg select-all \
                                 bg-[#F4F4F5] dark:bg-[#09090B] \
                                 border border-[#E4E4E7] dark:border-[#27272A]"
                            ),
                        ),
                        box_tw(
                            text_tw(
                                "select-none: drag blocked",
                                tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]"),
                            ),
                            tw!(
                                "px-3 py-2 rounded-lg select-none \
                                 bg-[#F4F4F5] dark:bg-[#09090B] \
                                 border border-[#E4E4E7] dark:border-[#27272A]"
                            ),
                        ),
                    ],
                    tw!("gap-3"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let accent_controls = surface_card([col_tw(
            [
                text_tw(
                    "Native Controls with accent-* (Slider, Toggler, Radio)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                row_tw(
                    [
                        slider(0.0..=100.0, self.accent_slider, Message::SliderChanged).tw(tw!(
                            "w-[200px] accent-[#F59E0B]"
                        )),
                        text_tw(
                            format!("{:.0}%", self.accent_slider),
                            tw!("text-xs font-semibold tabular-nums text-[#09090B] dark:text-[#FAFAFA]"),
                        )
                        .into(),
                    ],
                    tw!("items-center gap-3"),
                ),
                row_tw(
                    [
                        toggler(self.accent_toggled)
                            .label("Amber accent toggler")
                            .on_toggle(Message::TogglerChanged)
                            .tw(tw!("accent-[#F59E0B]")),
                        radio("Sky A", 1u8, Some(self.accent_radio), Message::RadioChanged)
                            .tw(tw!("accent-[#38BDF8]")),
                        radio("Sky B", 2u8, Some(self.accent_radio), Message::RadioChanged)
                            .tw(tw!("accent-[#38BDF8]")),
                    ],
                    tw!("items-center gap-4"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let bottom_row = grid_tw(
            [field_and_select, accent_controls],
            tw!("w-full grid-cols-2 gap-4"),
        );

        col_tw([motion_section, mid_row, bottom_row], tw!("w-full gap-5"))
    }

    // ------------------------------------------------------------------------
    // Tab 5: Typography & G9
    // ------------------------------------------------------------------------

    fn view_tab_typography_g9(&self) -> Element<'_, Message> {
        // 1. font-feature-settings & font-variant-numeric side by side
        let feat_row = |tag: &'static str, sample: &'static str, st: TwStyle| -> Element<'_, Message> {
            row_tw(
                [
                    text_tw(
                        tag,
                        tw!("w-[195px] text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                    )
                    .into(),
                    text_tw(
                        sample,
                        st.merge(tw!("text-base text-[#09090B] dark:text-[#FAFAFA]")),
                    )
                    .into(),
                ],
                tw!("w-full items-center gap-3 py-1 border-b border-[#E4E4E7]/60 dark:border-[#27272A]/60"),
            )
        };

        let ffs_card = surface_card([col_tw(
            [
                text_tw(
                    "font-feature-settings (#65)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                feat_row("plain baseline", "1111 / 8888  1/2  1st  0000  Small Caps", tw!("")),
                feat_row(
                    "font-features-[\"tnum\"]",
                    "1111111111 vs 8888888888 (1234567890)",
                    tw!("font-features-[\"tnum\"]"),
                ),
                feat_row(
                    "font-features-[\"frac\"]",
                    "1/2  3/4  5/8  11/16",
                    tw!("font-features-[\"frac\"]"),
                ),
                feat_row(
                    "font-features-[\"smcp\"]",
                    "Small Caps Typography Engine",
                    tw!("font-features-[\"smcp\"]"),
                ),
                feat_row(
                    "font-features-[\"zero\"]",
                    "0000  0123456789",
                    tw!("font-features-[\"zero\"]"),
                ),
                feat_row(
                    "font-features-[\"ordn\"]",
                    "1st  2nd  3rd  4th",
                    tw!("font-features-[\"ordn\"]"),
                ),
            ],
            tw!("w-full gap-1.5"),
        )]);

        let fvn_card = surface_card([col_tw(
            [
                text_tw(
                    "font-variant-numeric (#64)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                feat_row("tabular-nums", "1234567890  1111 / 8888", tw!("tabular-nums")),
                feat_row("diagonal-fractions", "1/2  3/4  5/8", tw!("diagonal-fractions")),
                feat_row("stacked-fractions", "1/2  3/4  5/8", tw!("stacked-fractions")),
                feat_row("slashed-zero", "0000  0123456789", tw!("slashed-zero")),
                feat_row("ordinal", "1st  2nd  3rd  4th", tw!("ordinal")),
                feat_row("oldstyle-nums", "1234567890", tw!("oldstyle-nums")),
            ],
            tw!("w-full gap-1.5"),
        )]);

        let typo_row = grid_tw([ffs_card, fvn_card], tw!("w-full grid-cols-2 gap-4"));

        // 2. font-smoothing (#60) + list-style-image (#69)
        let smoothing_card = surface_card([col_tw(
            [
                text_tw(
                    "Font Smoothing (#60: DISABLE_HINTING vs Hinted)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                grid_tw(
                    [
                        box_tw(
                            col_tw(
                                [
                                    text_tw(
                                        "antialiased",
                                        tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "Quick Brown Fox",
                                        tw!("text-2xl font-semibold antialiased text-[#09090B] dark:text-[#FAFAFA]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "Unhinted smooth outlines with lighter optical grayscale weight.",
                                        tw!("text-sm antialiased text-[#3F3F46] dark:text-[#D4D4D8]"),
                                    )
                                    .into(),
                                ],
                                tw!("gap-1.5"),
                            ),
                            tw!(
                                "p-3.5 rounded-lg bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
                                 border border-[#E4E4E7] dark:border-[#27272A]"
                            ),
                        ),
                        box_tw(
                            col_tw(
                                [
                                    text_tw(
                                        "subpixel-antialiased",
                                        tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "Quick Brown Fox",
                                        tw!("text-2xl font-semibold subpixel-antialiased text-[#09090B] dark:text-[#FAFAFA]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "Hinted crisp pixel-grid-aligned stems at full optical contrast.",
                                        tw!("text-sm subpixel-antialiased text-[#3F3F46] dark:text-[#D4D4D8]"),
                                    )
                                    .into(),
                                ],
                                tw!("gap-1.5"),
                            ),
                            tw!(
                                "p-3.5 rounded-lg bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
                                 border border-[#E4E4E7] dark:border-[#27272A]"
                            ),
                        ),
                    ],
                    tw!("w-full grid-cols-2 gap-3"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        static LIST_INSIDE_STYLE: std::sync::OnceLock<IssStyle> = std::sync::OnceLock::new();
        static LIST_OUTSIDE_STYLE: std::sync::OnceLock<IssStyle> = std::sync::OnceLock::new();
        let list_inside_style = LIST_INSIDE_STYLE.get_or_init(|| {
            let marker_uri = amber_diamond_png_data_uri();
            parse_classes(&format!(
                "w-full gap-1.5 list-inside list-image-[url({marker_uri})]"
            ))
            .expect("list-inside style")
        });
        let list_outside_style = LIST_OUTSIDE_STYLE.get_or_init(|| {
            let marker_uri = amber_diamond_png_data_uri();
            parse_classes(&format!(
                "w-full pl-6 gap-1.5 list-outside list-image-[url({marker_uri})]"
            ))
            .expect("list-outside style")
        });

        let list_card = surface_card([col_tw(
            [
                text_tw(
                    "list-style-image (#69: inline base64 PNG marker)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                grid_tw(
                    [
                        col_tw(
                            [
                                text_tw(
                                    "list-inside",
                                    tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                                )
                                .into(),
                                list_tw(
                                    [
                                        list_item_tw(
                                            "Cached PNG marker inside flow",
                                            tw!("text-sm text-[#09090B] dark:text-[#FAFAFA]"),
                                        ),
                                        list_item_tw(
                                            "Zero repeat PNG decodes per frame",
                                            tw!("text-sm text-[#09090B] dark:text-[#FAFAFA]"),
                                        ),
                                    ],
                                    list_inside_style,
                                ),
                            ],
                            tw!("gap-2"),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "list-outside",
                                    tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                                )
                                .into(),
                                list_tw(
                                    [
                                        list_item_tw(
                                            "Marker hangs in left/RTL gutter",
                                            tw!("text-sm text-[#09090B] dark:text-[#FAFAFA]"),
                                        ),
                                        list_item_tw(
                                            "Toggle RTL in header to mirror",
                                            tw!("text-sm text-[#09090B] dark:text-[#FAFAFA]"),
                                        ),
                                    ],
                                    list_outside_style,
                                ),
                            ],
                            tw!("gap-2"),
                        ),
                    ],
                    tw!("w-full grid-cols-2 gap-4"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let mid_row = grid_tw([smoothing_card, list_card], tw!("w-full grid-cols-2 gap-4"));

        // 3. background-attachment (#90: bg-scroll vs bg-local vs bg-fixed)
        let bg_att_box = |tag: &'static str, att_tw: TwStyle| -> Element<'_, Message> {
            let lines: Vec<Element<'_, Message>> = (1..=8)
                .map(|i| {
                    text_tw(
                        format!("Row {i:02}: scroll me with wheel"),
                        tw!("text-xs font-medium tabular-nums text-[#FAFAFA]"),
                    )
                    .into()
                })
                .collect();
            col_tw(
                [
                    text_tw(
                        tag,
                        tw!("text-[11px] font-mono font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                    )
                    .into(),
                    box_tw(
                        col_tw(lines, tw!("w-full p-3 gap-2")),
                        att_tw.merge(tw!(
                            "w-full h-[116px] overflow-y-auto rounded-xl \
                             bg-linear-to-b from-[#F59E0B] via-[#18181B] to-[#38BDF8] \
                             border border-[#E4E4E7] dark:border-[#3F3F46]"
                        )),
                    ),
                ],
                tw!("gap-1.5"),
            )
        };

        let bg_att_section = surface_card([col_tw(
            [
                text_tw(
                    "background-attachment (#90: wheel-scroll each box to compare)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                grid_tw(
                    [
                        bg_att_box("bg-scroll (box-anchored)", tw!("bg-scroll")),
                        bg_att_box("bg-local (scrolls with content)", tw!("bg-local")),
                        bg_att_box("bg-fixed (viewport-anchored)", tw!("bg-fixed")),
                    ],
                    tw!("w-full grid-cols-3 gap-3"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        // 4. touch-action (#178), will-change (#180), and forced-color-adjust (#184)
        let touch_box = |tag: &'static str, hint: &'static str, ta_tw: TwStyle| -> Element<'_, Message> {
            let rows: Vec<Element<'_, Message>> = (1..=7)
                .map(|i| {
                    text_tw(
                        format!("Item {i:02} ({hint})"),
                        tw!("text-xs tabular-nums text-[#3F3F46] dark:text-[#D4D4D8]"),
                    )
                    .into()
                })
                .collect();
            col_tw(
                [
                    text_tw(
                        tag,
                        tw!("text-[11px] font-mono text-[#52525B] dark:text-[#A1A1AA]"),
                    )
                    .into(),
                    scroll_box_tw(
                        col_tw(rows, tw!("w-full p-2.5 gap-1.5")),
                        ta_tw.merge(tw!(
                            "w-full h-[92px] overflow-y-auto rounded-lg \
                             bg-[#F4F4F5]/70 dark:bg-[#09090B]/60 \
                             border border-[#E4E4E7] dark:border-[#27272A]"
                        )),
                    ),
                ],
                tw!("gap-1.5"),
            )
        };

        let touch_card = surface_card([col_tw(
            [
                text_tw(
                    "touch-action (#178: wheel/touch axis filter)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                grid_tw(
                    [
                        touch_box("touch-none", "scroll blocked", tw!("touch-none")),
                        touch_box("touch-pan-y", "vertical allowed", tw!("touch-pan-y")),
                    ],
                    tw!("w-full grid-cols-2 gap-3"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let wc_and_fca_card = surface_card([col_tw(
            [
                text_tw(
                    "will-change (#180) & forced-color-adjust (#184)",
                    tw!("text-sm font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                )
                .into(),
                row_tw(
                    [
                        box_tw(
                            col_tw(
                                [
                                    text_tw(
                                        "will-change-transform",
                                        tw!("text-[11px] font-mono font-semibold text-[#09090B] dark:text-[#FAFAFA]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "GPU texture pinned across idle frames",
                                        tw!("text-xs text-[#52525B] dark:text-[#A1A1AA]"),
                                    )
                                    .into(),
                                ],
                                tw!("gap-1"),
                            ),
                            tw!(
                                "flex-1 p-3 rounded-lg rotate-1 will-change-transform \
                                 bg-[#F4F4F5] dark:bg-[#09090B] \
                                 border border-[#D4D4D8] dark:border-[#3F3F46]"
                            ),
                        ),
                        box_tw(
                            col_tw(
                                [
                                    text_tw(
                                        "forced-color-adjust-none",
                                        tw!("text-[11px] font-mono font-semibold text-[#09090B]"),
                                    )
                                    .into(),
                                    text_tw(
                                        "Keeps amber fill when Forced Colors is ON",
                                        tw!("text-xs text-[#18181B]"),
                                    )
                                    .into(),
                                ],
                                tw!("gap-1"),
                            ),
                            tw!(
                                "flex-1 p-3 rounded-lg forced-color-adjust-none \
                                 bg-[#F59E0B] border-2 border-[#38BDF8]"
                            ),
                        ),
                    ],
                    tw!("w-full gap-3 items-stretch"),
                ),
            ],
            tw!("w-full gap-3"),
        )]);

        let bottom_row = grid_tw([touch_card, wc_and_fca_card], tw!("w-full grid-cols-2 gap-4"));

        col_tw(
            [typo_row, mid_row, bg_att_section, bottom_row],
            tw!("w-full gap-5"),
        )
    }
}

// ============================================================================
// Reusable Monochrome Card & Pill Helpers
// ============================================================================

fn surface_card<'a>(
    children: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    col_tw(
        children,
        tw!(
            "w-full p-4 rounded-xl bg-[#FFFFFF] dark:bg-[#18181B] \
             border border-[#E4E4E7] dark:border-[#27272A]"
        ),
    )
}

fn pill_button<'a>(label: &'static str, active: bool, msg: Message) -> Element<'a, Message> {
    let btn_cls = if active {
        tw!(
            "px-2.5 py-1 rounded-md bg-[#09090B] dark:bg-[#FAFAFA] \
             border border-[#09090B] dark:border-[#FAFAFA]"
        )
    } else {
        tw!(
            "px-2.5 py-1 rounded-md bg-[#F4F4F5] dark:bg-[#09090B] \
             hover:bg-[#E4E4E7] dark:hover:bg-[#27272A] \
             border border-[#E4E4E7] dark:border-[#27272A]"
        )
    };
    let txt_cls = if active {
        tw!("text-[11px] font-mono font-semibold text-[#FAFAFA] dark:text-[#09090B]")
    } else {
        tw!("text-[11px] font-mono font-medium text-[#3F3F46] dark:text-[#D4D4D8]")
    };
    button(text(label).tw(txt_cls)).on_press(msg).tw(btn_cls)
}

// ============================================================================
// Inline 8x8 Crisp Amber Diamond PNG (`data:image/png;base64,...`) for `#69`
// ============================================================================

fn amber_diamond_png_data_uri() -> &'static str {
    static URI: OnceLock<String> = OnceLock::new();
    URI.get_or_init(|| {
        const W: u32 = 8;
        const H: u32 = 8;
        let mut rgba = vec![0u8; (W * H * 4) as usize];
        for y in 0..H {
            for x in 0..W {
                let dx = (x as i32 * 2 - 7).abs();
                let dy = (y as i32 * 2 - 7).abs();
                if dx + dy <= 6 {
                    let i = ((y * W + x) as usize) * 4;
                    rgba[i] = 0xF5;
                    rgba[i + 1] = 0x9E;
                    rgba[i + 2] = 0x0B;
                    rgba[i + 3] = 0xFF;
                }
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, W, H);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().expect("png header");
            writer.write_image_data(&rgba).expect("png data");
        }
        const B64: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::from("data:image/png;base64,");
        for chunk in png_bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(B64[((n >> 18) & 63) as usize] as char);
            out.push(B64[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 {
                B64[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                B64[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        out
    })
}

// ============================================================================
// Live Size Readout Widget (Reads Live Parent Layout Size During Draw)
// ============================================================================

struct LiveSizeReadout {
    title: &'static str,
}

impl LiveSizeReadout {
    fn new(title: &'static str) -> Self {
        Self { title }
    }
}

impl<M, Theme, Renderer> Widget<M, Theme, Renderer> for LiveSizeReadout
where
    Renderer: adv_text::Renderer<Font = Font>,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        let w = if max.width.is_finite() {
            max.width.max(60.0)
        } else {
            160.0
        };
        let h = if max.height.is_finite() {
            max.height.max(40.0)
        } else {
            60.0
        };
        layout::Node::new(Size::new(w, h))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        // Outer box has p-3 (24px) + 1px border each side (2px) = 26px on each axis.
        let label = format!(
            "{:.0} x {:.0} px",
            (b.width + 26.0).round(),
            (b.height + 26.0).round()
        );
        let subtitle_color = iced::Color {
            a: style.text_color.a * 0.72,
            ..style.text_color
        };
        renderer.fill_text(
            adv_text::Text {
                content: self.title.to_owned(),
                bounds: Size::new(b.width, 18.0),
                size: Pixels(11.0),
                line_height: adv_text::LineHeight::Absolute(Pixels(16.0)),
                font: Font::MONOSPACE,
                align_x: adv_text::Alignment::Left,
                align_y: alignment::Vertical::Top,
                shaping: adv_text::Shaping::Basic,
                wrapping: adv_text::Wrapping::None,
            },
            b.position(),
            subtitle_color,
            *viewport,
        );
        renderer.fill_text(
            adv_text::Text {
                content: label,
                bounds: Size::new(b.width, (b.height - 22.0).max(20.0)),
                size: Pixels(13.0),
                line_height: adv_text::LineHeight::Absolute(Pixels(20.0)),
                font: Font::DEFAULT,
                align_x: adv_text::Alignment::Left,
                align_y: alignment::Vertical::Top,
                shaping: adv_text::Shaping::Basic,
                wrapping: adv_text::Wrapping::None,
            },
            Point::new(b.x, b.y + 22.0),
            style.text_color,
            *viewport,
        );
    }
}

// ============================================================================
// MediaPrefsScope Widget (Propagates Forced Colors & Reduced Motion Live)
// ============================================================================

struct MediaPrefsScope<'a, M, Theme, Renderer> {
    viewport: IssViewport,
    content: Element<'a, M, Theme, Renderer>,
}

impl<'a, M, Theme, Renderer> MediaPrefsScope<'a, M, Theme, Renderer> {
    fn new(viewport: IssViewport, content: Element<'a, M, Theme, Renderer>) -> Self {
        Self { viewport, content }
    }
}

impl<'a, M, Theme, Renderer> Widget<M, Theme, Renderer> for MediaPrefsScope<'a, M, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        with_media_prefs(&self.viewport, || {
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        with_media_prefs(&self.viewport, || {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        with_media_prefs(&self.viewport, || {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        });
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
        with_media_prefs(&self.viewport, || {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        with_media_prefs(&self.viewport, || {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        })
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let vp = self.viewport.clone();
        with_media_prefs(&vp, || {
            self.content
                .as_widget_mut()
                .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
        })
        .map(|inner| overlay::Element::new(Box::new(MediaPrefsOverlay { vp, inner })))
    }
}

struct MediaPrefsOverlay<'a, M, Theme, Renderer> {
    vp: IssViewport,
    inner: overlay::Element<'a, M, Theme, Renderer>,
}

impl<M, Theme, Renderer> iced::advanced::Overlay<M, Theme, Renderer>
    for MediaPrefsOverlay<'_, M, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        with_media_prefs(&self.vp, || self.inner.as_overlay_mut().layout(renderer, bounds))
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        with_media_prefs(&self.vp, || {
            self.inner
                .as_overlay()
                .draw(renderer, theme, style, layout, cursor);
        });
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        with_media_prefs(&self.vp, || {
            self.inner
                .as_overlay_mut()
                .update(event, layout, cursor, renderer, clipboard, shell);
        });
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        with_media_prefs(&self.vp, || {
            self.inner
                .as_overlay()
                .mouse_interaction(layout, cursor, renderer)
        })
    }
}

// ============================================================================
// ModalHost Widget (Real Iced Overlay Hosted Inside `iss::backdrop_host`)
// ============================================================================

struct ModalHost<'a, M, Theme, Renderer> {
    base: Element<'a, M, Theme, Renderer>,
    modal: Option<Element<'a, M, Theme, Renderer>>,
    on_backdrop_click: M,
}

impl<'a, M, Theme, Renderer> ModalHost<'a, M, Theme, Renderer> {
    fn new(
        base: Element<'a, M, Theme, Renderer>,
        modal: Option<Element<'a, M, Theme, Renderer>>,
        on_backdrop_click: M,
    ) -> Self {
        Self {
            base,
            modal,
            on_backdrop_click,
        }
    }
}

impl<'a, M, Theme, Renderer> Widget<M, Theme, Renderer> for ModalHost<'a, M, Theme, Renderer>
where
    M: Clone + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        let mut c = vec![Tree::new(&self.base)];
        if let Some(ref m) = self.modal {
            c.push(Tree::new(m));
        }
        c
    }

    fn diff(&self, tree: &mut Tree) {
        if let Some(ref m) = self.modal {
            tree.diff_children(&[&self.base, m]);
        } else {
            tree.diff_children(std::slice::from_ref(&self.base));
        }
    }

    fn size(&self) -> Size<Length> {
        self.base.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.base
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.base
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
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.base.as_widget_mut().update(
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

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.base.as_widget().mouse_interaction(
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
        _layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        _translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let modal = self.modal.as_mut()?;
        let modal_tree = tree.children.get_mut(1)?;
        Some(overlay::Element::new(Box::new(ModalOverlay {
            content: modal,
            tree: modal_tree,
            on_backdrop_click: self.on_backdrop_click.clone(),
        })))
    }
}

struct ModalOverlay<'a, 'b, M, Theme, Renderer> {
    content: &'b mut Element<'a, M, Theme, Renderer>,
    tree: &'b mut Tree,
    on_backdrop_click: M,
}

impl<M, Theme, Renderer> iced::advanced::Overlay<M, Theme, Renderer>
    for ModalOverlay<'_, '_, M, Theme, Renderer>
where
    M: Clone,
    Renderer: iced::advanced::Renderer,
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(self.tree, renderer, &layout::Limits::new(bounds, bounds))
            .move_to(Point::ORIGIN)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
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

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let vp = layout.bounds();
        self.content.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &vp,
        );
        if shell.is_event_captured() {
            return;
        }
        // Clicking outside the centered 480px dialog card dismisses the frosted modal.
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(pos) = cursor.position() {
                let dialog_hit = layout
                    .children()
                    .next()
                    .and_then(|s| s.children().next())
                    .map(|d| d.bounds());
                let inside_dialog = dialog_hit.is_some_and(|b| b.contains(pos));
                if !inside_dialog {
                    shell.publish(self.on_backdrop_click.clone());
                }
            }
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let vp = layout.bounds();
        self.content
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, &vp, renderer)
    }
}

#[cfg(all(test, feature = "wgpu", not(feature = "tiny-skia")))]
mod perf_profile {
    use super::*;
    use iced::advanced::Renderer as _;
    use iced_graphics::{Shell as GShell, Viewport};
    use iced_wgpu::wgpu;
    use std::time::Instant;

    #[test]
    fn profile_all_v03_eye_test_scenarios() {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
            flags: wgpu::InstanceFlags::empty(),
            ..Default::default()
        });
        let adapter = iced::futures::executor::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            },
        ))
        .expect("wgpu adapter");
        let (device, queue) = iced::futures::executor::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("v03_eye_test perf profile device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits {
                    max_bind_groups: 2,
                    max_non_sampler_bindings: 2048,
                    ..wgpu::Limits::default()
                },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            },
        ))
        .expect("wgpu device");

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
        let (w, h, sf) = (1280u32, 820u32, 1.0f32);
        let target_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("perf_profile swapchain bgra8unormsrgb"),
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
        let gvp = Viewport::with_physical_size(Size::new(w, h), sf);

        let mut app = App::new();
        let mut tree: Option<Tree> = None;

        println!(
            "{:<36} | {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} | {:>7} | {:>3} {:>6} | {:>3} {:>5} | {:>5} | {:>6} | {:>5}",
            "Scenario",
            "view",
            "diff",
            "lay",
            "draw",
            "ovly",
            "pres",
            "TOTAL",
            "ss#",
            "ss_ms",
            "gp#",
            "gp_ms",
            "hit/m",
            "up_KB",
            "rtxt#"
        );
        println!("{}", "-".repeat(134));

        let mut run_step = |label: &str, app: &App| {
            iss::__testing::gpu::reset_gpu_perf_stats();
            iss::_reset_raw_text_shape_stats();
            let t_total = Instant::now();

            let t0 = Instant::now();
            let mut ui = app.view();
            let view_ms = t0.elapsed().as_secs_f64() * 1e3;

            let t1 = Instant::now();
            let tr = match tree.as_mut() {
                Some(t) => {
                    t.diff(&ui);
                    t
                }
                None => {
                    tree = Some(Tree::new(&ui));
                    tree.as_mut().unwrap()
                }
            };
            let diff_ms = t1.elapsed().as_secs_f64() * 1e3;

            let t2 = Instant::now();
            let node = ui.as_widget_mut().layout(
                tr,
                &renderer,
                &layout::Limits::new(Size::ZERO, lvp.size()),
            );
            let layout_ms = t2.elapsed().as_secs_f64() * 1e3;

            let theme = app.iced_theme();
            let style = renderer::Style {
                text_color: if app.dark_mode {
                    iced::Color::WHITE
                } else {
                    iced::Color::BLACK
                },
            };

            let t3 = Instant::now();
            renderer.reset(lvp);
            ui.as_widget().draw(
                tr,
                &mut renderer,
                &theme,
                &style,
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &lvp,
            );
            let draw_ms = t3.elapsed().as_secs_f64() * 1e3;

            let t4 = Instant::now();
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
                    &theme,
                    &style,
                    Layout::new(&ov_node),
                    mouse::Cursor::Unavailable,
                );
            }
            let ovly_ms = t4.elapsed().as_secs_f64() * 1e3;

            let t5 = Instant::now();
            let _sub = renderer.present(
                Some(iced::Color::BLACK),
                surface_format,
                &target_view,
                &gvp,
            );
            let pres_ms = t5.elapsed().as_secs_f64() * 1e3;
            let total_ms = t_total.elapsed().as_secs_f64() * 1e3;

            let stats = iss::__testing::gpu::gpu_perf_stats();
            let (rtxt_calls, _rtxt_us) = iss::_raw_text_shape_stats();
            println!(
                "{:<36} | {:>6.2} {:>6.2} {:>6.2} {:>6.2} {:>6.2} {:>6.2} | {:>7.2} | {:>3} {:>6.2} | {:>3} {:>5.2} | {:>2}/{:<2} | {:>6.0} | {:>5}",
                label,
                view_ms,
                diff_ms,
                layout_ms,
                draw_ms,
                ovly_ms,
                pres_ms,
                total_ms,
                stats.screenshot_calls,
                stats.screenshot_us as f64 / 1e3,
                stats.gpu_present_calls,
                stats.gpu_present_us as f64 / 1e3,
                stats.subtree_cache_hits,
                stats.subtree_cache_misses,
                stats.gpu_upload_bytes as f64 / 1024.0,
                rtxt_calls,
            );
            if stats.screenshot_calls > 0 {
                println!(
                    "   ss breakdown: subtree={} b_flush={} b_final={} overlay={} mix_blend={}",
                    stats.screenshot_subtree_calls,
                    stats.screenshot_backdrop_flush_calls,
                    stats.screenshot_backdrop_final_calls,
                    stats.screenshot_overlay_calls,
                    stats.screenshot_mix_blend_calls,
                );
            }
        };

        // 1. Initial Cold Frame + Steady Frame on Tab 1
        run_step("Tab 1: Glass (COLD frame 0)", &app);
        run_step("Tab 1: Glass (warm frame 1)", &app);

        // Tab 1 state updates
        let _ = app.update(Message::OpenModal);
        run_step("Tab 1: Open Frosted Modal", &app);
        run_step("Tab 1: Frosted Modal (warm)", &app);
        let _ = app.update(Message::CloseModal);
        run_step("Tab 1: Close Frosted Modal", &app);
        let _ = app.update(Message::ToggleDark);
        run_step("Tab 1: Toggle Light Mode", &app);
        let _ = app.update(Message::ToggleDark);
        run_step("Tab 1: Toggle Dark Mode back", &app);

        // 2. Switch Tab 1 -> Tab 2 (Cold + State updates)
        let _ = app.update(Message::SelectTab(Tab::TransformsHitTest));
        run_step("Switch -> Tab 2: Transforms (COLD)", &app);
        run_step("Tab 2: Transforms (warm)", &app);
        for i in 0..6 {
            let _ = app.update(Message::HitTransformCard(i));
            run_step(&format!("Tab 2: Click card #{i}"), &app);
        }
        let _ = app.update(Message::ToggleFlip);
        run_step("Tab 2: Click Flip (back)", &app);
        let _ = app.update(Message::ToggleFlip);
        run_step("Tab 2: Click Flip (front)", &app);

        // 3. Switch Tab 2 -> Tab 3 (Cold + State updates)
        let _ = app.update(Message::SelectTab(Tab::BlendMasksFilters));
        run_step("Switch -> Tab 3: Blend/Filt (COLD)", &app);
        run_step("Tab 3: Blend/Filt (warm)", &app);
        let _ = app.update(Message::SelectBlend(BlendChoice::Screen));
        run_step("Tab 3: Blend -> Screen", &app);
        let _ = app.update(Message::SelectBlend(BlendChoice::Difference));
        run_step("Tab 3: Blend -> Difference", &app);
        let _ = app.update(Message::ToggleFilter(FilterToggle::BlurXs));
        run_step("Tab 3: Toggle Filter blur-xs", &app);
        let _ = app.update(Message::ToggleFilter(FilterToggle::Grayscale));
        run_step("Tab 3: Toggle Filter grayscale", &app);
        let _ = app.update(Message::ToggleFilter(FilterToggle::DropShadowLg));
        run_step("Tab 3: Toggle Filter drop-shadow-lg", &app);

        // 4. Switch Tab 3 -> Tab 4 (Cold + State updates)
        let _ = app.update(Message::SelectTab(Tab::SvgMotionInteractive));
        run_step("Switch -> Tab 4: SVG/Motion (COLD)", &app);
        run_step("Tab 4: SVG/Motion (warm)", &app);
        let _ = app.update(Message::FieldTextChanged("Hello!".into()));
        run_step("Tab 4: Type char in field-sizing", &app);
        let _ = app.update(Message::ToggleMotionReduce);
        run_step("Tab 4: Click Pause motion-reduce", &app);
        let _ = app.update(Message::SliderChanged(82.0));
        run_step("Tab 4: Drag slider -> 82%", &app);
        let _ = app.update(Message::ToggleMotionReduce);

        // 5. Switch Tab 4 -> Tab 5 (Cold + State updates)
        let _ = app.update(Message::SelectTab(Tab::TypographyG9));
        run_step("Switch -> Tab 5: Typo/G9 (COLD)", &app);
        run_step("Tab 5: Typo/G9 (warm)", &app);
        let _ = app.update(Message::ToggleForcedColors);
        run_step("Tab 5: Toggle Forced Colors ON", &app);
        let _ = app.update(Message::ToggleForcedColors);
        run_step("Tab 5: Toggle Forced Colors OFF", &app);
        let _ = app.update(Message::ToggleRtl);
        run_step("Tab 5: Toggle RTL ON", &app);
        let _ = app.update(Message::ToggleRtl);
        run_step("Tab 5: Toggle RTL OFF", &app);

        // 6. Revisit all tabs (Tab 5 -> 1 -> 2 -> 3 -> 4 -> 5)
        let _ = app.update(Message::SelectTab(Tab::GlassOverlays));
        run_step("Revisit -> Tab 1: Glass", &app);
        let _ = app.update(Message::SelectTab(Tab::TransformsHitTest));
        run_step("Revisit -> Tab 2: Transforms", &app);
        let _ = app.update(Message::SelectTab(Tab::BlendMasksFilters));
        run_step("Revisit -> Tab 3: Blend/Filt", &app);
        let _ = app.update(Message::SelectTab(Tab::SvgMotionInteractive));
        run_step("Revisit -> Tab 4: SVG/Motion", &app);
        let _ = app.update(Message::SelectTab(Tab::TypographyG9));
        run_step("Revisit -> Tab 5: Typo/G9", &app);

        println!(
            "Final SVG cache stats: {:?}, bg_url decodes: {}",
            iss::_svg_wgpu_cache_stats(),
            iss::_bg_url_decode_count()
        );
    }

    #[test]
    fn profile_cold_tab4_first_visit() {
        use iced::advanced::layout::Layout;
        use iced::advanced::widget::tree::Tree;
        use iced::advanced::{layout, renderer};
        use iced::{mouse, window, Color, Event, Font, Pixels, Rectangle, Size};
        use iced_graphics::{Shell as GShell, Viewport};
        use iced_wgpu::wgpu;
        use std::time::{Duration, Instant};

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
            flags: wgpu::InstanceFlags::empty(),
            ..Default::default()
        });
        let Some(adapter) = iced::futures::executor::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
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
        }) else {
            return;
        };
        let Ok((device, queue)) = iced::futures::executor::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("v03_eye_test cold tab4 profiler"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits {
                    max_bind_groups: 2,
                    max_non_sampler_bindings: 2048,
                    ..wgpu::Limits::default()
                },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            },
        )) else {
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
            label: Some("v03_eye_test cold tab4 target"),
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
        let lvp = Rectangle::with_size(Size::new(1280.0, 820.0));
        let gvp = Viewport::with_physical_size(Size::new(1280, 820), 1.0);
        let mut app = App::new();
        let mut tree_opt: Option<Tree> = None;
        let mut now = Instant::now();
        let mut cb = iced::advanced::clipboard::Null;

        let mut step = |label: &str, app: &App, tick_anim: bool| {
            iss::__testing::gpu::reset_gpu_perf_stats();
            let t0 = Instant::now();
            let mut el = app.view();
            let tv = t0.elapsed().as_secs_f64() * 1e3;
            let tr = match tree_opt.as_mut() {
                Some(t) => {
                    t.diff(&el);
                    t
                }
                None => {
                    tree_opt = Some(Tree::new(&el));
                    tree_opt.as_mut().unwrap()
                }
            };
            let t_lay = Instant::now();
            let node = el.as_widget_mut().layout(
                tr,
                &renderer,
                &layout::Limits::new(Size::ZERO, lvp.size()),
            );
            let lay_ms = t_lay.elapsed().as_secs_f64() * 1e3;
            if tick_anim {
                now += Duration::from_millis(32);
                let mut msgs = Vec::new();
                let mut shell = iced::advanced::Shell::new(&mut msgs);
                el.as_widget_mut().update(
                    tr,
                    &Event::Window(window::Event::RedrawRequested(now)),
                    Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &renderer,
                    &mut cb,
                    &mut shell,
                    &lvp,
                );
            }
            let t_dr = Instant::now();
            iced::advanced::Renderer::reset(&mut renderer, lvp);
            el.as_widget().draw(
                tr,
                &mut renderer,
                &app.iced_theme(),
                &renderer::Style {
                    text_color: Color::WHITE,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &lvp,
            );
            let dr_ms = t_dr.elapsed().as_secs_f64() * 1e3;
            let t_pr = Instant::now();
            let _sub = renderer.present(Some(Color::BLACK), surface_format, &target_view, &gvp);
            let pr_ms = t_pr.elapsed().as_secs_f64() * 1e3;
            let st = iss::__testing::gpu::gpu_perf_stats();
            println!(
                "{label:<36} | view={tv:5.2} lay={lay_ms:6.2} draw={dr_ms:6.2} pres={pr_ms:6.2} | TOTAL={:6.2}ms | ss#={} gp#={}",
                t0.elapsed().as_secs_f64() * 1e3,
                st.screenshot_calls,
                st.gpu_present_calls,
            );
        };

        step("Tab 1 Frame 0 (cold handshake)", &app, false);
        step("Tab 1 Frame 1 (warm)", &app, false);
        let _ = app.update(Message::SelectTab(Tab::SvgMotionInteractive));
        step("Tab 1 -> Tab 4 DIRECT (COLD)", &app, false);
        step("Tab 4 Anim Tick 1 (60fps spin+ping)", &app, true);
        step("Tab 4 Anim Tick 2 (60fps cached)", &app, true);
        step("Tab 4 Anim Tick 3 (60fps cached)", &app, true);
    }
}
