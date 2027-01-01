mod versions;
pub(super) use versions::show as versions;

use super::{
    CARD, ERROR, INK, Panel, QUIET, SURFACE,
    catalog::{Item, Product},
    child, instruments, voice_library,
};
use crate::{
    app::App,
    i18n::t,
    synthesis::{
        runtime::VoiceState,
        settings::{PhonemeSource, VoiceSelection},
    },
    ui::{
        icons::{Icon, IconButton},
        prompt,
        theme::*,
    },
};
use eframe::egui::*;

enum Action {
    Versions,
    Details,
    ShowFolder(std::path::PathBuf),
    AssignVoice(VoiceSelection),
    Reload(VoiceSelection),
    Unload,
    Instrument,
}

struct Info {
    state: Option<(&'static str, Color32)>,
    button: Option<(&'static str, Action)>,
    current: bool,
}

impl Info {
    fn for_item(app: &App, item: Item<'_>, current: bool, ink: Color32) -> Self {
        let mut info = Self { state: None, button: None, current };
        if !item.complete() {
            info.button = Some((t("处理问题"), Action::Details));
            return info;
        }
        let track = app.editor.current_track();
        match item {
            Item::Voice(e) => {
                let key = e.selection();
                let can_assign = !track.is_instrument()
                    && !track.is_instrumental()
                    && !app.synthesis.library.is_scanning()
                    && app.synthesis.library.settings_error().is_none();
                let voice_state = app.synthesis.voice_state(&key);
                if matches!(voice_state, VoiceState::Loading) {
                    info.state = Some((t("正在加载"), QUIET));
                } else if app.synthesis.voice_error(&key).is_some() {
                    info.button = Some((t("处理问题"), Action::Details));
                } else if app.synthesis.library.settings.phoneme_source(e)
                    .is_none_or(|source|app.resources.phonemes.missing.contains(&source))
                {
                    info.button = Some((t("Phoneme data"),Action::Details));
                } else if current {
                    info.state = Some((t("当前音轨"), ink));
                } else if can_assign {
                    info.button = Some((t("用于当前音轨"), Action::AssignVoice(key)));
                } else if matches!(voice_state, VoiceState::Loaded(_)) {
                    info.state = Some((t("已加载"), ink));
                }
            }
            Item::Instrument(_) => {
                if info.current {
                    info.state = Some((t("当前音轨"), ink));
                } else if track.is_instrument() && !app.synthesis.instruments.is_scanning() {
                    info.button = Some((t("用于当前音轨"), Action::Instrument));
                }
            }
            Item::Unavailable(_) => {}
        }
        info
    }
}

pub(super) fn show(app: &mut App, ui: &mut Ui, row: &Product, state: &mut Panel) {
    let expanded = state.expanded.as_ref() == Some(&row.key);
    let compact = ui.available_width() < 555.;
    let margin = if compact { 12 } else { 20 };
    let height = if compact { 124. } else { 84. };
    let bounds = Rect::from_min_size(
        ui.next_widget_position(),
        vec2(ui.available_width(), height + 2. * margin as f32),
    );
    let reveal = state.reveal.as_ref() == Some(&row.key);
    if reveal {
        ui.scroll_to_rect_animation(bounds, Some(Align::Min), style::ScrollAnimation::none());
        state.reveal = None;
    }
    if !expanded && !ui.is_rect_visible(bounds) {
        ui.allocate_space(bounds.size());
        return;
    }
    ui.push_id(&row.key, |ui| {
        Frame::new().fill(CARD).inner_margin(margin).corner_radius(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            let Some(item) = row.source.get(app) else { return };
            let ink = accent(ui);
            let info = Info::for_item(app, item, row.current, ink);
            let art_size = if compact { 56. } else { 80. };
            let art = Rect::from_min_size(r.min, Vec2::splat(art_size));
            match item {
                Item::Voice(e) => voice_library::management::artwork(ui, art, e),
                Item::Instrument(e) => instruments::manager::artwork(ui, art, Some(e)),
                Item::Unavailable(_) => instruments::manager::artwork(ui, art, None),
            }
            let x = art.right() + if compact { 12. } else { 20. };
            let right = r.right() - if compact { 32. } else { 191. };
            let name_rect = Rect::from_min_max(pos2(x, r.top()), pos2(right.max(x), r.top() + 26.));
            let mut name = child(ui, name_rect, ui.id().with("name"));
            name.add(
                Label::new(
                    RichText::new(item.name())
                        .font(section_title_font())
                        .size(if compact { 16. } else { 20. })
                        .color(INK),
                )
                .truncate(),
            );
            let meta = Rect::from_min_max(name_rect.left_bottom(), pos2(right.max(x), r.top() + 51.));
            let changed = revision(ui, meta, row, state, item.vendor());
            let tags = Rect::from_min_max(
                pos2(if compact { r.left() } else { x }, r.top() + if compact { 58. } else { 56. }),
                pos2(if compact { r.right() } else { right }, r.top() + if compact { 81. } else { 82. }),
            );
            chips(ui, tags, item);
            let menu_rect = Rect::from_min_size(r.right_top() - vec2(24., 1.), Vec2::splat(26.));
            let mut menu = child(ui, menu_rect, ui.id().with("more"));
            let more = menu.add(
                IconButton::new(Icon::MoreVertical, t("详情与诊断")).size(menu_rect.size()).icon_size(16.),
            );
            let mut action = None;
            Popup::menu(&more).style(crate::ui::chrome::menu_style).show(|ui| {
                ui.set_min_width(190.);
                ui.spacing_mut().interact_size.y = 32.;
                if (row.versions.len() > 1
                    || item.invalid()
                        && state.index.items(app, super::Scope::All).any(|(_, entry)| {
                            entry.id() == item.id() && entry.revision() != item.revision()
                        }))
                    && ui.button(t("Installed versions")).clicked()
                {
                    action = Some(Action::Versions);
                    ui.close();
                }
                if ui.button(t(if expanded { "收起详情" } else { "详情与诊断" })).clicked() {
                    action = Some(Action::Details);
                    ui.close();
                }
                if ui.button(t("Show Folder")).clicked() {
                    let path = match item {
                        Item::Voice(e) => e.directory.clone(),
                        Item::Instrument(e) => e.main.clone(),
                        Item::Unavailable(e) => e.directory.clone(),
                    };
                    action = Some(Action::ShowFolder(path));
                    ui.close();
                }
                if let Item::Voice(e) = item {
                    let sel = e.selection();
                    if e.availability.is_loadable()
                        && !matches!(
                            app.synthesis.voice_state(&sel),
                            VoiceState::Loading | VoiceState::Unloaded
                        )
                        && ui.button(t("重新加载")).clicked()
                    {
                        action = Some(Action::Reload(sel));
                        ui.close();
                    }
                    if info.current && ui.button(t("取消当前音轨歌声")).clicked() {
                        action = Some(Action::Unload);
                        ui.close();
                    }
                }
            });
            if let Some((label, color)) = info.state {
                let line = if compact {
                    Rect::from_min_size(
                        r.left_bottom() - vec2(0., 32.),
                        vec2((r.width() - if info.button.is_some() { 162. } else { 0. }).max(0.), 30.),
                    )
                } else {
                    Rect::from_min_size(r.right_top() - vec2(192., 0.), vec2(158., 26.))
                };
                let painter = ui.painter().with_clip_rect(line.intersect(ui.clip_rect()));
                let text = painter.layout_no_wrap(label.into(), FontId::proportional(12.), color);
                let start = pos2(
                    if compact { line.left() + 18. } else { line.right() - text.size().x },
                    line.center().y,
                );
                if color == ink {
                    Icon::OwnedTick.paint(
                        ui,
                        Rect::from_center_size(start - vec2(12., 0.), Vec2::splat(14.)),
                        color,
                    );
                }
                painter.galley(start - vec2(0., text.size().y / 2.), text, color);
            }
            if let Some((label, command)) = info.button {
                let problem = matches!(command, Action::Details);
                let outline = problem;
                let width =
                    (ui.painter().layout_no_wrap(label.into(), FontId::proportional(14.), INK).size().x
                        + 28.)
                        .clamp(100., 174.)
                        .min(r.width());
                let size = vec2(width, 36.);
                let mut controls =
                    child(ui, Rect::from_min_size(r.max - size, size), ui.id().with("action"));
                let color = if problem { ERROR } else { ink };
                let button = Button::new(RichText::new(label).size(14.).color(if outline {
                    color
                } else {
                    SURFACE
                }))
                .corner_radius(12)
                .stroke(Stroke::new(1., color));
                if prompt::action_button(
                    &mut controls,
                    button,
                    size,
                    !changed,
                    if outline { CARD } else { ink },
                )
                .clicked()
                {
                    action = Some(command);
                }
            }
            if !changed && let Some(action) = action {
                match action {
                    Action::Versions => state.history = Some((row.key.clone(), row.selected)),
                    Action::AssignVoice(key) => {
                        app.select_voice(key);
                        state.assigned = app.error.is_none();
                    }
                    Action::Reload(key) => app.synthesis.reload_voice(&key),
                    Action::Unload => app.unload_voice(),
                    Action::ShowFolder(path) => {
                        let folder = if path.is_file() { path.parent().unwrap_or(&path) } else { &path };
                        if let Err(error) = crate::ui::open_directory(folder) {
                            app.error = Some(error);
                        }
                    }
                    Action::Details => state.expanded = (!expanded).then(|| row.key.clone()),
                    Action::Instrument => {
                        app.commit_lyric();
                        if let Some(Item::Instrument(e)) = row.source.get(app) {
                            let entry = e.clone();
                            app.editor.select_instrument(&entry);
                            state.assigned = true;
                        }
                    }
                }
            }
            if state.expanded.as_ref() == Some(&row.key) && !changed {
                ui.add_space(14.);
                ui.separator();
                ui.add_space(12.);
                ui.spacing_mut().item_spacing.y = 9.;
                match row.source.get(app) {
                    Some(Item::Voice(e)) => {
                        let version = e.family.is_some_and(|f| f.requires_identity());
                        let key = e.selection();
                        let loadable = e.availability.is_loadable();
                        let incompatible = e.incompatible_model().is_some();
                        let source = app.synthesis.library.settings.phoneme_source(e);
                        let missing_directory = source.filter(|s|app.resources.phonemes.missing.contains(s));
                        if voice_library::management::details(app, ui, e, reveal || !expanded) && loadable {
                            app.synthesis.reload_voice(&key);
                        }
                        if !incompatible {
                            voice_library::dictionaries::choice(app,ui,&key);
                        }
                        if let Some(PhonemeSource::Preset(version)) = missing_directory
                            && ui.button(t("设置词典目录")).clicked()
                        {
                            voice_library::management::choose_phonemes(app, version);
                        }
                        if version && !incompatible {
                            ui.collapsing(t("Version settings"), |ui| {
                                voice_library::management::version(app, ui, key)
                            });
                        }
                    }
                    Some(Item::Instrument(e)) => {
                        let key = e.selection.clone();
                        instruments::manager::details(app, ui, e);
                        if e.auxiliary.is_some() {
                            ui.collapsing(t("Version settings"), |ui| {
                                instruments::manager::version(app, ui, &key)
                            });
                        }
                    }
                    Some(Item::Unavailable(e)) => {
                        let invalid = e.incompatible_model().is_some();
                        if invalid {
                            super::error_label(ui, "The model file is invalid or unsupported.");
                        } else {
                            for line in &e.errors {
                                super::error_label(ui, line);
                            }
                        }
                        ui.collapsing(t("Diagnostics"), |ui| {
                            if invalid {
                                for line in &e.errors {
                                    super::error_label(ui, line);
                                }
                            }
                            ui.add(
                                Label::new(format!("ID  {}", e.selection.database_id))
                                    .wrap()
                                    .selectable(true),
                            );
                            ui.add(Label::new(e.directory.display().to_string()).wrap().selectable(true));
                        });
                    }
                    None => {}
                }
                for &other in state.index.other_failures(row.source) {
                    match other.get(app) {
                        Some(Item::Voice(e)) => {
                            ui.add(Label::new(e.directory.display().to_string()).wrap().selectable(true));
                            if let Some(reason) = e.incompatible_model() {
                                super::error_label(ui, reason);
                            }
                        }
                        Some(Item::Unavailable(e)) => {
                            ui.add(Label::new(e.directory.display().to_string()).wrap().selectable(true));
                            for reason in &e.errors {
                                super::error_label(ui, reason);
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
    });
}

fn revision(ui: &mut Ui, rect: Rect, row: &Product, state: &mut Panel, vendor: &str) -> bool {
    let mut inner = child(ui, rect, ui.id().with("version"));
    let mut selected = row.selected;
    inner.spacing_mut().interact_size.y = 22.;
    inner.spacing_mut().item_spacing.x = 6.;
    inner.horizontal_centered(|ui| {
        if row.versions.len() > 1 {
            ComboBox::from_id_salt("revision").width(74.).selected_text(format!("v{selected}")).show_ui(
                ui,
                |ui| {
                    for &(version, available) in &row.versions {
                        let suffix = if available { "" } else { t(" · 不可用") };
                        ui.selectable_value(&mut selected, version, format!("v{version}{suffix}"));
                    }
                },
            );
        } else {
            ui.label(RichText::new(format!("v{selected}")).size(14.).color(QUIET));
        }
        if !vendor.is_empty() && ui.available_width() > 20. {
            ui.add(Label::new(RichText::new(format!("· {vendor}")).size(14.).color(QUIET)).truncate());
        }
    });
    if selected == row.selected {
        return false;
    }
    state.versions.insert(row.key.clone(), selected);
    true
}

fn chips(ui: &Ui, rect: Rect, item: Item<'_>) {
    let mut x = rect.left();
    let paint = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let mut chip = |label: &str| {
        let text = paint.layout_no_wrap(label.to_owned(), FontId::proportional(12.), INK);
        let size = vec2(text.size().x + 20., rect.height().min(24.));
        if x + size.x > rect.right() {
            return;
        }
        let bounds = Rect::from_min_size(pos2(x, rect.top()), size);
        paint.rect_filled(bounds, 12, Color32::from_gray(69));
        paint.galley(bounds.center() - text.size() * 0.5, text, INK);
        x += size.x + 6.;
    };
    match item {
        Item::Voice(e) => {
            chip(item.family());
            for lang in &e.languages {
                chip(voice_library::language_name(lang));
            }
            for genre in &e.genres {
                chip(t(genre));
            }
        }
        Item::Instrument(e) => {
            if let Some(range) = e.recommended_range.as_deref() {
                chip(range);
            } else if let Some([low, high]) = e.pitch_range {
                chip(&format!("{}–{}", crate::ui::pitch_name(low), crate::ui::pitch_name(high)));
            }
            if let Some(category) = &e.category {
                chip(t(category));
            }
        }
        Item::Unavailable(e) => {
            chip(if e.incompatible_model().is_some() { t("Invalid") } else { t("不可用") })
        }
    }
}
