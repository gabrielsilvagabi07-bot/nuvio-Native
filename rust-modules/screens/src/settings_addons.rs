//! Settings > Addons — installed Nuvio addons and their per-addon enable switch.
//!
//! Ported from the authoritative fork's `screens/src/addons.rs` and adapted to this tree's
//! Settings family: a route `FormTable` (`FormTable::page`) over the shared `family` plumbing,
//! `plx_os::i18n` messages, and a `word::ADDONS` route word. The addon inventory and the write are
//! the two Nuvio shim functions the application crate publishes; this screen only lists what they
//! return and asks the app to flip a switch, so it keeps no store of its own.

use std::borrow::Cow;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use plx_machine::machine::{
    Canon, Cx, Delivery, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InstanceId, Key,
    LogicalState, Machine, MachineId, ScreenEvent,
};
use plx_machine::present::Provenance;
use plx_ui::form::{Form, FormId, FormSection, FormTable, RowKey, RowKind};
use plx_ui::frame::Budget;
use plx_ui::route_screen::RouteLayout;
use plx_ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy, Screen};
use plx_ui::table::Row;
use plx_ui::table_screen::{Header, TableScreen};
use plx_ui::Rect;

use super::super::registry::{AppFx, HomeRowsEdit, HomeRowsView, PreferenceCmd};
use super::super::family::{form_activate, form_focus, form_right_target, InnerHost, SettingsPage};

#[derive(Clone, PartialEq, Eq, Debug)]
enum AddonId {
    /// the pull-cloud action sits above the per-addon switches.
    Sync,
    Row(usize),
    SmartAudio,
    ExternalAudioLanguage,
    SourceFormat(usize),
    SourceTemplate,
    SourceSave,
    FilterMode(usize),
    FilterPattern,
    FilterImport,
    FilterSave,
    SourceColored,
    SourceGlass,
    HomeLimit,
    ImdbPoster,
    WatchedPoster,
    HomeRow(usize),
}

impl FormId for AddonId {
    fn key(&self) -> RowKey {
        const HOME_KEY_BASE: u32 = 1 << 29;
        RowKey(match self {
            AddonId::Sync => 0,
            AddonId::Row(i) => *i as u32 + 1,
            AddonId::SmartAudio => HOME_KEY_BASE - 38,
            AddonId::ExternalAudioLanguage => HOME_KEY_BASE - 1,
            AddonId::SourceFormat(index) => HOME_KEY_BASE - 10 - *index as u32,
            AddonId::SourceTemplate => HOME_KEY_BASE - 20,
            AddonId::SourceSave => HOME_KEY_BASE - 21,
            AddonId::FilterMode(index) => HOME_KEY_BASE - 30 - *index as u32,
            AddonId::FilterPattern => HOME_KEY_BASE - 33,
            AddonId::FilterImport => HOME_KEY_BASE - 34,
            AddonId::FilterSave => HOME_KEY_BASE - 35,
            AddonId::SourceColored => HOME_KEY_BASE - 36,
            AddonId::SourceGlass => HOME_KEY_BASE - 37,
            AddonId::ImdbPoster => HOME_KEY_BASE - 2,
            AddonId::WatchedPoster => HOME_KEY_BASE - 3,
            AddonId::HomeLimit => HOME_KEY_BASE,
            AddonId::HomeRow(i) => HOME_KEY_BASE + 1 + *i as u32,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum AddonAction {
    Sync,
    Toggle(usize),
    SourceFormat(usize),
    SourceTemplate,
    SourceSave,
    FilterMode(usize),
    FilterPattern,
    FilterImport,
    FilterSave,
    SourceColored,
    SourceGlass,
    HomeLimit,
    ImdbPoster,
    WatchedPoster,
    HomeToggle(usize),
    SmartAudio,
    ExternalAudioLanguage,
}

const FILTER_MODES: [&str; 3] = ["off", "require", "prefer"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceEditor { Template, Pattern, Import }

#[derive(Default)]
struct SourceDrafts<'a> {
    template: Option<&'a str>,
    pattern: Option<&'a str>,
    mode: Option<usize>,
    import: bool,
    sources_only: bool,
}

/// The pure builder over a supplied inventory, so a fit test can exercise the real form without
/// reading the shim's process-global registry.
fn addons_form(
    addons: &[(String, String, bool)],
    syncing: bool,
    home: Option<&HomeRowsView>,
    pending: bool,
    failed: bool,
    draft: SourceDrafts<'_>,
) -> Form<AddonId, AddonAction, SettingsPage> {
    let mut section = FormSection::new("");
    // an action row, not a toggle — there is no persistent on/off state to store.
    // The label is app-owned copy from the fork's own catalog, so it is localized like any other.
    section = section.item(
        AddonId::Sync,
        RowKind::Button,
        AddonAction::Sync,
        Row::new(if syncing {
            plx_os::i18n::msg::settings_addons_syncing()
        } else {
            plx_os::i18n::msg::settings_addons_sync()
        }),
    );
    for (i, (_key, name, enabled)) in addons.iter().enumerate() {
        section = section.item(
            AddonId::Row(i),
            RowKind::Toggle,
            AddonAction::Toggle(i),
            // The addon name is chosen by the user who installed it, not app-owned prose.
            Row::new(name).server_label().toggle(*enabled),
        );
    }
    let form = if draft.sources_only { Form::new() } else { Form::new().section(section) };
    let Some(home) = home else { return form };
    let limit = home.limit.map_or_else(
        || plx_os::i18n::msg::settings_home_rows_unlimited().into(),
        |limit| limit.to_string(),
    );
    let mut rows = FormSection::new(plx_os::i18n::msg::settings_home_rows_section()).item(
        AddonId::HomeLimit,
        RowKind::Button,
        AddonAction::HomeLimit,
        Row::new(plx_os::i18n::msg::settings_home_rows_limit())
            .value(limit)
            .detail(if failed {
                plx_os::i18n::msg::settings_home_rows_failed()
            } else {
                plx_os::i18n::msg::settings_home_rows_hint()
            }),
    ).disabled(pending);
    rows = rows.item(
        AddonId::ImdbPoster, RowKind::Toggle, AddonAction::ImdbPoster,
        Row::new(plx_os::i18n::msg::settings_home_imdb_poster()).toggle(home.imdb_poster),
    ).disabled(pending).item(
        AddonId::WatchedPoster, RowKind::Toggle, AddonAction::WatchedPoster,
        Row::new(plx_os::i18n::msg::settings_home_watched_poster()).toggle(home.watched_poster),
    ).disabled(pending);
    for (i, (_, name, visible)) in home.rows.iter().enumerate() {
        rows = rows.item(
            AddonId::HomeRow(i),
            RowKind::Toggle,
            AddonAction::HomeToggle(i),
            Row::new(name).server_label().toggle(*visible),
        ).disabled(pending);
    }
    let language = if home.external_audio_language.is_empty() {
        plx_os::i18n::msg::settings_external_audio_all()
    } else {
        plx_plex::plex::languages::label(&home.external_audio_language)
    };
    let audio = FormSection::new(plx_os::i18n::msg::widgets_tracks_external_audio()).item(
        AddonId::ExternalAudioLanguage,
        RowKind::Button,
        AddonAction::ExternalAudioLanguage,
        Row::new(plx_os::i18n::msg::settings_external_audio_language())
            .value(language)
            .detail(plx_os::i18n::msg::settings_external_audio_hint()),
    ).disabled(pending)
    .item(AddonId::SmartAudio, RowKind::Toggle, AddonAction::SmartAudio,
        Row::new(msg::settings_external_audio_smart()).toggle(home.smart_audio)
            .detail(msg::settings_external_audio_smart_hint())).disabled(pending);
    use plx_os::i18n::msg;
    let appearance = FormSection::new("")
        .item(AddonId::SourceColored, RowKind::Toggle, AddonAction::SourceColored,
            Row::new(msg::settings_sources_colored()).toggle(home.source_colored)).disabled(pending)
        .item(AddonId::SourceGlass, RowKind::Toggle, AddonAction::SourceGlass,
            Row::new(msg::settings_sources_glass()).toggle(home.source_glass)).disabled(pending);
    let mut filter = FormSection::new(msg::settings_sources_filter());
    for (index, label) in [msg::settings_sources_filter_off(), msg::settings_sources_filter_require(),
        msg::settings_sources_filter_prefer()].into_iter().enumerate()
    {
        let checked = draft.mode.map_or(home.source_filter_mode == FILTER_MODES[index], |mode| mode == index);
        filter = filter.item(AddonId::FilterMode(index), RowKind::Choice, AddonAction::FilterMode(index),
            Row::new(label).checked(checked)).disabled(pending);
    }
    let pattern = draft.pattern.unwrap_or(&home.source_filter_pattern);
    filter = filter.item(AddonId::FilterPattern, RowKind::Button, AddonAction::FilterPattern,
        Row::new(msg::settings_sources_filter_pattern()).value(if draft.import { &home.source_filter_pattern } else { pattern }).server_value()).disabled(pending)
        .item(AddonId::FilterImport, RowKind::Button, AddonAction::FilterImport,
            Row::new(msg::settings_sources_filter_import()).value(if draft.import { pattern } else { "JSON" }).server_value()).disabled(pending)
        .item(AddonId::FilterSave, RowKind::Button, AddonAction::FilterSave,
            Row::new(msg::settings_sources_filter_save()).detail(msg::settings_sources_filter_hint())).disabled(pending);
    let mut format = FormSection::new(msg::settings_sources_formatter());
    for (index, (mode, label, detail)) in [
        ("native", "Visual Native", "Dublado PT-BR, instantâneas, qualidade e seeds"),
        ("addon", msg::settings_sources_addon(), msg::settings_sources_addon_hint()),
        ("custom", msg::settings_sources_custom(), msg::settings_sources_custom_hint()),
        ("quality","Visual Native · Qualidade","Maior resolução primeiro"),
        ("instant","Visual Native · Instantâneas","Priorizar fontes em cache"),
        ("seeds","Visual Native · Seeds","Priorizar a maior quantidade de seeds"),
    ].iter().enumerate() {
        format = format.item(AddonId::SourceFormat(index), RowKind::Choice,
            AddonAction::SourceFormat(index), Row::new(*label).detail(*detail)
                .checked(home.source_formatter == *mode)).disabled(pending);
    }
    format = format.item(AddonId::SourceTemplate, RowKind::Button, AddonAction::SourceTemplate,
        Row::new(msg::settings_sources_edit()).value(draft.template.unwrap_or(&home.source_template))
            .server_value()).disabled(pending)
        .item(AddonId::SourceSave, RowKind::Button, AddonAction::SourceSave,
            Row::new(msg::settings_sources_save())).disabled(pending)
        .note(msg::settings_sources_fields())
        .note(r#"{"name":"{quality} · {videoCodec}","description":"{description}\n{size} · {addon}"}"#);
    if failed {
        format = format.note(msg::settings_sources_error());
    }
    if draft.sources_only {
        form.section(appearance).section(filter).section(format)
    } else {
        form.section(format).section(audio).section(rows)
    }
}

struct AddonsState {
    sel: RowKey,
    addons: Vec<(String, String, bool)>,
    /// transient label state for the Sync action. Never persisted.
    syncing: bool,
    home: Option<HomeRowsView>,
    home_pending: bool,
    home_failed: bool,
    template_draft: Option<plx_ui::text_buffer::TextBuffer>,
    editor: Option<SourceEditor>,
    filter_draft: Option<plx_ui::text_buffer::TextBuffer>,
    filter_mode: Option<usize>,
    filter_import: bool,
}

impl LogicalState for AddonsState {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0);
        w.u32(self.addons.len() as u32);
        for (k, n, e) in &self.addons {
            w.str(k);
            w.str(n);
            w.bool(*e);
        }
        w.bool(self.syncing);
        w.bool(self.home_pending);
        w.bool(self.home_failed);
        w.u8(self.editor.map_or(0, |editor| editor as u8 + 1));
        w.str(self.filter_draft.as_ref().map_or("", |draft| draft.text()));
        w.u32(self.filter_mode.map_or(u32::MAX, |mode| mode as u32));
        w.bool(self.filter_import);
        w.str(self.template_draft.as_ref().map_or("", |draft| draft.text()));
        if let Some(home) = &self.home {
            w.bool(true);
            w.str(&home.source_formatter);
            w.str(&home.source_template);
            w.str(&home.source_filter_mode);
            w.str(&home.source_filter_pattern);
            w.bool(home.source_colored);
            w.bool(home.source_glass);
            w.bool(home.smart_audio);
            w.str(&home.external_audio_language);
            w.u32(home.limit.map_or(u32::MAX, |limit| limit as u32));
            w.u32(home.rows.len() as u32);
            for (key, title, visible) in &home.rows {
                w.str(key);
                w.str(title);
                w.bool(*visible);
            }
        } else {
            w.bool(false);
        }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("addons sel={} count={} syncing={}", self.sel.0, self.addons.len(), self.syncing));
    }
}

pub struct AddonsPage {
    entry: EntryId,
    sources_only: bool,
    form: FormTable<AddonId, AddonAction, SettingsPage>,
    state: AddonsState,
    /// remaining frame time for the transient "Syncing…" label. No wall clock,
    /// no IO — the screen only counts the `dt` the frame pump already gives it.
    sync_left: Option<Duration>,
    home_reply: Option<Receiver<Option<HomeRowsView>>>,
    filter_save_pending: bool,
}

impl AddonsPage {
    pub fn new(entry: EntryId) -> Self {
        Self::with_scope(entry, false)
    }

    pub fn new_sources(entry: EntryId) -> Self {
        Self::with_scope(entry, true)
    }

    fn with_scope(entry: EntryId, sources_only: bool) -> Self {
        let addons = plx_plex::plex::nuvio::installed_addons();
        let mut page = Self {
            entry,
            sources_only,
            form: FormTable::page(super::super::registry::BAND),
            state: AddonsState {
                sel: RowKey(0), addons, syncing: false, home: None, home_pending: false, home_failed: false, template_draft: None, editor: None, filter_draft: None, filter_mode: None, filter_import: false,
            },
            sync_left: None,
            home_reply: None,
            filter_save_pending: false,
        };
        page.rebuild(None);
        page
    }

    fn rebuild(&mut self, keep: Option<AddonId>) {
        self.state.addons = plx_plex::plex::nuvio::installed_addons();
        self.form.set(addons_form(
            &self.state.addons, self.state.syncing, self.state.home.as_ref(),
            self.state.home_pending, self.state.home_failed,
            SourceDrafts {
                template: self.state.template_draft.as_ref().map(|draft| draft.text()),
                pattern: self.state.filter_draft.as_ref().map(|draft| draft.text()),
                mode: self.state.filter_mode,
                import: self.state.filter_import,
                sources_only: self.sources_only,
            },
        ), keep.as_ref());
        self.state.sel = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(RowKey(0), |k| k);
    }

    fn request_home_rows(&mut self, edit: Option<HomeRowsEdit>, fx: &mut Effects<'_, InnerHost>) {
        if self.home_reply.is_some() {
            return;
        }
        self.filter_save_pending = matches!(edit, Some(HomeRowsEdit::SourceFilter { .. }));
        let (reply, receipt) = mpsc::channel();
        self.home_reply = Some(receipt);
        self.state.home_pending = true;
        self.state.home_failed = false;
        self.rebuild(self.form.selected_id().cloned());
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::HomeRows { edit, reply })));
        fx.invalidate(Provenance::Input);
    }

    fn poll_home_rows(&mut self, fx: &mut Effects<'_, InnerHost>) {
        let Some(receipt) = &self.home_reply else { return };
        match receipt.try_recv() {
            Ok(Some(home)) => {
                let initial = self.state.home.is_none();
                self.state.home = Some(home);
                if self.filter_save_pending {
                    self.state.filter_draft = None;
                    self.state.filter_import = false;
                    self.state.filter_mode = None;
                }
                if initial && self.sources_only {
                    self.rebuild(Some(AddonId::SourceColored));
                    fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                        focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: AddonId::SourceColored.key().0 }),
                    }))));
                }
            }
            Ok(None) | Err(TryRecvError::Disconnected) => self.state.home_failed = true,
            Err(TryRecvError::Empty) => return,
        }
        self.home_reply = None;
        self.filter_save_pending = false;
        self.state.home_pending = false;
        self.rebuild(self.form.selected_id().cloned());
        fx.invalidate(Provenance::Landing(MachineId::Instance(InstanceId(0))));
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(
            Header::new(RouteLayout::screen(), Some(plx_os::i18n::msg::settings_title()),
                if self.sources_only { plx_os::i18n::msg::settings_sources_title() } else { plx_os::i18n::msg::settings_addons_title() },
                if self.sources_only { "" } else { plx_os::i18n::msg::settings_addons_detail() }),
            &self.form.table, GroupId(0), self.entry,
        ).keyed(&self.form)
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        match form_activate(&self.form, key, fx) {
            Some(AddonAction::Sync) => {
                // the worker does the account read; the screen only flips a
                // transient label and never performs IO in `step`.
                if !self.state.syncing && plx_plex::plex::nuvio::sync_addons() {
                    self.state.syncing = true;
                    self.sync_left = Some(Duration::from_secs(4));
                    self.rebuild(Some(AddonId::Sync));
                    fx.invalidate(Provenance::Input);
                }
            }
            Some(AddonAction::Toggle(i)) => {
                if i < self.state.addons.len() {
                    let (k, _name, enabled) = &self.state.addons[i];
                    let _ = plx_plex::plex::nuvio::set_addon_enabled(k.clone(), !*enabled);
                    let keep = self.form.selected_id().cloned();
                    self.rebuild(keep);
                    fx.invalidate(Provenance::Input);
                }
            }
            Some(AddonAction::SourceFormat(index)) => {
                if let Some(home) = &self.state.home {
                    let mode = ["native", "addon", "custom", "quality", "instant", "seeds"].get(index).copied().unwrap_or("native");
                    self.request_home_rows(Some(HomeRowsEdit::SourceFormatter {
                        mode: mode.into(), template: home.source_template.clone(),
                    }), fx);
                }
            }
            Some(AddonAction::SourceTemplate) => {
                if let Some(home) = &self.state.home {
                    self.state.template_draft.get_or_insert_with(||
                        plx_ui::text_buffer::TextBuffer::new(home.source_template.clone(), home.source_template.len()));
                    self.state.editor = Some(SourceEditor::Template);
                    fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up: true }));
                    self.rebuild(Some(AddonId::SourceTemplate));
                    fx.invalidate(Provenance::Input);
                }
            }
            Some(AddonAction::SourceSave) => {
                if let Some(home) = &self.state.home {
                    let template = self.state.template_draft.as_ref()
                        .map_or_else(|| home.source_template.clone(), |draft| draft.text().to_owned());
                    self.request_home_rows(Some(HomeRowsEdit::SourceFormatter {
                        mode: "custom".into(), template,
                    }), fx);
                }
            }
            Some(AddonAction::FilterMode(mode)) => {
                self.state.filter_mode = Some(mode);
                self.rebuild(Some(AddonId::FilterMode(mode)));
                fx.invalidate(Provenance::Input);
            }
            Some(action @ (AddonAction::FilterPattern | AddonAction::FilterImport)) => {
                let importing = action == AddonAction::FilterImport;
                if let Some(home) = &self.state.home {
                    let value = if importing { "" } else { &home.source_filter_pattern };
                    if self.state.filter_import != importing || self.state.filter_draft.is_none() {
                        self.state.filter_draft = Some(plx_ui::text_buffer::TextBuffer::new(value.into(), value.len()));
                    }
                    self.state.filter_import = importing;
                    self.state.editor = Some(if importing { SourceEditor::Import } else { SourceEditor::Pattern });
                    fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up: true }));
                    fx.invalidate(Provenance::Input);
                }
            }
            Some(AddonAction::FilterSave) => {
                if let Some(home) = &self.state.home {
                    let mode = if self.state.filter_import { "import" } else {
                        self.state.filter_mode.map_or(home.source_filter_mode.as_str(), |mode| FILTER_MODES[mode])
                    };
                    let pattern = self.state.filter_draft.as_ref()
                        .map_or(home.source_filter_pattern.as_str(), |draft| draft.text());
                    self.request_home_rows(Some(HomeRowsEdit::SourceFilter { mode: mode.into(), pattern: pattern.into() }), fx);
                }
            }
            Some(action @ (AddonAction::SourceColored | AddonAction::SourceGlass)) => {
                if let Some(home) = &self.state.home {
                    self.request_home_rows(Some(HomeRowsEdit::SourceAppearance {
                        colored: home.source_colored ^ (action == AddonAction::SourceColored),
                        glass: home.source_glass ^ (action == AddonAction::SourceGlass),
                    }), fx);
                }
            }
            Some(AddonAction::SmartAudio) => {
                if let Some(home) = &self.state.home {
                    self.request_home_rows(Some(HomeRowsEdit::SmartAudio(!home.smart_audio)), fx);
                }
            }
            Some(AddonAction::ExternalAudioLanguage) => {
                if let Some(home) = &self.state.home {
                    const LANGUAGES: &[&str] = &["", "pt", "en", "es", "fr", "it", "de", "ja", "ko", "zh", "hi", "ru", "ar"];
                    let next = LANGUAGES.iter().position(|code| *code == home.external_audio_language)
                        .map_or(0, |i| (i + 1) % LANGUAGES.len());
                    self.request_home_rows(Some(HomeRowsEdit::ExternalAudioLanguage(LANGUAGES[next].into())), fx);
                }
            }
            Some(action @ (AddonAction::ImdbPoster | AddonAction::WatchedPoster)) => {
                if let Some(home) = &self.state.home {
                    self.request_home_rows(Some(HomeRowsEdit::PosterBadges {
                        imdb: home.imdb_poster ^ (action == AddonAction::ImdbPoster),
                        watched: home.watched_poster ^ (action == AddonAction::WatchedPoster),
                    }), fx);
                }
            }
            Some(AddonAction::HomeLimit) => {
                if let Some(home) = &self.state.home {
                    self.request_home_rows(Some(HomeRowsEdit::Limit(next_limit(home.limit))), fx);
                }
            }
            Some(AddonAction::HomeToggle(i)) => {
                if let Some((key, _, visible)) = self.state.home.as_ref().and_then(|home| home.rows.get(i)) {
                    self.request_home_rows(Some(HomeRowsEdit::Visibility {
                        key: key.clone(), visible: !visible,
                    }), fx);
                }
            }
            None => {}
        }
    }
}

fn next_limit(limit: Option<usize>) -> Option<usize> {
    const STEPS: [usize; 7] = [0, 4, 8, 12, 16, 24, 32];
    match limit {
        None => STEPS.first().copied(),
        Some(limit) => STEPS.into_iter().find(|&step| step > limit),
    }
}

impl Machine<InnerHost> for AddonsPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        if let Some(editor) = self.state.editor {
            use plx_machine::machine::{InputKind, TextEdit, Edge};
            if let ScreenEvent::Input(input) = ev {
                let edit = match &input.kind {
                    InputKind::Text(edit) => Some(edit.clone()),
                    InputKind::Key { key: Key::Left, edge, .. } if *edge != Edge::Up => Some(TextEdit::Left),
                    InputKind::Key { key: Key::Right, edge, .. } if *edge != Edge::Up => Some(TextEdit::Right),
                    InputKind::Key { sym, edge, .. } if *edge != Edge::Up && *sym == plx_ui::consts::SDLK_BACKSPACE => Some(TextEdit::Backspace),
                    InputKind::Key { sym, edge, .. } if *edge != Edge::Up && *sym == plx_ui::consts::SDLK_CLEAR => Some(TextEdit::Clear),
                    _ => None,
                };
                if let Some(edit) = edit {
                    let draft = match editor {
                        SourceEditor::Template => &mut self.state.template_draft,
                        SourceEditor::Pattern | SourceEditor::Import => &mut self.state.filter_draft,
                    };
                    if let Some(draft) = draft {
                        let mut next = draft.clone();
                        next.edit(&edit);
                        if next.text().len() <= 4096 { *draft = next; }
                    }
                    self.rebuild(Some(match editor {
                        SourceEditor::Template => AddonId::SourceTemplate,
                        SourceEditor::Pattern => AddonId::FilterPattern,
                        SourceEditor::Import => AddonId::FilterImport,
                    }));
                    fx.invalidate(Provenance::Input);
                    return Handled::Yes;
                }
                if matches!(&input.kind, InputKind::SystemKeyboard(false)
                    | InputKind::Key { key: Key::Back | Key::Ok, edge: Edge::Down, .. }) {
                    self.state.editor = None;
                    fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up: false }));
                    self.rebuild(Some(if editor == SourceEditor::Template { AddonId::SourceSave } else { AddonId::FilterSave }));
                    fx.invalidate(Provenance::Input);
                    return Handled::Yes;
                }
            }
        }
        match ev {
            ScreenEvent::Mount => {
                self.request_home_rows(None, fx);
                fx.push(Fx::Deliver(
                    MachineId::Instance(InstanceId(0)),
                    Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                        focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.sel.0 }),
                    })),
                ));
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                self.poll_home_rows(fx);
                if let Some(left) = self.sync_left {
                    let left = left.saturating_sub(Duration::from_secs_f32(t.dt().max(0.0)));
                    self.sync_left = (!left.is_zero()).then_some(left);
                    if self.sync_left.is_none() {
                        self.state.syncing = false;
                        self.rebuild(self.form.selected_id().cloned());
                        self.request_home_rows(None, fx);
                    }
                }
                self.form.table.update(t.dt(), RouteLayout::screen().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                if let Some(key) = self.form.key_at(self.form.table.sel.max(0) as usize) { self.state.sel = key; }
                Handled::Yes
            }
            ScreenEvent::Activate(key) => { self.activate(*key, fx); Handled::Yes }
            ScreenEvent::Input(plx_machine::machine::InputEvent { kind: plx_machine::machine::InputKind::Key {
                key: Key::Right, at_edge: true, .. }, .. }) => {
                if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) {
                    self.activate(key, fx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

plx_ui::focusable_via_view!(AddonsPage, InnerHost, view);

impl Screen<InnerHost> for AddonsPage {
    fn name(&self) -> &'static str {
        if self.sources_only { super::super::registry::word::NUVIO_SOURCES } else { super::super::registry::word::ADDONS }
    }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(plx_os::i18n::msg::settings_title())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        plx_ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plx_os::i18n::{language_on_this_thread_for_test, SHIPPED};

    /// The real builder over a representative inventory fits in every shipped language. Addon
    /// names are user text (`server_label`), so only the app-owned strings are under test.
    #[test]
    fn addons_form_fits_in_every_language() {
        let addons = vec![
            ("com.example.long".into(), "A sample add-on with a name chosen by its author".into(), true),
            ("com.example.short".into(), "Short".into(), false),
        ];
        let mut out = Vec::new();
        for language in SHIPPED {
            let _guard = language_on_this_thread_for_test(language);
            let mut form: FormTable<AddonId, AddonAction, SettingsPage> = FormTable::page(crate::registry::BAND);
            let home = HomeRowsView {
                imdb_poster: true,
                watched_poster: true,
                source_formatter: "native".into(),
                source_template: String::new(),
                source_filter_mode: "off".into(),
                source_filter_pattern: String::new(),
                source_colored: true,
                source_glass: true,
                smart_audio: false,
                external_audio_language: String::new(),
                limit: None,
                rows: vec![("catalog".into(), "A catalog title".into(), true)],
            };
            for failed in [false, true] {
                form.set(addons_form(&addons, false, Some(&home), false, failed, SourceDrafts::default()), None);
                out.extend(form.table.app_fit_failures(RouteLayout::screen().sectioned_table().w, language.tag()));
            }
        }
        plx_ui::table::assert_no_fit_failures(&out);
    }

    #[test]
    fn home_limit_cycles_through_presets_and_returns_to_all() {
        let mut limit = None;
        for expected in [Some(0), Some(4), Some(8), Some(12), Some(16), Some(24), Some(32), None] {
            limit = next_limit(limit);
            assert_eq!(limit, expected);
        }
    }

    /// The builder assigns one keyed, toggleable row per installed addon, in inventory order.
    #[test]
    fn addons_form_lists_every_addon_as_a_toggle() {
        let addons = vec![
            ("a".into(), "Alpha".into(), true),
            ("b".into(), "Beta".into(), false),
        ];
        let form = addons_form(&addons, false, None, false, false, SourceDrafts::default());
        let mut table: FormTable<AddonId, AddonAction, SettingsPage> = FormTable::page(crate::registry::BAND);
        table.set(form, None);
        // row 0 is the Sync action, the addon toggles follow it.
        assert_eq!(table.table.n_rows(), 3);
        assert_eq!(table.key_at(0).unwrap().0, 0);
        assert_eq!(table.key_at(1).unwrap().0, 1);
        assert_eq!(table.key_at(2).unwrap().0, 2);
        assert_eq!(table.binding_at(0).unwrap().kind, RowKind::Button);
        assert_eq!(table.binding_at(1).unwrap().kind, RowKind::Toggle);
        assert_eq!(table.binding_at(2).unwrap().kind, RowKind::Toggle);
    }
}
