//! A line chart of the brightness across the screen.

use eframe::egui::{
    Align2, Color32, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};

use crate::theme;

/// Space below the chart for the labels of the axis.
const AXIS: f32 = 20.0;

/// Draws `values` over a width of `width` millimetres. Hovering shows single values.
pub fn show(ui: &mut Ui, size: Vec2, values: &[f32], width: f32, colour: Color32) {
    let (response, painter) = ui.allocate_painter(size, Sense::hover());
    let chart = Rect::from_min_max(response.rect.min, response.rect.max - vec2(0.0, AXIS));
    let top = values.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
    let label = FontId::proportional(11.0);

    let position = |index: f32, value: f32| {
        pos2(
            chart.left() + chart.width() * index / (values.len() - 1) as f32,
            chart.bottom() - (chart.height() - 18.0) * value / top,
        )
    };

    // Grid lines at half and full height.
    for share in [0.5, 1.0] {
        let y = position(0.0, top * share).y;
        painter.hline(chart.x_range(), y, Stroke::new(1.0, theme::GRID));
        painter.text(
            pos2(chart.left() + 2.0, y - 2.0),
            Align2::LEFT_BOTTOM,
            format!("{}×", short(top * share)),
            label.clone(),
            theme::MUTED,
        );
    }

    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, &value)| position(i as f32, value))
        .collect();
    painter.add(Shape::mesh(area(&points, chart.bottom(), colour)));
    painter.add(Shape::line(points, Stroke::new(2.0, colour)));
    painter.hline(
        chart.x_range(),
        chart.bottom(),
        Stroke::new(1.0, theme::MUTED),
    );

    for (share, align) in [
        (0.0, Align2::LEFT_TOP),
        (0.5, Align2::CENTER_TOP),
        (1.0, Align2::RIGHT_TOP),
    ] {
        painter.text(
            pos2(chart.left() + chart.width() * share, chart.bottom() + 4.0),
            align,
            format!("{:.2} mm", width * (share - 0.5)),
            label.clone(),
            theme::MUTED,
        );
    }

    let Some(mouse) = response.hover_pos() else {
        return;
    };
    let share = ((mouse.x - chart.left()) / chart.width()).clamp(0.0, 1.0);
    let index = (share * (values.len() - 1) as f32).round();
    let value = values[index as usize];
    let point = position(index, value);

    painter.vline(point.x, chart.y_range(), Stroke::new(1.0, theme::MUTED));
    painter.circle(point, 4.0, colour, Stroke::new(2.0, theme::SPACE));
    response.on_hover_text_at_pointer(format!(
        "{:.3} mm\n{}× the incoming light",
        width * (share - 0.5),
        short(value)
    ));
}

/// Returns a transparent fill between the line and the axis.
fn area(points: &[Pos2], bottom: f32, colour: Color32) -> Mesh {
    let mut mesh = Mesh::default();

    for point in points {
        mesh.colored_vertex(*point, colour.gamma_multiply(0.28));
        mesh.colored_vertex(pos2(point.x, bottom), colour.gamma_multiply(0.03));
    }

    for index in 1..points.len() as u32 {
        let corner = 2 * index;
        mesh.add_triangle(corner - 2, corner - 1, corner);
        mesh.add_triangle(corner - 1, corner, corner + 1);
    }

    mesh
}

/// Formats a number with about three digits.
pub fn short(value: f32) -> String {
    match value {
        v if v >= 100.0 => format!("{v:.0}"),
        v if v >= 10.0 => format!("{v:.1}"),
        v => format!("{v:.2}"),
    }
}
