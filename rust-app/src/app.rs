use crate::{
    core::{self, Batch, Kind, Match, Media, Operation, Scan},
    desktop, diagnostics, filename_diff,
    providers::Providers,
    settings::{MediaLocation, Paths, Settings},
    theme::{self, GREEN, MUTED, YELLOW},
};
use anyhow::Result;
use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Row {
    item: Media,
    group: Option<String>,
    checked: bool,
    selected: bool,
    error: Option<String>,
}
impl Row {
    fn new(item: Media) -> Self {
        let group = core::show_key(&item);
        Self {
            group,
            checked: false,
            selected: false,
            error: item.parsing_warning.clone(),
            item,
        }
    }
    fn status(&self) -> &'static str {
        if self.error.is_some() {
            "Skipped"
        } else if self.item.proposed.is_empty() {
            "Needs match"
        } else if self.item.proposed == self.item.name() {
            "Unchanged"
        } else {
            "Ready"
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Show,
    Selected,
    File,
}
#[derive(Clone, Copy, PartialEq)]
enum SettingsPage {
    General,
    Locations,
    Matching,
    About,
}

#[derive(Clone, Debug, PartialEq)]
enum LocationState {
    Scanning,
    Available { files: usize, warnings: usize },
    Unavailable(String),
}
impl LocationState {
    fn label(&self) -> &'static str {
        match self {
            Self::Scanning => "Scanning",
            Self::Available { warnings, .. } => {
                if *warnings == 0 {
                    "Available"
                } else {
                    "Scan warnings"
                }
            }
            Self::Unavailable(_) => "Unavailable",
        }
    }
    fn details(&self) -> String {
        match self {
            Self::Scanning => "Scanning this location in the background.".into(),
            Self::Available { files, warnings } => format!(
                "Latest scan: {files} media files, {warnings} warnings. Select the location to refresh."
            ),
            Self::Unavailable(error) => {
                format!("Latest scan failed: {error}\nReconnect the share and choose Retry.")
            }
        }
    }
}
#[derive(Clone, Copy)]
enum FileAction {
    Search,
    Adjust,
    ToggleChecked,
    OpenFolder,
}

#[derive(Clone)]
struct Remembered {
    matches: Vec<Match>,
    selected: Option<usize>,
    query: String,
}
struct Review {
    items: Vec<Media>,
    operations: Vec<Operation>,
}
enum Event {
    Scanned(Scan),
    LocationFolder(Option<PathBuf>),
    Matches(Kind, String, Vec<Match>),
    Prepared(Batch),
    Review(Review),
    Renamed(usize),
    Undone(usize),
    Folder(Option<PathBuf>),
    FolderOpened,
}
type JobResult = std::result::Result<Event, String>;

pub struct MediaApp {
    paths: Paths,
    settings: Settings,
    saved_token: String,
    saved_settings: Settings,
    editing_location: Option<String>,
    location_name: String,
    location_path: String,
    location_recursive: bool,
    token_changed: Option<Instant>,
    show_token: bool,
    rows: Vec<Row>,
    active: Option<usize>,
    folder: String,
    recursive: bool,
    kind: Kind,
    query: String,
    year: String,
    season: u32,
    episode: u32,
    filename: String,
    matches: Vec<Match>,
    result_kind: Option<Kind>,
    selected_match: Option<usize>,
    remembered: HashMap<String, Remembered>,
    scope: Scope,
    collection: Option<String>,
    status_filter: String,
    collections: Vec<(String, String)>,
    provider: Arc<Mutex<Providers>>,
    receiver: Option<mpsc::Receiver<JobResult>>,
    status: String,
    error: bool,
    review: Option<Review>,
    confirm_undo: bool,
    show_settings: bool,
    settings_page: SettingsPage,
    show_adjust: bool,
    show_match_details: bool,
    show_skips: bool,
    show_scope: bool,
    show_errors: bool,
    errors: VecDeque<diagnostics::Entry>,
    operation: String,
    scan_warnings: Vec<String>,
    after_scan: Option<String>,
    location_states: HashMap<String, LocationState>,
    pending_scan: Option<String>,
    last_rename: Option<usize>,
    smoke: bool,
    started: Instant,
    screenshot_requested: bool,
    preview_rect: egui::Rect,
    rename_rect: egui::Rect,
    table_layout: (f32, f32),
}

impl MediaApp {
    pub fn new(ctx: &egui::Context, paths: Paths, smoke: bool) -> Self {
        theme::apply(ctx);
        let loaded = paths.load();
        let load_error = loaded.as_ref().err().map(|e| format!("{e:#}"));
        let settings = loaded.unwrap_or_default();
        let mut app = Self {
            saved_token: settings.tmdb_token.clone(),
            saved_settings: settings.clone(),
            editing_location: None,
            location_name: String::new(),
            location_path: String::new(),
            location_recursive: true,
            settings,
            paths,
            token_changed: None,
            show_token: false,
            rows: vec![],
            active: None,
            folder: String::new(),
            recursive: true,
            kind: Kind::Movie,
            query: String::new(),
            year: String::new(),
            season: 1,
            episode: 1,
            filename: String::new(),
            matches: vec![],
            result_kind: None,
            selected_match: None,
            remembered: HashMap::new(),
            scope: Scope::Show,
            collection: None,
            status_filter: "All statuses".into(),
            collections: vec![],
            provider: Arc::new(Mutex::new(
                Providers::new().expect("Cannot initialize HTTPS client"),
            )),
            receiver: None,
            status: load_error.clone().unwrap_or_else(|| {
                "Choose a folder to begin. Files stay in place until you confirm a rename.".into()
            }),
            error: load_error.is_some(),
            review: None,
            confirm_undo: false,
            show_settings: false,
            settings_page: SettingsPage::General,
            show_adjust: false,
            show_match_details: false,
            show_skips: false,
            show_scope: false,
            show_errors: false,
            errors: VecDeque::new(),
            operation: "Startup".into(),
            scan_warnings: vec![],
            after_scan: None,
            location_states: HashMap::new(),
            pending_scan: None,
            last_rename: None,
            smoke,
            started: Instant::now(),
            screenshot_requested: false,
            preview_rect: egui::Rect::NOTHING,
            rename_rect: egui::Rect::NOTHING,
            table_layout: (0.0, 0.0),
        };
        if let Some(error) = load_error {
            app.fail(error);
        }
        if smoke {
            app.load_demo();
            if let Ok(scale) = std::env::var("SIGNALSORT_SMOKE_SCALE")
                && let Ok(scale) = scale.parse::<f32>()
                && (0.8..=1.6).contains(&scale)
            {
                ctx.set_zoom_factor(scale);
            }
            match std::env::var("SIGNALSORT_SMOKE_VIEW").as_deref() {
                Ok("skipped") => {
                    app.filter_skipped();
                }
                Ok("skipped-correction") => {
                    app.filter_skipped();
                    if let Some(i) = app.active {
                        app.file_action(ctx, i, FileAction::Adjust);
                    }
                }
                Ok("complete") => {
                    let items: Vec<_> = app
                        .rows
                        .iter()
                        .filter(|r| r.checked)
                        .map(|r| r.item.clone())
                        .collect();
                    let n = app.paths.store.apply(&items).unwrap();
                    app.last_rename = Some(n);
                    app.after_scan = Some("Rename complete. Undo is available.".into());
                    app.receive_scan(core::scan(&PathBuf::from(&app.folder), false).unwrap());
                }
                Ok("unavailable") => {
                    app.location_name = "NAS TV".into();
                    app.location_path = PathBuf::from(&app.folder)
                        .join("offline-share")
                        .display()
                        .to_string();
                    app.save_location();
                    let id = app.editing_location.clone().unwrap();
                    app.use_location(ctx, &id);
                }
                Ok("review") => {
                    let items: Vec<_> = app
                        .rows
                        .iter()
                        .filter(|r| r.checked)
                        .map(|r| r.item.clone())
                        .collect();
                    let operations = app.paths.store.validate(&items).unwrap();
                    app.review = Some(Review { items, operations });
                }
                Ok("scope") => {
                    app.status_filter = "Ready".into();
                    app.show_scope = true;
                }
                Ok("errors") => {
                    app.operation = "Demonstration: renaming a network-share file".into();
                    app.fail("Rename stopped after 1 of 3 files completed.\nFailed: /demo/share/Show.S01E02.mkv -> /demo/share/Show - S01E02 - Second.mkv\nOperation not permitted (os error 1).\nUse Undo last batch before retrying. Recovery record: /demo/history/batch.json");
                    app.show_errors = true;
                }
                Ok("locations") => {
                    app.location_name = "NAS TV".into();
                    app.location_path = "/mnt/nas/TV".into();
                    app.save_location();
                    app.settings_page = SettingsPage::Locations;
                    app.show_settings = true;
                }
                Ok("settings") => {
                    app.show_settings = true;
                }
                Ok("matching") => {
                    app.settings_page = SettingsPage::Matching;
                    app.show_settings = true;
                }
                Ok("about") => {
                    app.settings_page = SettingsPage::About;
                    app.show_settings = true;
                }
                Ok("adjust") => {
                    app.show_adjust = true;
                }
                Ok("details") => {
                    app.show_match_details = true;
                }
                Ok("empty") => {
                    app.rows.clear();
                    app.active = None;
                    app.clear_results();
                    app.errors.clear();
                    app.message("Choose a folder to begin.");
                }
                _ => {}
            }
        }
        if !smoke
            && !app.error
            && let Some(id) = app.settings.last_location.clone()
        {
            app.use_location(ctx, &id);
        }
        app
    }
    fn busy(&self) -> bool {
        self.receiver.is_some()
    }
    fn message(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.error = false;
    }
    fn fail(&mut self, error: impl Into<String>) {
        let details = diagnostics::redact(
            &error.into(),
            &[&self.settings.tmdb_token, &self.saved_token],
        );
        self.status = diagnostics::record(&mut self.errors, self.operation.clone(), details);
        self.error = true;
    }
    fn spawn(
        &mut self,
        ctx: &egui::Context,
        message: String,
        task: impl FnOnce() -> Result<Event> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.operation = message.clone();
        self.message(message);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task))
                .map_err(|_| "Background operation ended unexpectedly. Undo can recover an interrupted rename batch.".to_owned())
                .and_then(|r| r.map_err(|e| format!("{e:#}")));
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let event = self.receiver.as_ref().and_then(|r| match r.try_recv() {
            Ok(event) => Some(event),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                "Background operation disconnected. Rescan or use Undo to recover.".into(),
            )),
        });
        let Some(event) = event else {
            return;
        };
        self.receiver = None;
        if let Some(path) = self.pending_scan.take() {
            let state = match &event {
                Ok(Event::Scanned(scan)) => LocationState::Available {
                    files: scan.items.len(),
                    warnings: scan.warnings.len(),
                },
                Err(error) => {
                    self.after_scan = None;
                    LocationState::Unavailable(diagnostics::redact(
                        error,
                        &[&self.settings.tmdb_token, &self.saved_token],
                    ))
                }
                _ => LocationState::Unavailable(
                    "Scan ended without a file list. Retry the location.".into(),
                ),
            };
            self.location_states.insert(path, state);
        }
        match event {
            Err(e) => self.fail(e),
            Ok(Event::Folder(Some(path))) => {
                self.folder = path.to_string_lossy().into_owned();
                self.start_scan(ctx);
            }
            Ok(Event::Folder(None)) => self.message("Folder selection canceled."),
            Ok(Event::LocationFolder(Some(path))) => {
                self.location_path = path.to_string_lossy().into_owned();
            }
            Ok(Event::LocationFolder(None)) => {}
            Ok(Event::FolderOpened) => self.message("Opened the containing folder."),
            Ok(Event::Scanned(scan)) => self.receive_scan(scan),
            Ok(Event::Matches(kind, query, matches)) => {
                self.matches = matches;
                self.result_kind = Some(kind);
                self.selected_match = None;
                self.query = query;
                self.remember_choice();
                self.message(if self.matches.is_empty() {
                    "No results. Try a shorter title or different spelling.".into()
                } else {
                    format!(
                        "{} results. Choose the correct listing, then build previews.",
                        self.matches.len()
                    )
                });
            }
            Ok(Event::Prepared(batch)) => self.receive_batch(batch),
            Ok(Event::Review(review)) => {
                if review.operations.is_empty() {
                    self.message("No checked filenames need changing.");
                } else {
                    self.review = Some(review);
                }
            }
            Ok(Event::Renamed(n)) => {
                self.last_rename = (n > 0).then_some(n);
                self.after_scan =
                    Some("Rename complete. Undo last batch can restore the original names.".into());
                self.start_scan(ctx);
            }
            Ok(Event::Undone(n)) => {
                self.last_rename = None;
                self.after_scan = Some(format!("Restored {n} filenames."));
                self.start_scan(ctx);
            }
        }
    }
    fn receive_scan(&mut self, scan: Scan) {
        for warning in &scan.warnings {
            let details =
                diagnostics::redact(warning, &[&self.settings.tmdb_token, &self.saved_token]);
            diagnostics::record(&mut self.errors, "Scan warning".into(), details);
        }
        self.scan_warnings = scan.warnings;
        self.rows = scan.items.into_iter().map(Row::new).collect();
        self.rebuild_collections();
        self.active = None;
        self.collection = None;
        self.status_filter = "All statuses".into();
        self.clear_results();
        if !self.rows.is_empty() {
            self.select(0, false, false);
        }
        let message = self.after_scan.take().unwrap_or_else(|| {
            format!(
                "{} media files found. Double-click a file to search its title.",
                self.rows.len()
            )
        });
        self.message(message);
        if !self.scan_warnings.is_empty() {
            self.status.push_str(&format!(
                " {} paths could not be read; see Tools > Skipped files / scan details.",
                self.scan_warnings.len()
            ));
        }
    }
    fn start_scan(&mut self, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        if self.folder.trim().is_empty() {
            self.fail("Choose or enter a media folder first.");
            return;
        }
        let mut folder = self.folder.clone();
        if (folder == "~" || folder.starts_with("~/"))
            && let Some(home) = dirs::home_dir()
        {
            folder = home
                .join(folder.trim_start_matches('~').trim_start_matches('/'))
                .to_string_lossy()
                .into_owned();
        }
        let recursive = self.recursive;
        self.pending_scan = Some(self.folder.clone());
        self.location_states
            .insert(self.folder.clone(), LocationState::Scanning);
        // Never leave another location's rows actionable after a failed scan.
        self.rows.clear();
        self.active = None;
        self.collections.clear();
        self.scan_warnings.clear();
        self.clear_results();
        self.spawn(ctx, "Scanning media files…".into(), move || {
            Ok(Event::Scanned(core::scan(
                &PathBuf::from(folder),
                recursive,
            )?))
        });
    }
    fn clear_results(&mut self) {
        self.matches.clear();
        self.selected_match = None;
        self.result_kind = None;
    }
    fn remember_choice(&mut self) {
        if self.result_kind != Some(Kind::Tv) {
            return;
        }
        if let Some(key) = self.active.and_then(|i| self.rows[i].group.clone()) {
            self.remembered.insert(
                key,
                Remembered {
                    matches: self.matches.clone(),
                    selected: self.selected_match,
                    query: self.query.clone(),
                },
            );
        }
    }
    fn select(&mut self, index: usize, control: bool, shift: bool) {
        self.remember_choice();
        if shift {
            let anchor = self.active.unwrap_or(index);
            for i in anchor.min(index)..=anchor.max(index) {
                if self.visible(i) {
                    self.rows[i].selected = true;
                }
            }
        } else if control {
            self.rows[index].selected = !self.rows[index].selected;
        } else {
            for row in &mut self.rows {
                row.selected = false;
            }
            self.rows[index].selected = true;
        }
        let preserve = self.scope == Scope::Selected
            && self.kind == Kind::Tv
            && self.rows[index].item.kind == Kind::Tv
            && !self.matches.is_empty();
        self.active = Some(index);
        let item = &self.rows[index].item;
        self.kind = item.kind;
        self.year = item.year.clone();
        self.season = item.season.unwrap_or(1);
        self.episode = item.episode.unwrap_or(1);
        self.filename = item.proposed.clone();
        if !preserve {
            self.query = item.query.clone();
            let remembered = self.rows[index]
                .group
                .as_ref()
                .and_then(|k| self.remembered.get(k))
                .cloned();
            self.clear_results();
            if let Some(remembered) = remembered {
                self.matches = remembered.matches;
                self.selected_match = remembered.selected;
                self.query = remembered.query;
                self.result_kind = Some(Kind::Tv);
            }
        }
    }
    fn visible(&self, index: usize) -> bool {
        let row = &self.rows[index];
        let group = match self.collection.as_deref() {
            None => true,
            Some("type:Movie") => row.item.kind == Kind::Movie,
            Some(key) => key
                .strip_prefix("show:")
                .is_some_and(|k| row.group.as_deref() == Some(k)),
        };
        group && (self.status_filter == "All statuses" || row.status() == self.status_filter)
    }
    fn reconcile_selection(&mut self) {
        if self.active.is_some_and(|i| self.visible(i)) {
            return;
        }
        if let Some(i) = (0..self.rows.len()).find(|&i| self.visible(i)) {
            self.select(i, false, false);
        } else {
            self.remember_choice();
            self.active = None;
            self.clear_results();
        }
    }
    fn batch_rows(&self) -> Vec<usize> {
        let Some(active) = self.active else {
            return vec![];
        };
        match self.scope {
            Scope::File => vec![active],
            Scope::Selected => (0..self.rows.len())
                .filter(|&i| self.rows[i].selected && self.visible(i))
                .collect(),
            Scope::Show => {
                let key = self.rows[active].group.as_deref();
                (0..self.rows.len())
                    .filter(|&i| key.is_some() && self.rows[i].group.as_deref() == key)
                    .collect()
            }
        }
    }
    fn preview_rows(&self) -> Vec<usize> {
        if self.kind == Kind::Tv {
            self.batch_rows()
        } else {
            self.active.into_iter().collect()
        }
    }
    fn scope_summary(&self) -> (String, usize) {
        let rows = self.preview_rows();
        let seasons: HashSet<_> = rows
            .iter()
            .filter_map(|&i| {
                if self.scope == Scope::File {
                    Some(self.season)
                } else {
                    self.rows[i].item.season
                }
            })
            .collect();
        let hidden = rows.iter().filter(|&&i| !self.visible(i)).count();
        let summary = if self.kind == Kind::Tv {
            format!(
                "{} files across {} season{}",
                rows.len(),
                seasons.len(),
                if seasons.len() == 1 { "" } else { "s" }
            )
        } else {
            format!("{} movie file", rows.len())
        };
        (summary, hidden)
    }
    fn start_search(&mut self, ctx: &egui::Context) {
        let Some(index) = self.active else {
            self.fail("Select a visible file first.");
            return;
        };
        if self.query.trim().is_empty() {
            self.fail("Enter a title to search.");
            return;
        }
        if self.kind == Kind::Movie && self.settings.tmdb_token.trim().is_empty() {
            self.settings_page = SettingsPage::Matching;
            self.show_settings = true;
            self.fail("Add your TMDB API Read Access Token in Settings. TV does not need a key.");
            return;
        }
        self.rows[index].item.kind = self.kind;
        self.rows[index].item.query = self.query.clone();
        self.rows[index].item.year = self.year.clone();
        self.rows[index].group = core::show_key(&self.rows[index].item);
        self.rebuild_collections();
        let kind = self.kind;
        let query = self.query.trim().to_owned();
        let year = self.year.trim().to_owned();
        let token = self.settings.tmdb_token.clone();
        let provider = self.provider.clone();
        self.clear_results();
        self.spawn(ctx, "Searching online source…".into(), move || {
            let matches = provider
                .lock()
                .map_err(|_| anyhow::anyhow!("The matcher needs an app restart"))?
                .search(kind, &query, &token, &year)?;
            Ok(Event::Matches(kind, query, matches))
        });
    }
    fn start_preview(&mut self, ctx: &egui::Context, only_file: bool) {
        let Some(active) = self.active else {
            return;
        };
        let Some(selected) = self.selected_match else {
            self.fail("Choose the correct search result first.");
            return;
        };
        if self.result_kind != Some(self.kind) || self.rows[active].item.kind != self.kind {
            self.fail("Media type changed. Search again before matching.");
            return;
        }
        let matched = self.matches[selected].clone();
        let single = only_file || self.kind != Kind::Tv || self.scope == Scope::File;
        let mut items: Vec<_> = (if single {
            vec![active]
        } else {
            self.batch_rows()
        })
        .into_iter()
        .map(|i| (i, self.rows[i].item.clone()))
        .collect();
        if items.is_empty() {
            self.fail("Select episode files to match.");
            return;
        }
        if single {
            items[0].1.season = Some(self.season);
            items[0].1.episode = Some(self.episode);
        }
        let provider = self.provider.clone();
        let store = self.paths.store.clone();
        self.remember_choice();
        self.spawn(
            ctx,
            format!("Building {} filename previews…", items.len()),
            move || {
                if !single {
                    let guide = provider
                        .lock()
                        .map_err(|_| anyhow::anyhow!("Restart the matcher"))?
                        .guide(&matched)?;
                    return Ok(Event::Prepared(core::prepare_tv(
                        &items, &matched, &guide, &store,
                    )));
                }
                let (index, mut item) = items.remove(0);
                let episode = if item.kind == Kind::Tv {
                    Some(
                        provider
                            .lock()
                            .map_err(|_| anyhow::anyhow!("Restart the matcher"))?
                            .episode(&matched, item.season.unwrap(), item.episode.unwrap())?,
                    )
                } else {
                    None
                };
                item.proposed =
                    core::proposal(&item, &matched, episode.as_ref().map(|e| e.name.as_str()))?;
                item.source = episode.and_then(|e| e.url).unwrap_or(matched.source);
                store.validate(std::slice::from_ref(&item))?;
                Ok(Event::Prepared(Batch {
                    prepared: vec![(index, item)],
                    skipped: vec![],
                }))
            },
        );
    }
    fn stage_manual(&mut self, ctx: &egui::Context) {
        let Some(i) = self.active else {
            return;
        };
        let mut item = self.rows[i].item.clone();
        item.proposed = self.filename.trim().to_owned();
        let store = self.paths.store.clone();
        self.spawn(ctx, "Checking the edited filename…".into(), move || {
            store.validate(std::slice::from_ref(&item))?;
            Ok(Event::Prepared(Batch {
                prepared: vec![(i, item)],
                skipped: vec![],
            }))
        });
    }
    fn receive_batch(&mut self, batch: Batch) {
        let count = batch.prepared.len();
        let skipped = batch.skipped.len();
        for (i, item) in batch.prepared {
            self.rows[i].item = item;
            self.rows[i].error = None;
            self.rows[i].checked = self.rows[i].status() == "Ready";
        }
        for (i, error) in batch.skipped {
            let details = format!("{}: {error}", self.rows[i].item.path.display());
            let details =
                diagnostics::redact(&details, &[&self.settings.tmdb_token, &self.saved_token]);
            diagnostics::record(&mut self.errors, "Preview skipped".into(), details);
            self.rows[i].error = Some(error);
            self.rows[i].checked = false;
        }
        if let Some(i) = self.active {
            self.filename = self.rows[i].item.proposed.clone();
        }
        self.reconcile_selection();
        self.message(format!("{count} previews ready; {skipped} skipped. Review the checked filenames before renaming."));
    }
    fn start_review(&mut self, ctx: &egui::Context) {
        let items: Vec<_> = self
            .rows
            .iter()
            .filter(|r| r.checked)
            .map(|r| r.item.clone())
            .collect();
        if items.is_empty() {
            return;
        }
        let store = self.paths.store.clone();
        self.spawn(
            ctx,
            "Checking the complete rename batch…".into(),
            move || {
                let operations = store.validate(&items)?;
                Ok(Event::Review(Review { items, operations }))
            },
        );
    }
    fn save_settings(&mut self) -> bool {
        if self.settings == self.saved_settings {
            self.token_changed = None;
            return true;
        }
        match self.paths.save(&self.settings) {
            Ok(()) => {
                self.saved_token = self.settings.tmdb_token.clone();
                self.saved_settings = self.settings.clone();
                self.token_changed = None;
                true
            }
            Err(e) => {
                self.token_changed = None;
                self.fail(format!("{e:#}"));
                false
            }
        }
    }
    fn filter_skipped(&mut self) {
        self.collection = None;
        self.status_filter = "Skipped".into();
        self.reconcile_selection();
    }
    fn file_action(&mut self, ctx: &egui::Context, index: usize, action: FileAction) {
        if self.busy() || index >= self.rows.len() {
            return;
        }
        match action {
            FileAction::ToggleChecked => {
                if self.rows[index].status() == "Ready" {
                    self.rows[index].checked = !self.rows[index].checked;
                }
            }
            FileAction::Search => {
                self.select(index, false, false);
                self.start_search(ctx);
            }
            FileAction::Adjust => {
                self.select(index, false, false);
                self.show_adjust = true;
            }
            FileAction::OpenFolder => {
                let Some(parent) = self.rows[index].item.path.parent().map(|p| p.to_path_buf())
                else {
                    return;
                };
                self.spawn(ctx, "Opening the containing folder…".into(), move || {
                    desktop::open_directory(&parent)?;
                    Ok(Event::FolderOpened)
                });
            }
        }
    }
    fn show_context(&self) -> Option<(String, String)> {
        let active = self.rows.get(self.active?)?;
        if self.kind != Kind::Tv || active.item.kind != Kind::Tv {
            return None;
        }
        let members: Vec<_> = self
            .rows
            .iter()
            .filter(|row| {
                row.item.kind == Kind::Tv && active.group.is_some() && row.group == active.group
            })
            .collect();
        let count = members.len().max(1);
        let seasons: HashSet<_> = members.iter().filter_map(|row| row.item.season).collect();
        let title = self
            .selected_match
            .and_then(|i| self.matches.get(i))
            .filter(|_| self.result_kind == Some(Kind::Tv))
            .map(|m| m.title.clone())
            .unwrap_or_else(|| active.item.query.clone());
        let numbering = match (active.item.season, active.item.episode) {
            (Some(s), Some(e)) => format!("S{s:02}E{e:02}"),
            _ => "Numbering needs correction".into(),
        };
        Some((
            title,
            format!(
                "{count} episode file{} · {} season{} · {numbering}",
                if count == 1 { "" } else { "s" },
                seasons.len(),
                if seasons.len() == 1 { "" } else { "s" }
            ),
        ))
    }
    fn location_summary(&self, path: &str) -> (&'static str, String) {
        self.location_states
            .get(path)
            .map(|s| (s.label(), s.details()))
            .unwrap_or((
                "Not scanned",
                "No scan result in this session. Select the location to scan it.".into(),
            ))
    }
    fn edit_location(&mut self, id: Option<&str>) {
        let location = id
            .and_then(|id| self.settings.locations.iter().find(|l| l.id == id))
            .cloned();
        if let Some(location) = location {
            self.editing_location = Some(location.id);
            self.location_name = location.name;
            self.location_path = location.path;
            self.location_recursive = location.recursive;
        } else {
            self.editing_location = None;
            self.location_name.clear();
            self.location_path.clear();
            self.location_recursive = self.recursive;
        }
    }
    fn save_location(&mut self) -> bool {
        let location = MediaLocation {
            id: self
                .editing_location
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            name: self.location_name.trim().into(),
            path: self.location_path.trim().into(),
            recursive: self.location_recursive,
        };
        if let Err(error) = location.validate() {
            self.fail(error.to_string());
            return false;
        }
        if self
            .settings
            .locations
            .iter()
            .any(|l| l.id != location.id && l.path == location.path)
        {
            self.fail("This path is already saved. Select that location to edit it.");
            return false;
        }
        let previous = self.settings.clone();
        if let Some(index) = self
            .settings
            .locations
            .iter()
            .position(|l| l.id == location.id)
        {
            self.settings.locations[index] = location.clone();
        } else {
            self.settings.locations.push(location.clone());
        }
        if !self.save_settings() {
            self.settings = previous;
            return false;
        }
        self.editing_location = Some(location.id);
        self.message("Media location saved. Choose Use location to open it.");
        true
    }
    fn remove_location(&mut self, id: &str) {
        let previous = self.settings.clone();
        self.settings.locations.retain(|l| l.id != id);
        if self.settings.last_location.as_deref() == Some(id) {
            self.settings.last_location = None;
        }
        if !self.save_settings() {
            self.settings = previous;
            return;
        }
        self.edit_location(None);
        self.message("Saved location removed.");
    }
    fn use_location(&mut self, ctx: &egui::Context, id: &str) {
        if self.busy() {
            return;
        }
        let Some(location) = self.settings.locations.iter().find(|l| l.id == id).cloned() else {
            return;
        };
        let previous = self.settings.last_location.clone();
        self.settings.last_location = Some(location.id);
        if !self.save_settings() {
            self.settings.last_location = previous;
            return;
        }
        self.folder = location.path;
        self.recursive = location.recursive;
        self.start_scan(ctx);
    }
    fn save_current_location(&mut self) {
        self.edit_location(None);
        self.location_path = self.folder.clone();
        self.location_name = PathBuf::from(&self.folder)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.settings_page = SettingsPage::Locations;
        self.show_settings = true;
    }
    fn locations_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Media locations");
        ui.label(RichText::new("Save local folders or mounted network shares. The last used saved location opens on startup.").color(MUTED));
        ui.add_enabled_ui(!self.busy(), |ui| {
            let mut edit = None;
            egui::ScrollArea::vertical().id_salt("location_list").max_height(110.0).show(ui, |ui| {
                for location in &self.settings.locations {
                    if ui.selectable_label(self.editing_location.as_deref() == Some(&location.id), format!("{}{} · {}", location.name, if location.path == self.folder { " · Active" } else { "" }, self.location_summary(&location.path).0)).on_hover_text(self.location_summary(&location.path).1).clicked() { edit = Some(location.id.clone()); }
                    ui.add(egui::Label::new(RichText::new(&location.path).small().color(MUTED)).truncate()).on_hover_text(&location.path);
                }
            });
            if let Some(id) = edit { self.edit_location(Some(&id)); }
            ui.horizontal(|ui| {
                if ui.button("New location").clicked() { self.edit_location(None); }
                if let Some(id) = self.editing_location.clone() {
                    let saved = self.settings.locations.iter().find(|l| l.id == id);
                    let unchanged = saved.is_some_and(|l| l.name == self.location_name.trim() && l.path == self.location_path.trim() && l.recursive == self.location_recursive);
                    if ui.add_enabled(unchanged, egui::Button::new("Use location")).on_hover_text("Save changes before opening this location").clicked() { self.show_settings = false; self.show_token = false; self.use_location(ctx, &id); }
                    if ui.button("Remove location").clicked() { self.remove_location(&id); }
                }
            });
            ui.separator();
            let name_label = ui.label("Location name");
            ui.add(egui::TextEdit::singleline(&mut self.location_name).hint_text("Movies, TV, or NAS").desired_width(f32::INFINITY)).labelled_by(name_label.id);
            let path_label = ui.label("Folder path");
            ui.add(egui::TextEdit::singleline(&mut self.location_path).hint_text("/mnt/nas/TV").desired_width(f32::INFINITY)).labelled_by(path_label.id);
            if ui.button("Browse folders…").clicked() {
                self.spawn(ctx, "Choosing a saved media location…".into(), || Ok(Event::LocationFolder(rfd::FileDialog::new().pick_folder())));
            }
            theme::checkbox(ui, &mut self.location_recursive, "Scan subfolders at this location");
            ui.label(RichText::new("Mount SMB/NFS shares first and choose their mounted path. Windows also supports UNC paths. Offline locations can be saved.").small().color(MUTED));
            if self.error { ui.colored_label(theme::ERROR_TEXT, &self.status); }
        });
    }
    fn choose_folder(&mut self, ctx: &egui::Context) {
        self.spawn(ctx, "Choosing a media folder…".into(), || {
            Ok(Event::Folder(rfd::FileDialog::new().pick_folder()))
        });
    }
    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("SignalSort")
                    .monospace()
                    .size(22.0)
                    .strong()
                    .color(GREEN),
            );
            ui.add_space(12.0);
            ui.menu_button("File", |ui| {
                if ui.button("Open folder…").clicked() {
                    ui.close();
                    self.choose_folder(ctx);
                }
                if ui
                    .add_enabled(
                        !self.folder.trim().is_empty(),
                        egui::Button::new("Save current location…"),
                    )
                    .clicked()
                {
                    ui.close();
                    self.save_current_location();
                }
                if ui.button("Manage media locations…").clicked() {
                    ui.close();
                    self.settings_page = SettingsPage::Locations;
                    self.show_settings = true;
                }
                if ui
                    .add_enabled(
                        !self.folder.trim().is_empty(),
                        egui::Button::new("Rescan folder"),
                    )
                    .clicked()
                {
                    ui.close();
                    self.start_scan(ctx);
                }
            });
            ui.menu_button("Tools", |ui| {
                if ui.button("Undo last batch…").clicked() {
                    self.confirm_undo = true;
                    ui.close();
                }
                ui.separator();
                if ui
                    .button(format!("Error console ({})…", self.errors.len()))
                    .clicked()
                {
                    self.show_errors = true;
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.rows.iter().any(|r| r.error.is_some())
                            || !self.scan_warnings.is_empty(),
                        egui::Button::new("Skipped files / scan details…"),
                    )
                    .clicked()
                {
                    self.show_skips = true;
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Settings").clicked() {
                    self.show_settings = true;
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Open folder…").clicked() {
                self.choose_folder(ctx);
            }
            let selected_name = self
                .settings
                .locations
                .iter()
                .find(|l| l.path == self.folder)
                .map(|l| l.name.as_str())
                .unwrap_or("Saved locations")
                .to_owned();
            let mut chosen = None;
            egui::ComboBox::from_id_salt("saved_locations")
                .width(150.0)
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    for location in &self.settings.locations {
                        if ui
                            .selectable_label(
                                location.path == self.folder,
                                format!(
                                    "{}{} · {}",
                                    location.name,
                                    if location.path == self.folder {
                                        " · Active"
                                    } else {
                                        ""
                                    },
                                    self.location_summary(&location.path).0
                                ),
                            )
                            .on_hover_text(format!(
                                "{}\n{}",
                                location.path,
                                self.location_summary(&location.path).1
                            ))
                            .clicked()
                        {
                            chosen = Some(location.id.clone());
                        }
                    }
                    ui.separator();
                    if ui.button("Manage locations…").clicked() {
                        self.settings_page = SettingsPage::Locations;
                        self.show_settings = true;
                        ui.close();
                    }
                });
            if let Some(id) = chosen {
                self.use_location(ctx, &id);
            }
            let state = self.location_states.get(&self.folder).cloned();
            let show_state = state.is_some()
                || self
                    .settings
                    .locations
                    .iter()
                    .any(|l| l.path == self.folder);
            let retry = matches!(state, Some(LocationState::Unavailable(_)));
            let reserved = if retry {
                154.0
            } else if show_state {
                104.0
            } else {
                0.0
            };
            let width = (ui.available_width() - reserved).max(120.0);
            let edit = ui.add_sized(
                [width, 32.0],
                egui::TextEdit::singleline(&mut self.folder)
                    .id(egui::Id::new("folder"))
                    .hint_text("Folder or mounted network share · Enter to scan"),
            );
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.start_scan(ctx);
            }
            if show_state {
                let (label, details) = self.location_summary(&self.folder);
                ui.colored_label(if retry { YELLOW } else { MUTED }, label)
                    .on_hover_text(details);
            }
            if retry && ui.button("Retry").clicked() {
                self.start_scan(ctx);
            }
        });
    }
    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let checked = self.rows.iter().filter(|r| r.checked).count();
        let hidden = self
            .rows
            .iter()
            .enumerate()
            .filter(|(i, r)| r.checked && !self.visible(*i))
            .count();
        ui.horizontal(|ui| {
            if let Some(count) = self.last_rename {
                ui.label(
                    RichText::new(format!(
                        "Renamed {count} file{}",
                        if count == 1 { "" } else { "s" }
                    ))
                    .color(GREEN),
                );
                if ui.button("Undo…").clicked() {
                    self.confirm_undo = true;
                }
                ui.separator();
            }
            ui.label(
                RichText::new(if checked == 0 {
                    "No files checked".into()
                } else {
                    format!(
                        "{checked} checked{}",
                        if hidden > 0 {
                            format!(" · {hidden} hidden by filters")
                        } else {
                            String::new()
                        }
                    )
                })
                .color(MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let response = ui.add_enabled(
                    checked > 0,
                    theme::primary_button(format!("Review & rename ({checked})")),
                );
                theme::primary_focus(ui, &response);
                self.rename_rect = response.rect;
                if response.clicked() {
                    self.start_review(ctx);
                }
            });
        });
    }
    fn rebuild_collections(&mut self) {
        let mut groups: HashMap<String, (String, usize)> = HashMap::new();
        for row in &self.rows {
            if let Some(key) = &row.group {
                let entry = groups
                    .entry(key.clone())
                    .or_insert_with(|| (row.item.query.clone(), 0));
                entry.1 += 1;
            }
        }
        self.collections = groups
            .into_iter()
            .map(|(key, (title, count))| {
                (format!("show:{key}"), format!("{title} · {count} episodes"))
            })
            .collect();
        self.collections.sort_by(|a, b| a.1.cmp(&b.1));
        self.collections
            .extend([("type:Movie".into(), "Movies".into())]);
    }
    fn files_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let ready = self.rows.iter().filter(|r| r.status() == "Ready").count();
        let skipped = self.rows.iter().filter(|r| r.error.is_some()).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Files").size(18.0).strong());
            ui.label(
                RichText::new(format!("{} total · {ready} ready", self.rows.len())).color(MUTED),
            );
            if ui
                .add_enabled(
                    skipped > 0,
                    egui::Button::new(
                        RichText::new(format!("{skipped} skipped")).color(if skipped > 0 {
                            YELLOW
                        } else {
                            MUTED
                        }),
                    )
                    .frame(false),
                )
                .on_hover_text(
                    "Show all skipped files; click a Skipped status to correct that file",
                )
                .clicked()
            {
                self.filter_skipped();
            }
        });
        ui.add_space(4.0);
        let group_label = self
            .collection
            .as_ref()
            .and_then(|k| self.collections.iter().find(|g| &g.0 == k))
            .map(|g| g.1.clone())
            .unwrap_or_else(|| "All media".into());
        let old_filter = (self.collection.clone(), self.status_filter.clone());
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("collection")
                .width(220.0)
                .selected_text(group_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.collection, None, "All media");
                    for (key, label) in &self.collections {
                        ui.selectable_value(&mut self.collection, Some(key.clone()), label);
                    }
                });
            egui::ComboBox::from_id_salt("state_filter")
                .selected_text(&self.status_filter)
                .show_ui(ui, |ui| {
                    for state in [
                        "All statuses",
                        "Needs match",
                        "Ready",
                        "Skipped",
                        "Unchanged",
                    ] {
                        ui.selectable_value(&mut self.status_filter, state.to_owned(), state);
                    }
                });
            ui.menu_button("Batch actions", |ui| {
                if ui.button("Check ready files").clicked() {
                    for i in 0..self.rows.len() {
                        if self.visible(i) && self.rows[i].status() == "Ready" {
                            self.rows[i].checked = true;
                        }
                    }
                    ui.close();
                }
                if ui.button("Clear checks").clicked() {
                    for row in &mut self.rows {
                        row.checked = false;
                    }
                    ui.close();
                }
                ui.separator();
                if ui
                    .add_enabled(
                        skipped > 0 || !self.scan_warnings.is_empty(),
                        egui::Button::new("Skipped files / scan details…"),
                    )
                    .clicked()
                {
                    self.show_skips = true;
                    ui.close();
                }
            });
        });
        if old_filter != (self.collection.clone(), self.status_filter.clone()) {
            self.reconcile_selection();
        }
        let visible: Vec<_> = (0..self.rows.len()).filter(|&i| self.visible(i)).collect();
        let mut clicked = None;
        let mut search_clicked = false;
        let mut action = None;
        let height = ui.available_height().max(80.0);
        ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
            if visible.is_empty() {
                ui.add_space(70.0);
                ui.vertical_centered(|ui| {
                    ui.label(if self.rows.is_empty() {
                        "Choose a folder to see your movies and TV episodes."
                    } else {
                        "No files match these filters. Try All media and All statuses."
                    });
                });
                return;
            }
            let width = ui.available_width();
            let layout = (width, ctx.zoom_factor());
            let table = TableBuilder::new(ui);
            // Cached resizable widths must be recalculated when native zoom or
            // the available workspace changes, or later columns can disappear.
            if (self.table_layout.0 - layout.0).abs() > 1.0 || self.table_layout.1 != layout.1 {
                table.reset();
                self.table_layout = layout;
            }
            let filename_max = (width - 44.0 - 52.0 - 95.0 - 120.0 - 4.0 * 8.0 - 20.0).max(120.0);
            table
                .striped(true)
                .resizable(false)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(44.0))
                .column(
                    Column::remainder()
                        .at_least(120.0)
                        .at_most(filename_max)
                        .clip(true)
                        .resizable(true),
                )
                .column(Column::exact(52.0))
                .column(Column::remainder().at_least(120.0).clip(true))
                .column(Column::exact(95.0))
                .header(32.0, |mut header| {
                    for title in [
                        "Use",
                        "Current filename",
                        "Type",
                        "Proposed filename",
                        "Status",
                    ] {
                        header.col(|ui| {
                            ui.strong(title);
                        });
                    }
                })
                .body(|body| {
                    body.rows(36.0, visible.len(), |mut row| {
                        let i = visible[row.index()];
                        let data = &mut self.rows[i];
                        let current_name = data.item.name();
                        row.set_selected(data.selected);
                        row.col(|ui| {
                            let enabled = data.status() == "Ready";
                            let response = ui
                                .add_enabled_ui(enabled, |ui| {
                                    theme::checkbox(ui, &mut data.checked, "")
                                })
                                .inner
                                .on_hover_text(format!(
                                    "Include {} in rename batch",
                                    data.item.name()
                                ));
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::Checkbox,
                                    enabled,
                                    data.checked,
                                    format!("Include {}", data.item.name()),
                                )
                            });
                        });
                        row.col(|ui| {
                            let response = ui
                                .add(
                                    egui::Label::new(filename_diff::layout(
                                        &current_name,
                                        if data.item.proposed.is_empty() {
                                            &current_name
                                        } else {
                                            &data.item.proposed
                                        },
                                        false,
                                    ))
                                    .truncate()
                                    .sense(egui::Sense::click()),
                                )
                                .on_hover_text(data.item.path.display().to_string());
                            response.context_menu(|ui| {
                                if ui.button("Search title online").clicked() {
                                    action = Some((i, FileAction::Search));
                                    ui.close();
                                }
                                if ui.button("Adjust filename…").clicked() {
                                    action = Some((i, FileAction::Adjust));
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        data.status() == "Ready",
                                        egui::Button::new(if data.checked {
                                            "Exclude from rename"
                                        } else {
                                            "Include in rename"
                                        }),
                                    )
                                    .clicked()
                                {
                                    action = Some((i, FileAction::ToggleChecked));
                                    ui.close();
                                }
                                ui.separator();
                                if ui.button("Open containing folder").clicked() {
                                    action = Some((i, FileAction::OpenFolder));
                                    ui.close();
                                }
                            });
                            if response.clicked() || response.double_clicked() {
                                clicked = Some((
                                    i,
                                    ui.input(|i| i.modifiers.command),
                                    ui.input(|i| i.modifiers.shift),
                                ));
                                search_clicked = response.double_clicked();
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(data.item.kind.label()).color(MUTED));
                        });
                        row.col(|ui| {
                            ui.add(
                                egui::Label::new(filename_diff::layout(
                                    &data.item.name(),
                                    &data.item.proposed,
                                    true,
                                ))
                                .truncate(),
                            )
                            .on_hover_text(data.error.as_ref().unwrap_or(&data.item.proposed));
                        });
                        row.col(|ui| {
                            let status = data.status();
                            if status == "Skipped" {
                                if ui
                                    .button(RichText::new("Skipped…").color(YELLOW))
                                    .on_hover_text(format!(
                                        "{}\nClick to correct this file",
                                        data.error.as_deref().unwrap_or(status)
                                    ))
                                    .clicked()
                                {
                                    action = Some((i, FileAction::Adjust));
                                }
                            } else {
                                ui.colored_label(
                                    if status == "Ready" { GREEN } else { MUTED },
                                    status,
                                );
                            }
                        });
                    })
                });
        });
        if let Some((i, action)) = action {
            self.file_action(ctx, i, action);
        } else if let Some((i, control, shift)) = clicked {
            self.select(i, control, shift);
            if search_clicked {
                self.start_search(ctx);
            }
        }
    }
    fn matching_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let current_kind = self.kind;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Match").size(18.0).strong());
            egui::ComboBox::from_id_salt("media_type")
                .selected_text(self.kind.label())
                .show_ui(ui, |ui| {
                    for kind in [Kind::Movie, Kind::Tv] {
                        ui.selectable_value(&mut self.kind, kind, kind.label());
                    }
                });
            ui.menu_button("More", |ui| {
                if ui
                    .add_enabled(
                        self.active.is_some(),
                        egui::Button::new("Adjust this file…"),
                    )
                    .clicked()
                {
                    self.show_adjust = true;
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.selected_match.is_some(),
                        egui::Button::new("Match details…"),
                    )
                    .clicked()
                {
                    self.show_match_details = true;
                    ui.close();
                }
            });
        });
        if self.kind != current_kind {
            self.clear_results();
        }
        if let Some(i) = self.active {
            if let Some((title, context)) = self.show_context() {
                ui.add(egui::Label::new(RichText::new(title).strong()).truncate())
                    .on_hover_text(self.rows[i].item.path.display().to_string());
                ui.label(RichText::new(context).small().color(MUTED));
            } else {
                ui.add(
                    egui::Label::new(RichText::new(self.rows[i].item.name()).small().color(MUTED))
                        .truncate(),
                )
                .on_hover_text(self.rows[i].item.path.display().to_string());
            }
        } else {
            ui.label(RichText::new("Select a file to find its title.").color(MUTED));
        }
        let scroll_height = (ui.available_height() - 165.0).max(60.0);
        ui.allocate_ui(egui::vec2(ui.available_width(), scroll_height), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("matcher_scroll")
                .show(ui, |ui| {
                    ui.label("Search title");
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 84.0).max(100.0);
                        let response = ui.add_sized(
                            [width, 32.0],
                            egui::TextEdit::singleline(&mut self.query)
                                .id(egui::Id::new("search"))
                                .hint_text("Movie or TV title"),
                        );
                        if response.changed() {
                            self.clear_results();
                        }
                        let enter =
                            response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui
                            .add_enabled(self.active.is_some(), egui::Button::new("Search"))
                            .clicked()
                            || enter
                        {
                            self.start_search(ctx);
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if self.matches.is_empty() {
                            "Choose a listing after searching.".into()
                        } else {
                            format!(
                                "{} {} · choose the correct listing",
                                self.matches.len(),
                                if self.matches.len() == 1 {
                                    "result"
                                } else {
                                    "results"
                                }
                            )
                        })
                        .small()
                        .color(MUTED),
                    );
                    let mut choose = None;
                    let mut preview = false;
                    for (i, matched) in self.matches.iter().enumerate() {
                        let response = ui
                            .add_sized(
                                [ui.available_width(), 40.0],
                                egui::Button::selectable(
                                    self.selected_match == Some(i),
                                    &matched.label,
                                ),
                            )
                            .on_hover_text(&matched.description);
                        if response.clicked() || response.double_clicked() {
                            choose = Some(i);
                            preview = response.double_clicked();
                        }
                    }
                    if let Some(i) = choose {
                        self.selected_match = Some(i);
                        self.remember_choice();
                    }
                    if preview {
                        self.start_preview(ctx, false);
                    }
                });
        });
        ui.separator();
        if self.kind == Kind::Tv {
            ui.horizontal(|ui| {
                ui.label("Apply to");
                egui::ComboBox::from_id_salt("scope").selected_text(match self.scope {
                    Scope::Show => "Whole show", Scope::Selected => "Selected rows", Scope::File => "This file only",
                }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.scope, Scope::Show, "Whole show").on_hover_text("All scanned episodes with this title prefix, including hidden rows. Each keeps its numbering.");
                    ui.selectable_value(&mut self.scope, Scope::Selected, "Selected rows").on_hover_text("Highlighted visible rows only. Ctrl/Shift selects rows. Each keeps its numbering.");
                    ui.selectable_value(&mut self.scope, Scope::File, "This file only").on_hover_text("Only the active file. Use More > Adjust this file to change its numbering.");
                });
            });
        }
        let count = self.preview_rows().len();
        let (summary, hidden) = self.scope_summary();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(summary).color(MUTED));
            if ui
                .add_enabled(count > 0, egui::Button::new("Inspect files…").frame(false))
                .clicked()
            {
                self.show_scope = true;
            }
        });
        if hidden > 0 {
            ui.colored_label(YELLOW, format!("Includes {hidden} files hidden by filters"));
        }
        let response = ui.add_enabled(
            self.selected_match.is_some() && self.result_kind == Some(self.kind) && count > 0,
            egui::Button::new(
                RichText::new(format!("Build preview · {count} files"))
                    .color(GREEN)
                    .strong(),
            )
            .fill(theme::SELECTION)
            .stroke(egui::Stroke::new(1.0_f32, theme::BORDER))
            .min_size(egui::vec2(ui.available_width(), 36.0)),
        );
        self.preview_rect = response.rect;
        if response.clicked() {
            self.start_preview(ctx, false);
        }
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.show_scope {
            let mut open = true;
            egui::Window::new("Files affected by this match")
                .open(&mut open).default_size([720.0, 480.0]).show(ctx, |ui| {
                    let (summary, hidden) = self.scope_summary();
                    ui.heading(summary);
                    if let Some(matched) = self.selected_match.and_then(|i| self.matches.get(i)) {
                        ui.label(format!("Source listing: {}", matched.label));
                    }
                    ui.label("These files will receive previews. No files are renamed until the final review and confirmation.");
                    if hidden > 0 { ui.colored_label(YELLOW, format!("Files hidden by current filters: {hidden}.")); }
                    egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        for i in self.preview_rows() {
                            let row = &self.rows[i];
                            ui.separator();
                            ui.label(row.item.path.display().to_string());
                            if row.item.kind == Kind::Tv {
                                let numbers = if self.scope == Scope::File { (Some(self.season), Some(self.episode)) }
                                    else { (row.item.season, row.item.episode) };
                                ui.label(match numbers { (Some(s), Some(e)) => format!("S{s:02}E{e:02}"), _ => "Episode numbering needs correction".into() });
                            }
                            if !self.visible(i) { ui.colored_label(YELLOW, "Hidden by filters"); }
                            if let Some(warning) = &row.item.parsing_warning { ui.colored_label(YELLOW, warning); }
                        }
                    });
                });
            self.show_scope = open;
        }
        if self.show_errors {
            let mut open = true;
            egui::Window::new("Error console")
                .open(&mut open)
                .default_size([800.0, 500.0])
                .show(ctx, |ui| {
                    ui.label("Session only. Details include local paths; API tokens are redacted.");
                    ui.horizontal(|ui| {
                        if ui.button("Copy report").clicked() {
                            ctx.copy_text(diagnostics::report(&self.errors));
                        }
                        if ui.button("Clear console").clicked() {
                            self.errors.clear();
                        }
                    });
                    if self.errors.is_empty() {
                        ui.label("No errors recorded in this session.");
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for entry in self.errors.iter().rev() {
                            ui.separator();
                            ui.strong(&entry.operation);
                            ui.colored_label(YELLOW, entry.guidance);
                            ui.add(egui::Label::new(&entry.details).selectable(true).wrap());
                        }
                    });
                });
            self.show_errors = open;
        }
        if self.show_match_details {
            let mut open = true;
            egui::Window::new("Match details")
                .open(&mut open)
                .default_width(520.0)
                .show(ctx, |ui| {
                    if let Some(matched) = self.selected_match.and_then(|i| self.matches.get(i)) {
                        ui.heading(&matched.label);
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                ui.label(&matched.description);
                            });
                        ui.hyperlink_to("Open source page", &matched.source);
                    }
                });
            self.show_match_details = open;
        }
        if self.show_adjust {
            let mut open = true;
            let mut match_file = false;
            let mut stage_file = false;
            egui::Window::new("Adjust this file").open(&mut open).collapsible(false).default_width(520.0).show(ctx, |ui| {
                ui.add_enabled_ui(!self.busy(), |ui| {
                    if let Some(i) = self.active {
                        ui.label(RichText::new(self.rows[i].item.name()).monospace().color(MUTED));
                        if let Some(reason) = &self.rows[i].error {
                            egui::ScrollArea::vertical().id_salt("correction_reason").max_height(100.0).show(ui, |ui| { ui.colored_label(YELLOW, reason); });
                            ui.label(RichText::new("Correct the match or filename below, then rebuild the preview.").small().color(MUTED));
                        }
                    }
                    ui.add_space(8.0);
                    ui.strong("Match corrections");
                    if self.kind == Kind::Movie { ui.label("Movie year (optional)"); ui.text_edit_singleline(&mut self.year); }
                    if self.kind == Kind::Tv {
                        ui.horizontal(|ui| {
                            ui.label("Season"); ui.add(egui::DragValue::new(&mut self.season).range(0..=99));
                            ui.label("Episode"); ui.add(egui::DragValue::new(&mut self.episode).range(1..=999));
                        });
                    }
                    if ui.add_enabled(self.selected_match.is_some(), egui::Button::new("Match only this file")).clicked() { match_file = true; }
                    ui.add_space(12.0);
                    ui.separator();
                    ui.strong("Manual filename");
                    ui.label("Proposed filename (keep the extension)");
                    ui.add(egui::TextEdit::singleline(&mut self.filename).desired_width(f32::INFINITY));
                    if ui.add_enabled(self.active.is_some(), egui::Button::new("Update file preview")).clicked() { stage_file = true; }
                    ui.label(RichText::new("Changes prepare a preview. Renaming still requires the final review.").small().color(MUTED));
                });
            });
            self.show_adjust = open;
            if match_file {
                self.show_adjust = false;
                self.start_preview(ctx, true);
            }
            if stage_file {
                self.show_adjust = false;
                self.stage_manual(ctx);
            }
        }
        if self.show_settings {
            let mut open = true;
            let mut close = false;
            egui::Window::new("Settings").open(&mut open).collapsible(false).resizable(true).default_width(560.0).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.settings_page, SettingsPage::General, "General");
                    ui.selectable_value(&mut self.settings_page, SettingsPage::Locations, "Locations");
                    ui.selectable_value(&mut self.settings_page, SettingsPage::Matching, "Matching");
                    ui.selectable_value(&mut self.settings_page, SettingsPage::About, "About & sources");
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    match self.settings_page {
                        SettingsPage::General => {
                            ui.heading("Scanning");
                            theme::checkbox(ui, &mut self.recursive, "Include subfolders");
                            ui.label(RichText::new("Applies to the next scan. Use File > Rescan folder to refresh the list.").color(MUTED));
                            ui.add_space(16.0);
                            ui.heading("Appearance");
                            let mut scale = ctx.zoom_factor();
                            if ui.add(egui::Slider::new(&mut scale, 0.8..=1.6).text("Interface scale")).changed() { ctx.set_zoom_factor(scale); }
                        }
                        SettingsPage::Locations => self.locations_ui(ui, ctx),
                        SettingsPage::Matching => {
                            ui.heading("Movie matching");
                            ui.label("TMDB API Read Access Token");
                            if ui.add(egui::TextEdit::singleline(&mut self.settings.tmdb_token).password(!self.show_token).desired_width(f32::INFINITY)).changed() { self.token_changed = Some(Instant::now()); }
                            theme::checkbox(ui, &mut self.show_token, "Show token");
                            ui.hyperlink_to("Get your TMDB token", "https://www.themoviedb.org/settings/api");
                            ui.label(RichText::new("Saved locally for future sessions. Clear the field to forget it. TV needs no key.").color(MUTED));
                            ui.label(RichText::new("Token files have owner-only permissions on Unix.").small().color(MUTED));
                        }
                        SettingsPage::About => {
                            ui.heading("SignalSort");
                            ui.label(format!("Version {} · Rust desktop application", env!("CARGO_PKG_VERSION")));
                            ui.add_space(12.0);
                            ui.strong("Metadata sources");
                            ui.hyperlink_to("TVmaze · CC BY-SA", "https://www.tvmaze.com");
                            ui.hyperlink_to("TMDB", "https://www.themoviedb.org");
                            ui.label(RichText::new("This product uses the TMDB API but is not endorsed or certified by TMDB.").color(MUTED));
                            ui.add_space(12.0);
                            ui.strong("Keyboard shortcuts");
                            ui.label("Ctrl+L  Folder path\nCtrl+F  Title search\nCtrl+Enter  Build preview");
                            ui.label(RichText::new("Double-click a file to search. Double-click a chosen result to build previews. Ctrl/Shift selects file rows.").color(MUTED));
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if self.settings_page == SettingsPage::Locations && ui.add_enabled(!self.busy(), egui::Button::new("Save location")).clicked() { self.save_location(); }
                    if ui.button("Done").clicked() { close = true; }
                });
            });
            if !open || close {
                self.save_settings();
                self.show_settings = false;
                self.show_token = false;
            }
        }
        if self.show_skips {
            egui::Window::new("Skipped files / scan details").open(&mut self.show_skips).default_size([650.0, 450.0]).show(ctx, |ui| {
                ui.label("Skipped files are unchecked. Use the Skipped filter and Adjust this file to correct them.");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for row in &self.rows { if let Some(error) = &row.error { ui.separator(); ui.label(row.item.path.display().to_string()); ui.colored_label(YELLOW, error); } }
                    for warning in &self.scan_warnings { ui.separator(); ui.colored_label(YELLOW, warning); }
                });
            });
        }
        if let Some(review) = &self.review {
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("Review rename batch").collapsible(false).resizable(true).default_size([850.0, 500.0]).show(ctx, |ui| {
                ui.heading(format!("Rename {} files?", review.operations.len()));
                ui.label("Files stay in their current folders. Existing files will not be overwritten. Undo is available.");
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| { for operation in &review.operations { ui.separator(); ui.add(egui::Label::new(filename_diff::path_layout(&operation.old, &operation.new, false)).wrap()); ui.add(egui::Label::new(filename_diff::path_layout(&operation.old, &operation.new, true)).wrap()); } });
                ui.separator(); ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() { cancel = true; }
                    let response = ui.add(theme::primary_button(format!("Rename {} files", review.operations.len())));
                    theme::primary_focus(ui, &response);
                    if response.clicked() { confirm = true; }
                });
            });
            if cancel {
                self.review = None;
            }
            if confirm {
                let review = self.review.take().unwrap();
                let store = self.paths.store.clone();
                self.last_rename = None;
                self.spawn(ctx, "Renaming checked files…".into(), move || {
                    Ok(Event::Renamed(store.apply(&review.items)?))
                });
            }
        }
        if self.confirm_undo {
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("Undo last batch?")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        "Restore the filenames in the most recent batch that has not been undone?",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui.button("Restore filenames").clicked() {
                            confirm = true;
                        }
                    });
                });
            if cancel {
                self.confirm_undo = false;
            }
            if confirm {
                self.confirm_undo = false;
                let store = self.paths.store.clone();
                self.last_rename = None;
                self.spawn(ctx, "Restoring filenames…".into(), move || {
                    Ok(Event::Undone(store.undo()?))
                });
            }
        }
    }
    fn load_demo(&mut self) {
        let root = self.paths.settings.parent().unwrap().join("demo-media");
        std::fs::create_dir_all(&root).unwrap();
        for name in [
            "Example.Show.S01E01.mkv",
            "Example.Show.S01E02.mkv",
            "Example.Show.S01E03.mkv",
            "Other.Show.S01E01.mkv",
            "Arrival.2016.mkv",
            "Another.Movie.2024.mp4",
        ] {
            std::fs::write(root.join(name), b"demo file").unwrap();
        }
        self.folder = root.to_string_lossy().into_owned();
        self.receive_scan(core::scan(&root, false).unwrap());
        let i = self
            .rows
            .iter()
            .position(|r| r.item.name().starts_with("Example"))
            .unwrap();
        self.select(i, false, false);
        self.matches = vec![Match {
            id: Some(1),
            title: "Example Show".into(),
            year: "2024".into(),
            label: "Example Show (2024) · English · Demo listing".into(),
            description: "Demonstration data for the Rust desktop workflow.".into(),
            source: "https://www.tvmaze.com".into(),
        }];
        self.result_kind = Some(Kind::Tv);
        self.selected_match = Some(0);
        self.remember_choice();
        let guide = [
            core::Episode {
                season: Some(1),
                number: Some(1),
                name: "Pilot".into(),
                url: None,
            },
            core::Episode {
                season: Some(1),
                number: Some(2),
                name: "Second".into(),
                url: None,
            },
        ];
        let items = self
            .batch_rows()
            .into_iter()
            .map(|i| (i, self.rows[i].item.clone()))
            .collect::<Vec<_>>();
        self.receive_batch(core::prepare_tv(
            &items,
            &self.matches[0],
            &guide,
            &self.paths.store,
        ));
    }
}

impl MediaApp {
    fn draw(&mut self, ctx: &egui::Context) {
        self.poll(ctx);
        if self.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status = "Wait for the operation to finish before closing. Undo history protects interrupted batches.".into();
        } else if ctx.input(|i| i.viewport().close_requested()) {
            self.save_settings();
        }
        if self
            .token_changed
            .is_some_and(|i| i.elapsed() >= Duration::from_millis(400))
        {
            self.save_settings();
        }
        if self.busy() || self.token_changed.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let blocked = self.busy()
            || self.review.is_some()
            || self.confirm_undo
            || self.show_settings
            || self.show_skips
            || self.show_scope
            || self.show_adjust
            || self.show_match_details;
        if !blocked {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                ctx.memory_mut(|m| m.request_focus(egui::Id::new("search")));
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L)) {
                ctx.memory_mut(|m| m.request_focus(egui::Id::new("folder")));
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
                self.start_preview(ctx, false);
            }
        }
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .inner_margin(16.0)
                    .fill(theme::BACKGROUND),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(!blocked, |ui| self.header(ui, ctx));
            });
        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::new()
                    .inner_margin(16.0)
                    .fill(theme::BACKGROUND),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(!blocked, |ui| self.footer(ui, ctx));
                ui.separator();
                ui.horizontal(|ui| {
                    if self.busy() {
                        ui.spinner();
                    }
                    if self.error && ui.button("Error details…").clicked() {
                        self.show_errors = true;
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.status).small().color(if self.error {
                                theme::ERROR_TEXT
                            } else {
                                MUTED
                            }),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.status);
                });
            });
        egui::SidePanel::right("matching")
            .default_width(350.0)
            .width_range(310.0..=500.0)
            .resizable(true)
            .frame(egui::Frame::new().inner_margin(16.0).fill(theme::SURFACE))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!blocked, |ui| self.matching_ui(ui, ctx));
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .inner_margin(16.0)
                    .fill(theme::BACKGROUND),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(!blocked, |ui| self.files_ui(ui, ctx));
            });
        self.dialogs(ctx);
        if self.smoke {
            if !self.screenshot_requested && self.started.elapsed() > Duration::from_millis(300) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                self.screenshot_requested = true;
            }
            ctx.input(|i| {
                for event in &i.events {
                    if let egui::Event::Screenshot { image, .. } = event {
                        let pixels: Vec<u8> =
                            image.pixels.iter().flat_map(|p| p.to_array()).collect();
                        let output = std::env::var("MEDIA_RENAMER_SCREENSHOT")
                            .unwrap_or_else(|_| "/tmp/signalsort.png".into());
                        if let Err(error) = image::save_buffer(
                            &output,
                            &pixels,
                            image.width() as u32,
                            image.height() as u32,
                            image::ColorType::Rgba8,
                        ) {
                            eprintln!("Screenshot failed: {error}");
                        }
                    }
                }
            });
            if self.started.elapsed() > Duration::from_secs(2) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}

impl eframe::App for MediaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, egui::Context, MediaApp) {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths {
            settings: temp.path().join("config/settings.json"),
            store: core::Store {
                folder: temp.path().join("history"),
            },
            legacy_settings: temp.path().join("missing.json"),
        };
        let ctx = egui::Context::default();
        let mut app = MediaApp::new(&ctx, paths, false);
        let media = temp.path().join("media");
        std::fs::create_dir(&media).unwrap();
        for name in [
            "Alpha.S01E01.mkv",
            "Alpha.S01E02.mkv",
            "Beta.S01E01.mkv",
            "Movie.mp4",
        ] {
            std::fs::write(media.join(name), b"test media").unwrap();
        }
        app.folder = media.to_string_lossy().into_owned();
        app.receive_scan(core::scan(&media, false).unwrap());
        (temp, ctx, app)
    }
    fn wait(app: &mut MediaApp, ctx: &egui::Context) {
        let start = Instant::now();
        while app.busy() && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(5));
            app.poll(ctx);
        }
        assert!(!app.busy(), "background operation timed out");
    }
    #[test]
    fn status_distinguishes_skip_and_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("Show.S01E01.mkv");
        std::fs::write(&path, b"test").unwrap();
        let mut row = Row::new(core::parse(path).unwrap());
        assert_eq!(row.status(), "Needs match");
        row.item.proposed = row.item.name();
        assert_eq!(row.status(), "Unchanged");
        row.item.proposed = "Show - Pilot.mkv".into();
        assert_eq!(row.status(), "Ready");
        row.error = Some("missing episode".into());
        assert_eq!(row.status(), "Skipped");
    }
    #[test]
    fn show_scope_preserves_each_episode_and_excludes_other_shows() {
        let (_temp, _ctx, mut app) = fixture();
        assert_eq!(app.batch_rows(), vec![0, 1]);
        app.season = 8;
        app.episode = 9;
        assert_eq!(app.rows[1].item.episode, Some(2));
        app.collection = Some("show:beta".into());
        // Whole-show grouping remains explicit and includes filtered-out files.
        assert_eq!(app.batch_rows(), vec![0, 1]);
        app.reconcile_selection();
        assert_eq!(app.active, Some(2));
        assert_eq!(app.batch_rows(), vec![2]);
    }
    #[test]
    fn selected_scope_uses_highlighted_visible_rows() {
        let (_temp, _ctx, mut app) = fixture();
        app.scope = Scope::Selected;
        app.select(2, true, false);
        assert_eq!(app.batch_rows(), vec![0, 2]);
        app.collection = Some("show:alpha".into());
        assert_eq!(app.batch_rows(), vec![0]);
    }
    #[test]
    fn scope_inspector_counts_seasons_hidden_rows_and_exact_files() {
        let (_temp, _ctx, mut app) = fixture();
        app.rows[1].item.season = Some(2);
        app.rows[0].item.proposed = "Alpha - Pilot.mkv".into();
        app.status_filter = "Needs match".into();
        assert_eq!(app.preview_rows(), vec![0, 1]);
        let (summary, hidden) = app.scope_summary();
        assert!(summary.contains("2 files across 2 seasons"));
        assert_eq!(hidden, 1);
        app.scope = Scope::Selected;
        app.rows[1].selected = true;
        assert_eq!(app.preview_rows(), vec![1]);
        assert_eq!(app.scope_summary().1, 0);
        app.scope = Scope::File;
        app.season = 0;
        assert_eq!(app.preview_rows(), vec![0]);
        assert!(app.scope_summary().0.contains("1 season"));
        app.kind = Kind::Movie;
        assert_eq!(app.preview_rows(), vec![0]);
    }
    #[test]
    fn remembered_show_choice_survives_group_switches() {
        let (_temp, _ctx, mut app) = fixture();
        app.matches = vec![Match {
            id: Some(1),
            title: "Alpha".into(),
            year: String::new(),
            description: String::new(),
            label: "Alpha".into(),
            source: "https://www.tvmaze.com/shows/1".into(),
        }];
        app.result_kind = Some(Kind::Tv);
        app.selected_match = Some(0);
        app.query = "Corrected title".into();
        app.remember_choice();
        app.select(2, false, false);
        assert!(app.matches.is_empty());
        app.select(1, false, false);
        assert_eq!(app.selected_match, Some(0));
        assert_eq!(app.query, "Corrected title");
    }
    #[test]
    fn stage_and_review_do_not_rename_without_confirmation() {
        let (_temp, ctx, mut app) = fixture();
        let path = app.rows[0].item.path.clone();
        app.filename = "Alpha - Pilot.mkv".into();
        app.stage_manual(&ctx);
        wait(&mut app, &ctx);
        assert!(app.rows[0].checked);
        assert_eq!(app.rows[0].status(), "Ready");
        assert!(path.exists());
        app.start_review(&ctx);
        wait(&mut app, &ctx);
        assert_eq!(app.review.as_ref().unwrap().operations.len(), 1);
        assert!(path.exists());
        assert!(!app.paths.store.folder.exists());
        app.review = None;
        assert!(path.exists());
    }
    #[test]
    fn failed_manual_correction_keeps_previous_preview() {
        let (_temp, ctx, mut app) = fixture();
        app.filename = "Alpha - Pilot.mkv".into();
        app.stage_manual(&ctx);
        wait(&mut app, &ctx);
        app.filename = "../escape.mkv".into();
        app.stage_manual(&ctx);
        wait(&mut app, &ctx);
        assert!(app.error);
        assert_eq!(app.rows[0].item.proposed, "Alpha - Pilot.mkv");
    }
    #[test]
    fn empty_filter_clears_the_active_match() {
        let (_temp, _ctx, mut app) = fixture();
        app.status_filter = "Skipped".into();
        app.reconcile_selection();
        assert!(app.active.is_none());
        assert!(app.batch_rows().is_empty());
    }
    fn render_ui(
        app: &mut MediaApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 820.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        )
    }
    fn label_position(output: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
        fn find(shape: &egui::epaint::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                egui::epaint::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, label)),
                _ => None,
            }
        }
        output.shapes.iter().find_map(|shape| {
            find(&shape.shape, label).filter(|pos| shape.clip_rect.contains(*pos))
        })
    }
    fn click_label(app: &mut MediaApp, ctx: &egui::Context, label: &str) {
        let output = render_ui(app, ctx, vec![]);
        let pos =
            label_position(&output, label).unwrap_or_else(|| panic!("Missing UI control: {label}"));
        render_ui(
            app,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        render_ui(
            app,
            ctx,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    #[test]
    fn batch_menu_preserves_visible_only_checks_and_global_clear() {
        let (_temp, ctx, mut app) = fixture();
        app.rows[0].item.proposed = "Alpha - Pilot.mkv".into();
        app.rows[2].item.proposed = "Beta - Pilot.mkv".into();
        app.collection = Some("show:alpha".into());
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "Batch actions");
        click_label(&mut app, &ctx, "Check ready files");
        assert!(app.rows[0].checked);
        assert!(!app.rows[2].checked);
        app.rows[2].checked = true;
        click_label(&mut app, &ctx, "Batch actions");
        click_label(&mut app, &ctx, "Clear checks");
        assert!(app.rows.iter().all(|r| !r.checked));
    }
    #[test]
    fn menus_reach_corrections_settings_and_undo_without_renaming() {
        let (_temp, ctx, mut app) = fixture();
        let original = app.rows[0].item.path.clone();
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "More");
        click_label(&mut app, &ctx, "Adjust this file…");
        assert!(app.show_adjust);
        app.filename = "Alpha - Pilot.mkv".into();
        click_label(&mut app, &ctx, "Update file preview");
        wait(&mut app, &ctx);
        assert!(!app.show_adjust);
        assert!(app.rows[0].checked && original.exists());
        click_label(&mut app, &ctx, "Settings");
        assert!(app.show_settings);
        let output = render_ui(&mut app, &ctx, vec![]);
        assert!(label_position(&output, "Include subfolders").is_some());
        assert!(label_position(&output, "TMDB API Read Access Token").is_none());
        click_label(&mut app, &ctx, "Matching");
        let output = render_ui(&mut app, &ctx, vec![]);
        assert!(label_position(&output, "TMDB API Read Access Token").is_some());
        click_label(&mut app, &ctx, "About & sources");
        let output = render_ui(&mut app, &ctx, vec![]);
        assert!(label_position(&output, "TVmaze · CC BY-SA").is_some());
        click_label(&mut app, &ctx, "Done");
        click_label(&mut app, &ctx, "Tools");
        click_label(&mut app, &ctx, "Undo last batch…");
        assert!(app.confirm_undo);
        assert!(original.exists());
        assert!(!app.paths.store.folder.exists());
        app.confirm_undo = false;
        app.select(3, false, false);
        app.start_search(&ctx);
        assert!(app.show_settings && app.settings_page == SettingsPage::Matching);
        assert!(!app.busy());
    }
    #[test]
    fn saved_locations_reopen_and_offline_switches_do_not_leave_stale_rows() {
        let (temp, ctx, mut app) = fixture();
        let folder = app.folder.clone();
        let original = app.rows[0].item.path.clone();
        app.location_name = "TV library".into();
        app.location_path = folder.clone();
        app.location_recursive = false;
        assert!(app.save_location());
        let local = app.editing_location.clone().unwrap();
        app.use_location(&ctx, &local);
        wait(&mut app, &ctx);
        assert_eq!(app.rows.len(), 4);
        assert!(!app.recursive);
        let paths = app.paths.clone();
        let restart_ctx = egui::Context::default();
        let mut restarted = MediaApp::new(&restart_ctx, paths, false);
        wait(&mut restarted, &restart_ctx);
        assert_eq!(restarted.folder, folder);
        assert_eq!(restarted.rows.len(), 4);
        assert!(!restarted.recursive);
        app.edit_location(None);
        app.location_name = "Offline NAS".into();
        app.location_path = temp
            .path()
            .join("disconnected-share/TV")
            .display()
            .to_string();
        assert!(app.save_location(), "Offline paths must be saveable");
        let offline = app.editing_location.clone().unwrap();
        app.use_location(&ctx, &offline);
        assert!(app.rows.is_empty() && app.active.is_none());
        wait(&mut app, &ctx);
        assert!(app.error && app.rows.is_empty());
        assert_eq!(app.paths.load().unwrap().locations.len(), 2);
        assert!(original.exists());
        assert!(!app.paths.store.folder.exists());
        // Reconnecting or selecting a reachable location recovers without data loss.
        app.use_location(&ctx, &local);
        wait(&mut app, &ctx);
        assert!(!app.error && app.rows.len() == 4);
        app.remove_location(&local);
        assert!(app.paths.load().unwrap().last_location.is_none());
        assert!(
            original.exists(),
            "Removing a bookmark must not delete media"
        );
    }
    #[test]
    fn location_editing_round_trips_and_failed_saves_keep_existing_profiles() {
        let (temp, _ctx, mut app) = fixture();
        app.location_name = "Original".into();
        app.location_path = app.folder.clone();
        assert!(app.save_location());
        let id = app.editing_location.clone().unwrap();
        app.location_name = "Renamed library".into();
        app.location_recursive = false;
        assert!(app.save_location());
        let loaded = app.paths.load().unwrap();
        assert_eq!(loaded.locations.len(), 1);
        assert_eq!(loaded.locations[0].id, id);
        assert_eq!(loaded.locations[0].name, "Renamed library");
        assert!(!loaded.locations[0].recursive);
        // Force a persistence error using a temporary directory as the file target.
        let file = app.paths.settings.clone();
        app.paths.settings = temp.path().to_path_buf();
        app.location_name = "Unsaved edit".into();
        assert!(!app.save_location());
        assert_eq!(app.settings.locations[0].name, "Renamed library");
        app.paths.settings = file;
        assert_eq!(
            app.paths.load().unwrap().locations[0].name,
            "Renamed library"
        );
        app.edit_location(None);
        app.location_name = "Duplicate".into();
        app.location_path = app.folder.clone();
        assert!(!app.save_location());
        assert_eq!(app.settings.locations.len(), 1);
    }
    #[test]
    fn location_controls_save_and_use_the_current_folder() {
        let (_temp, ctx, mut app) = fixture();
        let original = app.rows[0].item.path.clone();
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "File");
        click_label(&mut app, &ctx, "Save current location…");
        assert!(app.show_settings && app.settings_page == SettingsPage::Locations);
        app.location_name = "TV library".into();
        click_label(&mut app, &ctx, "Save location");
        assert_eq!(app.settings.locations.len(), 1);
        click_label(&mut app, &ctx, "Use location");
        wait(&mut app, &ctx);
        assert!(!app.show_settings);
        assert_eq!(app.rows.len(), 4);
        assert!(original.exists());
        click_label(&mut app, &ctx, "TV library");
        click_label(&mut app, &ctx, "Manage locations…");
        assert!(app.show_settings && app.settings_page == SettingsPage::Locations);
    }
    fn right_click_label(app: &mut MediaApp, ctx: &egui::Context, label: &str) {
        let output = render_ui(app, ctx, vec![]);
        let pos = label_position(&output, label).unwrap_or_else(|| panic!("Missing row: {label}"));
        render_ui(
            app,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        render_ui(
            app,
            ctx,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    #[test]
    fn skipped_count_and_status_open_the_correct_correction_without_renaming() {
        let (_temp, ctx, mut app) = fixture();
        app.rows[0].item.proposed = "Alpha - Pilot.mkv".into();
        app.rows[0].checked = true;
        app.rows[2].error = Some("Episode missing from guide.".into());
        app.collection = Some("show:alpha".into());
        let original = app.rows[2].item.path.clone();
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "1 skipped");
        assert!(app.collection.is_none());
        assert_eq!(app.status_filter, "Skipped");
        assert_eq!(app.active, Some(2));
        assert!(app.rows[0].checked, "Filtering must preserve hidden checks");
        click_label(&mut app, &ctx, "Skipped…");
        assert!(app.show_adjust);
        let output = render_ui(&mut app, &ctx, vec![]);
        assert!(label_position(&output, "Episode missing from guide.").is_some());
        app.filename = "Beta - Pilot.mkv".into();
        click_label(&mut app, &ctx, "Update file preview");
        wait(&mut app, &ctx);
        assert_eq!(app.rows[2].status(), "Ready");
        assert!(app.rows[2].checked && original.exists());
        assert!(!app.paths.store.folder.exists());
    }
    #[test]
    fn context_menu_targets_its_row_and_keeps_non_ready_files_unchecked() {
        let (_temp, ctx, mut app) = fixture();
        app.rows[2].item.proposed = "Beta - Pilot.mkv".into();
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        right_click_label(&mut app, &ctx, "Beta.S01E01.mkv");
        let output = render_ui(&mut app, &ctx, vec![]);
        assert!(label_position(&output, "Open containing folder").is_some());
        click_label(&mut app, &ctx, "Include in rename");
        assert!(app.rows[2].checked);
        assert_eq!(app.active, Some(0));
        right_click_label(&mut app, &ctx, "Beta.S01E01.mkv");
        click_label(&mut app, &ctx, "Exclude from rename");
        assert!(!app.rows[2].checked);
        right_click_label(&mut app, &ctx, "Beta.S01E01.mkv");
        click_label(&mut app, &ctx, "Adjust filename…");
        assert!(app.show_adjust);
        assert_eq!(app.active, Some(2));
        app.show_adjust = false;
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        app.file_action(&ctx, 0, FileAction::ToggleChecked);
        assert!(!app.rows[0].checked);
        for row in app.rows.iter_mut().take(3) {
            row.item.query.clear();
        }
        right_click_label(&mut app, &ctx, "Movie.mp4");
        click_label(&mut app, &ctx, "Search title online");
        assert_eq!(
            app.active,
            Some(3),
            "settings={}, busy={}, status={}",
            app.show_settings,
            app.busy(),
            app.status
        );
        assert!(app.show_settings && app.settings_page == SettingsPage::Matching);
        assert!(
            !app.busy(),
            "Missing movie credentials must stop before network access"
        );
    }
    #[test]
    fn show_context_counts_the_whole_group_without_changing_the_selected_scope() {
        let (_temp, _ctx, mut app) = fixture();
        app.rows[1].item.season = Some(2);
        app.scope = Scope::File;
        app.status_filter = "Ready".into(); // Metadata still includes hidden group members.
        let (title, details) = app.show_context().unwrap();
        assert_eq!(title, "Alpha");
        assert!(details.contains("2 episode files") && details.contains("2 seasons"));
        assert!(details.contains("S01E01"));
        assert_eq!(app.preview_rows(), vec![0]);
        assert!(app.selected_match.is_none());
    }
    #[test]
    fn retry_replaces_a_failed_scan_state_with_the_new_result() {
        let (temp, ctx, mut app) = fixture();
        app.start_scan(&ctx);
        assert!(matches!(
            app.location_states.get(&app.folder),
            Some(LocationState::Scanning)
        ));
        wait(&mut app, &ctx);
        assert!(matches!(
            app.location_states.get(&app.folder),
            Some(LocationState::Available { files: 4, .. })
        ));
        app.edit_location(None);
        app.location_name = "NAS TV".into();
        let share = temp.path().join("disconnected-share");
        app.location_path = share.display().to_string();
        assert!(app.save_location());
        let id = app.editing_location.clone().unwrap();
        app.use_location(&ctx, &id);
        wait(&mut app, &ctx);
        assert!(matches!(
            app.location_states.get(&app.folder),
            Some(LocationState::Unavailable(_))
        ));
        assert!(app.rows.is_empty());
        std::fs::create_dir(&share).unwrap();
        std::fs::write(share.join("Show.S01E01.mkv"), b"temporary media").unwrap();
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "Retry");
        wait(&mut app, &ctx);
        assert!(!app.error && app.rows.len() == 1);
        assert!(matches!(
            app.location_states.get(&app.folder),
            Some(LocationState::Available {
                files: 1,
                warnings: 0
            })
        ));
        assert_eq!(
            app.paths.load().unwrap().last_location.as_deref(),
            Some(id.as_str())
        );
    }
    #[test]
    fn rename_completion_undo_requires_confirmation_and_restores_temporary_files() {
        let (_temp, ctx, mut app) = fixture();
        let old = app.rows[0].item.path.clone();
        let new = old.with_file_name("Alpha - Pilot.mkv");
        app.filename = "Alpha - Pilot.mkv".into();
        app.stage_manual(&ctx);
        wait(&mut app, &ctx);
        app.start_review(&ctx);
        wait(&mut app, &ctx);
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "Rename 1 files");
        wait(&mut app, &ctx);
        assert_eq!(app.last_rename, Some(1));
        assert!(new.exists() && !old.exists());
        click_label(&mut app, &ctx, "Undo…");
        assert!(
            app.confirm_undo && new.exists(),
            "Opening Undo must not change a file"
        );
        click_label(&mut app, &ctx, "Restore filenames");
        wait(&mut app, &ctx);
        assert!(app.last_rename.is_none());
        assert!(old.exists() && !new.exists());
        assert_eq!(std::fs::read(old).unwrap(), b"test media");
    }
    #[test]
    fn failed_new_batch_clears_an_older_completion_notice() {
        let (_temp, ctx, mut app) = fixture();
        let old = app.rows[0].item.path.clone();
        let target = old.with_file_name("Occupied.mkv");
        app.filename = "Occupied.mkv".into();
        app.stage_manual(&ctx);
        wait(&mut app, &ctx);
        app.start_review(&ctx);
        wait(&mut app, &ctx);
        app.last_rename = Some(5);
        std::fs::write(&target, b"another client").unwrap();
        for _ in 0..3 {
            render_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, "Rename 1 files");
        wait(&mut app, &ctx);
        assert!(app.last_rename.is_none() && app.error);
        assert!(old.exists());
        assert_eq!(std::fs::read(target).unwrap(), b"another client");
    }
    #[test]
    fn desktop_layout_keeps_primary_actions_inside_window() {
        for (width, height, state, scale) in [
            (1024.0, 720.0, "populated", 1.0),
            (1280.0, 820.0, "populated", 1.0),
            (1024.0, 720.0, "empty", 1.0),
            (950.0, 680.0, "hidden", 1.0),
            (1280.0, 820.0, "error", 1.0),
            (1280.0, 820.0, "populated", 1.25),
        ] {
            let (_temp, ctx, mut app) = fixture();
            ctx.set_zoom_factor(scale);
            if state == "empty" {
                app.rows.clear();
                app.active = None;
            } else {
                app.rows[0].item.proposed = "A very long episode title with additional release information and a descriptive subtitle.mkv".into();
                app.query = "A long show title with a descriptive subtitle".into();
            }
            if state == "hidden" {
                app.rows[1].item.proposed = "Alpha - Second.mkv".into();
                app.status_filter = "Needs match".into();
            }
            if state == "error" {
                app.fail("Cannot match this episode. Choose a different listing or adjust the season and episode, then build the preview again.");
            }
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let mut output = None;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                };
                output = Some(ctx.run(input, |ctx| app.draw(ctx)));
            }
            if state != "empty" {
                for label in ["Current filename", "Proposed filename", "Status"] {
                    assert!(
                        label_position(output.as_ref().unwrap(), label).is_some(),
                        "Table column hidden at {width}x{height}, scale {scale}: {label}"
                    );
                }
            }
            assert!(
                rect.contains_rect(app.preview_rect),
                "preview action outside window: {:?}",
                app.preview_rect
            );
            assert!(
                rect.contains_rect(app.rename_rect),
                "rename action outside window: {:?}",
                app.rename_rect
            );
        }
    }
}
