//! Exact standalone keyword utilities for layout, flexbox, grid, typography, borders, and dividers.

use crate::schema::PropValue;
use crate::style::*;
use super::StyleSink;

pub(super) fn try_apply_layout_keyword<T: StyleSink>(style: &mut T, token: &str) -> bool {
    match token {
        "box-border" => {
            style.set_box_sizing(BoxSizing::Border);
            true
        }
        "box-content" => {
            style.set_box_sizing(BoxSizing::Content);
            true
        }
        "@container" => {
            style.push_base(PropValue::ContainerType(ContainerType::InlineSize));
            true
        }
        "@container-normal" => {
            style.push_base(PropValue::ContainerType(ContainerType::Normal));
            true
        }
        "block" => {
            style.set_display(Display::Block);
            true
        }
        "inline-block" => {
            style.set_display(Display::InlineBlock);
            true
        }
        "inline" => {
            style.set_display(Display::Inline);
            true
        }
        "flex" => {
            style.set_display(Display::Flex);
            true
        }
        "inline-flex" => {
            style.set_display(Display::InlineFlex);
            true
        }
        "flex-row" => {
            style.set_flex_direction(FlexDirection::Row);
            true
        }
        "flex-row-reverse" => {
            style.set_flex_direction(FlexDirection::RowReverse);
            true
        }
        "flex-col" => {
            style.set_flex_direction(FlexDirection::Col);
            true
        }
        "flex-col-reverse" => {
            style.set_flex_direction(FlexDirection::ColReverse);
            true
        }
        "flex-nowrap" => {
            style.set_flex_wrap(FlexWrap::Nowrap);
            true
        }
        "flex-wrap" => {
            style.set_flex_wrap(FlexWrap::Wrap);
            true
        }
        "flex-wrap-reverse" => {
            style.set_flex_wrap(FlexWrap::WrapReverse);
            true
        }
        "flex-1" => {
            style.set_flex_shorthand(1.0, 1.0, IssLength::Percent(0.0));
            true
        }
        "flex-auto" => {
            style.set_flex_shorthand(1.0, 1.0, IssLength::Auto);
            true
        }
        "flex-initial" => {
            style.set_flex_shorthand(0.0, 1.0, IssLength::Auto);
            true
        }
        "flex-none" => {
            style.set_flex_shorthand(0.0, 0.0, IssLength::Auto);
            true
        }
        "grow" => {
            style.set_flex_grow(1.0);
            true
        }
        "shrink" => {
            style.set_flex_shrink(1.0);
            true
        }
        "order-first" => {
            style.set_order(-9999);
            true
        }
        "order-last" => {
            style.set_order(9999);
            true
        }
        "order-none" => {
            style.set_order(0);
            true
        }
        "col-auto" => {
            style.set_grid_col(Some(GridLine::Auto), Some(GridLine::Auto));
            true
        }
        "col-span-full" => {
            style.set_grid_col(Some(GridLine::Line(1)), Some(GridLine::Line(-1)));
            true
        }
        "col-start-auto" => {
            style.set_grid_col(Some(GridLine::Auto), None);
            true
        }
        "col-end-auto" => {
            style.set_grid_col(None, Some(GridLine::Auto));
            true
        }
        "row-auto" => {
            style.set_grid_row(Some(GridLine::Auto), Some(GridLine::Auto));
            true
        }
        "row-span-full" => {
            style.set_grid_row(Some(GridLine::Line(1)), Some(GridLine::Line(-1)));
            true
        }
        "row-start-auto" => {
            style.set_grid_row(Some(GridLine::Auto), None);
            true
        }
        "row-end-auto" => {
            style.set_grid_row(None, Some(GridLine::Auto));
            true
        }
        "grid-flow-row" => {
            style.set_grid_auto_flow(GridAutoFlow::Row);
            true
        }
        "grid-flow-col" => {
            style.set_grid_auto_flow(GridAutoFlow::Col);
            true
        }
        "grid-flow-dense" => {
            style.set_grid_auto_flow(GridAutoFlow::Dense);
            true
        }
        "grid-flow-row-dense" => {
            style.set_grid_auto_flow(GridAutoFlow::RowDense);
            true
        }
        "grid-flow-col-dense" => {
            style.set_grid_auto_flow(GridAutoFlow::ColDense);
            true
        }
        "auto-cols-auto" => {
            style.set_grid_auto_columns(GridTrack::Auto);
            true
        }
        "auto-cols-min" => {
            style.set_grid_auto_columns(GridTrack::MinContent);
            true
        }
        "auto-cols-max" => {
            style.set_grid_auto_columns(GridTrack::MaxContent);
            true
        }
        "auto-cols-fr" => {
            style.set_grid_auto_columns(GridTrack::MinMax(
                GridTrackBound::Px(0.0),
                GridTrackBound::Fr(1.0),
            ));
            true
        }
        "auto-rows-auto" => {
            style.set_grid_auto_rows(GridTrack::Auto);
            true
        }
        "auto-rows-min" => {
            style.set_grid_auto_rows(GridTrack::MinContent);
            true
        }
        "auto-rows-max" => {
            style.set_grid_auto_rows(GridTrack::MaxContent);
            true
        }
        "auto-rows-fr" => {
            style.set_grid_auto_rows(GridTrack::MinMax(
                GridTrackBound::Px(0.0),
                GridTrackBound::Fr(1.0),
            ));
            true
        }
        "grid" => {
            style.set_display(Display::Grid);
            true
        }
        "inline-grid" => {
            style.set_display(Display::InlineGrid);
            true
        }
        "contents" => {
            style.set_display(Display::Contents);
            true
        }
        "flow-root" => {
            style.set_display(Display::FlowRoot);
            true
        }
        "table" => {
            style.set_display(Display::Table);
            true
        }
        "hidden" => {
            style.set_display(Display::None);
            true
        }
        "visible" => {
            style.set_visibility(Visibility::Visible);
            true
        }
        "invisible" => {
            style.set_visibility(Visibility::Hidden);
            true
        }
        "collapse" => {
            style.set_visibility(Visibility::Collapse);
            true
        }
        "float-none" => {
            style.set_float(Float::None);
            true
        }
        "float-left" => {
            style.set_float(Float::Left);
            true
        }
        "float-right" => {
            style.set_float(Float::Right);
            true
        }
        "float-start" => {
            style.set_float(Float::Start);
            true
        }
        "float-end" => {
            style.set_float(Float::End);
            true
        }
        "clear-none" => {
            style.set_clear(Clear::None);
            true
        }
        "clear-left" => {
            style.set_clear(Clear::Left);
            true
        }
        "clear-right" => {
            style.set_clear(Clear::Right);
            true
        }
        "clear-both" => {
            style.set_clear(Clear::Both);
            true
        }
        "clear-start" => {
            style.set_clear(Clear::Start);
            true
        }
        "clear-end" => {
            style.set_clear(Clear::End);
            true
        }
        "isolate" => {
            style.set_isolation(Isolation::Isolate);
            true
        }
        "isolation-auto" => {
            style.set_isolation(Isolation::Auto);
            true
        }
        "object-contain" => {
            style.set_object_fit(ObjectFit::Contain);
            true
        }
        "object-cover" => {
            style.set_object_fit(ObjectFit::Cover);
            true
        }
        "object-fill" => {
            style.set_object_fit(ObjectFit::Fill);
            true
        }
        "object-none" => {
            style.set_object_fit(ObjectFit::None);
            true
        }
        "object-scale-down" => {
            style.set_object_fit(ObjectFit::ScaleDown);
            true
        }
        "object-center" => {
            style.set_object_position(ObjectPosition::CENTER);
            true
        }
        "object-top" => {
            style.set_object_position(ObjectPosition::TOP);
            true
        }
        "object-bottom" => {
            style.set_object_position(ObjectPosition::BOTTOM);
            true
        }
        "object-left" => {
            style.set_object_position(ObjectPosition::LEFT);
            true
        }
        "object-right" => {
            style.set_object_position(ObjectPosition::RIGHT);
            true
        }
        "object-top-left" | "object-left-top" => {
            style.set_object_position(ObjectPosition::TOP_LEFT);
            true
        }
        "object-top-right" | "object-right-top" => {
            style.set_object_position(ObjectPosition::TOP_RIGHT);
            true
        }
        "object-bottom-left" | "object-left-bottom" => {
            style.set_object_position(ObjectPosition::BOTTOM_LEFT);
            true
        }
        "object-bottom-right" | "object-right-bottom" => {
            style.set_object_position(ObjectPosition::BOTTOM_RIGHT);
            true
        }
        "items-start" => {
            style.set_align_items(AlignItems::Start);
            true
        }
        "items-end" => {
            style.set_align_items(AlignItems::End);
            true
        }
        "items-end-safe" => {
            style.set_align_items(AlignItems::EndSafe);
            true
        }
        "items-center" => {
            style.set_align_items(AlignItems::Center);
            true
        }
        "items-center-safe" => {
            style.set_align_items(AlignItems::CenterSafe);
            true
        }
        "items-baseline" => {
            style.set_align_items(AlignItems::Baseline);
            true
        }
        "items-stretch" => {
            style.set_align_items(AlignItems::Stretch);
            true
        }
        "self-auto" => {
            style.set_align_self(AlignSelf::Auto);
            true
        }
        "self-start" => {
            style.set_align_self(AlignSelf::Start);
            true
        }
        "self-end" => {
            style.set_align_self(AlignSelf::End);
            true
        }
        "self-end-safe" => {
            style.set_align_self(AlignSelf::EndSafe);
            true
        }
        "self-center" => {
            style.set_align_self(AlignSelf::Center);
            true
        }
        "self-center-safe" => {
            style.set_align_self(AlignSelf::CenterSafe);
            true
        }
        "self-stretch" => {
            style.set_align_self(AlignSelf::Stretch);
            true
        }
        "self-baseline" => {
            style.set_align_self(AlignSelf::Baseline);
            true
        }
        "content-normal" => {
            style.set_align_content(AlignContent::Normal);
            true
        }
        "content-center" => {
            style.set_align_content(AlignContent::Center);
            true
        }
        "content-center-safe" => {
            style.set_align_content(AlignContent::CenterSafe);
            true
        }
        "content-start" => {
            style.set_align_content(AlignContent::Start);
            true
        }
        "content-end" => {
            style.set_align_content(AlignContent::End);
            true
        }
        "content-end-safe" => {
            style.set_align_content(AlignContent::EndSafe);
            true
        }
        "content-between" => {
            style.set_align_content(AlignContent::Between);
            true
        }
        "content-around" => {
            style.set_align_content(AlignContent::Around);
            true
        }
        "content-evenly" => {
            style.set_align_content(AlignContent::Evenly);
            true
        }
        "content-stretch" => {
            style.set_align_content(AlignContent::Stretch);
            true
        }
        "content-baseline" => {
            style.set_align_content(AlignContent::Baseline);
            true
        }
        "justify-normal" => {
            style.set_justify_content(JustifyContent::Normal);
            true
        }
        "justify-start" => {
            style.set_justify_content(JustifyContent::Start);
            true
        }
        "justify-end" => {
            style.set_justify_content(JustifyContent::End);
            true
        }
        "justify-end-safe" => {
            style.set_justify_content(JustifyContent::EndSafe);
            true
        }
        "justify-center" => {
            style.set_justify_content(JustifyContent::Center);
            true
        }
        "justify-center-safe" => {
            style.set_justify_content(JustifyContent::CenterSafe);
            true
        }
        "justify-between" => {
            style.set_justify_content(JustifyContent::Between);
            true
        }
        "justify-around" => {
            style.set_justify_content(JustifyContent::Around);
            true
        }
        "justify-evenly" => {
            style.set_justify_content(JustifyContent::Evenly);
            true
        }
        "justify-stretch" => {
            style.set_justify_content(JustifyContent::Stretch);
            true
        }
        "justify-items-start" => {
            style.set_justify_items(JustifyItems::Start);
            true
        }
        "justify-items-end" => {
            style.set_justify_items(JustifyItems::End);
            true
        }
        "justify-items-end-safe" => {
            style.set_justify_items(JustifyItems::EndSafe);
            true
        }
        "justify-items-center" => {
            style.set_justify_items(JustifyItems::Center);
            true
        }
        "justify-items-center-safe" => {
            style.set_justify_items(JustifyItems::CenterSafe);
            true
        }
        "justify-items-stretch" => {
            style.set_justify_items(JustifyItems::Stretch);
            true
        }
        "justify-items-normal" => {
            style.set_justify_items(JustifyItems::Normal);
            true
        }
        "justify-self-auto" => {
            style.set_justify_self(JustifySelf::Auto);
            true
        }
        "justify-self-start" => {
            style.set_justify_self(JustifySelf::Start);
            true
        }
        "justify-self-end" => {
            style.set_justify_self(JustifySelf::End);
            true
        }
        "justify-self-end-safe" => {
            style.set_justify_self(JustifySelf::EndSafe);
            true
        }
        "justify-self-center" => {
            style.set_justify_self(JustifySelf::Center);
            true
        }
        "justify-self-center-safe" => {
            style.set_justify_self(JustifySelf::CenterSafe);
            true
        }
        "justify-self-stretch" => {
            style.set_justify_self(JustifySelf::Stretch);
            true
        }
        "place-content-center" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Center), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Center), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-center-safe" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::CenterSafe), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::CenterSafe), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-start" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Start), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Start), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-end" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::End), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::End), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-end-safe" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::EndSafe), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::EndSafe), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-between" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Between), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Between), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-around" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Around), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Around), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-evenly" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Evenly), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Evenly), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-baseline" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Baseline), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Start), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-content-stretch" => {
            style.push_base_order(PropValue::AlignContent(AlignContent::Stretch), PropertyOrder::PLACE_CONTENT);
            style.push_base_order(PropValue::JustifyContent(JustifyContent::Stretch), PropertyOrder::PLACE_CONTENT);
            true
        }
        "place-items-start" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::Start), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::Start), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-items-end" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::End), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::End), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-items-end-safe" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::EndSafe), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::EndSafe), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-items-center" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::Center), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::Center), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-items-center-safe" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::CenterSafe), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::CenterSafe), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-items-baseline" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::Baseline), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::Start), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-items-stretch" => {
            style.push_base_order(PropValue::AlignItems(AlignItems::Stretch), PropertyOrder::PLACE_ITEMS);
            style.push_base_order(PropValue::JustifyItems(JustifyItems::Stretch), PropertyOrder::PLACE_ITEMS);
            true
        }
        "place-self-auto" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::Auto), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::Auto), PropertyOrder::PLACE_SELF);
            true
        }
        "place-self-start" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::Start), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::Start), PropertyOrder::PLACE_SELF);
            true
        }
        "place-self-end" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::End), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::End), PropertyOrder::PLACE_SELF);
            true
        }
        "place-self-end-safe" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::EndSafe), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::EndSafe), PropertyOrder::PLACE_SELF);
            true
        }
        "place-self-center" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::Center), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::Center), PropertyOrder::PLACE_SELF);
            true
        }
        "place-self-center-safe" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::CenterSafe), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::CenterSafe), PropertyOrder::PLACE_SELF);
            true
        }
        "place-self-stretch" => {
            style.push_base_order(PropValue::AlignSelf(AlignSelf::Stretch), PropertyOrder::PLACE_SELF);
            style.push_base_order(PropValue::JustifySelf(JustifySelf::Stretch), PropertyOrder::PLACE_SELF);
            true
        }
        "mx-auto" => {
            style.set_margin_x_auto();
            true
        }
        "my-auto" => {
            style.set_margin_auto(0b0101);
            true
        }
        "m-auto" => {
            style.set_margin_auto(0b1111);
            true
        }
        "mt-auto" => {
            style.set_margin_auto(0b0001);
            true
        }
        "mr-auto" => {
            style.set_margin_auto(0b0010);
            true
        }
        "me-auto" => {
            style.set_margin_auto_logical(0b0010);
            true
        }
        "mb-auto" => {
            style.set_margin_auto(0b0100);
            true
        }
        "ml-auto" => {
            style.set_margin_auto(0b1000);
            true
        }
        "ms-auto" => {
            style.set_margin_auto_logical(0b0001);
            true
        }
        "space-x-reverse" => {
            style.set_space_x_reverse();
            true
        }
        "space-y-reverse" => {
            style.set_space_y_reverse();
            true
        }
        "static" => {
            style.set_position(Position::Static);
            true
        }
        "relative" => {
            style.set_position(Position::Relative);
            true
        }
        "absolute" => {
            style.set_position(Position::Absolute);
            true
        }
        "fixed" => {
            style.set_position(Position::Fixed);
            true
        }
        "sticky" => {
            style.set_position(Position::Sticky);
            true
        }
        "overflow-hidden" => {
            style.set_overflow(Some(Overflow::Hidden), Some(Overflow::Hidden));
            true
        }
        "overflow-clip" => {
            style.set_overflow(Some(Overflow::Clip), Some(Overflow::Clip));
            true
        }
        "overflow-visible" => {
            style.set_overflow(Some(Overflow::Visible), Some(Overflow::Visible));
            true
        }
        "overflow-auto" => {
            style.set_overflow(Some(Overflow::Auto), Some(Overflow::Auto));
            true
        }
        "overflow-scroll" => {
            style.set_overflow(Some(Overflow::Scroll), Some(Overflow::Scroll));
            true
        }
        "overflow-x-auto" => {
            style.set_overflow(Some(Overflow::Auto), None);
            true
        }
        "overflow-y-auto" => {
            style.set_overflow(None, Some(Overflow::Auto));
            true
        }
        "overflow-x-hidden" => {
            style.set_overflow(Some(Overflow::Hidden), None);
            true
        }
        "overflow-y-hidden" => {
            style.set_overflow(None, Some(Overflow::Hidden));
            true
        }
        "overflow-x-clip" => {
            style.set_overflow(Some(Overflow::Clip), None);
            true
        }
        "overflow-y-clip" => {
            style.set_overflow(None, Some(Overflow::Clip));
            true
        }
        "overflow-x-visible" => {
            style.set_overflow(Some(Overflow::Visible), None);
            true
        }
        "overflow-y-visible" => {
            style.set_overflow(None, Some(Overflow::Visible));
            true
        }
        "overflow-x-scroll" => {
            style.set_overflow(Some(Overflow::Scroll), None);
            true
        }
        "overflow-y-scroll" => {
            style.set_overflow(None, Some(Overflow::Scroll));
            true
        }
        "overscroll-auto" => {
            style.set_overscroll(Some(OverscrollBehavior::Auto), Some(OverscrollBehavior::Auto));
            true
        }
        "overscroll-contain" => {
            style.set_overscroll(
                Some(OverscrollBehavior::Contain),
                Some(OverscrollBehavior::Contain),
            );
            true
        }
        "overscroll-none" => {
            style.set_overscroll(Some(OverscrollBehavior::None), Some(OverscrollBehavior::None));
            true
        }
        "overscroll-x-auto" => {
            style.set_overscroll(Some(OverscrollBehavior::Auto), None);
            true
        }
        "overscroll-x-contain" => {
            style.set_overscroll(Some(OverscrollBehavior::Contain), None);
            true
        }
        "overscroll-x-none" => {
            style.set_overscroll(Some(OverscrollBehavior::None), None);
            true
        }
        "overscroll-y-auto" => {
            style.set_overscroll(None, Some(OverscrollBehavior::Auto));
            true
        }
        "overscroll-y-contain" => {
            style.set_overscroll(None, Some(OverscrollBehavior::Contain));
            true
        }
        "overscroll-y-none" => {
            style.set_overscroll(None, Some(OverscrollBehavior::None));
            true
        }
        "border" => {
            style.set_border_widths(Some(1.0), Some(1.0), Some(1.0), Some(1.0));
            true
        }
        "border-t" => {
            style.set_border_widths(Some(1.0), None, None, None);
            true
        }
        "border-r" => {
            style.set_border_widths(None, Some(1.0), None, None);
            true
        }
        "border-b" => {
            style.set_border_widths(None, None, Some(1.0), None);
            true
        }
        "border-l" => {
            style.set_border_widths(None, None, None, Some(1.0));
            true
        }
        "border-x" => {
            style.set_border_widths(None, Some(1.0), None, Some(1.0));
            true
        }
        "border-y" => {
            style.set_border_widths(Some(1.0), None, Some(1.0), None);
            true
        }
        "border-s" => {
            style.set_border_width_logical(0b0001, 1.0);
            true
        }
        "border-e" => {
            style.set_border_width_logical(0b0010, 1.0);
            true
        }
        "border-solid" => {
            style.set_border_style(BorderStyle::Solid);
            true
        }
        "border-dashed" => {
            style.set_border_style(BorderStyle::Dashed);
            true
        }
        "border-dotted" => {
            style.set_border_style(BorderStyle::Dotted);
            true
        }
        "border-double" => {
            style.set_border_style(BorderStyle::Double);
            true
        }
        "border-hidden" => {
            style.set_border_style(BorderStyle::Hidden);
            true
        }
        "border-none" => {
            style.set_border_style(BorderStyle::None);
            true
        }
        "border-inherit" => {
            style.set_border_color_keyword(BorderColorKeyword::Inherit);
            true
        }
        "border-current" => {
            style.set_border_color_keyword(BorderColorKeyword::Current);
            true
        }
        "ring" => {
            style.set_ring_width(1.0);
            true
        }
        "divide-y" => {
            style.set_divide_y(1.0);
            true
        }
        "divide-x" => {
            style.set_divide_x(1.0);
            true
        }
        "divide-x-reverse" => {
            style.set_divide_x_reverse();
            true
        }
        "divide-y-reverse" => {
            style.set_divide_y_reverse();
            true
        }
        "divide-solid" => {
            style.set_divide_style(BorderStyle::Solid);
            true
        }
        "divide-dashed" => {
            style.set_divide_style(BorderStyle::Dashed);
            true
        }
        "divide-dotted" => {
            style.set_divide_style(BorderStyle::Dotted);
            true
        }
        "divide-double" => {
            style.set_divide_style(BorderStyle::Double);
            true
        }
        "divide-none" => {
            style.set_divide_style(BorderStyle::None);
            true
        }
        "divide-inherit" => {
            style.set_divide_color_keyword(BorderColorKeyword::Inherit);
            true
        }
        "divide-current" => {
            style.set_divide_color_keyword(BorderColorKeyword::Current);
            true
        }
        _ => false,
    }
}
