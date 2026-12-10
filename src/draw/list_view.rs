use std::marker::PhantomData;

use raqote::{AntialiasMode, DrawOptions, Image, IntPoint, IntRect, Point};

use super::{DrawTarget, Drawable, Space};
use crate::feedback::{DamageRect, Feedback};
use crate::font::{Font, FontBackend, FontColor};
use crate::state::ContinuousMatch;
use crate::style::Margin;
use crate::Color;
use unicode_segmentation::UnicodeSegmentation;

// Padding past the measured text width so the shifted end-point stays past the last glyph.
const MARQUEE_DRAW_PADDING: f32 = 100.0;

pub struct Params {
    pub font: Font,
    pub font_size: u16,
    pub font_color: Color,
    pub selected_font_color: Color,
    pub match_color: Option<Color>,
    pub icon_size: Option<u16>,
    pub fallback_icon: Option<crate::icon::Icon>,
    pub margin: Margin,
    pub hide_actions: bool,
    pub hide_marquee: bool,
    pub action_left_margin: f32,
    pub item_spacing: f32,
    pub icon_spacing: f32,
}

pub struct ListItem<'a> {
    pub name: &'a str,
    pub subname: Option<&'a str>,
    pub icon: Option<Image<'a>>,
    pub match_mask: Option<ContinuousMatch<'a>>,
}

pub struct ListView<'a, It> {
    items: It,
    skip_offset: usize,
    selected_item: usize,
    has_subitems: bool,
    feedback: Feedback,
    marquee_scroll_offset: f32,
    selected_only: bool,
    params: &'a Params,
    _tparam: PhantomData<&'a ()>,
}

impl Params {
    fn common_bounds(&self, scale: u16) -> (Margin, f32, f32) {
        let margin = &self.margin * f32::from(scale);
        let item_spacing = self.item_spacing * f32::from(scale);
        let icon_size = self.icon_size.unwrap_or(0) * scale;
        let font_size = f32::from(self.font_size * scale);
        let entry_height = font_size.max(f32::from(icon_size));
        (margin, item_spacing, entry_height)
    }

    pub fn row_step(&self, scale: u16) -> f32 {
        let (_, item_spacing, entry_height) = self.common_bounds(scale);
        entry_height + item_spacing
    }

    pub fn entries_fitted(&self, scale: u16, has_subname: bool, space: Space) -> usize {
        let (margin, item_spacing, entry_height) = self.common_bounds(scale);

        (((space.height - margin.top - margin.bottom + item_spacing)
            / (entry_height + item_spacing)) as usize)
            .saturating_sub(has_subname as usize)
    }

    pub fn space_for_entries(&self, count: usize, scale: u16, has_subname: bool) -> Space {
        let (margin, item_spacing, entry_height) = self.common_bounds(scale);

        let has_subname = (has_subname && !self.hide_actions) as usize;
        let count = has_subname + count;
        let height = count as f32 * entry_height
            + (count - 1 + has_subname) as f32 * item_spacing
            + margin.top
            + margin.bottom;
        Space { height, width: 0.0 }
    }
}

impl<'a, It> ListView<'a, It> {
    pub fn new(
        items: It,
        skip_offset: usize,
        selected_item: usize,
        has_subitems: bool,
        feedback: Feedback,
        marquee_scroll_offset: f32,
        params: &'a Params,
    ) -> Self {
        Self {
            items,
            skip_offset,
            selected_item,
            has_subitems,
            feedback,
            marquee_scroll_offset,
            selected_only: false,
            params,
            _tparam: PhantomData,
        }
    }

    pub fn selected_only(mut self, selected_only: bool) -> Self {
        self.selected_only = selected_only;
        self
    }
}

impl<'a, It> Drawable for ListView<'a, It>
where
    It: Iterator<Item = ListItem<'a>>,
{
    fn draw(mut self, dt: &mut DrawTarget<'_>, scale: u16, space: Space, point: Point) -> Space {
        let (margin, item_spacing, entry_height) = self.params.common_bounds(scale);
        let icon_size = self.params.icon_size.unwrap_or(0) * scale;
        let icon_spacing = self.params.icon_spacing * f32::from(scale);

        let icon_size_f32 = f32::from(icon_size);
        let font_size = f32::from(self.params.font_size * scale);
        let top_offset = point.y + margin.top + (icon_size_f32 - font_size).max(0.) / 2.;

        let hide_actions = self.params.hide_actions;
        let has_subname = self.has_subitems && !hide_actions;

        let displayed_items = self.params.entries_fitted(scale, has_subname, space);

        let max_offset = self.skip_offset + displayed_items;
        let (selected_item, skip_offset) = if self.selected_item < self.skip_offset {
            (0, self.selected_item)
        } else if max_offset <= self.selected_item {
            (
                displayed_items - 1,
                self.skip_offset + (self.selected_item - max_offset) + 1,
            )
        } else {
            (self.selected_item - self.skip_offset, self.skip_offset)
        };

        self.feedback.report_skip_offset(skip_offset);

        for (i, item) in self
            .items
            .skip(skip_offset)
            .enumerate()
            .take(displayed_items)
        {
            if self.selected_only && (i + 1 < selected_item || i > selected_item + 1) {
                continue;
            }

            let relative_offset = (i as f32 + (i > selected_item && has_subname) as i32 as f32)
                * (entry_height + item_spacing);
            let x_offset = point.x + margin.left;
            let y_offset = top_offset + relative_offset;

            let fallback_icon = self
                .params
                .fallback_icon
                .as_ref()
                .and_then(|i| i.as_image());
            if let Some(icon) = item.icon.as_ref().or(fallback_icon.as_ref()) {
                if icon.width == icon.height && icon.height == i32::from(icon_size) {
                    dt.draw_image_at(
                        x_offset,
                        y_offset + (font_size - icon_size_f32) / 2.,
                        icon,
                        &DrawOptions::default(),
                    );
                } else {
                    dt.draw_image_with_size_at(
                        icon_size_f32,
                        icon_size_f32,
                        x_offset,
                        y_offset + (font_size - icon_size_f32) / 2.,
                        icon,
                        &DrawOptions::default(),
                    );
                }
            }

            let pos = Point::new(x_offset + icon_size_f32 + icon_spacing, y_offset);
            let end_pos = Point::new(point.x + space.width - margin.right, y_offset);

            let color = if i == selected_item {
                self.params.selected_font_color
            } else {
                self.params.font_color
            }
            .as_source();

            let antialias = AntialiasMode::Gray;
            let draw_opts = DrawOptions {
                antialias,
                ..DrawOptions::new()
            };

            let color = if let (Some(match_color), Some(match_mask)) =
                (self.params.match_color, item.match_mask)
            {
                let mut special_color =
                    vec![color; UnicodeSegmentation::graphemes(item.name, true).count()];

                let match_color = match_color.as_source();
                let special_len = special_color.len();
                let mut last_idx = 0; // exclusive

                match_mask.for_each(|m| {
                    let unmatch_range = last_idx..m.start();
                    if !unmatch_range.is_empty() {
                        special_color[unmatch_range].fill(color);
                    }

                    let match_range = m.start()..(m.start() + m.len()).min(special_len);
                    last_idx = match_range.end;
                    if !match_range.is_empty() {
                        special_color[match_range].fill(match_color);
                    }
                });

                FontColor::Multiple(special_color)
            } else {
                FontColor::Single(color)
            };

            let font = &self.params.font;

            if i == selected_item && !self.params.hide_marquee {
                let available_width = end_pos.x - pos.x;
                let text_width = font.measure_text_width(item.name, font_size);

                if text_width > available_width {
                    self.feedback
                        .report_marquee_overflow(text_width - available_width);

                    let clip = IntRect::new(
                        IntPoint::new(pos.x as i32, 0),
                        IntPoint::new(end_pos.x as i32, dt.height()),
                    );
                    dt.push_clip_rect(clip);

                    let shifted_pos = Point::new(pos.x - self.marquee_scroll_offset, pos.y);
                    let wide_end = Point::new(pos.x + text_width + MARQUEE_DRAW_PADDING, end_pos.y);
                    font.draw(
                        dt,
                        item.name,
                        font_size,
                        shifted_pos,
                        wide_end,
                        color,
                        &draw_opts,
                    );

                    dt.pop_clip();
                } else {
                    font.draw(dt, item.name, font_size, pos, end_pos, color, &draw_opts);
                }
            } else {
                font.draw(dt, item.name, font_size, pos, end_pos, color, &draw_opts);
            }

            if i == selected_item && has_subname {
                if let Some(subname) = item.subname {
                    font.draw(
                        dt,
                        subname,
                        font_size,
                        Point::new(
                            pos.x + self.params.action_left_margin,
                            pos.y + entry_height + item_spacing,
                        ),
                        Point::new(end_pos.x, pos.y + entry_height + item_spacing),
                        FontColor::Single(self.params.font_color.as_source()),
                        &draw_opts,
                    );
                }
            }

            if i == selected_item {
                let row_top = y_offset - (icon_size_f32 - font_size).max(0.) / 2.;
                let row_height_with_gap =
                    (entry_height + item_spacing) * if has_subname { 2.0 } else { 1.0 };
                self.feedback.report_selected_item_rect(DamageRect {
                    x: point.x as i32,
                    y: row_top as i32,
                    width: space.width as i32,
                    height: row_height_with_gap.ceil() as i32,
                });
            }
        }

        space
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use test_case::test_matrix;

    #[test_matrix(
        [0, 1, 2, 10, 100],
        [1, 2, 3],
        [false, true]
    )]
    fn test_param_entries_fit(count: usize, scale: u16, has_subname: bool) {
        let param = Params {
            font: crate::font::InnerFont::default().into(),
            font_size: 24,
            font_color: Color::from_rgba(15, 15, 15, 255),
            selected_font_color: Color::from_rgba(15, 15, 15, 255),
            match_color: None,
            icon_size: Some(16),
            fallback_icon: None,
            margin: Margin {
                top: 10.,
                bottom: 5.,
                left: 2.,
                right: 3.,
            },
            hide_actions: false,
            hide_marquee: false,
            action_left_margin: 0.,
            item_spacing: 1.5,
            icon_spacing: 0.5,
        };

        let space = param.space_for_entries(count, scale, true);
        let x = param.entries_fitted(scale, true, space);

        dbg!((count, scale, has_subname, space.height, x));
        assert_eq!(x, count);
    }
}
