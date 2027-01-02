mod category;
pub fn filter_button(
    ui: &mut eframe::egui::Ui,
    label: &str,
    active: bool,
) -> eframe::egui::Response {
    use eframe::egui::*;
    ui.add(
        Button::new(label)
            .selected(active)
            .min_size(vec2(76., 36.))
            .corner_radius(4),
    )
}
mod presentation;
pub use category::{Category, dialogs, search_products};
pub use presentation::{
    ACCENT, HEADER_HEIGHT, Sort, action_button, details_action, dialog, header, more, product,
    search, sorting, toolbar_style,
};
mod card;
mod catalog;
pub(super) mod paths;
mod startup;
mod toolbar;

use super::{child, instruments, voice_library};
use crate::{
    app::App,
    i18n::t,
    synthesis::{
        settings::{PhonemeData, PhonemeSource},
        voice::VoiceRevision,
    },
};
use catalog::Key as ResourceKey;
use eframe::egui::*;
use std::collections::BTreeMap;

pub(crate) use startup::check_startup;

pub const SURFACE: Color32 = Color32::from_gray(27);
pub const CARD: Color32 = Color32::from_gray(38);
pub const INK: Color32 = Color32::from_gray(242);
const QUIET: Color32 = Color32::from_gray(168);
const ERROR: Color32 = Color32::from_rgb(234, 149, 126);

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum Scope {
    #[default]
    All,
    Voices,
    Instruments,
    Invalid,
}

#[derive(Default)]
pub(crate) struct Manager {
    panel: Option<Panel>,
    checked: bool,
    notice: Vec<startup::Failure>,
    phonemes: Directories,
}

impl Manager {
    pub fn is_open(&self) -> bool {
        self.panel.is_some() || !self.notice.is_empty()
    }

    fn open(&mut self, scope: Scope) {
        self.notice.clear();
        self.panel = Some(Panel {
            scope,
            return_to_track: matches!(scope, Scope::Voices | Scope::Instruments),
            ..Default::default()
        });
    }

    pub fn all(&mut self) {
        self.open(Scope::All);
    }
    pub fn voices(&mut self) {
        self.open(Scope::Voices);
    }
    pub fn voice_issues(&mut self, entry: &crate::synthesis::voice::VoiceCatalogEntry) {
        self.open(Scope::Voices);
        let Some(panel) = &mut self.panel else { return };
        let key = catalog::Item::Voice(entry).key();
        panel.query = catalog::Item::Voice(entry).name().to_owned();
        panel.versions.insert(key.clone(), entry.revision);
        panel.reveal = Some(key.clone());
        panel.expanded = Some(key);
    }
    pub fn instruments(&mut self) {
        self.open(Scope::Instruments);
    }

    pub fn close(&mut self) {
        self.panel = None;
        self.notice.clear();
    }
}

#[derive(Default)]
struct Panel {
    index: catalog::Index,
    view: Option<catalog::View>,
    scope: Scope,
    query: String,
    sort: Sort,
    filters: toolbar::Filters,
    filtering: bool,
    versions: BTreeMap<ResourceKey, VoiceRevision>,
    expanded: Option<ResourceKey>,
    history: Option<(ResourceKey, VoiceRevision)>,
    reveal: Option<ResourceKey>,
    return_to_track: bool,
    assigned: bool,
    reset_scroll: bool,
    first: bool,
}

impl Panel {
    fn refresh(&mut self, app: &App) {
        let generation = catalog::Generation::current(app);
        if self.index.generation != Some(generation) {
            self.index = catalog::Index::build(app, generation);
            self.view = None;
        }
    }
}

#[derive(Default)]
struct Directories {
    source: Option<(u64, PhonemeData)>,
    missing: Vec<PhonemeSource>,
    generation: u64,
    queued: BTreeMap<std::path::PathBuf, Vec<PhonemeSource>>,
    pending: Option<(u64, std::sync::mpsc::Receiver<Vec<PhonemeSource>>)>,
}

impl Directories {
    fn refresh(&mut self, revision: u64, paths: &PhonemeData, ctx: &Context) {
        if self
            .source
            .as_ref()
            .is_none_or(|(old, prev)| *old != revision || prev != paths)
        {
            self.source = Some((revision, paths.clone()));
            self.generation = self.generation.wrapping_add(1);
            self.queued.clear();
            self.missing.clear();
            for version in paths.sources() {
                if let Some(path) = paths.path(version) {
                    self.queued
                        .entry(path.to_owned())
                        .or_default()
                        .push(version);
                } else {
                    self.missing.push(version);
                }
            }
        }
        if let Some((generation, pending)) = &self.pending {
            match pending.try_recv() {
                Ok(absent) => {
                    if *generation == self.generation {
                        self.missing.extend(absent);
                    }
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
                _ => {}
            }
        }
        if self.pending.is_none() && !self.queued.is_empty() {
            let (sender, receiver) = std::sync::mpsc::channel();
            let directories = std::mem::take(&mut self.queued);
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let missing = directories
                    .into_iter()
                    .filter(|(path, _)| !path.is_dir())
                    .flat_map(|(_, versions)| versions)
                    .collect();
                if sender.send(missing).is_ok() {
                    repaint.request_repaint();
                }
            });
            self.pending = Some((self.generation, receiver));
        }
    }
}

pub(crate) fn error_label(ui: &mut Ui, value: impl Into<String>) {
    ui.add(Label::new(RichText::new(crate::i18n::message(&value.into())).color(ERROR)).wrap());
}

pub(crate) fn show(app: &mut App, ctx: &Context) {
    if !app.resources.notice.is_empty() {
        startup::notice(&mut app.resources, ctx);
        return;
    }
    let Some(mut panel) = app.resources.panel.take() else {
        return;
    };
    let had_popup = Popup::is_any_open(ctx) || panel.history.is_some();
    let library = &app.synthesis.library;
    app.resources.phonemes.refresh(
        library.catalog_revision,
        &library.settings.phoneme_data,
        ctx,
    );
    panel.refresh(app);
    let size = (ctx.content_rect().size() - vec2(32., 40.))
        .min(vec2(1120., 650.))
        .max(vec2(232., 196.));
    let mut close = false;
    let mut open_settings = false;
    let modal = Modal::new(Id::new("resources"))
        .backdrop_color(Color32::from_black_alpha(105))
        .frame(Frame::new().fill(SURFACE).corner_radius(6))
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut area = child(ui, rect, "library");
            let invalid = panel.index.invalid_count();
            let top = toolbar::header(
                &mut area,
                &mut panel,
                invalid,
                &mut close,
                &mut open_settings,
            );
            let margin = (size.x * 0.08).clamp(16., 90.);
            let mut content = child(
                ui,
                Rect::from_min_max(
                    pos2(rect.left() + margin, top + 1.),
                    pos2(rect.right() - margin, rect.bottom() - 16.),
                ),
                "library-contents",
            );
            content.style_mut().spacing.scroll.floating = false;
            let pinned = size.y >= if panel.filtering { 530. } else { 320. }
                && (!panel.filtering || size.x >= 690.);
            if pinned {
                content.spacing_mut().item_spacing.y = 0.;
                content.set_width(content.available_width().max(1.));
                content.add_space(19.);
                let width = (content.available_width()
                    - content.spacing().scroll.allocated_width())
                .max(1.);
                content.allocate_ui_with_layout(
                    vec2(width, 0.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        toolbar::show(app, ui, &mut panel);
                    },
                );
                content.add_space(if size.x < 600. { 16. } else { 24. });
            }
            let mut scroll = ScrollArea::vertical()
                .id_salt("resources")
                .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysVisible)
                .auto_shrink([false, false]);
            if !panel.first || std::mem::take(&mut panel.reset_scroll) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            panel.first = true;
            let offset = scroll.show(&mut content, |ui| {
                if !pinned {
                    ui.set_width(ui.available_width().max(1.));
                    ui.add_space(19.);
                }
                ui.spacing_mut().item_spacing.y = 0.;
                if !pinned {
                    toolbar::show(app, ui, &mut panel);
                    ui.add_space(if ui.available_width() < 600. {
                        16.
                    } else {
                        24.
                    });
                }
                list(app, ui, &mut panel, &mut open_settings);
                if panel.scope == Scope::Invalid
                    && !app.synthesis.library.is_scanning()
                    && app.synthesis.instruments.scan_finished()
                {
                    app.resources.checked = true;
                }
            });
            if panel.reset_scroll {
                let mut state = offset.state;
                state.offset.y = 0.;
                state.store(ui.ctx(), offset.id);
                panel.reset_scroll = false;
            }
        });
    if modal.is_top_modal
        && !had_popup
        && !modal.any_popup_open
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        if !panel.query.is_empty() {
            panel.query.clear();
            panel.reset_scroll = true;
        } else {
            close = true;
        }
    }
    if open_settings {
        crate::ui::settings::open_resource_tab(app, ctx, panel.scope == Scope::Instruments);
        return;
    }
    if panel.history.is_some() && !close {
        card::versions(app, ctx, &mut panel);
    }
    if !close && !(panel.assigned && panel.return_to_track) {
        app.resources.panel = Some(panel);
    }
}

fn list(app: &mut App, ui: &mut Ui, panel: &mut Panel, open_settings: &mut bool) {
    let library = &app.synthesis.library;
    let instruments = &app.synthesis.instruments;
    let voices = panel.scope != Scope::Instruments;
    let players = panel.scope != Scope::Voices;
    let scanning = voices && library.is_scanning() || players && instruments.is_scanning();
    if let Some(error) = library
        .settings_error()
        .or(library.catalog_error().filter(|_| voices))
        .or(instruments.scan_error.as_deref().filter(|_| players))
    {
        ui.collapsing(t("查看原因"), |ui| error_label(ui, error));
        ui.add_space(12.);
    }
    let warnings = app
        .synthesis
        .library
        .catalog()
        .into_iter()
        .flat_map(|c| c.warnings.iter())
        .chain(app.synthesis.instruments.catalog.warnings.iter());
    let count = warnings.clone().count();
    if count > 0 {
        ui.collapsing(crate::lformat!("扫描提示（{}）", count), |ui| {
            for message in warnings {
                error_label(ui, message);
            }
        });
    }
    crate::ui::library_install::banner(app, ui);
    let rows = catalog::products(app, panel);
    if rows.is_empty() {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 12.;
            ui.add_space(30.);
            if scanning {
                ui.spinner();
            } else if !panel.query.is_empty() || panel.filters.active() {
                ui.weak(t("No matches"));
                if ui.button(t("清除搜索与筛选")).clicked() {
                    panel.query.clear();
                    panel.filters = Default::default();
                }
            } else if panel.scope == Scope::Invalid {
                ui.label(t("No invalid models"));
            } else if ui.button(t("资源目录设置")).clicked() {
                *open_settings = true;
            }
        });
    }
    for row in rows.iter() {
        card::show(app, ui, row, panel);
        ui.add_space(16.);
    }
}
