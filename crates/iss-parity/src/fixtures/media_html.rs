//! Pinned `@font-face` stylesheet constants and synthetic viewport/media scope class filtering
//! for [`ParityNode`] real Tailwind CSS v4 reference rendering.

/// Exact `@font-face` declarations pinning `Inter`, `Liberation Mono`, and `Liberation Serif`
/// to the identical embedded SIL OFL font bytes loaded into Iced's `FontSystem`.
pub(super) const PINNED_FONTS_CSS: &str = r#"@font-face {
  font-family: 'Inter';
  src: url('Inter-Regular.otf') format('opentype');
  font-weight: 400;
  font-style: normal;
}
@font-face {
  font-family: 'Inter';
  src: url('Inter-Medium.otf') format('opentype');
  font-weight: 500;
  font-style: normal;
}
@font-face {
  font-family: 'Inter';
  src: url('Inter-SemiBold.otf') format('opentype');
  font-weight: 600;
  font-style: normal;
}
@font-face {
  font-family: 'Inter';
  src: url('Inter-Bold.otf') format('opentype');
  font-weight: 700;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Regular.ttf') format('truetype');
  font-weight: 400;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Bold.ttf') format('truetype');
  font-weight: 700;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Italic.ttf') format('truetype');
  font-weight: 400;
  font-style: italic;
}
@font-face {
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Regular.ttf') format('truetype');
  font-weight: 400;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Bold.ttf') format('truetype');
  font-weight: 700;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Italic.ttf') format('truetype');
  font-weight: 400;
  font-style: italic;
}"#;

/// Active synthetic viewport scope (used ONLY inside `ViewportScope` subtrees where a single
/// 480px Chromium screenshot renders two different viewport widths side-by-side). Standard
/// responsive fixtures like `page_13_responsive` leave this `None` so Chromium evaluates native `@media`.
#[derive(Debug, Clone, Copy)]
pub(super) struct SyntheticScope {
    pub(super) viewport_width: Option<f32>,
}

fn parse_px_value(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(px) = s.strip_suffix("px") {
        px.parse::<f32>().ok()
    } else if let Some(rem) = s.strip_suffix("rem") {
        rem.parse::<f32>().ok().map(|v| v * 16.0)
    } else {
        None
    }
}

fn split_variant_prefixes(token: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in token.char_indices() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                parts.push(&token[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&token[start..]);
    parts
}

/// Evaluates synthetic `ViewportScope` breakpoint prefixes against `scope`, rewriting matched
/// viewport-prefixed utilities to `iss-vp-lo:` or `iss-vp-hi:` Tailwind CSS v4 custom variants so
/// they stay in Tailwind v4's variant cascade section (AFTER unprefixed utilities) instead of
/// being demoted to base utilities.
pub(super) fn filter_token_for_synthetic_scope(token: &str, scope: &SyntheticScope) -> Option<String> {
    let parts = split_variant_prefixes(token);
    if parts.len() <= 1 {
        return Some(token.to_owned());
    }
    let utility = *parts.last()?;
    let variants = &parts[..parts.len() - 1];
    let mut kept_variants: Vec<&str> = Vec::with_capacity(variants.len());
    let mut matched_vp_tier: u8 = 0;

    for &v in variants {
        if let Some(w) = scope.viewport_width {
            let vp_match = match v {
                "sm" => Some((w >= 640.0, 2u8)),
                "md" => Some((w >= 768.0, 2u8)),
                "lg" => Some((w >= 1024.0, 2u8)),
                "xl" => Some((w >= 1280.0, 2u8)),
                "2xl" => Some((w >= 1536.0, 2u8)),
                "max-sm" => Some((w < 640.0, 2u8)),
                "max-md" => Some((w < 768.0, 2u8)),
                "max-lg" => Some((w < 1024.0, 2u8)),
                "max-xl" => Some((w < 1280.0, 2u8)),
                "max-2xl" => Some((w < 1536.0, 2u8)),
                _ if v.starts_with("min-[") && v.ends_with(']') => {
                    parse_px_value(&v[5..v.len() - 1])
                        .map(|min_w| (w >= min_w, if min_w >= 640.0 { 2u8 } else { 1u8 }))
                }
                _ if v.starts_with("max-[") && v.ends_with(']') => {
                    parse_px_value(&v[5..v.len() - 1]).map(|max_w| (w < max_w, 2u8))
                }
                _ => None,
            };
            if let Some((matched, tier)) = vp_match {
                if !matched {
                    return None;
                }
                matched_vp_tier = matched_vp_tier.max(tier);
                continue;
            }
        }

        kept_variants.push(v);
    }

    if matched_vp_tier > 0 {
        let pfx = if matched_vp_tier >= 2 {
            "iss-vp-hi"
        } else {
            "iss-vp-lo"
        };
        kept_variants.insert(0, pfx);
    }

    if kept_variants.is_empty() {
        Some(utility.to_owned())
    } else {
        let mut out = kept_variants.join(":");
        out.push(':');
        out.push_str(utility);
        Some(out)
    }
}
