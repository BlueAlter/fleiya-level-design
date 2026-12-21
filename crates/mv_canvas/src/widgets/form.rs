//! Shared form row sizing and `DragValue` helpers locked to [`FORM_CONTROL_H`].

use egui::emath::Numeric;
use egui::{vec2, Align, DragValue, Layout, Response, Ui};

use crate::theme::FORM_CONTROL_H;

/// Width specification for one slot in [`split_row_widths`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowSlot {
    /// Fixed width in logical pixels (scaled down if the row is too narrow).
    Fixed(f32),
    /// Flexible share of the remaining width (`weight > 0`).
    Flex(f32),
    /// Flexible share with a preferred minimum width (clamped if the row is too narrow).
    FlexMin { weight: f32, min: f32 },
}

/// Splits `total_w` across `slots` separated by `spacing`.
///
/// Guarantees:
/// - No returned width is negative.
/// - `widths.iter().sum::<f32>() + spacing * (n - 1) <= total_w + 1e-3` (and exact when `total_w`
///   can accommodate the spacing).
/// - When `total_w` is smaller than the requested fixed/minimum widths, slots shrink
///   proportionally rather than pushing the parent panel wider.
pub fn split_row_widths(total_w: f32, spacing: f32, slots: &[RowSlot]) -> Vec<f32> {
    let n = slots.len();
    if n == 0 {
        return Vec::new();
    }
    let gap_total = spacing.max(0.0) * (n.saturating_sub(1) as f32);
    let usable = (total_w - gap_total).max(0.0);
    if usable <= 0.0 {
        return vec![0.0; n];
    }

    let fixed_sum: f32 = slots
        .iter()
        .map(|s| match *s {
            RowSlot::Fixed(w) => w.max(0.0),
            RowSlot::Flex(_) | RowSlot::FlexMin { .. } => 0.0,
        })
        .sum();

    if fixed_sum >= usable {
        let scale = usable / fixed_sum;
        return slots
            .iter()
            .map(|s| match *s {
                RowSlot::Fixed(w) => w.max(0.0) * scale,
                RowSlot::Flex(_) | RowSlot::FlexMin { .. } => 0.0,
            })
            .collect();
    }

    let flex_budget = (usable - fixed_sum).max(0.0);
    let flex_weight_sum: f32 = slots
        .iter()
        .map(|s| match *s {
            RowSlot::Fixed(_) => 0.0,
            RowSlot::Flex(w) | RowSlot::FlexMin { weight: w, .. } => w.max(0.0),
        })
        .sum();

    let mut out = vec![0.0; n];
    for (i, slot) in slots.iter().enumerate() {
        out[i] = match *slot {
            RowSlot::Fixed(w) => w.max(0.0),
            RowSlot::Flex(w) => {
                if flex_weight_sum > 0.0 {
                    flex_budget * (w.max(0.0) / flex_weight_sum)
                } else {
                    0.0
                }
            }
            RowSlot::FlexMin { weight, min } => {
                if flex_weight_sum > 0.0 {
                    (flex_budget * (weight.max(0.0) / flex_weight_sum)).max(min.max(0.0))
                } else {
                    0.0
                }
            }
        };
    }

    // If FlexMin raised any slot above flex_budget, scale all flex slots to fit exactly.
    let flex_actual: f32 = slots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s {
            RowSlot::Fixed(_) => None,
            _ => Some(out[i]),
        })
        .sum();
    if flex_actual > flex_budget && flex_actual > 0.0 {
        let scale = flex_budget / flex_actual;
        for (i, s) in slots.iter().enumerate() {
            if !matches!(s, RowSlot::Fixed(_)) {
                out[i] *= scale;
            }
        }
    }

    out
}

/// Renders a theme-styled [`DragValue`] locked to [`FORM_CONTROL_H`] and `width`
/// with center-left alignment matching [`crate::theme::form_text_edit`].
pub fn form_drag_value<'a, Num: Numeric>(
    ui: &mut Ui,
    width: f32,
    value: &'a mut Num,
    configure: impl FnOnce(DragValue<'a>) -> DragValue<'a>,
) -> Response {
    let w = width.max(1.0);
    let dv = configure(DragValue::new(value));
    ui.allocate_ui_with_layout(
        vec2(w, FORM_CONTROL_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(w);
            ui.set_max_width(w);
            ui.add_sized([w, FORM_CONTROL_H], dv)
        },
    )
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_row_widths_sums_exact_and_clamps() {
        let w = split_row_widths(200.0, 4.0, &[RowSlot::Flex(1.0), RowSlot::Flex(1.0)]);
        assert_eq!(w.len(), 2);
        assert!((w[0] - 98.0).abs() < 0.01);
        assert!((w[1] - 98.0).abs() < 0.01);
        assert!((w[0] + w[1] + 4.0 - 200.0).abs() < 0.01);

        let mixed = split_row_widths(
            200.0,
            4.0,
            &[
                RowSlot::Fixed(20.0),
                RowSlot::Flex(1.0),
                RowSlot::Fixed(26.0),
            ],
        );
        assert!((mixed[0] - 20.0).abs() < 0.01);
        assert!((mixed[2] - 26.0).abs() < 0.01);
        assert!((mixed.iter().sum::<f32>() + 8.0 - 200.0).abs() < 0.01);

        // Narrow row scales down without negatives or overflow.
        let narrow = split_row_widths(
            40.0,
            4.0,
            &[
                RowSlot::Fixed(30.0),
                RowSlot::Flex(1.0),
                RowSlot::Fixed(30.0),
            ],
        );
        assert!(narrow.iter().all(|&x| x >= 0.0));
        assert!(narrow.iter().sum::<f32>() + 8.0 <= 40.01);

        // FlexMin respects minimum when space allows and scales down when tight.
        let tight = split_row_widths(
            80.0,
            4.0,
            &[
                RowSlot::FlexMin {
                    weight: 1.0,
                    min: 60.0,
                },
                RowSlot::FlexMin {
                    weight: 1.0,
                    min: 60.0,
                },
            ],
        );
        assert!(tight.iter().all(|&x| x >= 0.0));
        assert!((tight[0] + tight[1] + 4.0 - 80.0).abs() < 0.01);

        // Zero/negative width returns zeros.
        assert_eq!(split_row_widths(0.0, 4.0, &[RowSlot::Flex(1.0)]), vec![0.0]);
        assert_eq!(split_row_widths(100.0, 4.0, &[]), Vec::<f32>::new());
    }
}
