//! Canonical Tailwind v4 property declaration ordering keys.



/// Canonical Tailwind CSS v4 `@layer utilities` property-group cascade order.
///
/// Shorthands strictly precede axis utilities, which strictly precede single-side/corner
/// longhands, while orthogonal properties and same-specificity peers preserve source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(transparent)]
pub struct PropertyOrder(pub u16);

impl PropertyOrder {
    // 1. Padding
    pub const PADDING_ALL: Self = Self(100);
    pub const PADDING_AXIS: Self = Self(101);
    pub const PADDING_SIDE: Self = Self(102);

    // 2. Margin
    pub const MARGIN_ALL: Self = Self(110);
    pub const MARGIN_AXIS: Self = Self(111);
    pub const MARGIN_SIDE: Self = Self(112);

    // 3. Space-between
    pub const SPACE: Self = Self(115);

    // 4. Border width & color
    pub const BORDER_WIDTH_ALL: Self = Self(120);
    pub const BORDER_WIDTH_AXIS: Self = Self(121);
    pub const BORDER_WIDTH_SIDE: Self = Self(122);
    pub const BORDER_COLOR_ALL: Self = Self(125);
    pub const BORDER_COLOR_AXIS: Self = Self(126);
    pub const BORDER_COLOR_SIDE: Self = Self(127);
    pub const BORDER_STYLE: Self = Self(128);
    pub const BORDER_STYLE_SIDE: Self = Self(129);

    // 5. Border radius & border-image
    pub const RADIUS_ALL: Self = Self(130);
    pub const RADIUS_SIDE: Self = Self(131);
    pub const RADIUS_CORNER: Self = Self(132);
    pub const BORDER_IMAGE_SHORTHAND: Self = Self(133);
    pub const BORDER_IMAGE_LONGHAND: Self = Self(134);

    // 6. Inset / Positioning
    pub const POSITION: Self = Self(139);
    pub const INSET_ALL: Self = Self(140);
    pub const INSET_AXIS: Self = Self(141);
    pub const INSET_SIDE: Self = Self(142);
    pub const Z_INDEX: Self = Self(145);

    // 7. Sizing
    pub const SIZE_SHORTHAND: Self = Self(150);
    pub const SIZE_AXIS: Self = Self(151);
    pub const SIZE_BOUNDS: Self = Self(152);
    pub const ASPECT_RATIO: Self = Self(155);

    // 8. Gap
    pub const GAP_ALL: Self = Self(160);
    pub const GAP_AXIS: Self = Self(161);

    // 9. Overflow & Overscroll
    pub const OVERFLOW_ALL: Self = Self(170);
    pub const OVERFLOW_AXIS: Self = Self(171);
    pub const OVERSCROLL_ALL: Self = Self(175);
    pub const OVERSCROLL_AXIS: Self = Self(176);

    // 10. Scroll margin & scroll padding
    pub const SCROLL_MARGIN_ALL: Self = Self(180);
    pub const SCROLL_MARGIN_AXIS: Self = Self(181);
    pub const SCROLL_MARGIN_SIDE: Self = Self(182);
    pub const SCROLL_PADDING_ALL: Self = Self(185);
    pub const SCROLL_PADDING_AXIS: Self = Self(186);
    pub const SCROLL_PADDING_SIDE: Self = Self(187);

    // 11. Mask stops, position, size
    pub const MASK_STOP_AXIS: Self = Self(190);
    pub const MASK_POSITION: Self = Self(193);
    pub const MASK_SIZE: Self = Self(195);
    pub const MASK_PROP: Self = Self(197);

    // 12. Flexbox shorthand vs longhands
    pub const FLEX_SHORTHAND: Self = Self(200);
    pub const FLEX_LONGHAND: Self = Self(201);
    pub const FLEX_CONTAINER: Self = Self(202);
    pub const ORDER: Self = Self(203);

    // 13. Grid placement shorthand vs start/end longhands
    pub const GRID_TEMPLATE_COLS: Self = Self(208);
    pub const GRID_TEMPLATE_ROWS: Self = Self(209);
    pub const GRID_COL_SHORTHAND: Self = Self(210);
    pub const GRID_COL_LONGHAND: Self = Self(211);
    pub const GRID_ROW_SHORTHAND: Self = Self(215);
    pub const GRID_ROW_LONGHAND: Self = Self(216);
    pub const GRID_AUTO: Self = Self(218);

    // 14. 2D Alignment (`place-*` before `items-*`/`justify-*`/`content-*`/`self-*`)
    pub const PLACE_CONTENT: Self = Self(220);
    pub const ALIGN_CONTENT: Self = Self(221);
    pub const PLACE_ITEMS: Self = Self(222);
    pub const ALIGN_ITEMS: Self = Self(223);
    pub const PLACE_SELF: Self = Self(224);
    pub const ALIGN_SELF: Self = Self(225);

    // 15. Outline shorthand vs width/style/color/offset
    pub const OUTLINE_SHORTHAND: Self = Self(230);
    pub const OUTLINE_LONGHAND: Self = Self(231);

    // 16. Ring & Divide
    pub const RING: Self = Self(235);
    pub const DIVIDE: Self = Self(237);

    // 17. Table & Border spacing
    pub const BORDER_SPACING_ALL: Self = Self(240);
    pub const BORDER_SPACING_AXIS: Self = Self(241);
    pub const TABLE_PROP: Self = Self(242);

    // 18. Transforms (CSS `scale`, `translate`, `rotate`, and `transform` functions)
    pub const SCALE_ALL: Self = Self(250);
    pub const TRANSLATE_ALL: Self = Self(260);
    /// CSS `rotate` property (orthogonal to `transform: rotateX/Y/Z(...)`).
    pub const ROTATE_PROP: Self = Self(270);
    /// `transform` function list (`skewX/Y`, `rotateX/Y/Z`, `transform-none/gpu/cpu/[...]`).
    pub const TRANSFORM_FN: Self = Self(276);
    pub const TRANSFORM_ORIGIN: Self = Self(278);
    pub const PERSPECTIVE_ORIGIN: Self = Self(280);
    pub const TRANSFORM_MISC: Self = Self(282);

    // 19. Backgrounds
    pub const BG_COLOR: Self = Self(300);
    pub const BG_IMAGE: Self = Self(301);
    pub const BG_GRAD_STOP: Self = Self(302);
    pub const BG_POSITION: Self = Self(303);
    pub const BG_SIZE: Self = Self(305);
    pub const BG_MISC: Self = Self(307);

    // 20. Effects & Shadows
    pub const SHADOW: Self = Self(310);
    pub const INSET_SHADOW: Self = Self(311);
    pub const TEXT_SHADOW: Self = Self(312);
    pub const OPACITY_BLEND: Self = Self(315);

    // 21. Filters & Backdrop filters
    pub const FILTER: Self = Self(320);
    pub const DROP_SHADOW: Self = Self(321);
    pub const BACKDROP_FILTER: Self = Self(325);
    pub const CLIP_PATH: Self = Self(327);

    // 22. Typography
    pub const FONT_SIZE: Self = Self(340);
    pub const LINE_HEIGHT: Self = Self(341);
    pub const TYPO_PROP: Self = Self(345);

    // 23. Box model, layout misc, motion, SVG, interactivity, a11y, container
    pub const LAYOUT_MISC: Self = Self(360);
    pub const MOTION: Self = Self(370);
    pub const SVG: Self = Self(380);
    pub const INTERACTIVITY: Self = Self(390);
    pub const A11Y: Self = Self(395);
    pub const CONTAINER: Self = Self(398);

    /// Returns a compact family ID when this [`PropertyOrder`] participates in a shorthand < axis
    /// < longhand cascade group.
    #[inline]
    pub const fn family_id(self) -> Option<u8> {
        match self.0 {
            100..=102 => Some(1),  // padding
            110..=112 => Some(2),  // margin
            120..=122 => Some(3),  // border-width
            125..=127 => Some(4),  // border-color
            130..=132 => Some(5),  // border-radius
            140..=142 => Some(6),  // inset
            150..=152 => Some(7),  // sizing
            160..=161 => Some(8),  // gap
            170..=171 => Some(9),  // overflow
            175..=176 => Some(10), // overscroll
            180..=182 => Some(11), // scroll-margin
            185..=187 => Some(12), // scroll-padding
            190..=191 => Some(13), // mask stops/image
            200..=201 => Some(14), // flex
            210..=211 => Some(15), // grid-col
            215..=216 => Some(16), // grid-row
            220..=221 => Some(17), // place-content
            222..=223 => Some(18), // place-items
            224..=225 => Some(19), // place-self
            230..=231 => Some(20), // outline
            240..=241 => Some(21), // border-spacing
            250..=251 => Some(22), // scale
            260..=261 => Some(23), // translate
            275..=276 => Some(24), // skew / transform-fn
            340..=341 => Some(25), // font-size / line-height
            _ => None,
        }
    }
}

