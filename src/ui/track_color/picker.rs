use super::{TEXT, TrackColor, color32};
use eframe::egui::*;

#[derive(Clone, Default)]
struct ColorEdit {
    source: TrackColor,
    hsv: (f32, f32, f32),
    hex: String,
    rgb: [String; 3],
    frame: u64,
}

impl ColorEdit {
    fn new(color: TrackColor, frame: u64) -> Self {
        let [r, g, b, _] = color.rgba();
        let hsv = ecolor::hsv_from_rgb([r, g, b].map(|n| n as f32 / 255.));
        Self {
            source: color,
            hsv,
            hex: format!("#{r:02X}{g:02X}{b:02X}"),
            rgb: [r, g, b].map(|n| n.to_string()),
            frame,
        }
    }

    fn color(&self) -> TrackColor {
        let [r, g, b] = ecolor::rgb_from_hsv(self.hsv).map(|n| (n * 255.).round() as u8);
        TrackColor::from_rgb(r, g, b)
    }

    fn refresh(&mut self, keep: Option<usize>) {
        let [r, g, b, _] = self.color().rgba();
        if keep != Some(3) {
            self.hex = format!("#{r:02X}{g:02X}{b:02X}");
        }
        for (index, n) in [r, g, b].into_iter().enumerate() {
            if keep != Some(index) {
                self.rgb[index] = n.to_string();
            }
        }
    }

    fn apply_text(&mut self, index: usize) -> bool {
        let rgb = if index == 3 {
            let text = self.hex.trim();
            let s = text.strip_prefix('#').unwrap_or(text);
            if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
                return false;
            }
            let Ok(n) = u32::from_str_radix(s, 16) else { return false };
            let [_, r, g, b] = n.to_be_bytes();
            [r, g, b]
        } else {
            let [Ok(r), Ok(g), Ok(b)] = self.rgb.each_ref().map(|s| s.trim().parse::<u8>()) else {
                return false;
            };
            [r, g, b]
        };
        let (h, s, v) = ecolor::hsv_from_rgb(rgb.map(|n| n as f32 / 255.));
        self.hsv = (if s == 0. { self.hsv.0 } else { h }, s, v);
        self.refresh(Some(index));
        true
    }
}

fn gradient(p: &Painter, rect: Rect, colors: [Color32; 4]) {
    let mut mesh = Mesh::default();
    for (point, color) in
        [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()].into_iter().zip(colors)
    {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

fn hue_at(value: f32) -> Color32 {
    let [r, g, b] = ecolor::rgb_from_hsv((value, 1., 1.)).map(|n| (n * 255.).round() as u8);
    Color32::from_rgb(r, g, b)
}

fn cursor(p: &Painter, at: Pos2, fill: Color32) {
    p.circle(at, 5.5, fill, Stroke::new(3., Color32::from_black_alpha(130)));
    p.circle_stroke(at, 5.5, Stroke::new(1.5, Color32::WHITE));
}

fn palette(ui: &mut Ui, row: Rect, color: TrackColor, count: usize) -> Option<TrackColor> {
    let step = row.width() / count as f32;
    let radius = (step * 0.5 - 4.).clamp(5., 9.);
    let mut picked = None;
    for (i, &(name, value)) in TrackColor::PALETTE.iter().enumerate() {
        let center = row.min + vec2((i % count) as f32 * step + step * 0.5, (i / count) as f32 * 26. + 13.);
        let hit = Rect::from_center_size(center, vec2(step, 26.));
        let button = ui.interact(hit, ui.id().with(("swatch", i)), Sense::click());
        button.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::SelectableLabel,
                ui.is_enabled(),
                value == color,
                crate::i18n::t(name),
            )
        });
        if value == color || button.hovered() || button.has_focus() {
            let ring = if value == color { TEXT() } else { crate::ui::theme::MUTED() };
            ui.painter().circle_stroke(center, radius + 2.25, Stroke::new(1., ring));
        }
        ui.painter().circle_filled(center, radius, color32(value));
        if button.on_hover_text(crate::i18n::t(name)).clicked() {
            picked = Some(value);
        }
    }
    picked
}

fn spectrum(ui: &mut Ui, bounds: Rect, edit: &mut ColorEdit) -> bool {
    let block = bounds.with_max_y(bounds.bottom() - 23.);
    let preview = block.with_max_x(block.left() + block.width() * 0.245);
    let square = block.with_min_x(preview.right());
    let bar = Rect::from_min_max(
        pos2(block.left() + 3., bounds.bottom() - 10.),
        pos2(block.right() - 3., bounds.bottom() - 4.),
    );
    let pad = ui.interact(square, ui.id().with("saturation"), Sense::click_and_drag());
    let hue = ui.interact(bar.expand2(vec2(2., 5.)), ui.id().with("hue"), Sense::click_and_drag());
    for (area, response) in [(square, &pad), (bar, &hue)] {
        if (response.is_pointer_button_down_on() || response.clicked() || response.drag_stopped())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let fraction = ((pos.x - area.left()) / area.width()).clamp(0., 1.);
            if response.id == hue.id {
                edit.hsv.0 = fraction;
            } else {
                edit.hsv.1 = fraction;
                edit.hsv.2 = ((square.bottom() - pos.y) / square.height()).clamp(0., 1.);
            }
            edit.refresh(None);
        }
    }
    let p = ui.painter();
    let chosen = color32(edit.color());
    let color = hue_at(edit.hsv.0);
    p.rect_filled(preview, CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, chosen);
    gradient(p, square, [Color32::WHITE, color, color, Color32::WHITE]);
    gradient(p, square, [Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::BLACK, Color32::BLACK]);
    for step in 0..6 {
        let u = step as f32 / 6.;
        let v = (step + 1) as f32 / 6.;
        let segment = Rect::from_min_max(
            pos2(lerp(bar.x_range(), u), bar.top()),
            pos2(lerp(bar.x_range(), v), bar.bottom()),
        );
        gradient(p, segment, [hue_at(u), hue_at(v), hue_at(v), hue_at(u)]);
    }
    for x in [bar.left(), bar.right()] {
        p.circle_filled(pos2(x, bar.center().y), 3., hue_at(0.));
    }
    cursor(p, pos2(lerp(square.x_range(), edit.hsv.1), lerp(square.y_range(), 1. - edit.hsv.2)), chosen);
    cursor(p, pos2(lerp(bar.x_range(), edit.hsv.0), bar.center().y), color);
    pad.clicked() || pad.drag_stopped() || hue.clicked() || hue.drag_stopped()
}

fn numbers(ui: &mut Ui, r: Rect, edit: &mut ColorEdit) -> bool {
    let mut commit = false;
    let width = (r.width() - 10.) / 3.;
    for i in [3, 0, 1, 2] {
        let hex = i == 3;
        let top = r.top() + if hex { 0. } else { 58. };
        let left = r.left() + if hex { 0. } else { i as f32 * (width + 5.) };
        let rect = Rect::from_min_size(pos2(left, top + 18.), vec2(if hex { r.width() } else { width }, 28.));
        let name = ["R", "G", "B", "HEX"][i];
        ui.painter().text(
            pos2(rect.left() + 1., top),
            Align2::LEFT_TOP,
            name,
            FontId::proportional(11.),
            crate::ui::theme::MUTED(),
        );
        let field = if hex { &mut edit.hex } else { &mut edit.rgb[i] };
        let mut child = crate::ui::child(ui, rect, ui.id().with(("channel", i)));
        let response = child.add_sized(
            rect.size(),
            TextEdit::singleline(field)
                .id(child.id().with("number"))
                .char_limit(if hex { 7 } else { 3 })
                .margin(vec2(2., 3.))
                .font(FontId::proportional(12.))
                .background_color(crate::ui::theme::PANEL())
                .horizontal_align(Align::Center)
                .vertical_align(Align::Center),
        );
        if response.gained_focus() {
            let mut state = TextEdit::load_state(ui.ctx(), response.id).unwrap_or_default();
            state.cursor.set_char_range(Some(text::CCursorRange::two(
                text::CCursor::new(0),
                text::CCursor::new(field.chars().count()),
            )));
            state.store(ui.ctx(), response.id);
        }
        if response.changed() && !edit.apply_text(i) {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 1.,
                Stroke::new(1., ui.visuals().error_fg_color),
            );
        }
        if response.lost_focus() {
            if !ui.input(|v| v.key_pressed(Key::Escape)) && edit.apply_text(i) {
                commit = true;
            } else {
                *edit = ColorEdit::new(edit.source, edit.frame);
            }
            edit.refresh(None);
        }
    }
    commit
}

pub(in crate::ui) fn picker(ui: &mut Ui, current: TrackColor) -> Option<(TrackColor, bool)> {
    let frame = ui.ctx().cumulative_frame_nr();
    let id = ui.id().with("track-color");
    let mut edit = ui
        .data_mut(|d| d.remove_temp::<ColorEdit>(id))
        .filter(|e| e.source == current && e.frame + 1 >= frame)
        .unwrap_or_else(|| ColorEdit::new(current, frame));
    let width = ui.available_width();
    let columns = if width >= 298. { 12 } else { 6 };
    let swatch_height = 26. * (12 / columns) as f32;
    let narrow = width < 304.;
    let height = swatch_height + if narrow { 263. } else { 153. };
    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let inner = row.shrink2(vec2(13., 0.));
    ui.painter().text(
        inner.left_top() + vec2(0., 6.),
        Align2::LEFT_TOP,
        crate::i18n::t("音轨颜色"),
        crate::ui::theme::section_title_font(),
        TEXT(),
    );
    let swatches = Rect::from_min_size(inner.min + vec2(-3., 23.), vec2(inner.width() + 6., swatch_height));
    if let Some(c) = palette(ui, swatches, edit.color(), columns) {
        return Some((c, true));
    }
    let start = inner.left_top() + vec2(0., swatch_height + 33.);
    let right_width = if narrow { inner.width() } else { 124. };
    let channel_area = Rect::from_min_size(
        pos2(inner.right() - right_width, start.y + if narrow { 110. } else { 0. }),
        vec2(right_width, 104.),
    );
    let pad = Rect::from_min_size(
        start,
        vec2(if narrow { inner.width() } else { inner.width() - right_width - 16. }, 104.),
    );
    let dragged = spectrum(ui, pad, &mut edit);
    let entered = numbers(ui, channel_area, &mut edit);
    let change = (dragged || entered) && edit.color() != current;
    if change {
        edit.source = edit.color();
    }
    edit.frame = frame;
    let color = edit.source;
    ui.data_mut(|d| d.insert_temp(id, edit));
    change.then_some((color, false))
}
