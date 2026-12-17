//! Universal live utility preset stage (`util-preset`).
//!
//! One real ISS renderer for every utility docs page that has no bespoke demo. The docs page
//! hands over a preset spec through `PreviewApp::set_preset_spec`; the demo parses each preset
//! with `iss::parse_classes`, applies the active one to a domain-authentic Studio stage, and
//! re-renders through the same tiny-skia path as every other docs demo. No CSS overlays.
//!
//! Spec format (plain text, one record per line, tab separated):
//!
//! ```text
//! <kind>
//! @frame <classes>        optional, appended to the stage frame
//! @item <classes>         optional, appended to the target element base
//! @siblings <classes>     optional, appended to the non-target flex items
//! @count <n>              optional, number of cells or items
//! label<TAB>classes[<TAB>note]
//! ```

use iced::widget::{Space, button, text};
use iss::{
    IssStyle, TwExt, box_tw, cn, col_tw, columns_tw, flex_tw, flow_tw, grid_tw, image_tw, list_item_tw, list_tw,
    parse_classes, row_tw, stack_tw, svg_tw, table_cell_tw, table_header_cell_tw, table_row_tw,
    table_tw, table_with_caption_tw, text_tw, table_caption_tw, tw, SvgLineCap, SvgLineJoin, SvgScene,
};

use super::landing::backdrop_handle;
use super::{LandingLook, Msg, UiElement, wrap_docs_look};

/// Stage template selected by the first line of the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetKind {
    FlexItem,
    FlexBox,
    GridBox,
    GridItem,
    Box,
    Ghost,
    Type,
    TypeLong,
    TypeWord,
    TypeNum,
    Filter,
    Backdrop,
    Blend,
    Isolate,
    BgBlend,
    Mask,
    List,
    Table,
    TableCaption,
    Image,
    Svg,
    Position,
    Stack,
    Columns,
    Clip,
    Persp,
    Float,
    Clear,
    Note,
}

impl PresetKind {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name.trim() {
            "flex-item" => Self::FlexItem,
            "flex-box" => Self::FlexBox,
            "grid-box" => Self::GridBox,
            "grid-item" => Self::GridItem,
            "box" => Self::Box,
            "ghost" => Self::Ghost,
            "type" => Self::Type,
            "type-long" => Self::TypeLong,
            "type-word" => Self::TypeWord,
            "type-num" => Self::TypeNum,
            "filter" => Self::Filter,
            "backdrop" => Self::Backdrop,
            "blend" => Self::Blend,
            "isolate" => Self::Isolate,
            "bg-blend" => Self::BgBlend,
            "mask" => Self::Mask,
            "list" => Self::List,
            "table" => Self::Table,
            "table-caption" => Self::TableCaption,
            "image" => Self::Image,
            "svg" => Self::Svg,
            "position" => Self::Position,
            "stack" => Self::Stack,
            "columns" => Self::Columns,
            "clip" => Self::Clip,
            "persp" => Self::Persp,
            "float" => Self::Float,
            "clear" => Self::Clear,
            "note" => Self::Note,
            _ => return None,
        })
    }
}

#[derive(Clone)]
pub struct Preset {
    pub label: String,
    pub classes: String,
    pub note: String,
    pub style: IssStyle,
}

pub struct UtilPresetDemo {
    pub look: LandingLook,
    kind: PresetKind,
    frame: Option<IssStyle>,
    item: Option<IssStyle>,
    siblings: Option<IssStyle>,
    count: usize,
    presets: Vec<Preset>,
    active: usize,
    diagnostic: String,
}

impl Default for UtilPresetDemo {
    fn default() -> Self {
        Self {
            look: LandingLook::default(),
            kind: PresetKind::Box,
            frame: None,
            item: None,
            siblings: None,
            count: 0,
            presets: vec![Preset {
                label: "default".into(),
                classes: String::new(),
                note: String::new(),
                style: IssStyle::new(),
            }],
            active: 0,
            diagnostic: String::new(),
        }
    }
}

/// Parsed form of a spec string, independent of rendering.
pub struct ParsedSpec {
    pub kind: PresetKind,
    pub frame: Option<String>,
    pub item: Option<String>,
    pub siblings: Option<String>,
    pub count: usize,
    pub presets: Vec<(String, String, String)>,
}

/// Splits a spec string into its records without parsing any Tailwind classes.
pub fn split_spec(spec: &str) -> Result<ParsedSpec, String> {
    let mut lines = spec.lines().map(str::trim_end).filter(|l| !l.trim().is_empty());
    let kind_name = lines.next().ok_or_else(|| "empty preset spec".to_owned())?;
    let kind = PresetKind::parse(kind_name)
        .ok_or_else(|| format!("unknown preset kind `{}`", kind_name.trim()))?;
    let mut out = ParsedSpec {
        kind,
        frame: None,
        item: None,
        siblings: None,
        count: 0,
        presets: Vec::new(),
    };
    for line in lines {
        if let Some(rest) = line.strip_prefix("@frame") {
            out.frame = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("@item") {
            out.item = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("@siblings") {
            out.siblings = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("@count") {
            out.count = rest.trim().parse().map_err(|_| format!("bad @count `{rest}`"))?;
        } else {
            let mut parts = line.splitn(3, '\t');
            let label = parts.next().unwrap_or("").trim().to_owned();
            let classes = parts.next().unwrap_or("").trim().to_owned();
            let note = parts.next().unwrap_or("").trim().to_owned();
            if label.is_empty() {
                return Err(format!("preset line without a label: `{line}`"));
            }
            out.presets.push((label, classes, note));
        }
    }
    if out.presets.is_empty() {
        return Err("preset spec has no presets".to_owned());
    }
    Ok(out)
}

fn parse_or_diag(classes: &str, diag: &mut String) -> IssStyle {
    match parse_classes(classes) {
        Ok(s) => s,
        Err(err) => {
            if diag.is_empty() {
                *diag = err.diagnostic();
            }
            IssStyle::new()
        }
    }
}

fn lucide() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
}

fn icon_layers() -> SvgScene {
    lucide()
        .path("M12 3 L2 8 L12 13 L22 8 Z")
        .path("M2 13 L12 18 L22 13")
        .path("M2 17.5 L12 22 L22 17.5")
}

impl UtilPresetDemo {
    /// Applies a spec string. Returns `true` when every class parses cleanly.
    pub fn set_spec(&mut self, spec: &str) -> bool {
        self.diagnostic.clear();
        let parsed = match split_spec(spec) {
            Ok(p) => p,
            Err(msg) => {
                self.diagnostic = msg;
                return false;
            }
        };
        let mut diag = String::new();
        self.kind = parsed.kind;
        self.frame = parsed.frame.as_deref().map(|c| parse_or_diag(c, &mut diag));
        self.item = parsed.item.as_deref().map(|c| parse_or_diag(c, &mut diag));
        self.siblings = parsed.siblings.as_deref().map(|c| parse_or_diag(c, &mut diag));
        self.count = parsed.count;
        self.presets = parsed
            .presets
            .into_iter()
            .map(|(label, classes, note)| {
                let style = parse_or_diag(&classes, &mut diag);
                Preset { label, classes, note, style }
            })
            .collect();
        self.active = 0;
        self.diagnostic = diag;
        self.diagnostic.is_empty()
    }

    pub fn diagnostic(&self) -> &str {
        &self.diagnostic
    }

    pub fn preset_count(&self) -> usize {
        self.presets.len()
    }

    pub fn update(&mut self, msg: Msg) {
        if let Msg::SelectUtilPreset(n) = msg {
            self.active = n.min(self.presets.len().saturating_sub(1));
        }
    }

    pub fn state_mask(&self) -> u32 {
        self.active as u32
    }

    pub fn select(&mut self, idx: usize) {
        self.active = idx.min(self.presets.len().saturating_sub(1));
    }

    fn active_preset(&self) -> &Preset {
        &self.presets[self.active.min(self.presets.len() - 1)]
    }

    /// `base` merged with the `@item` override and the active preset (preset wins).
    fn target(&self, base: impl Into<IssStyle>) -> IssStyle {
        let base: IssStyle = base.into();
        let with_item = match &self.item {
            Some(it) => cn![base, it.clone()],
            None => base,
        };
        cn![with_item, self.active_preset().style.clone()]
    }

    fn framed(&self, base: impl Into<IssStyle>) -> IssStyle {
        let base: IssStyle = base.into();
        match &self.frame {
            Some(f) => cn![base, f.clone()],
            None => base,
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let stage = match self.kind {
            PresetKind::FlexItem => self.stage_flex_item(),
            PresetKind::FlexBox => self.stage_flex_box(),
            PresetKind::GridBox => self.stage_grid_box(),
            PresetKind::GridItem => self.stage_grid_item(),
            PresetKind::Box => self.stage_box(),
            PresetKind::Ghost => self.stage_ghost(),
            PresetKind::Type => self.stage_type(TYPE_SAMPLE),
            PresetKind::TypeLong => self.stage_type(TYPE_LONG),
            PresetKind::TypeWord => self.stage_type(TYPE_WORD),
            PresetKind::TypeNum => self.stage_type(TYPE_NUM),
            PresetKind::Filter => self.stage_filter(),
            PresetKind::Backdrop => self.stage_backdrop(),
            PresetKind::Blend => self.stage_blend(false),
            PresetKind::Isolate => self.stage_blend(true),
            PresetKind::BgBlend => self.stage_bg_blend(),
            PresetKind::Mask => self.stage_mask(),
            PresetKind::List => self.stage_list(),
            PresetKind::Table => self.stage_table(false),
            PresetKind::TableCaption => self.stage_table(true),
            PresetKind::Image => self.stage_image(),
            PresetKind::Svg => self.stage_svg(),
            PresetKind::Position => self.stage_position(),
            PresetKind::Stack => self.stage_stack(),
            PresetKind::Columns => self.stage_columns(),
            PresetKind::Clip => self.stage_clip(),
            PresetKind::Persp => self.stage_persp(),
            PresetKind::Float => self.stage_float(),
            PresetKind::Clear => self.stage_clear(),
            PresetKind::Note => self.stage_note(),
        };
        let shell = col_tw(
            [
                box_tw(
                    box_tw(
                        stage,
                        tw!("w-full h-full bg-(--color-surface) rounded-xl overflow-hidden"),
                    ),
                    tw!("w-full flex-1 bg-(--color-card) border border-(--color-line)/10 rounded-2xl p-3 shadow-sm overflow-hidden"),
                ),
                self.pills(),
            ],
            tw!("w-full h-full p-4 gap-3 bg-(--color-stage) items-center justify-between"),
        );
        wrap_docs_look(self.look, shell)
    }

    fn pills(&self) -> UiElement<'_> {
        let total: usize = self.presets.iter().map(|p| p.label.chars().count()).sum();
        let compact = total > 46 || self.presets.len() > 4;
        let items: Vec<UiElement<'_>> = self
            .presets
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let on = i == self.active;
                let (pad, size) = if compact {
                    ("px-2.5 py-1.5", "text-[11.5px]")
                } else {
                    ("px-3.5 py-1.5", "text-[12px]")
                };
                let (cls, txt) = if on {
                    (
                        format!("{pad} rounded-full bg-(--color-accent) shadow-sm cursor-pointer"),
                        format!("{size} font-semibold text-(--color-on-accent) tabular-nums"),
                    )
                } else {
                    (
                        format!("{pad} rounded-full bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/12 cursor-pointer"),
                        format!("{size} font-medium text-(--color-ink-2) tabular-nums"),
                    )
                };
                button(text(p.label.clone()).tw(style(&txt)))
                    .on_press(Msg::SelectUtilPreset(i))
                    .tw(style(&cls))
                    .into()
            })
            .collect();
        row_tw(
            items,
            style(if compact { "gap-1.5 items-center justify-center" } else { "gap-2 items-center justify-center" }),
        )
    }

    // ------------------------------------------------------------------
    // Layout stages
    // ------------------------------------------------------------------

    fn cell_label(&self, label: &str, on: bool) -> UiElement<'_> {
        let cls = if on {
            "text-[12px] font-semibold text-(--color-on-accent) tabular-nums"
        } else {
            "text-[12px] font-semibold text-(--color-accent-hi) tabular-nums"
        };
        text(label.to_owned()).tw(style(cls)).into()
    }

    fn plain_cell(&self, label: &str, base: impl Into<IssStyle>) -> UiElement<'_> {
        let base: IssStyle = base.into();
        box_tw(self.cell_label(label, false), base)
    }

    fn stage_flex_item(&self) -> UiElement<'_> {
        let idle = || {
            let base: IssStyle = tw!("w-[92px] h-14 rounded-xl bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center").into();
            match &self.siblings {
                Some(sib) => cn![base, sib.clone()],
                None => base,
            }
        };
        let hot = self.target(tw!("w-[92px] h-14 rounded-xl bg-(--color-accent) shadow-sm items-center justify-center"));
        let children = [
            self.plain_cell("A", idle()),
            box_tw(self.cell_label("B", true), hot),
            self.plain_cell("C", idle()),
        ];
        flex_tw(
            children,
            self.framed(tw!("flex-row w-full h-full p-3 gap-2 items-center")),
        )
    }

    fn stage_flex_box(&self) -> UiElement<'_> {
        let n = if self.count == 0 { 6 } else { self.count };
        let base = self.item.clone().map(|it| cn![tw!("w-28 h-10 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center"), it])
            .unwrap_or_else(|| tw!("w-28 h-10 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center").into());
        let kids: Vec<UiElement<'_>> = (1..=n)
            .map(|i| self.plain_cell(&i.to_string(), base.clone()))
            .collect();
        let frame = cn![
            self.framed(tw!("flex w-full h-full p-3 gap-2")),
            self.active_preset().style.clone()
        ];
        flex_tw(kids, frame)
    }

    fn stage_grid_box(&self) -> UiElement<'_> {
        let n = if self.count == 0 { 6 } else { self.count };
        let base = self.item.clone().map(|it| cn![tw!("rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center"), it])
            .unwrap_or_else(|| tw!("rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center").into());
        let kids: Vec<UiElement<'_>> = (1..=n)
            .map(|i| self.plain_cell(&i.to_string(), base.clone()))
            .collect();
        let frame = cn![
            self.framed(tw!("grid w-full h-full p-3 gap-2 grid-cols-3")),
            self.active_preset().style.clone()
        ];
        grid_tw(kids, frame)
    }

    fn stage_grid_item(&self) -> UiElement<'_> {
        let n = if self.count == 0 { 8 } else { self.count };
        let idle = tw!("rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center");
        let hot = self.target(tw!("rounded-lg bg-(--color-accent) shadow-sm items-center justify-center"));
        let kids: Vec<UiElement<'_>> = (1..=n)
            .map(|i| {
                if i == 2 {
                    box_tw(self.cell_label("2", true), hot.clone())
                } else {
                    self.plain_cell(&i.to_string(), idle.clone())
                }
            })
            .collect();
        grid_tw(kids, self.framed(tw!("grid w-full h-full p-3 gap-2 grid-cols-4")))
    }

    // ------------------------------------------------------------------
    // Box model stages
    // ------------------------------------------------------------------

    fn card_body(&self) -> UiElement<'_> {
        col_tw(
            [
                text("Studio card").tw(tw!("text-[13px] font-semibold text-(--color-ink)")).into(),
                text("Live ISS render")
                    .tw(tw!("text-[11px] font-medium text-(--color-mono)"))
                    .into(),
            ],
            tw!("gap-0.5 items-center"),
        )
    }

    fn stage_box(&self) -> UiElement<'_> {
        let card = self.target(tw!("w-[200px] h-[92px] rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-center"));
        box_tw(
            box_tw(self.card_body(), card),
            self.framed(tw!("w-full h-full p-3 items-center justify-center")),
        )
    }

    fn stage_ghost(&self) -> UiElement<'_> {
        let card = self.target(tw!("w-[168px] h-[88px] rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-center"));
        let centered = tw!("absolute inset-0 flex items-center justify-center");
        let ghost = box_tw(
            Space::new(),
            tw!("w-[168px] h-[88px] rounded-2xl border border-dashed border-(--color-line)/28"),
        );
        stack_tw(
            [
                box_tw(ghost, centered.clone()),
                box_tw(box_tw(self.card_body(), card), centered),
            ],
            self.framed(tw!("relative w-full h-full")),
        )
    }

    fn stage_clip(&self) -> UiElement<'_> {
        let card = self.target(tw!("relative w-[200px] h-[92px] rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md"));
        let inner = stack_tw(
            [
                box_tw(self.card_body(), tw!("absolute inset-0 flex items-center justify-center")),
                box_tw(
                    Space::new(),
                    tw!("absolute -top-6 -right-6 w-[72px] h-[72px] rounded-full bg-(--color-warm)/85"),
                ),
            ],
            card,
        );
        box_tw(inner, self.framed(tw!("w-full h-full items-center justify-center")))
    }

    fn stage_persp(&self) -> UiElement<'_> {
        let card = match &self.item {
            Some(it) => cn![tw!("w-[168px] h-[88px] rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-center"), it.clone()],
            None => tw!("w-[168px] h-[88px] rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-center").into(),
        };
        let wrapper = cn![
            self.framed(tw!("w-full h-full items-center justify-center")),
            self.active_preset().style.clone()
        ];
        box_tw(box_tw(self.card_body(), card), wrapper)
    }

    fn stage_columns(&self) -> UiElement<'_> {
        let heights = ["h-4", "h-5", "h-4", "h-6", "h-4", "h-5"];
        let n = if self.count == 0 { 6 } else { self.count };
        let kids: Vec<UiElement<'_>> = (0..n)
            .map(|i| {
                let cls = format!(
                    "w-full {} mb-1.5 rounded-md bg-(--color-accent)/12 border border-(--color-accent)/28 items-center justify-center",
                    heights[i % heights.len()]
                );
                self.plain_cell(&(i + 1).to_string(), style(&cls))
            })
            .collect();
        let cols = cn![
            self.framed(tw!("w-full h-full p-3 gap-2")),
            self.active_preset().style.clone()
        ];
        columns_tw(kids, cols)
    }

    fn stage_float(&self) -> UiElement<'_> {
        let target = self.target(tw!("w-[96px] h-[72px] rounded-xl bg-(--color-accent) shadow-sm items-center justify-center mr-3 mb-2"));
        let para = text(TYPE_LONG).tw(tw!("text-[13px] leading-5 font-medium text-(--color-ink-2)"));
        flow_tw(
            [box_tw(self.cell_label("Float", true), target), para.into()],
            self.framed(tw!("w-full h-full p-4")),
        )
    }

    fn stage_clear(&self) -> UiElement<'_> {
        let a = box_tw(
            self.cell_label("Float", false),
            tw!("float-left w-[110px] h-[64px] rounded-xl bg-(--color-warm)/20 border border-(--color-warm)/40 items-center justify-center mr-3"),
        );
        let b = self.target(tw!("w-[260px] h-10 rounded-xl bg-(--color-accent) shadow-sm items-center justify-center"));
        let c = text("Text flows after the cleared element.")
            .tw(tw!("text-[12px] font-medium text-(--color-ink-2)"));
        flow_tw(
            [a, box_tw(self.cell_label("Target", true), b), c.into()],
            self.framed(tw!("w-full h-full p-4")),
        )
    }

    fn stage_stack(&self) -> UiElement<'_> {
        let label = |t: &str| -> UiElement<'_> {
            text(t.to_owned()).tw(tw!("text-[12px] font-semibold text-(--color-on-accent) tabular-nums")).into()
        };
        let low = tw!("absolute left-[110px] top-9 w-[130px] h-[88px] rounded-2xl bg-(--color-warm)/90 border border-(--color-line)/14 shadow-md items-center justify-center z-10");
        let high = tw!("absolute left-[300px] top-9 w-[130px] h-[88px] rounded-2xl bg-(--color-ink-2)/90 border border-(--color-line)/14 shadow-md items-center justify-center z-30");
        let hot = self.target(tw!("absolute left-[205px] top-14 w-[130px] h-[88px] rounded-2xl bg-(--color-accent) shadow-lg items-center justify-center"));
        stack_tw(
            [
                box_tw(label("z-10"), low),
                box_tw(label("z-30"), high),
                box_tw(label("Target"), hot),
            ],
            self.framed(tw!("relative w-full h-full")),
        )
    }

    fn stage_position(&self) -> UiElement<'_> {
        let pill = self.target(tw!("absolute w-[104px] h-8 rounded-full bg-(--color-accent) shadow-sm items-center justify-center"));
        let chip = box_tw(
            text("Pinned").tw(tw!("text-[12px] font-semibold text-(--color-on-accent) tabular-nums")),
            pill,
        );
        let label = text("Anchor frame").tw(tw!("text-[11px] font-medium text-(--color-mono)"));
        box_tw(
            col_tw(
                [label.into(), chip],
                self.framed(tw!("relative w-full h-full p-3 gap-2 rounded-xl border border-dashed border-(--color-line)/24 items-center")),
            ),
            tw!("w-full h-full p-3"),
        )
    }

    // ------------------------------------------------------------------
    // Type stages
    // ------------------------------------------------------------------

    fn stage_type(&self, sample: &'static str) -> UiElement<'_> {
        let body = self.target(tw!("w-full text-[15px] leading-6 font-medium text-(--color-ink)"));
        col_tw(
            [
                text("TYPE SPECIMEN")
                    .tw(tw!("text-[10px] font-semibold tracking-[0.14em] text-(--color-mono)"))
                    .into(),
                text_tw(sample, body).into(),
            ],
            self.framed(tw!("w-full h-full p-5 gap-3.5 justify-center")),
        )
    }

    fn stage_note(&self) -> UiElement<'_> {
        let p = self.active_preset();
        let card = self.target(tw!("w-[380px] p-4 rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md"));
        let card = box_tw(
            col_tw(
                [
                    text("BEHAVIOR").tw(tw!("text-[10px] font-semibold tracking-[0.14em] text-(--color-mono)")).into(),
                    text(p.label.clone()).tw(tw!("text-[18px] font-semibold text-(--color-ink) tabular-nums")).into(),
                    text(if p.note.is_empty() { "Applied through the real ISS style engine.".to_owned() } else { p.note.clone() })
                        .tw(tw!("text-[12px] leading-5 font-medium text-(--color-ink-2)"))
                        .into(),
                ],
                tw!("gap-1.5"),
            ),
            card,
        );
        box_tw(card, self.framed(tw!("w-full h-full items-center justify-center")))
    }

    // ------------------------------------------------------------------
    // Effects stages
    // ------------------------------------------------------------------

    /// Colourful scene (sky gradient, amber disc, rose tile) used by filter and blend stages.
    fn scene(&self, outer: impl Into<IssStyle>) -> UiElement<'_> {
        let parts = [
            box_tw(
                Space::new(),
                tw!("absolute inset-0 bg-linear-to-br from-[#0F172A] via-[#1E3A5F] to-[#60A5FA]"),
            ),
            box_tw(Space::new(), tw!("absolute top-4 left-6 w-[76px] h-[76px] rounded-full bg-[#FBBF24]")),
            box_tw(Space::new(), tw!("absolute bottom-4 right-6 w-[96px] h-[54px] rounded-xl bg-[#F97316]")),
            box_tw(Space::new(), tw!("absolute top-5 right-24 w-[44px] h-[44px] rounded-lg bg-[#F8FAFC]")),
        ];
        let outer: IssStyle = outer.into();
        stack_tw(parts, outer)
    }

    fn stage_filter(&self) -> UiElement<'_> {
        let outer = self.target(tw!("relative w-[300px] h-[132px] rounded-2xl overflow-hidden isolate shadow-md"));
        box_tw(self.scene(outer), self.framed(tw!("w-full h-full items-center justify-center")))
    }

    fn stage_backdrop(&self) -> UiElement<'_> {
        let glass = self.target(tw!("w-[200px] h-[84px] rounded-xl bg-white/30 dark:bg-[#121622]/50 border border-(--color-line)/16 shadow-lg items-center justify-center"));
        let scene = self.scene(tw!("absolute inset-0"));
        stack_tw(
            [
                scene,
                box_tw(
                    box_tw(self.card_body_on_glass(), glass),
                    tw!("absolute inset-0 flex items-center justify-center"),
                ),
            ],
            self.framed(tw!("relative w-full h-full isolate")),
        )
    }

    fn card_body_on_glass(&self) -> UiElement<'_> {
        col_tw(
            [
                text("Frosted glass").tw(tw!("text-[13px] font-semibold text-(--color-ink)")).into(),
                text("Backdrop pass").tw(tw!("text-[11px] font-medium text-(--color-ink-2)")).into(),
            ],
            tw!("gap-0.5 items-center"),
        )
    }

    fn stage_blend(&self, isolate: bool) -> UiElement<'_> {
        let amber = box_tw(Space::new(), tw!("absolute top-5 left-[210px] w-[96px] h-[96px] rounded-full bg-[#FBBF24]"));
        let sky = box_tw(
            Space::new(),
            self.target(tw!("absolute top-5 left-[270px] w-[96px] h-[96px] rounded-full bg-[#FB7185]")),
        );
        let rose = box_tw(Space::new(), tw!("absolute top-[54px] left-[240px] w-[70px] h-[70px] rounded-xl bg-[#F8FAFC]"));
        let bg = box_tw(
            Space::new(),
            tw!("absolute inset-0 bg-linear-to-r from-[#0F172A] via-[#475569] to-[#F1F5F9]"),
        );
        if isolate {
            let group = box_tw(
                stack_tw(
                    [
                        box_tw(Space::new(), tw!("absolute left-0 top-0 w-[96px] h-[96px] rounded-full bg-[#FBBF24]")),
                        box_tw(Space::new(), tw!("absolute left-[48px] top-0 w-[96px] h-[96px] rounded-full bg-[#FB7185] mix-blend-multiply")),
                    ],
                    self.target(tw!("relative w-[144px] h-[96px]")),
                ),
                tw!("absolute left-[258px] top-[24px]"),
            );
            return stack_tw([bg, group], self.framed(tw!("relative w-full h-full isolate")));
        }
        stack_tw([bg, amber, sky, rose], self.framed(tw!("relative w-full h-full isolate")))
    }

    fn stage_bg_blend(&self) -> UiElement<'_> {
        let card = self.target(tw!("w-[300px] h-[120px] rounded-2xl bg-linear-to-r from-[#0F172A] to-[#FBBF24] bg-[#FB7185] shadow-md"));
        box_tw(
            box_tw(Space::new(), card),
            self.framed(tw!("w-full h-full items-center justify-center")),
        )
    }

    fn stage_mask(&self) -> UiElement<'_> {
        let card = self.target(tw!("w-[300px] h-[124px] rounded-2xl bg-linear-to-br from-[#1E3A5F] via-[#F59E0B] to-[#FB7185] shadow-md"));
        box_tw(
            box_tw(Space::new(), card),
            self.framed(tw!("w-full h-full items-center justify-center")),
        )
    }

    // ------------------------------------------------------------------
    // Structure stages
    // ------------------------------------------------------------------

    fn stage_list(&self) -> UiElement<'_> {
        let items: Vec<UiElement<'_>> = ["Draft the spec", "Review with the team", "Ship the release"]
            .into_iter()
            .map(|t| list_item_tw(t, tw!("text-[14px] font-medium text-(--color-ink)")))
            .collect();
        let list = list_tw(items, self.target(tw!("w-[300px] gap-1.5 pl-6")));
        box_tw(list, self.framed(tw!("w-full h-full items-center justify-center")))
    }

    fn stage_table(&self, with_caption: bool) -> UiElement<'_> {
        let th = tw!("px-3 py-1.5 border border-(--color-line)/24 bg-(--color-subtle) text-[12px] font-semibold text-(--color-ink)");
        let td = tw!("px-3 py-1.5 border border-(--color-line)/24 text-[12px] font-medium text-(--color-ink-2) tabular-nums");
        let row = |a: &'static str, b: &'static str, c: &'static str, head: bool| {
            let cells = [a, b, c].map(|v| {
                if head {
                    table_header_cell_tw(text(v), th.clone())
                } else {
                    table_cell_tw(text(v), td.clone())
                }
            });
            table_row_tw(cells, tw!(""))
        };
        let rows = [
            row("Plan", "Seats", "Price", true),
            row("Studio", "12", "$480", false),
            row("Team", "40", "$1,200", false),
        ];
        let style = self.target(tw!("w-[420px]"));
        let table = if with_caption {
            table_with_caption_tw(
                table_caption_tw(
                    text("Quarterly ledger").tw(tw!("text-[11px] font-medium text-(--color-mono)")),
                    tw!("py-1.5"),
                ),
                rows,
                style,
            )
        } else {
            table_tw(rows, style)
        };
        box_tw(table, self.framed(tw!("w-full h-full items-center justify-center")))
    }

    fn stage_image(&self) -> UiElement<'_> {
        let base = tw!("w-[240px] h-[124px] rounded-2xl bg-(--color-card) border border-(--color-line)/14 shadow-md");
        let frame = self.target(base);
        let content: UiElement<'_> = match backdrop_handle(self.look) {
            Some(h) => image_tw(h, frame),
            None => box_tw(Space::new(), frame),
        };
        box_tw(content, self.framed(tw!("w-full h-full items-center justify-center")))
    }

    fn stage_svg(&self) -> UiElement<'_> {
        let icon = svg_tw(
            icon_layers(),
            self.target(tw!("w-24 h-24 fill-none stroke-(--color-accent-hi) stroke-[1.8]")),
        );
        box_tw(icon, self.framed(tw!("w-full h-full items-center justify-center")))
    }
}

fn style(classes: &str) -> IssStyle {
    parse_classes(classes).unwrap_or_else(|_| IssStyle::new())
}

const TYPE_SAMPLE: &str = "Quiet interfaces age well";
const TYPE_LONG: &str = "Good typography is invisible. It carries the reader through the page without asking for attention, and it holds up at every size, in every look, on every screen they own.";
const TYPE_WORD: &str = "Supercalifragilisticexpialidocious_configuration_Identifier_2024";
const TYPE_NUM: &str = "1,204.50  0123456789  $98.40";

/// Builds the spec string a docs page sends to `PreviewApp::set_preset_spec` from its manifest
/// entry. The website builds the exact same text in `src/lib/utility-presets.ts`.
pub fn build_spec(
    kind: &str,
    frame: Option<&str>,
    item: Option<&str>,
    siblings: Option<&str>,
    count: Option<usize>,
    presets: &[(String, String, String)],
) -> String {
    let mut out = String::from(kind);
    if let Some(f) = frame {
        out.push_str("\n@frame ");
        out.push_str(f);
    }
    if let Some(i) = item {
        out.push_str("\n@item ");
        out.push_str(i);
    }
    if let Some(sib) = siblings {
        out.push_str("\n@siblings ");
        out.push_str(sib);
    }
    if let Some(c) = count {
        out.push_str(&format!("\n@count {c}"));
    }
    for (label, classes, note) in presets {
        out.push('\n');
        out.push_str(label);
        out.push('\t');
        out.push_str(classes);
        if !note.is_empty() {
            out.push('\t');
            out.push_str(note);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PreviewApp;
    use std::path::{Path, PathBuf};

    const W: u32 = 680;
    const H: u32 = 264;
    /// Logical rows above the preset pill row (16 padding, 30 pills, 12 gap).
    const STAGE_ROWS: usize = 200;

    fn manifest_path() -> PathBuf {
        std::env::var_os("ISS_UTILITY_PRESETS")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../tetra/website/src/data/utility-presets.json")
            })
    }

    struct Page {
        slug: String,
        spec: String,
        presets: Vec<(String, String, String)>,
        frame: Option<String>,
        item: Option<String>,
        kind: String,
    }

    fn load_manifest() -> Option<Vec<Page>> {
        let raw = std::fs::read_to_string(manifest_path()).ok()?;
        let json: serde_json::Value = serde_json::from_str(&raw).expect("manifest is valid JSON");
        let pages = json["pages"].as_object().expect("pages object");
        let mut out = Vec::new();
        for (slug, p) in pages {
            let kind = p["kind"].as_str().expect("kind").to_owned();
            let frame = p["frame"].as_str().map(str::to_owned);
            let item = p["item"].as_str().map(str::to_owned);
            let siblings = p["siblings"].as_str().map(str::to_owned);
            let count = p["count"].as_u64().map(|c| c as usize);
            let presets: Vec<(String, String, String)> = p["presets"]
                .as_array()
                .expect("presets array")
                .iter()
                .map(|x| {
                    (
                        x["label"].as_str().expect("label").to_owned(),
                        x["classes"].as_str().expect("classes").to_owned(),
                        x["note"].as_str().unwrap_or("").to_owned(),
                    )
                })
                .collect();
            let spec = build_spec(&kind, frame.as_deref(), item.as_deref(), siblings.as_deref(), count, &presets);
            out.push(Page { slug: slug.clone(), spec, presets, frame, item, kind });
        }
        Some(out)
    }

    fn load_fonts() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tetra/website/public/fonts");
        for f in [
            "Inter-Regular.otf",
            "Inter-Medium.otf",
            "Inter-SemiBold.otf",
            "Inter-Bold.otf",
            "LiberationMono-Regular.ttf",
            "LiberationMono-Bold.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(dir.join(f)) {
                crate::load_font(&bytes);
            }
        }
    }

    fn render(app: &mut PreviewApp) -> Vec<u8> {
        app.dirty = true;
        app.force_repaint = true;
        app.render_frame();
        app.rgba_pixels().to_vec()
    }

    #[test]
    fn spec_round_trip_and_errors() {
        let spec = build_spec(
            "flex-item",
            Some("gap-4"),
            None,
            None,
            Some(3),
            &[("basis-1/4".into(), "basis-1/4".into(), String::new())],
        );
        let parsed = split_spec(&spec).expect("valid spec");
        assert_eq!(parsed.kind, PresetKind::FlexItem);
        assert_eq!(parsed.frame.as_deref(), Some("gap-4"));
        assert_eq!(parsed.count, 3);
        assert_eq!(parsed.presets.len(), 1);
        assert!(split_spec("nonsense\nx\ty").is_err());
        assert!(split_spec("box").is_err());
    }

    #[test]
    fn bad_class_reports_diagnostic() {
        let mut app = PreviewApp::new_native("util-preset", W, H, 1.0).expect("init");
        assert!(app.set_preset_spec("box\nok\tw-1/2"));
        assert!(!app.set_preset_spec("box\nbad\tw-1/2 roundd-xl"));
        assert!(!app.tw_diagnostic().is_empty());
    }

    #[test]
    fn manifest_presets_parse_and_repaint() {
        let Some(pages) = load_manifest() else {
            eprintln!("utility-presets.json not found, skipping manifest validation");
            return;
        };
        load_fonts();
        let mut parsed = 0usize;
        let mut failures = Vec::new();
        let mut static_pages = Vec::new();
        for page in &pages {
            for (label, classes, _) in &page.presets {
                match parse_classes(classes) {
                    Ok(_) => parsed += 1,
                    Err(e) => failures.push(format!("{}: `{}` -> {}", page.slug, label, e.diagnostic())),
                }
            }
            for extra in [&page.frame, &page.item].into_iter().flatten() {
                match parse_classes(extra) {
                    Ok(_) => parsed += 1,
                    Err(e) => failures.push(format!("{}: `{}` -> {}", page.slug, extra, e.diagnostic())),
                }
            }
            let mut app = PreviewApp::new_native("util-preset", W, H, 1.0).expect("init");
            if !app.set_preset_spec(&page.spec) {
                failures.push(format!("{}: spec rejected: {}", page.slug, app.tw_diagnostic()));
                continue;
            }
            for look in [0u32, 1] {
                app.set_look(look);
                let mut frames = Vec::new();
                for i in 0..page.presets.len() {
                    if let crate::demos::DemoState::UtilPreset(d) = &mut app.demo {
                        d.select(i);
                    }
                    frames.push(render(&mut app));
                }
                // Compare the stage only: the pill row changes with the active preset by itself.
                let stage_bytes = (W as usize) * 4 * STAGE_ROWS;
                let stage: Vec<&[u8]> = frames.iter().map(|f| &f[..stage_bytes]).collect();
                let mut seen: Vec<&[u8]> = Vec::new();
                let mut dupes = Vec::new();
                for (i, f) in stage.iter().enumerate() {
                    if seen.contains(f) {
                        dupes.push(page.presets[i].0.clone());
                    } else {
                        seen.push(f);
                    }
                }
                if seen.len() < 2 {
                    static_pages.push(format!("{} (look {look}): stage never changes", page.slug));
                } else if !dupes.is_empty() {
                    eprintln!("note: {} look {look}: stage repeats for {:?}", page.slug, dupes);
                }
            }
            for look in 2u32..5 {
                app.set_look(look);
                for i in [0, page.presets.len() - 1] {
                    if let crate::demos::DemoState::UtilPreset(d) = &mut app.demo {
                        d.select(i);
                    }
                    let _ = render(&mut app);
                }
            }
            let _ = &page.kind;
        }
        eprintln!("validated {parsed} preset class strings across {} pages", pages.len());
        assert!(
            failures.is_empty() && static_pages.is_empty(),
            "parse failures:\n{}\npresets that do not repaint:\n{}",
            failures.join("\n"),
            static_pages.join("\n")
        );
    }

    /// Dumps PNG contact sheets and `@2x` WebP posters. Run with:
    /// `ISS_PRESET_OUT=/tmp/out cargo test -p iss-web-preview dump_util_presets -- --ignored`
    /// `ISS_PRESET_ONLY=flex-basis,width` limits the pages and `ISS_PRESET_POSTERS=dir`
    /// writes `light/` and `dark/` WebP posters of the first preset.
    #[test]
    #[ignore]
    fn dump_util_presets() {
        let pages = load_manifest().expect("manifest present");
        load_fonts();
        let out = std::env::var("ISS_PRESET_OUT").ok().map(PathBuf::from);
        let posters = std::env::var("ISS_PRESET_POSTERS").ok().map(PathBuf::from);
        let only: Option<Vec<String>> = std::env::var("ISS_PRESET_ONLY")
            .ok()
            .map(|v| v.split(',').map(str::to_owned).collect());
        let looks: Vec<u32> = std::env::var("ISS_PRESET_LOOKS")
            .ok()
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_else(|| vec![0, 1]);
        if let Some(dir) = &out {
            std::fs::create_dir_all(dir).unwrap();
        }
        for page in &pages {
            if let Some(o) = &only {
                if !o.contains(&page.slug) {
                    continue;
                }
            }
            for &look in &looks {
                let dpr = if posters.is_some() { 2.0 } else { 1.0 };
                let mut app = PreviewApp::new_native("util-preset", W, H, dpr).expect("init");
                assert!(app.set_preset_spec(&page.spec), "{}: {}", page.slug, app.tw_diagnostic());
                app.set_look(look);
                for i in 0..page.presets.len() {
                    if let crate::demos::DemoState::UtilPreset(d) = &mut app.demo {
                        d.select(i);
                    }
                    let px = render(&mut app);
                    let (pw, ph) = (app.physical_width(), app.physical_height());
                    if let Some(dir) = &out {
                        let mut pm = tiny_skia::Pixmap::new(pw, ph).unwrap();
                        pm.data_mut().copy_from_slice(&px);
                        pm.save_png(dir.join(format!("{}-l{look}-p{i}.png", page.slug))).unwrap();
                    }
                    if let (Some(dir), 0) = (&posters, i) {
                        let sub = if look == 0 { "light" } else { "dark" };
                        std::fs::create_dir_all(dir.join(sub)).unwrap();
                        let mut buf = Vec::new();
                        image_webp::WebPEncoder::new(&mut buf)
                            .encode(&px, pw, ph, image_webp::ColorType::Rgba8)
                            .expect("webp encode");
                        std::fs::write(dir.join(sub).join(format!("util-{}.webp", page.slug)), buf).unwrap();
                    }
                }
            }
        }
    }
}
