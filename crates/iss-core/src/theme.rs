//! Tailwind CSS v4 `@theme` design-token registry ([`IssTheme`], [`ThemeValue`]).
//!
//! Supports every official Tailwind CSS v4 `@theme` namespace (`--color-*`, `--spacing`,
//! `--spacing-*`, `--radius-*`, `--font-*`, `--text-*`, `--shadow-*`, `--ease-*`,
//! `--breakpoint-*`, `--container-*`) plus arbitrary custom CSS variables (`--*`),
//! CSS `@theme { ... }` parsing via [`IssTheme::from_css_vars`], inheritance via
//! [`IssTheme::merge`], and CSS custom property emission via [`IssTheme::to_css_vars`].

use crate::color::{parse_arbitrary_color, parse_color_token, IssColor};
use crate::palette;
use crate::style::{CompactShadow, StyleRef, ViewportResolveCtx};

/// Deterministic 32-bit FNV-1a hash usable in `const fn` for zero-alloc theme-variable lookups.
#[inline]
pub const fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut i = 0usize;
    while i < bytes.len() {
        hash ^= bytes[i] as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        i += 1;
    }
    hash
}

/// Validates and splits a single balanced CSS `var(--name)` or `var(--name, fallback)` call
/// (including nested fallbacks such as `var(--a, var(--b, #22c55e))`).
pub(crate) fn split_balanced_var_expr(raw: &str) -> Option<(&str, Option<&str>)> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("var(") || !trimmed.ends_with(')') {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut depth: i32 = 0;
    for (i, &b) in bytes.iter().enumerate().skip(3) {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 && i + 1 != bytes.len() {
                    // Balanced `var(...)` closed before the end (e.g. `var(--a) + var(--b)`).
                    return None;
                }
                if depth < 0 {
                    return None;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    let body = &trimmed[4..trimmed.len() - 1];
    let (raw_name, raw_fb) = match body.split_once(',') {
        Some((n, fb)) => (n.trim(), Some(fb.trim())),
        None => (body.trim(), None),
    };
    let rest = raw_name.strip_prefix("--")?;
    if rest.is_empty()
        || !rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some((raw_name, raw_fb))
}

#[derive(Debug, Clone, PartialEq)]
struct ThemeEntry {
    hash: u32,
    key: String,
    val: ThemeValue,
    parsed_shadow: Option<CompactShadow>,
}

impl ThemeEntry {
    fn new(key: String, val: ThemeValue) -> Self {
        let hash = fnv1a_32(key.as_bytes());
        let parsed_shadow = match &val {
            ThemeValue::Shadow(s) => parse_theme_shadow_str(s),
            ThemeValue::Raw(s)
                if key.starts_with("--shadow-") || key.starts_with("--inset-shadow-") =>
            {
                parse_theme_shadow_str(s)
            }
            _ => None,
        };
        Self {
            hash,
            key,
            val,
            parsed_shadow,
        }
    }
}

/// Typed value stored for a CSS custom property inside [`IssTheme`].
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeValue {
    /// RGBA color value (`--color-*` or any color custom property).
    Color(IssColor),
    /// Resolved CSS pixel length (`--spacing`, `--spacing-*`, `--radius-*`, `--text-*`, `--breakpoint-*`, `--container-*`).
    LengthPx(f32),
    /// Unitless CSS number (e.g. relative `--leading-*` multiplier or opacity).
    Number(f32),
    /// Font family stack (`--font-*`, e.g. `"Inter, sans-serif"`).
    Font(String),
    /// CSS box-shadow specification (`--shadow-*`, e.g. `"0 4px 16px rgba(0, 0, 0, 0.25)"`).
    Shadow(String),
    /// Cubic-bezier easing control points `[x1, y1, x2, y2]` (`--ease-*`).
    Ease([f32; 4]),
    /// Generic unparsed CSS string value.
    Raw(String),
}

impl ThemeValue {
    /// Formats this value as a standard CSS custom property value.
    pub fn to_css(&self) -> String {
        match self {
            Self::Color(c) => c.to_css(),
            Self::LengthPx(px) => format!("{}px", fmt_num(*px)),
            Self::Number(n) => fmt_num(*n),
            Self::Font(f) => f.clone(),
            Self::Shadow(s) => s.clone(),
            Self::Ease([x1, y1, x2, y2]) => format!(
                "cubic-bezier({}, {}, {}, {})",
                fmt_num(*x1),
                fmt_num(*y1),
                fmt_num(*x2),
                fmt_num(*y2)
            ),
            Self::Raw(s) => s.clone(),
        }
    }

    /// Attempts to interpret this token as an [`IssColor`].
    pub fn as_color(&self) -> Option<IssColor> {
        match self {
            Self::Color(c) => Some(*c),
            Self::Raw(s) => parse_theme_color_str(s),
            _ => None,
        }
    }

    /// Attempts to interpret this token as a CSS pixel length.
    pub fn as_px(&self) -> Option<f32> {
        match self {
            Self::LengthPx(px) => Some(*px),
            Self::Number(n) => Some(*n),
            Self::Raw(s) => parse_theme_length_px(s),
            _ => None,
        }
    }

    /// Attempts to interpret this token as a unitless number (without forcing px conversion).
    pub fn as_number(&self) -> Option<f32> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Raw(s) => s.trim().parse::<f32>().ok().filter(|v| v.is_finite()),
            _ => None,
        }
    }

    /// Attempts to interpret this token as a font family string.
    pub fn as_font(&self) -> Option<&str> {
        match self {
            Self::Font(s) | Self::Raw(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Attempts to interpret this token as a parsed [`CompactShadow`].
    pub fn as_shadow(&self) -> Option<CompactShadow> {
        match self {
            Self::Shadow(s) | Self::Raw(s) => parse_theme_shadow_str(s),
            _ => None,
        }
    }

    /// Attempts to interpret this token as cubic-bezier control points `[x1, y1, x2, y2]`.
    pub fn as_ease(&self) -> Option<[f32; 4]> {
        match self {
            Self::Ease(pts) => Some(*pts),
            Self::Raw(s) => parse_theme_cubic_bezier(s),
            _ => None,
        }
    }

    /// Returns the raw string payload for string-valued theme tokens (`Raw`, `Font`, `Shadow`).
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Raw(s) | Self::Font(s) | Self::Shadow(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

impl From<IssColor> for ThemeValue {
    #[inline]
    fn from(c: IssColor) -> Self {
        Self::Color(c)
    }
}

impl From<f32> for ThemeValue {
    #[inline]
    fn from(v: f32) -> Self {
        Self::LengthPx(v)
    }
}

impl From<f64> for ThemeValue {
    #[inline]
    fn from(v: f64) -> Self {
        Self::LengthPx(v as f32)
    }
}

impl From<i32> for ThemeValue {
    #[inline]
    fn from(v: i32) -> Self {
        Self::LengthPx(v as f32)
    }
}

impl From<[f32; 4]> for ThemeValue {
    #[inline]
    fn from(pts: [f32; 4]) -> Self {
        Self::Ease(pts)
    }
}

impl From<&str> for ThemeValue {
    fn from(s: &str) -> Self {
        parse_css_var_value(s, "")
    }
}

impl From<String> for ThemeValue {
    fn from(s: String) -> Self {
        parse_css_var_value(&s, "")
    }
}

/// Input accepted by [`IssTheme::ease`]: either `[x1, y1, x2, y2]` control points or a CSS
/// `cubic-bezier(...)` string.
pub trait IntoThemeEase {
    fn into_theme_ease(self) -> ThemeValue;
}

impl IntoThemeEase for [f32; 4] {
    #[inline]
    fn into_theme_ease(self) -> ThemeValue {
        ThemeValue::Ease(self)
    }
}

impl IntoThemeEase for (f32, f32, f32, f32) {
    #[inline]
    fn into_theme_ease(self) -> ThemeValue {
        ThemeValue::Ease([self.0, self.1, self.2, self.3])
    }
}

impl IntoThemeEase for &str {
    fn into_theme_ease(self) -> ThemeValue {
        match parse_theme_cubic_bezier(self) {
            Some(pts) => ThemeValue::Ease(pts),
            None => ThemeValue::Raw(self.trim().to_owned()),
        }
    }
}

impl IntoThemeEase for String {
    fn into_theme_ease(self) -> ThemeValue {
        self.as_str().into_theme_ease()
    }
}

/// Tailwind CSS v4 `@theme` design-token registry and semantic Light/Dark theme state.
///
/// Stores custom properties across all Tailwind CSS v4 `@theme` namespaces (`--color-*`,
/// `--spacing`, `--spacing-*`, `--radius-*`, `--font-*`, `--text-*`, `--shadow-*`, `--ease-*`,
/// `--breakpoint-*`, `--container-*`) plus arbitrary `--*` custom variables, and resolves
/// `(--var)` / `[var(--var, fallback)]` token bindings dynamically at runtime.
#[derive(Debug, Clone, PartialEq)]
pub struct IssTheme {
    pub is_dark: bool,
    pub canvas: IssColor,
    pub surface: IssColor,
    pub surface_elevated: IssColor,
    pub surface_muted: IssColor,
    pub border: IssColor,
    pub border_subtle: IssColor,
    pub text_primary: IssColor,
    pub text_secondary: IssColor,
    pub text_muted: IssColor,
    pub accent: IssColor,
    pub accent_fg: IssColor,
    /// Base `--spacing` multiplier in px (Tailwind CSS v4 default is `4.0` px / `0.25rem`).
    spacing_unit_px: f32,
    /// Compact parallel FNV-1a 32-bit hash array aligned 1:1 with `tokens` so scanning up to
    /// 16 custom properties touches only ONE 64-byte CPU cache line.
    hashes: Vec<u32>,
    /// Canonical sorted custom CSS variable registry (`--name` -> [`ThemeValue`]) with
    /// pre-parsed shadows for zero-allocation runtime lookups.
    tokens: Vec<ThemeEntry>,
}

impl Default for IssTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl IssTheme {
    pub const DARK: Self = Self {
        is_dark: true,
        canvas: palette::ZINC_950,
        surface: palette::ZINC_900,
        surface_elevated: palette::ZINC_800,
        surface_muted: IssColor::hex(0x141416),
        border: palette::ZINC_800,
        border_subtle: palette::ZINC_700,
        text_primary: palette::ZINC_100,
        text_secondary: palette::ZINC_300,
        text_muted: palette::ZINC_400,
        accent: IssColor::hex(0xF5E027),
        accent_fg: IssColor::hex(0x141416),
        spacing_unit_px: 4.0,
        hashes: Vec::new(),
        tokens: Vec::new(),
    };

    pub const LIGHT: Self = Self {
        is_dark: false,
        canvas: palette::ZINC_50,
        surface: palette::WHITE,
        surface_elevated: palette::ZINC_100,
        surface_muted: palette::ZINC_100,
        border: palette::ZINC_200,
        border_subtle: palette::ZINC_300,
        text_primary: palette::ZINC_900,
        text_secondary: palette::ZINC_700,
        text_muted: palette::ZINC_500,
        accent: IssColor::hex(0xF5E027),
        accent_fg: IssColor::hex(0x141416),
        spacing_unit_px: 4.0,
        hashes: Vec::new(),
        tokens: Vec::new(),
    };

    /// Creates an empty light [`IssTheme`] token registry with default Tailwind v4 `--spacing` (`4px`).
    #[inline]
    pub const fn new() -> Self {
        Self::LIGHT
    }

    /// Creates a light [`IssTheme`] token registry.
    #[inline]
    pub const fn light() -> Self {
        Self::LIGHT
    }

    /// Creates a dark [`IssTheme`] token registry.
    #[inline]
    pub const fn dark() -> Self {
        Self::DARK
    }

    #[inline]
    pub const fn from_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::DARK
        } else {
            Self::LIGHT
        }
    }

    /// Sets whether `dark:*` variants activate when resolving with this theme.
    #[inline]
    pub fn with_dark(mut self, is_dark: bool) -> Self {
        self.is_dark = is_dark;
        self
    }

    fn insert_entry(&mut self, key: String, val: ThemeValue) {
        let entry = ThemeEntry::new(key, val);
        let h = entry.hash;
        match self.tokens.binary_search_by(|e| e.key.as_str().cmp(entry.key.as_str())) {
            Ok(idx) => {
                self.tokens[idx] = entry;
                self.hashes[idx] = h;
            }
            Err(idx) => {
                self.tokens.insert(idx, entry);
                self.hashes.insert(idx, h);
            }
        }
    }

    #[inline]
    fn contains_canonical(&self, key: &str) -> bool {
        self.get_by_hash_bytes(fnv1a_32(key.as_bytes()), key.as_bytes())
            .is_some()
    }

    /// Zero-allocation canonical `--name` byte-slice lookup using the cache-compact `hashes` table
    /// (avoids UTF-8 validation and touches only 1 cache line for up to 16 theme tokens).
    #[inline]
    pub(crate) fn get_by_hash_bytes(&self, hash: u32, key_bytes: &[u8]) -> Option<&ThemeValue> {
        let hashes = self.hashes.as_slice();
        for (idx, &h) in hashes.iter().enumerate() {
            if h == hash {
                let entry = &self.tokens[idx];
                if entry.key.as_bytes() == key_bytes {
                    return Some(&entry.val);
                }
            }
        }
        None
    }

    /// Zero-allocation canonical `--name` entry lookup using a precomputed FNV-1a 32-bit hash.
    #[inline]
    pub(crate) fn get_by_hash(&self, hash: u32, canonical_name: &str) -> Option<&ThemeValue> {
        self.get_by_hash_bytes(hash, canonical_name.as_bytes())
    }

    /// Zero-allocation pre-parsed shadow lookup using a precomputed FNV-1a 32-bit hash.
    #[inline]
    pub(crate) fn get_shadow_by_hash_bytes(
        &self,
        hash: u32,
        key_bytes: &[u8],
    ) -> Option<CompactShadow> {
        let hashes = self.hashes.as_slice();
        for (idx, &h) in hashes.iter().enumerate() {
            if h == hash {
                let entry = &self.tokens[idx];
                if entry.key.as_bytes() == key_bytes {
                    return entry.parsed_shadow.or_else(|| entry.val.as_shadow());
                }
            }
        }
        None
    }

    /// Zero-allocation pre-parsed shadow lookup using a precomputed FNV-1a 32-bit hash.
    #[inline]
    pub(crate) fn get_shadow_by_hash(
        &self,
        hash: u32,
        canonical_name: &str,
    ) -> Option<CompactShadow> {
        self.get_shadow_by_hash_bytes(hash, canonical_name.as_bytes())
    }

    /// Binds a color token in the `--color-*` namespace (accepts `"primary"` or `"--color-primary"`).
    pub fn color(mut self, name: &str, color: IssColor) -> Self {
        let key = normalize_var_name("--color-", name);
        self.insert_entry(key, ThemeValue::Color(color));
        self
    }

    /// Overrides the foundational `--spacing` base unit in px (Tailwind CSS v4 default: `4.0`).
    pub fn spacing_base(mut self, px: f32) -> Self {
        self.spacing_unit_px = px;
        self.insert_entry(String::from("--spacing"), ThemeValue::LengthPx(px));
        self
    }

    /// Binds a spacing token in the `--spacing-*` namespace (accepts `"card"` or `"--spacing-card"`).
    pub fn spacing(mut self, name: &str, px: f32) -> Self {
        let key = normalize_var_name("--spacing-", name);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self
    }

    /// Binds a border-radius token in the `--radius-*` namespace (accepts `"card"` or `"--radius-card"`).
    pub fn radius(mut self, name: &str, px: f32) -> Self {
        let key = normalize_var_name("--radius-", name);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self
    }

    /// Binds a font-family token in the `--font-*` namespace (accepts `"display"` or `"--font-display"`).
    pub fn font(mut self, name: &str, family: impl Into<String>) -> Self {
        let key = normalize_var_name("--font-", name);
        self.insert_entry(key, ThemeValue::Font(family.into()));
        self
    }

    /// Binds a font-size token in the `--text-*` namespace (accepts `"title"` or `"--text-title"`).
    pub fn text_size(mut self, name: &str, px: f32) -> Self {
        let key = normalize_var_name("--text-", name);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self
    }

    /// Binds a box-shadow token in the `--shadow-*` namespace (accepts `"card"` or `"--shadow-card"`).
    pub fn shadow(mut self, name: &str, shadow_spec: impl Into<String>) -> Self {
        let key = normalize_var_name("--shadow-", name);
        self.insert_entry(key, ThemeValue::Shadow(shadow_spec.into()));
        self
    }

    /// Binds an inset box-shadow token in the `--inset-shadow-*` namespace (accepts `"edge-frost"` or `"--inset-shadow-edge-frost"`).
    pub fn inset_shadow(mut self, name: &str, shadow_spec: impl Into<String>) -> Self {
        let key = normalize_var_name("--inset-shadow-", name);
        self.insert_entry(key, ThemeValue::Shadow(shadow_spec.into()));
        self
    }

    /// Binds a blur radius token in the `--blur-*` namespace (accepts `"frost"` or `"--blur-frost"`).
    pub fn blur(mut self, name: &str, px: f32) -> Self {
        let key = normalize_var_name("--blur-", name);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self
    }

    /// Binds a letter-spacing token in the `--tracking-*` namespace (accepts `"ui"` or `"--tracking-ui"`).
    pub fn tracking(mut self, name: &str, value: impl Into<String>) -> Self {
        let key = normalize_var_name("--tracking-", name);
        let raw = value.into();
        let val = parse_css_var_value(&raw, &key);
        self.insert_entry(key, val);
        self
    }

    /// Binds a line-height token in the `--leading-*` namespace (accepts `"snug"` or `"--leading-snug"`).
    pub fn leading(mut self, name: &str, value: impl Into<ThemeValue>) -> Self {
        let key = normalize_var_name("--leading-", name);
        self.insert_entry(key, value.into());
        self
    }

    /// Binds a font-size token (`--text-<name>`) together with its paired `--text-<name>--line-height`.
    pub fn text_size_with_leading(
        mut self,
        name: &str,
        px: f32,
        line_height: impl Into<String>,
    ) -> Self {
        let key = normalize_var_name("--text-", name);
        let lh_key = format!("{key}--line-height");
        let lh_raw = line_height.into();
        let lh_val = parse_css_var_value(&lh_raw, &lh_key);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self.insert_entry(lh_key, lh_val);
        self
    }

    /// Binds a keyframe animation token in the `--animate-*` namespace (accepts `"fade-up"` or `"--animate-fade-up"`).
    pub fn animate(mut self, name: &str, spec: impl Into<String>) -> Self {
        let key = normalize_var_name("--animate-", name);
        self.insert_entry(key, ThemeValue::Raw(spec.into()));
        self
    }

    /// Binds a transition easing token in the `--ease-*` namespace (accepts `"fluid"` or `"--ease-fluid"`).
    pub fn ease(mut self, name: &str, easing: impl IntoThemeEase) -> Self {
        let key = normalize_var_name("--ease-", name);
        self.insert_entry(key, easing.into_theme_ease());
        self
    }

    /// Binds a responsive breakpoint token in the `--breakpoint-*` namespace (px).
    pub fn breakpoint(mut self, name: &str, px: f32) -> Self {
        let key = normalize_var_name("--breakpoint-", name);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self
    }

    /// Binds a container-query breakpoint token in the `--container-*` namespace (px).
    pub fn container_breakpoint(mut self, name: &str, px: f32) -> Self {
        let key = normalize_var_name("--container-", name);
        self.insert_entry(key, ThemeValue::LengthPx(px));
        self
    }

    /// Binds any generic CSS custom property `--<name>` (accepts `"--foo"` or `"foo"`).
    pub fn var(mut self, raw_name: &str, value: impl Into<ThemeValue>) -> Self {
        let key = normalize_var_name("--", raw_name);
        let val = value.into();
        if key == "--spacing" {
            if let Some(px) = val.as_px() {
                self.spacing_unit_px = px;
            }
        }
        self.insert_entry(key, val);
        self
    }

    /// Parses Tailwind CSS v4 `@theme { --color-primary: #38bdf8; --radius-card: 16px; ... }`
    /// or bare CSS custom property declarations into an [`IssTheme`].
    pub fn from_css_vars(css: &str) -> Self {
        Self::new().with_css_vars(css)
    }

    /// Parses CSS custom property declarations (`@theme { ... }`, `:root { ... }`, or bare
    /// `--key: value;` lines) and overlays them onto `self`.
    pub fn with_css_vars(mut self, css: &str) -> Self {
        let stripped = strip_css_comments(css);
        // Extract inner bodies if wrapped in `@theme { ... }` or `:root { ... }`, else scan all text.
        let body = extract_css_decl_body(&stripped);
        for decl in split_top_level_semicolons(&body) {
            let trimmed = decl.trim();
            if trimmed.is_empty() || !trimmed.starts_with("--") {
                continue;
            }
            let Some((raw_key, raw_val)) = trimmed.split_once(':') else {
                continue;
            };
            let key = raw_key.trim();
            let val_str = raw_val.trim();
            if key.len() <= 2 || val_str.is_empty() {
                continue;
            }
            let val = parse_css_var_value(val_str, key);
            if key == "--spacing" {
                if let Some(px) = val.as_px() {
                    self.spacing_unit_px = px;
                }
            }
            self.insert_entry(key.to_owned(), val);
        }
        self
    }

    /// Merges `child` overrides on top of `self` (CSS custom property inheritance) and returns a new [`IssTheme`].
    pub fn merge(&self, child: &IssTheme) -> IssTheme {
        let mut out = self.clone();
        out.extend_from(child);
        out
    }

    /// Mutably overlays all tokens from `child` onto `self`.
    pub fn extend_from(&mut self, child: &IssTheme) {
        if child.contains_canonical("--spacing") {
            self.spacing_unit_px = child.spacing_unit_px;
        }
        for e in &child.tokens {
            self.insert_entry(e.key.clone(), e.val.clone());
        }
    }

    /// Emits deterministic CSS custom property declarations (`--color-primary: #38bdf8; ...`)
    /// suitable for inline `style="..."` or `:root { ... }` in 1:1 Chromium parity rendering.
    pub fn to_css_vars(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(self.tokens.len() + 1);
        if (self.spacing_unit_px - 4.0).abs() > 1e-4 && !self.contains_canonical("--spacing") {
            parts.push(format!("--spacing: {}px", fmt_num(self.spacing_unit_px)));
        }
        for e in &self.tokens {
            parts.push(format!("{}: {}", e.key, e.val.to_css()));
        }
        parts.join("; ")
    }

    /// Returns the active `--spacing` base unit in CSS pixels (default `4.0`).
    #[inline]
    pub fn spacing_base_px(&self) -> f32 {
        self.spacing_unit_px
    }

    /// Looks up a raw [`ThemeValue`] by canonical `--name` (or bare `name`) with zero heap allocations.
    #[inline]
    pub fn get(&self, var_name: &str) -> Option<&ThemeValue> {
        if var_name.starts_with("--") {
            return self.get_by_hash(fnv1a_32(var_name.as_bytes()), var_name);
        }
        // Zero-alloc stack prefixing for bare names (up to 62 bytes).
        if var_name.len() <= 62 {
            let mut buf = [0u8; 64];
            buf[0] = b'-';
            buf[1] = b'-';
            buf[2..2 + var_name.len()].copy_from_slice(var_name.as_bytes());
            let slice = &buf[..2 + var_name.len()];
            let hash = fnv1a_32(slice);
            for e in &self.tokens {
                if e.hash == hash && e.key.as_bytes() == slice {
                    return Some(&e.val);
                }
            }
            return None;
        }
        let prefixed = format!("--{var_name}");
        self.get_by_hash(fnv1a_32(prefixed.as_bytes()), &prefixed)
    }

    /// Looks up a color token (`--color-*` or custom `--*`).
    #[inline]
    pub fn get_color(&self, var_name: &str) -> Option<IssColor> {
        self.get(var_name).and_then(ThemeValue::as_color)
    }

    /// Looks up a pixel-length token (`--spacing-*`, `--radius-*`, `--text-*`, etc.).
    #[inline]
    pub fn get_px(&self, var_name: &str) -> Option<f32> {
        if var_name == "--spacing" {
            return Some(self.spacing_unit_px);
        }
        self.get(var_name).and_then(ThemeValue::as_px)
    }

    /// Looks up a unitless number token (e.g. `--leading-body: 1.5`).
    #[inline]
    pub fn get_number(&self, var_name: &str) -> Option<f32> {
        self.get(var_name).and_then(ThemeValue::as_number)
    }

    /// Looks up a font-family string token (`--font-*`).
    #[inline]
    pub fn get_font(&self, var_name: &str) -> Option<&str> {
        self.get(var_name).and_then(ThemeValue::as_font)
    }

    /// Looks up a pre-parsed box-shadow token (`--shadow-*`).
    #[inline]
    pub fn get_shadow(&self, var_name: &str) -> Option<CompactShadow> {
        if var_name.starts_with("--") {
            return self.get_shadow_by_hash(fnv1a_32(var_name.as_bytes()), var_name);
        }
        self.get(var_name).and_then(ThemeValue::as_shadow)
    }

    /// Looks up a cubic-bezier easing curve (`--ease-*`).
    #[inline]
    pub fn get_ease(&self, var_name: &str) -> Option<[f32; 4]> {
        self.get(var_name).and_then(ThemeValue::as_ease)
    }

    /// Looks up a custom responsive breakpoint threshold in px (`--breakpoint-<name>`).
    pub fn breakpoint_px(&self, name: &str) -> Option<f32> {
        let key = normalize_var_name("--breakpoint-", name);
        self.get_px(&key)
    }

    /// Looks up a custom container-query breakpoint threshold in px (`--container-<name>`).
    pub fn container_breakpoint_px(&self, name: &str) -> Option<f32> {
        let key = normalize_var_name("--container-", name);
        self.get_px(&key)
    }

    /// Returns the number of registered custom variables in this theme.
    #[inline]
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    /// Returns `true` when no custom variables have been registered.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// Iterates over all registered `(--name, &ThemeValue)` entries in deterministic order.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ThemeValue)> {
        self.tokens.iter().map(|e| (e.key.as_str(), &e.val))
    }

    /// Returns `true` when canonical custom property `canonical_name` (e.g. `"--color-frost-shell"`)
    /// is registered in this theme.
    #[inline]
    pub fn has_var(&self, canonical_name: &str) -> bool {
        self.contains_canonical(canonical_name)
    }

    /// Parses Tailwind CSS v4 utility classes recognizing custom `@theme` named utilities
    /// registered in `self` (emitting dynamic `ThemeVarBinding`s so theme switches update live).
    #[inline]
    pub fn parse_classes(&self, classes: &str) -> Result<crate::IssStyle, crate::ParseError> {
        crate::parser::parse_classes_with_theme(classes, self)
    }

    /// Parses Tailwind CSS v4 utility classes against `self`'s `@theme` tokens, panicking on error.
    #[inline]
    pub fn tw(&self, classes: &str) -> crate::IssStyle {
        self.parse_classes(classes)
            .unwrap_or_else(|e| panic!("IssTheme::tw failed: {}", e.diagnostic()))
    }

    /// Resolves both theme-variable tokens and `dark:` overrides on `style`.
    #[inline]
    pub fn resolve<'a>(&self, style: impl Into<StyleRef<'a>>) -> StyleRef<'a> {
        let sref: StyleRef<'a> = style.into();
        if sref.has_theme_tokens() {
            let themed = sref.resolve_theme(self);
            return StyleRef::Owned(themed.resolve_dark(self.is_dark));
        }
        sref.resolve_dark(self.is_dark)
    }

    /// Resolves theme-variable tokens, responsive breakpoints, and `dark:` overrides for `viewport_width`.
    #[inline]
    pub fn resolve_at<'a>(
        &self,
        style: impl Into<StyleRef<'a>>,
        viewport_width: f32,
    ) -> StyleRef<'a> {
        let sref: StyleRef<'a> = style.into();
        if sref.has_theme_tokens() {
            let ctx = ViewportResolveCtx {
                width: viewport_width,
                is_dark: self.is_dark,
                ..ViewportResolveCtx::default()
            };
            return StyleRef::Owned(sref.resolve_theme_and_viewport(&[self], &ctx));
        }
        sref.resolve(viewport_width, self.is_dark)
    }
}

use crate::css::fmt_num;

fn normalize_var_name(prefix: &str, name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.starts_with("--") {
        trimmed.to_owned()
    } else {
        format!("{prefix}{trimmed}")
    }
}

fn strip_css_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            }
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn extract_css_decl_body(css: &str) -> String {
    if !css.contains('{') {
        return css.to_owned();
    }
    let mut out = String::new();
    let mut depth: i32 = 0;
    let mut in_block = false;
    for ch in css.chars() {
        match ch {
            '{' => {
                depth += 1;
                in_block = true;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    in_block = false;
                    out.push(';');
                }
            }
            c if in_block => out.push(c),
            _ => {}
        }
    }
    out
}

fn split_top_level_semicolons(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut quote: Option<u8> = None;
    let mut start = 0usize;
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Parses a CSS value string (from `from_css_vars` or a `var(--x, fallback)` fallback)
/// into a typed [`ThemeValue`], using `var_key` namespace hints when available.
pub(crate) fn parse_css_var_value(raw: &str, var_key: &str) -> ThemeValue {
    let trimmed = raw.trim();
    if var_key.starts_with("--font-") {
        return ThemeValue::Font(unquote_font_stack(trimmed));
    }
    if var_key.starts_with("--shadow-") || var_key.starts_with("--inset-shadow-") {
        return ThemeValue::Shadow(trimmed.to_owned());
    }
    if var_key.starts_with("--animate-") {
        return ThemeValue::Raw(trimmed.to_owned());
    }
    if var_key.starts_with("--ease-") {
        if let Some(pts) = parse_theme_cubic_bezier(trimmed) {
            return ThemeValue::Ease(pts);
        }
        return ThemeValue::Raw(trimmed.to_owned());
    }
    if var_key.starts_with("--color-") {
        if let Some(c) = parse_theme_color_str(trimmed) {
            return ThemeValue::Color(c);
        }
    }
    if let Some(pts) = parse_theme_cubic_bezier(trimmed) {
        return ThemeValue::Ease(pts);
    }
    if let Some(c) = parse_theme_color_str(trimmed) {
        return ThemeValue::Color(c);
    }
    if !(trimmed.ends_with("em") && !trimmed.ends_with("rem")) {
        if let Some(px) = parse_theme_length_px_strict(trimmed) {
            return ThemeValue::LengthPx(px);
        }
    }
    if let Ok(n) = trimmed.parse::<f32>() {
        if n.is_finite() {
            return ThemeValue::Number(n);
        }
    }
    ThemeValue::Raw(trimmed.to_owned())
}

fn unquote_font_stack(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.len() >= 2
        && !trimmed.contains(',')
        && ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('"') && trimmed.ends_with('"')))
    {
        return trimmed[1..trimmed.len() - 1].to_owned();
    }
    trimmed.to_owned()
}

/// Parses a CSS color string (`#hex`, `rgb(...)`, `hsl(...)`, `oklch(...)`, or Tailwind named color).
pub(crate) fn parse_theme_color_str(raw: &str) -> Option<IssColor> {
    let trimmed = raw.trim();
    parse_arbitrary_color(trimmed).or_else(|| parse_color_token(trimmed))
}

/// Parses a CSS length (`16px`, `1rem`, `0.5em`, `0`) into CSS pixels (`1rem = 16px`).
pub(crate) fn parse_theme_length_px_strict(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if t == "0" {
        return Some(0.0);
    }
    if let Some(s) = t.strip_suffix("px") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(s) = t.strip_suffix("rem") {
        let v: f32 = s.trim().parse().ok()?;
        let px = v * 16.0;
        return px.is_finite().then_some(px);
    }
    if let Some(s) = t.strip_suffix("em") {
        let v: f32 = s.trim().parse().ok()?;
        let px = v * 16.0;
        return px.is_finite().then_some(px);
    }
    None
}

/// Parses a CSS length or bare numeric value into CSS pixels.
pub(crate) fn parse_theme_length_px(raw: &str) -> Option<f32> {
    parse_theme_length_px_strict(raw).or_else(|| {
        let v: f32 = raw.trim().parse().ok()?;
        v.is_finite().then_some(v)
    })
}

/// Parses a CSS `cubic-bezier(x1, y1, x2, y2)` string into `[f32; 4]`.
pub(crate) fn parse_theme_cubic_bezier(raw: &str) -> Option<[f32; 4]> {
    let trimmed = raw.trim();
    let body = trimmed
        .strip_prefix("cubic-bezier(")
        .and_then(|s| s.strip_suffix(')'))?;
    let mut vals = [0.0f32; 4];
    let mut count = 0usize;
    for part in body.split(',') {
        if count >= 4 {
            return None;
        }
        let v: f32 = part.trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        vals[count] = v;
        count += 1;
    }
    if count != 4 || !(0.0..=1.0).contains(&vals[0]) || !(0.0..=1.0).contains(&vals[2]) {
        return None;
    }
    Some(vals)
}

/// Splits a comma-separated CSS list at top-level commas (outside parentheses and quotes).
fn split_top_level_commas(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut quote: Option<u8> = None;
    let mut start = 0usize;
    for (i, &b) in raw.as_bytes().iter().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(raw[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if start <= raw.len() {
        let tail = raw[start..].trim();
        if !tail.is_empty() {
            out.push(tail);
        }
    }
    out
}

/// Parses a single-layer (or multi-layer, taking the primary layer) CSS box-shadow specification
/// (`0 4px 16px -2px rgba(0, 0, 0, 0.25)`) into a [`CompactShadow`].
pub(crate) fn parse_theme_shadow_str(raw: &str) -> Option<CompactShadow> {
    for layer in split_top_level_commas(raw) {
        if let Some(cs) = parse_single_theme_shadow_layer(layer) {
            return Some(cs);
        }
    }
    None
}

fn parse_single_theme_shadow_layer(raw: &str) -> Option<CompactShadow> {
    let mut parts: Vec<&str> = Vec::new();
    let mut depth: i32 = 0;
    let mut start: Option<usize> = None;
    for (i, b) in raw.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                if let Some(st) = start.take() {
                    parts.push(&raw[st..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        parts.push(&raw[st..]);
    }
    parts.retain(|p| *p != "inset");
    if parts.len() < 2 {
        return None;
    }
    let mut lengths: Vec<f32> = Vec::new();
    let mut color: Option<IssColor> = None;
    for p in parts {
        if let Some(px) = parse_theme_length_px_strict(p) {
            lengths.push(px);
        } else if color.is_none() {
            if let Some((_, Some(fb))) = split_balanced_var_expr(p) {
                color = parse_theme_color_str(fb);
            } else {
                color = parse_theme_color_str(p);
            }
        } else {
            return None;
        }
    }
    if lengths.len() < 2 || lengths.len() > 4 {
        return None;
    }
    let dx = lengths[0];
    let dy = lengths[1];
    let blur = lengths.get(2).copied().unwrap_or(0.0).max(0.0);
    let spread = lengths.get(3).copied().unwrap_or(0.0);
    let col = color.unwrap_or(IssColor::rgba(0, 0, 0, 255));
    Some(CompactShadow::from_px(dx, dy, blur, spread, col))
}

/// Substitutes all CSS `var(--name)` / `var(--name, fallback)` occurrences inside `raw`
/// against `themes` (outermost first, innermost last).
pub(crate) fn substitute_theme_vars_in_str(
    raw: &str,
    themes: &[&IssTheme],
    depth: u8,
) -> Option<String> {
    if depth >= 8 {
        return None;
    }
    if !raw.contains("var(") {
        return Some(raw.to_owned());
    }
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"var(") {
            let mut paren = 0i32;
            let mut end = None;
            for (j, &b) in bytes[i + 3..].iter().enumerate() {
                match b {
                    b'(' => paren += 1,
                    b')' => {
                        paren -= 1;
                        if paren == 0 {
                            end = Some(i + 3 + j + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let end_idx = end?;
            let expr = &raw[i..end_idx];
            let (var_name, fb) = split_balanced_var_expr(expr)?;
            let resolved_str = lookup_var_as_css_string(themes, var_name, fb, depth + 1)?;
            out.push_str(&resolved_str);
            i = end_idx;
        } else {
            let ch = raw[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    Some(out)
}

fn lookup_var_as_css_string(
    themes: &[&IssTheme],
    var_name: &str,
    fallback: Option<&str>,
    depth: u8,
) -> Option<String> {
    if depth >= 8 {
        return None;
    }
    let hash = fnv1a_32(var_name.as_bytes());
    let key_bytes = var_name.as_bytes();
    for t in themes.iter().rev() {
        if let Some(val) = t.get_by_hash_bytes(hash, key_bytes) {
            let s = val.to_css();
            if s.contains("var(") {
                return substitute_theme_vars_in_str(&s, themes, depth + 1);
            }
            return Some(s);
        }
        if key_bytes == b"--spacing" {
            return Some(format!("{}px", fmt_num(t.spacing_base_px())));
        }
    }
    let fb = fallback?;
    if fb.is_empty() {
        return None;
    }
    if fb.contains("var(") {
        substitute_theme_vars_in_str(fb, themes, depth + 1)
    } else {
        Some(fb.to_owned())
    }
}

/// Linear CSS length value `(px, pct, is_number)` produced by runtime `calc()` / `clamp()` / `min()` / `max()`.
#[derive(Debug, Clone, Copy)]
struct CalcVal {
    px: f32,
    pct: f32,
    is_scalar: bool,
}

impl CalcVal {
    fn scalar(v: f32) -> Self {
        Self { px: v, pct: 0.0, is_scalar: true }
    }
    fn px(v: f32) -> Self {
        Self { px: v, pct: 0.0, is_scalar: false }
    }
    fn pct(v: f32) -> Self {
        Self { px: 0.0, pct: v, is_scalar: false }
    }
    fn add(self, rhs: Self) -> Option<Self> {
        if self.is_scalar && rhs.is_scalar {
            return Some(Self::scalar(self.px + rhs.px));
        }
        // Allow `0` scalar to add with length cleanly.
        if self.is_scalar && self.px == 0.0 {
            return Some(rhs);
        }
        if rhs.is_scalar && rhs.px == 0.0 {
            return Some(self);
        }
        if self.is_scalar != rhs.is_scalar {
            return None;
        }
        Some(Self {
            px: self.px + rhs.px,
            pct: self.pct + rhs.pct,
            is_scalar: false,
        })
    }
    fn sub(self, rhs: Self) -> Option<Self> {
        self.add(Self {
            px: -rhs.px,
            pct: -rhs.pct,
            is_scalar: rhs.is_scalar,
        })
    }
    fn mul(self, rhs: Self) -> Option<Self> {
        match (self.is_scalar, rhs.is_scalar) {
            (true, true) => Some(Self::scalar(self.px * rhs.px)),
            (true, false) => Some(Self {
                px: self.px * rhs.px,
                pct: self.px * rhs.pct,
                is_scalar: false,
            }),
            (false, true) => Some(Self {
                px: self.px * rhs.px,
                pct: self.pct * rhs.px,
                is_scalar: false,
            }),
            (false, false) => None,
        }
    }
    fn div(self, rhs: Self) -> Option<Self> {
        if !rhs.is_scalar || rhs.px.abs() < 1e-9 {
            return None;
        }
        if self.is_scalar {
            Some(Self::scalar(self.px / rhs.px))
        } else {
            Some(Self {
                px: self.px / rhs.px,
                pct: self.pct / rhs.px,
                is_scalar: false,
            })
        }
    }
}

struct CalcParser<'a> {
    src: &'a str,
    pos: usize,
    vp_w: f32,
    vp_h: f32,
    depth: u8,
}

impl<'a> CalcParser<'a> {
    fn skip_ws(&mut self) {
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Option<CalcVal> {
        if self.depth > 16 {
            return None;
        }
        self.depth += 1;
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    lhs = lhs.add(rhs)?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    lhs = lhs.sub(rhs)?;
                }
                _ => break,
            }
        }
        self.depth -= 1;
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<CalcVal> {
        let mut lhs = self.parse_unary()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    lhs = lhs.mul(rhs)?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    lhs = lhs.div(rhs)?;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_unary(&mut self) -> Option<CalcVal> {
        self.skip_ws();
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(b'-') => {
                self.pos += 1;
                let v = self.parse_unary()?;
                Some(CalcVal {
                    px: -v.px,
                    pct: -v.pct,
                    is_scalar: v.is_scalar,
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<CalcVal> {
        self.skip_ws();
        let rest = &self.src[self.pos..];
        if rest.starts_with('(') {
            self.pos += 1;
            let v = self.parse_expr()?;
            self.skip_ws();
            if self.peek() != Some(b')') {
                return None;
            }
            self.pos += 1;
            return Some(v);
        }
        if let Some(after_fn) = strip_fn_prefix(rest, "calc(") {
            self.pos += rest.len() - after_fn.len();
            let v = self.parse_expr()?;
            self.skip_ws();
            if self.peek() != Some(b')') {
                return None;
            }
            self.pos += 1;
            return Some(v);
        }
        for (name, kind) in [("clamp(", 0u8), ("min(", 1u8), ("max(", 2u8)] {
            if let Some(after_fn) = strip_fn_prefix(rest, name) {
                self.pos += rest.len() - after_fn.len();
                let mut args = Vec::new();
                loop {
                    args.push(self.parse_expr()?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.pos += 1;
                        }
                        Some(b')') => {
                            self.pos += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                if args.is_empty() {
                    return None;
                }
                // Resolve mixed `%` + `px` arguments against the viewport width basis for `min`/`max`/`clamp`.
                let is_scalar = args.iter().all(|a| a.is_scalar);
                let resolved_px = |a: &CalcVal| a.px + a.pct * self.vp_w / 100.0;
                let out_px = match kind {
                    0 => {
                        if args.len() != 3 {
                            return None;
                        }
                        resolved_px(&args[1]).clamp(resolved_px(&args[0]), resolved_px(&args[2]))
                    }
                    1 => args.iter().map(resolved_px).fold(f32::INFINITY, f32::min),
                    _ => args.iter().map(resolved_px).fold(f32::NEG_INFINITY, f32::max),
                };
                return Some(CalcVal {
                    px: out_px,
                    pct: 0.0,
                    is_scalar,
                });
            }
        }
        // Parse numeric literal + optional unit.
        let bytes = self.src.as_bytes();
        let num_start = self.pos;
        let mut has_digit = false;
        while self.pos < bytes.len()
            && (bytes[self.pos].is_ascii_digit() || bytes[self.pos] == b'.')
        {
            if bytes[self.pos].is_ascii_digit() {
                has_digit = true;
            }
            self.pos += 1;
        }
        if !has_digit {
            return None;
        }
        let num: f32 = self.src[num_start..self.pos].parse().ok()?;
        if !num.is_finite() {
            return None;
        }
        let unit_start = self.pos;
        while self.pos < bytes.len()
            && (bytes[self.pos].is_ascii_alphabetic() || bytes[self.pos] == b'%')
        {
            self.pos += 1;
        }
        let unit = &self.src[unit_start..self.pos];
        match unit {
            "" => Some(CalcVal::scalar(num)),
            "px" => Some(CalcVal::px(num)),
            "rem" | "em" => Some(CalcVal::px(num * 16.0)),
            "%" => Some(CalcVal::pct(num)),
            "vw" | "dvw" | "svw" | "lvw" => Some(CalcVal::px(num * self.vp_w / 100.0)),
            "vh" | "dvh" | "svh" | "lvh" => Some(CalcVal::px(num * self.vp_h / 100.0)),
            "vmin" => Some(CalcVal::px(num * self.vp_w.min(self.vp_h) / 100.0)),
            "vmax" => Some(CalcVal::px(num * self.vp_w.max(self.vp_h) / 100.0)),
            _ => None,
        }
    }
}

fn strip_fn_prefix<'a>(s: &'a str, fn_prefix: &str) -> Option<&'a str> {
    if s.len() < fn_prefix.len() {
        return None;
    }
    let (head, tail) = s.split_at(fn_prefix.len());
    head.eq_ignore_ascii_case(fn_prefix).then_some(tail)
}

/// Evaluates a CSS math expression (`calc(...)`, `clamp(...)`, `min(...)`, `max(...)`) that may
/// reference CSS custom properties (`var(--name, fallback)`) against `themes` and viewport size,
/// returning `(px, pct)`.
pub(crate) fn eval_theme_calc_expr(
    raw: &str,
    themes: &[&IssTheme],
    viewport_w: Option<f32>,
    viewport_h: Option<f32>,
) -> Option<(f32, f32)> {
    let expanded = substitute_theme_vars_in_str(raw.trim(), themes, 0)?;
    let mut parser = CalcParser {
        src: expanded.trim(),
        pos: 0,
        vp_w: viewport_w.unwrap_or(1280.0),
        vp_h: viewport_h.unwrap_or(800.0),
        depth: 0,
    };
    let val = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos != parser.src.len() {
        return None;
    }
    if !val.px.is_finite() || !val.pct.is_finite() {
        return None;
    }
    Some((val.px, val.pct))
}
