//! Ordered CSS filter and backdrop-filter ASTs (`FilterDecl<S>`, `FilterChain`, `FilterPass`).
//!
//! Preserves exact authored non-commutative order (e.g. `invert -> sepia -> hue-rotate -> blur`)
//! and compiles consecutive color ops into ordered `ColorSequence` passes (up to 8 ops/pass).

use std::sync::Arc;

use crate::color::IssColor;
use crate::storage::{OwnedStorage, SmallCopyCow, SmallCow, StaticStorage, Storage};
use crate::values::{ColorExpr, LengthExpr};

/// Authored CSS filter function inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterOpSpec<S: Storage> {
    Blur(LengthExpr<S>),
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    HueRotateDeg(f32),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
    DropShadow {
        offset_x: LengthExpr<S>,
        offset_y: LengthExpr<S>,
        blur_sigma: LengthExpr<S>,
        color: ColorExpr<S>,
    },
}

impl Copy for FilterOpSpec<StaticStorage> {}

impl<S: Storage> FilterOpSpec<S> {
    /// Returns `true` when a length operand depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::Blur(l) => l.has_live_unit(),
            Self::DropShadow {
                offset_x,
                offset_y,
                blur_sigma,
                ..
            } => offset_x.has_live_unit() || offset_y.has_live_unit() || blur_sigma.has_live_unit(),
            Self::Brightness(_)
            | Self::Contrast(_)
            | Self::Grayscale(_)
            | Self::HueRotateDeg(_)
            | Self::Invert(_)
            | Self::Opacity(_)
            | Self::Saturate(_)
            | Self::Sepia(_) => false,
        }
    }
}

impl<S: Storage> FilterOpSpec<S> {
    pub fn to_owned_spec(&self) -> FilterOpSpec<OwnedStorage> {
        match self {
            Self::Blur(l) => FilterOpSpec::Blur(l.to_owned_expr()),
            Self::Brightness(v) => FilterOpSpec::Brightness(*v),
            Self::Contrast(v) => FilterOpSpec::Contrast(*v),
            Self::Grayscale(v) => FilterOpSpec::Grayscale(*v),
            Self::HueRotateDeg(v) => FilterOpSpec::HueRotateDeg(*v),
            Self::Invert(v) => FilterOpSpec::Invert(*v),
            Self::Opacity(v) => FilterOpSpec::Opacity(*v),
            Self::Saturate(v) => FilterOpSpec::Saturate(*v),
            Self::Sepia(v) => FilterOpSpec::Sepia(*v),
            Self::DropShadow {
                offset_x,
                offset_y,
                blur_sigma,
                color,
            } => FilterOpSpec::DropShadow {
                offset_x: offset_x.to_owned_expr(),
                offset_y: offset_y.to_owned_expr(),
                blur_sigma: blur_sigma.to_owned_expr(),
                color: color.to_owned_expr(),
            },
        }
    }
}

/// Composable Tailwind v4 utility filter slots (emitted in canonical TW v4 order).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterSlots<S: Storage> {
    pub blur: Option<LengthExpr<S>>,
    pub brightness: Option<f32>,
    pub contrast: Option<f32>,
    pub grayscale: Option<f32>,
    pub hue_rotate_deg: Option<f32>,
    pub invert: Option<f32>,
    pub opacity: Option<f32>,
    pub saturate: Option<f32>,
    pub sepia: Option<f32>,
    pub drop_shadow: Option<DropShadowOp>,
    pub drop_shadow_preset: Option<crate::DropShadowPreset>,
    pub drop_shadow_color: Option<ColorExpr<S>>,
    pub drop_shadow_alpha: Option<f32>,
}

impl Copy for FilterSlots<StaticStorage> {}

impl<S: Storage> FilterSlots<S> {
    /// Returns `true` when the blur slot depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        self.blur.as_ref().is_some_and(LengthExpr::has_live_unit)
    }
}

impl<S: Storage> FilterSlots<S> {
    pub const fn empty() -> Self {
        Self {
            blur: None,
            brightness: None,
            contrast: None,
            grayscale: None,
            hue_rotate_deg: None,
            invert: None,
            opacity: None,
            saturate: None,
            sepia: None,
            drop_shadow: None,
            drop_shadow_preset: None,
            drop_shadow_color: None,
            drop_shadow_alpha: None,
        }
    }

    pub fn to_owned_slots(&self) -> FilterSlots<OwnedStorage> {
        FilterSlots {
            blur: self.blur.as_ref().map(LengthExpr::to_owned_expr),
            brightness: self.brightness,
            contrast: self.contrast,
            grayscale: self.grayscale,
            hue_rotate_deg: self.hue_rotate_deg,
            invert: self.invert,
            opacity: self.opacity,
            saturate: self.saturate,
            sepia: self.sepia,
            drop_shadow: self.drop_shadow,
            drop_shadow_preset: self.drop_shadow_preset,
            drop_shadow_color: self.drop_shadow_color.as_ref().map(ColorExpr::to_owned_expr),
            drop_shadow_alpha: self.drop_shadow_alpha,
        }
    }
}

impl FilterSlots<OwnedStorage> {
    /// Right-biased per-slot overlay (`other` overrides `self` where `Some`).
    /// Arbitrary `drop_shadow` and preset `drop_shadow_preset` are mutually exclusive so
    /// setting one clears the other (preserving true associativity and override semantics).
    pub fn overlay(&self, other: &Self) -> Self {
        let (drop_shadow, drop_shadow_preset) = if other.drop_shadow.is_some() {
            (other.drop_shadow, None)
        } else if other.drop_shadow_preset.is_some() {
            (None, other.drop_shadow_preset)
        } else {
            (self.drop_shadow, self.drop_shadow_preset)
        };
        let drop_shadow_changed =
            other.drop_shadow.is_some() || other.drop_shadow_preset.is_some();
        Self {
            blur: other.blur.clone().or_else(|| self.blur.clone()),
            brightness: other.brightness.or(self.brightness),
            contrast: other.contrast.or(self.contrast),
            grayscale: other.grayscale.or(self.grayscale),
            hue_rotate_deg: other.hue_rotate_deg.or(self.hue_rotate_deg),
            invert: other.invert.or(self.invert),
            opacity: other.opacity.or(self.opacity),
            saturate: other.saturate.or(self.saturate),
            sepia: other.sepia.or(self.sepia),
            drop_shadow,
            drop_shadow_preset,
            drop_shadow_color: other
                .drop_shadow_color
                .clone()
                .or_else(|| self.drop_shadow_color.clone()),
            drop_shadow_alpha: other.drop_shadow_alpha.or(if drop_shadow_changed {
                None
            } else {
                self.drop_shadow_alpha
            }),
        }
    }
}

/// Authored explicit ordered filter chain (`Concrete` fast-path borrows `.rodata` with 0 allocs).
#[derive(Debug, Clone, PartialEq)]
pub enum FilterChainSpec<S: Storage> {
    Concrete(S::Slice<FilterOp>),
    Expr(S::Slice<FilterOpSpec<S>>),
}

impl Copy for FilterChainSpec<StaticStorage> {}

impl<S: Storage> FilterChainSpec<S> {
    /// Returns `true` when any op length depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::Concrete(_) => false,
            Self::Expr(ops) => ops.as_ref().iter().any(FilterOpSpec::has_live_unit),
        }
    }
}

impl<S: Storage> FilterChainSpec<S> {
    pub fn to_owned_spec(&self) -> FilterChainSpec<OwnedStorage> {
        match self {
            Self::Concrete(ops) => FilterChainSpec::Concrete(Arc::from(ops.as_ref())),
            Self::Expr(ops) => {
                let owned: Vec<FilterOpSpec<OwnedStorage>> =
                    ops.as_ref().iter().map(FilterOpSpec::to_owned_spec).collect();
                FilterChainSpec::Expr(Arc::from(owned))
            }
        }
    }
}

/// Authored filter declaration following the Reset-Barrier Monoid (RFC-00 R1, R8).
#[derive(Debug, Clone, PartialEq)]
pub enum FilterDecl<S: Storage> {
    /// Explicit ordered chain (`[filter:...]`, `filter-[...]`, `filter-none`).
    Explicit(FilterChainSpec<S>),
    /// Composable Tailwind v4 utility slots (`blur-sm brightness-110`), out-of-line via `S::Ref`.
    Slots {
        slots: S::Ref<FilterSlots<S>>,
        resets_prior: bool,
    },
}

impl Copy for FilterDecl<StaticStorage> {}

impl<S: Storage> FilterDecl<S> {
    /// Returns `true` when any authored length depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::Explicit(chain) => chain.has_live_unit(),
            Self::Slots { slots, .. } => slots.has_live_unit(),
        }
    }
}

impl<S: Storage> FilterDecl<S> {
    pub fn to_owned_decl(&self) -> FilterDecl<OwnedStorage> {
        match self {
            Self::Explicit(chain) => FilterDecl::Explicit(chain.to_owned_spec()),
            Self::Slots {
                slots,
                resets_prior,
            } => FilterDecl::Slots {
                slots: Arc::new(slots.to_owned_slots()),
                resets_prior: *resets_prior,
            },
        }
    }
}

/// Authored backdrop-filter declaration (shares `FilterDecl<S>`).
pub type BackdropFilterDecl<S> = FilterDecl<S>;

/// Resolved concrete drop-shadow filter op.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DropShadowOp {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_sigma: f32,
    pub color: IssColor,
}

/// Resolved concrete filter op stored in `ComputedEffects` and `PaintPlan`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterOp {
    Blur(f32),         // sigma in logical px (>= 0.0)
    Brightness(f32),   // >= 0.0 (1.0 = identity)
    Contrast(f32),     // >= 0.0 (1.0 = identity)
    Grayscale(f32),    // 0.0..=1.0
    HueRotateDeg(f32), // degrees
    Invert(f32),       // 0.0..=1.0
    Opacity(f32),      // 0.0..=1.0
    Saturate(f32),     // >= 0.0 (1.0 = identity)
    Sepia(f32),        // 0.0..=1.0
    DropShadow(DropShadowOp),
}

impl Default for FilterOp {
    #[inline]
    fn default() -> Self {
        Self::Opacity(1.0)
    }
}

/// Pure color-transfer filter op eligible for ordered single-pass fusion (up to 8 ops/pass).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorFilterOp {
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    HueRotateDeg(f32),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
}

impl Default for ColorFilterOp {
    #[inline]
    fn default() -> Self {
        Self::Opacity(1.0)
    }
}

impl ColorFilterOp {
    /// Returns `true` when this color op is an exact no-op identity.
    #[inline]
    pub fn is_identity(self) -> bool {
        match self {
            Self::Brightness(v) => (v - 1.0).abs() < 1e-4,
            Self::Contrast(v) => (v - 1.0).abs() < 1e-4,
            Self::Grayscale(v) => v <= 1e-4,
            Self::HueRotateDeg(d) => (d.rem_euclid(360.0)).abs() < 1e-3 || (360.0 - d.rem_euclid(360.0)).abs() < 1e-3,
            Self::Invert(v) => v <= 1e-4,
            Self::Opacity(v) => (v - 1.0).abs() < 1e-4,
            Self::Saturate(v) => (v - 1.0).abs() < 1e-4,
            Self::Sepia(v) => v <= 1e-4,
        }
    }
}

/// Ordered resolved filter list (0 allocs for static `.rodata` or dynamic chains `<= 4` ops).
pub type FilterChain = SmallCopyCow<FilterOp, 4>;

/// Compiled ordered execution stage consumed identically by `WgpuBackend` and `SkiaBackend`.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterPass {
    /// Up to 8 consecutive color ops executed in exact authored order with per-op W3C `[0, 1]` clamp.
    ColorSequence(SmallCopyCow<ColorFilterOp, 8>),
    /// Separable Gaussian blur pass (always splits adjacent `ColorSequence` stages).
    Blur { sigma_px: f32 },
    /// Element-only alpha-silhouette drop shadow.
    DropShadow(DropShadowOp),
}

fn flush_color(
    passes: &mut Vec<FilterPass>,
    buf: &mut [ColorFilterOp; 8],
    len: &mut u8,
) {
    if *len > 0 {
        passes.push(FilterPass::ColorSequence(SmallCopyCow::Inline {
            len: *len,
            items: *buf,
        }));
        *len = 0;
    }
}

fn push_color(
    passes: &mut Vec<FilterPass>,
    buf: &mut [ColorFilterOp; 8],
    len: &mut u8,
    op: ColorFilterOp,
) {
    if op.is_identity() {
        return;
    }
    if usize::from(*len) >= 8 {
        flush_color(passes, buf, len);
    }
    buf[usize::from(*len)] = op;
    *len += 1;
}

/// Partitions a [`FilterOp`] slice into minimal ordered [`FilterPass`] stages without ever
/// reordering non-commutative operations. Identity ops are skipped; chains with `> 8`
/// consecutive color ops split cleanly across sequential `ColorSequence` passes.
pub fn compile_filter_passes(chain: &[FilterOp]) -> SmallCow<FilterPass, 4> {
    let mut passes: Vec<FilterPass> = Vec::new();
    let mut cur_color = [ColorFilterOp::default(); 8];
    let mut cur_len: u8 = 0;

    for &op in chain {
        match op {
            FilterOp::Blur(sigma) => {
                if sigma >= 0.05 {
                    flush_color(&mut passes, &mut cur_color, &mut cur_len);
                    passes.push(FilterPass::Blur { sigma_px: sigma });
                }
            }
            FilterOp::DropShadow(ds) => {
                flush_color(&mut passes, &mut cur_color, &mut cur_len);
                passes.push(FilterPass::DropShadow(ds));
            }
            FilterOp::Brightness(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Brightness(v.max(0.0)));
            }
            FilterOp::Contrast(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Contrast(v.max(0.0)));
            }
            FilterOp::Grayscale(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Grayscale(v.clamp(0.0, 1.0)));
            }
            FilterOp::HueRotateDeg(d) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::HueRotateDeg(d));
            }
            FilterOp::Invert(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Invert(v.clamp(0.0, 1.0)));
            }
            FilterOp::Opacity(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Opacity(v.clamp(0.0, 1.0)));
            }
            FilterOp::Saturate(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Saturate(v.max(0.0)));
            }
            FilterOp::Sepia(v) => {
                push_color(&mut passes, &mut cur_color, &mut cur_len, ColorFilterOp::Sepia(v.clamp(0.0, 1.0)));
            }
        }
    }
    flush_color(&mut passes, &mut cur_color, &mut cur_len);
    SmallCow::from_vec(passes)
}

/// Parses an arbitrary CSS filter function list (e.g. `invert(90%) sepia(85%) hue-rotate(150deg) blur(4px)`)
/// into an ordered [`FilterChain`]. When `is_backdrop` is `true`, `drop-shadow(...)` is rejected per W3C Filter Effects L2.
pub fn parse_css_filter_chain(raw: &str, is_backdrop: bool) -> Option<FilterChain> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Some(FilterChain::EMPTY);
    }

    let mut ops = Vec::new();
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'_') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && bytes[i] != b'(' {
            if bytes[i].is_ascii_whitespace() {
                return None;
            }
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'(' {
            return None;
        }
        let name = trimmed[name_start..i].trim().to_ascii_lowercase();
        i += 1; // skip '('
        let arg_start = i;
        let mut depth = 1i32;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
        let arg = trimmed[arg_start..i - 1].trim();

        match name.as_str() {
            "blur" => {
                let px = parse_filter_px(arg)?;
                ops.push(FilterOp::Blur(px.max(0.0)));
            }
            "brightness" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Brightness(v.max(0.0)));
            }
            "contrast" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Contrast(v.max(0.0)));
            }
            "grayscale" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Grayscale(v.clamp(0.0, 1.0)));
            }
            "hue-rotate" => {
                let deg = parse_filter_angle_deg(arg)?;
                ops.push(FilterOp::HueRotateDeg(deg));
            }
            "invert" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Invert(v.clamp(0.0, 1.0)));
            }
            "opacity" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Opacity(v.clamp(0.0, 1.0)));
            }
            "saturate" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Saturate(v.max(0.0)));
            }
            "sepia" => {
                let v = parse_filter_number_or_pct(arg, 1.0)?;
                ops.push(FilterOp::Sepia(v.clamp(0.0, 1.0)));
            }
            "drop-shadow" => {
                if is_backdrop {
                    return None;
                }
                let ds = parse_drop_shadow_arg(arg)?;
                ops.push(FilterOp::DropShadow(ds));
            }
            _ => return None,
        }
    }

    Some(FilterChain::from_vec(ops))
}

fn parse_filter_px(arg: &str) -> Option<f32> {
    let s = arg.trim();
    if s.is_empty() || s == "0" {
        return Some(0.0);
    }
    if let Some(px) = s.strip_suffix("px") {
        let v: f32 = px.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(rem) = s.strip_suffix("rem") {
        let v: f32 = rem.trim().parse().ok()?;
        return v.is_finite().then_some(v * 16.0);
    }
    if let Some(em) = s.strip_suffix("em") {
        let v: f32 = em.trim().parse().ok()?;
        return v.is_finite().then_some(v * 16.0);
    }
    None
}

fn parse_filter_number_or_pct(arg: &str, empty_default: f32) -> Option<f32> {
    let s = arg.trim();
    if s.is_empty() {
        return Some(empty_default);
    }
    if let Some(p) = s.strip_suffix('%') {
        let v: f32 = p.trim().parse().ok()?;
        return v.is_finite().then_some(v / 100.0);
    }
    let v: f32 = s.parse().ok()?;
    v.is_finite().then_some(v)
}

fn parse_filter_angle_deg(arg: &str) -> Option<f32> {
    let s = arg.trim();
    if s.is_empty() || s == "0" {
        return Some(0.0);
    }
    if let Some(d) = s.strip_suffix("deg") {
        let v: f32 = d.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(r) = s.strip_suffix("rad") {
        let v: f32 = r.trim().parse().ok()?;
        return v.is_finite().then_some(v.to_degrees());
    }
    if let Some(g) = s.strip_suffix("grad") {
        let v: f32 = g.trim().parse().ok()?;
        return v.is_finite().then_some(v * 0.9);
    }
    if let Some(t) = s.strip_suffix("turn") {
        let v: f32 = t.trim().parse().ok()?;
        return v.is_finite().then_some(v * 360.0);
    }
    None
}

fn parse_drop_shadow_arg(arg: &str) -> Option<DropShadowOp> {
    // Split tokens preserving parenthesized color functions like `rgba(0, 0, 0, 0.25)`.
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in arg.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            c if (c.is_ascii_whitespace() || c == '_') && depth == 0 => {
                if !cur.is_empty() {
                    tokens.push(core::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    if tokens.len() < 2 {
        return None;
    }

    let mut lengths = Vec::new();
    let mut color = IssColor::BLACK;
    for tok in &tokens {
        if let Some(px) = parse_filter_px(tok) {
            lengths.push(px);
        } else {
            color = crate::color::parse_arbitrary_color(tok)?;
        }
    }
    if lengths.len() < 2 || lengths.len() > 3 {
        return None;
    }
    Some(DropShadowOp {
        offset_x: lengths[0],
        offset_y: lengths[1],
        blur_sigma: lengths.get(2).copied().unwrap_or(0.0).max(0.0),
        color,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_passes_preserves_exact_order_and_splits_over_8() {
        let chain = [
            FilterOp::Invert(0.9),
            FilterOp::Sepia(0.85),
            FilterOp::HueRotateDeg(150.0),
            FilterOp::Blur(4.0),
            FilterOp::Brightness(1.45),
            FilterOp::Contrast(1.6),
        ];
        let passes = compile_filter_passes(&chain);
        assert_eq!(passes.len(), 3);
        assert_eq!(
            passes.get(0),
            Some(&FilterPass::ColorSequence(SmallCopyCow::from_slice(&[
                ColorFilterOp::Invert(0.9),
                ColorFilterOp::Sepia(0.85),
                ColorFilterOp::HueRotateDeg(150.0),
            ])))
        );
        assert_eq!(passes.get(1), Some(&FilterPass::Blur { sigma_px: 4.0 }));
        assert_eq!(
            passes.get(2),
            Some(&FilterPass::ColorSequence(SmallCopyCow::from_slice(&[
                ColorFilterOp::Brightness(1.45),
                ColorFilterOp::Contrast(1.6),
            ])))
        );

        // 10 consecutive non-identity color ops split cleanly into 8 + 2.
        let ten = [ColorFilterOp::Brightness(1.1); 10];
        let ops: Vec<FilterOp> = ten.iter().map(|_| FilterOp::Brightness(1.1)).collect();
        let split = compile_filter_passes(&ops);
        assert_eq!(split.len(), 2);
        match (split.get(0), split.get(1)) {
            (Some(FilterPass::ColorSequence(a)), Some(FilterPass::ColorSequence(b))) => {
                assert_eq!(a.len(), 8);
                assert_eq!(b.len(), 2);
            }
            other => panic!("expected 2 color passes, got {other:?}"),
        }
    }

    #[test]
    fn parse_css_filter_chain_handles_authored_order_and_rejects_backdrop_drop_shadow() {
        let parsed = parse_css_filter_chain("invert(90%) sepia(85%) hue-rotate(150deg) blur(4px)", true)
            .expect("valid backdrop filter chain");
        assert_eq!(
            parsed.as_slice(),
            &[
                FilterOp::Invert(0.9),
                FilterOp::Sepia(0.85),
                FilterOp::HueRotateDeg(150.0),
                FilterOp::Blur(4.0),
            ]
        );
        assert!(parse_css_filter_chain("drop-shadow(0 4px 8px #000)", true).is_none());
        assert!(parse_css_filter_chain("drop-shadow(0 4px 8px #000)", false).is_some());
    }

    #[test]
    fn static_filter_decl_needs_no_drop() {
        assert!(!core::mem::needs_drop::<FilterDecl<StaticStorage>>());
        assert!(!core::mem::needs_drop::<FilterSlots<StaticStorage>>());
    }
}
