use super::*;

pub(super) fn breakdown_column(index: i32) -> Option<BreakdownColumn> {
    match index {
        1 => Some(BreakdownColumn::Tokens),
        2 => Some(BreakdownColumn::Proportion),
        3 => Some(BreakdownColumn::Cost),
        4 => Some(BreakdownColumn::Origin),
        _ => None,
    }
}

pub(super) fn table_widths(table: &mut Table) {
    let widths = if table.w() < 700 {
        [83, 104, 94, 80]
    } else {
        [101, 124, 107, 94]
    };
    let name_width = table.w().max(500) - 22 - widths.iter().sum::<i32>();
    for (column, width) in std::iter::once(name_width).chain(widths).enumerate() {
        table.set_col_width(column as i32, width);
    }
}

pub(super) fn choice(tooltip: &str) -> Choice {
    let mut control = Choice::default();
    control.set_frame(FrameType::RFlatBox);
    control.set_color(color(SURFACE));
    control.set_text_color(color(FG));
    control.set_selection_color(color(LINE));
    control.set_text_size(13);
    control.set_tooltip(tooltip);
    control.super_draw(false);
    control.draw(drawing::selector);
    control
}

pub(super) fn button(label: &str) -> Button {
    let mut control = Button::default().with_label(label);
    control.set_frame(FrameType::RFlatBox);
    control.set_down_frame(FrameType::RFlatBox);
    control.set_label_size(13);
    select_button(&mut control, false);
    control
}

pub(super) fn segmented_control() -> Flex {
    let mut control = Flex::default().row();
    control.set_frame(FrameType::RFlatBox);
    control.set_color(color(SURFACE));
    control.set_margin(3);
    control.set_pad(2);
    control
}

pub(super) fn select_button(button: &mut Button, active: bool) {
    button.set_color(color(if active { 0x343434 } else { SURFACE }));
    button.set_selection_color(color(if active { 0x404040 } else { LINE }));
    button.set_label_color(color(if active { FG } else { 0xcacaca }));
    button.redraw();
}

pub(super) fn selected_option<T: Clone>(choice: &Choice, options: &[T]) -> Option<T> {
    usize::try_from(choice.value() - 1)
        .ok()
        .and_then(|index| options.get(index).cloned())
}
