#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod art;
mod editor;
mod local;
mod network;
mod preview;
mod view;

use editor::Editor;
use gpui::{prelude::*, *};
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{InputEvent, InputState},
};
use local::Operation;
use std::{
    fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use vaultnote_core::{
    embedded_relay::EmbeddedRelayStatus,
    error::{AppError, CommandError},
    models::*,
    nearby_pairing::PendingNearbyPairing,
    runtime::RuntimeState,
    storage,
    sync_engine::SyncConnectionStatus,
};
use zeroize::Zeroizing;

type Field = Entity<InputState>;
type Result<T> = std::result::Result<T, AppError>;
type Cx<'a> = Context<'a, Vault>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setup {
    Choose,
    Local,
    Android,
    Backup,
}

#[derive(Clone, Debug)]
enum Cmd {
    Setup(Setup),
    ToggleStorage,
    Encrypt,
    ImportBackup,
    Proceed,
    Cancel,
    Unlock,
    Lock,
    New,
    Open(String),
    Section(&'static str),
    Page(usize),
    Save,
    KeepCopy,
    Pin,
    Favorite,
    Archive,
    Trash,
    Restore,
    Attach,
    Export(String),
    Preview(String),
    ClosePreview,
    Zoom(i8),
    Add(bool),
    Check(usize),
    Remove(usize),
    Reset,
    Network,
    Host,
    RecoverHost,
    Manual,
    Sync,
    Approve(String),
    Reject(String),
    Pause,
    UnlockSync,
    Find,
    Focus,
    Quit,
}
struct Vault {
    runtime: Arc<RuntimeState>,
    pool: tokio::runtime::Handle,
    auth: AuthStatus,
    setup: Setup,
    plaintext: bool,
    operation: Option<Operation>,
    phone_approved: bool,
    password: Field,
    confirm: Field,
    search: Field,
    section: &'static str,
    offset: usize,
    items: Vec<VaultItemSummary>,
    editor: Option<Editor>,
    gallery: preview::Gallery,
    dirty: bool,
    save_due: Option<Instant>,
    search_due: Option<Instant>,
    error: Option<String>,
    notice: String,
    conflict: bool,
    network_open: bool,
    focus_mode: bool,
    sync: Option<SyncConnectionStatus>,
    host: Option<EmbeddedRelayStatus>,
    pending: Vec<PendingNearbyPairing>,
    job: Option<tokio::task::AbortHandle>,
    last_poll: Instant,
    last_sync: Instant,
    session: u64,
    sync_message: String,
    paused: bool,
    manual: Option<(Instant, Zeroizing<String>)>,
}

fn field(value: &str, hint: &'static str, masked: bool, window: &mut Window, cx: &mut Cx) -> Field {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(hint)
            .default_value(value.to_owned())
            .masked(masked)
    })
}
fn focus(input: &Field, w: &mut Window, cx: &mut Cx) {
    input.update(cx, |s, cx| s.focus(w, cx));
}

impl Vault {
    fn new(
        runtime: Arc<RuntimeState>,
        pool: tokio::runtime::Handle,
        auth: AuthStatus,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Self {
        let mut app = Self {
            runtime,
            pool,
            auth,
            setup: Setup::Choose,
            plaintext: false,
            operation: None,
            phone_approved: false,
            password: field("", "Password", true, w, cx),
            confirm: field("", "Confirm password", true, w, cx),
            search: field("", "Search all notes", false, w, cx),
            section: "active",
            offset: 0,
            items: vec![],
            editor: None,
            gallery: preview::Gallery::default(),
            dirty: false,
            save_due: None,
            search_due: None,
            error: None,
            notice: String::new(),
            conflict: false,
            network_open: false,
            focus_mode: false,
            sync: None,
            host: None,
            pending: vec![],
            job: None,
            last_poll: Instant::now(),
            last_sync: Instant::now(),
            session: 0,
            sync_message: String::new(),
            paused: false,
            manual: None,
        };
        app.credentials(w, cx);
        app.clear_search(w, cx);
        if app.auth.unlocked {
            if let Err(e) = app.opened(w, cx) {
                app.fail(e)
            }
        } else if !app.auth.setup_required {
            focus(&app.password, w, cx);
        }
        // The welcome and empty-library screens may have no focused input.
        let target = cx.weak_entity();
        cx.intercept_keystrokes(move |event, w, cx| {
            let k = &event.keystroke;
            let _ = target.update(cx, |v, cx| {
                if v.gallery.viewer.is_some() {
                    let command = match k.key.as_str() {
                        "escape" => Some(Cmd::ClosePreview),
                        "+" | "=" => Some(Cmd::Zoom(1)),
                        "-" => Some(Cmd::Zoom(-1)),
                        "0" => Some(Cmd::Zoom(0)),
                        "w" if k.modifiers.platform || k.modifiers.control => {
                            Some(Cmd::ClosePreview)
                        }
                        "q" if k.modifiers.platform || k.modifiers.control => Some(Cmd::Quit),
                        "l" if k.modifiers.platform || k.modifiers.control => Some(Cmd::Lock),
                        _ => None,
                    };
                    if let Some(command) = command {
                        v.dispatch(command, w, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                if k.key == "tab" {
                    if k.modifiers.shift {
                        w.focus_prev()
                    } else {
                        w.focus_next()
                    }
                    cx.stop_propagation();
                    return;
                }
                if k.key == "enter" && (!v.auth.unlocked || v.network_open || v.operation.is_some())
                {
                    let first = v.password.read(cx).focus_handle(cx).is_focused(w);
                    let second = v.confirm.read(cx).focus_handle(cx).is_focused(w);
                    if first || second {
                        let new_secret = matches!(v.operation, Some(Operation::Encrypt))
                            || v.auth.setup_required
                            || (v.network_open && !v.sync.as_ref().is_some_and(|s| s.configured));
                        if new_secret && first {
                            focus(&v.confirm, w, cx);
                        } else if v.operation.is_some() {
                            v.dispatch(Cmd::Proceed, w, cx);
                        } else if !v.auth.unlocked {
                            v.dispatch(Cmd::Unlock, w, cx);
                        } else if v.sync.as_ref().is_some_and(|s| s.requires_password) {
                            v.dispatch(Cmd::UnlockSync, w, cx);
                        } else if new_secret && !v.runtime.embedded_relay().is_enabled() {
                            // Token rotation always needs an explicit click.
                            v.dispatch(Cmd::Host, w, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                }
                let cmd = if k.modifiers.platform
                    || (k.modifiers.control && !cfg!(target_os = "macos"))
                {
                    match k.key.as_str() {
                        "n" => Cmd::New,
                        "k" => Cmd::Find,
                        "." => Cmd::Focus,
                        "s" => Cmd::Save,
                        "l" => Cmd::Lock,
                        "q" | "w" => Cmd::Quit,
                        _ => return,
                    }
                } else if k.key == "escape" && v.operation.is_some() {
                    Cmd::Cancel
                } else if k.key == "escape" && v.auth.setup_required {
                    Cmd::Setup(Setup::Choose)
                } else if k.key == "escape" && v.focus_mode {
                    Cmd::Focus
                } else if k.key == "escape" && v.network_open {
                    Cmd::Network
                } else {
                    return;
                };
                v.dispatch(cmd, w, cx);
                cx.stop_propagation();
            });
        })
        .detach();
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |v, cx| v.can_close(cx)).unwrap_or(true)
        });
        cx.on_app_quit(|this, cx| {
            let _ = this.flush(cx);
            async {}
        })
        .detach();
        cx.spawn_in(w, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                if this.update_in(cx, |v, w, cx| v.tick(w, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        app
    }
    fn credentials(&mut self, w: &mut Window, cx: &mut Cx) {
        self.password = field(
            "",
            if matches!(self.operation, Some(Operation::Import(..))) {
                "Backup password"
            } else if self.network_open {
                "Sync password"
            } else {
                "Vault password"
            },
            true,
            w,
            cx,
        );
        self.confirm = field("", "Repeat password", true, w, cx);
    }
    fn clear_search(&mut self, w: &mut Window, cx: &mut Cx) {
        self.search = field("", "Search all notes", false, w, cx);
        self.search_due = None;
        cx.subscribe(&self.search, |v, _, evt: &InputEvent, cx| {
            if matches!(evt, InputEvent::Change) {
                v.offset = 0;
                v.search_due = Some(Instant::now() + Duration::from_millis(150));
                cx.notify();
            }
        })
        .detach();
    }
    fn tick(&mut self, w: &mut Window, cx: &mut Cx) {
        if !self.auth.unlocked || self.operation.is_some() {
            return;
        }
        if self
            .manual
            .as_ref()
            .is_some_and(|(since, _)| since.elapsed() >= Duration::from_secs(90))
        {
            self.manual = None;
            cx.notify();
        }
        if self.save_due.is_some_and(|t| Instant::now() >= t) {
            if let Err(e) = self.flush(cx) {
                self.fail(e)
            }
            cx.notify();
        }
        if self.search_due.is_some_and(|t| Instant::now() >= t) {
            self.search_due = None;
            if let Err(e) = self.refresh(cx) {
                self.fail(e)
            }
            cx.notify();
        }
        self.poll_network(w, cx);
    }
    fn can_close(&mut self, cx: &mut Cx) -> bool {
        if self.operation.is_some() && self.job.is_some() {
            return false;
        }
        if !self.auth.unlocked {
            return !self.dirty;
        }
        if let Err(e) = self.flush(cx) {
            self.fail(e);
            cx.notify();
            return false;
        }
        true
    }
    fn fail(&mut self, e: AppError) {
        self.error = Some(match e {
            AppError::InvalidInput { field, reason } => format!("{field} · {reason}"),
            AppError::SyncChangedLocally if self.dirty => {
                self.conflict = true;
                "This note changed on another device. Keep your draft as a separate copy.".into()
            }
            other => CommandError::from(other).message.into(),
        });
    }
    fn refresh(&mut self, cx: &Cx) -> Result<()> {
        let q = self.search.read(cx).value();
        self.items = self
            .runtime
            .with_services(|s| s.vault.page(self.section, &q, self.offset))?;
        self.sync = Some(self.runtime.with_services(|s| s.sync.status())?);
        Ok(())
    }
    fn opened(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        self.refresh(cx)?;
        if !self.dirty {
            if let Some(first) = self.items.first() {
                self.show(first.id.clone(), w, cx)?;
            }
        } else {
            self.notice = "Unsaved draft recovered".into();
            self.save_due = Some(Instant::now());
        }
        if self.paused {
            return Ok(());
        }
        if self.runtime.embedded_relay().is_enabled()
            && self.sync.as_ref().is_some_and(|s| s.configured)
        {
            self.network(Cmd::Host, w, cx)?;
        } else if self.sync.as_ref().is_some_and(|s| s.unlocked) {
            self.network(Cmd::Sync, w, cx)?;
        }
        Ok(())
    }
    fn dispatch(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) {
        self.error = None;
        if let Err(e) = self.act(cmd, w, cx) {
            self.fail(e)
        }
        cx.notify();
    }
    fn act(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) -> Result<()> {
        if matches!(cmd, Cmd::Quit) {
            if self.can_close(cx) {
                cx.quit()
            }
            return Ok(());
        }
        if self.operation.is_some() {
            if self.job.is_some() || matches!(self.operation, Some(Operation::Recovery)) {
                return Ok(());
            }
            return match cmd {
                Cmd::Cancel | Cmd::Lock => {
                    self.operation = None;
                    self.credentials(w, cx);
                    if matches!(cmd, Cmd::Lock) {
                        self.act(Cmd::Lock, w, cx)?;
                    }
                    Ok(())
                }
                Cmd::Proceed => self.run_operation(w, cx),
                _ => Ok(()),
            };
        }
        if !self.auth.unlocked {
            if self.job.is_some() {
                return Ok(());
            }
            if self.auth.setup_required {
                if let Cmd::Setup(choice) = cmd {
                    self.setup = choice;
                    self.plaintext = false;
                    self.credentials(w, cx);
                    if choice != Setup::Choose {
                        focus(&self.password, w, cx);
                    }
                    return Ok(());
                }
                if self.setup == Setup::Choose {
                    return Ok(());
                }
                if matches!(cmd, Cmd::ToggleStorage) {
                    self.plaintext = !self.plaintext;
                    self.credentials(w, cx);
                    if !self.plaintext {
                        focus(&self.password, w, cx);
                    }
                    return Ok(());
                }
            }
            if !matches!(cmd, Cmd::Unlock) {
                return Ok(());
            }
            let pass = Zeroizing::new(self.password.read(cx).value().to_string());
            let plaintext = self.auth.setup_required && self.plaintext;
            if self.auth.setup_required && !plaintext {
                vaultnote_core::validation::validate_password(&pass)?;
                if self.confirm.read(cx).value().as_str() != pass.as_str() {
                    self.error = Some("The passwords don’t match.".into());
                    return Ok(());
                }
            }
            let rt = self.runtime.clone();
            let setup = self.auth.setup_required;
            self.credentials(w, cx);
            let task = self.pool.spawn_blocking(move || {
                if plaintext {
                    rt.initialize_unencrypted()
                } else if setup {
                    rt.initialize(&pass)
                } else {
                    rt.unlock(&pass)
                }
            });
            self.job = Some(task.abort_handle());
            cx.spawn_in(w, async move |this, cx| {
                let result = task.await.unwrap_or(Err(AppError::StateLock));
                this.update_in(cx, |v, w, cx| {
                    v.job = None;
                    match result {
                        Ok(a) => {
                            v.auth = a;
                            v.plaintext = false;
                            v.error = None;
                            if let Err(e) = v.opened(w, cx) {
                                v.fail(e)
                            } else if setup && v.setup == Setup::Android {
                                v.dispatch(Cmd::Network, w, cx);
                            } else if setup && v.setup == Setup::Backup {
                                v.dispatch(Cmd::ImportBackup, w, cx);
                            }
                        }
                        Err(e) => {
                            v.fail(e);
                            focus(&v.password, w, cx);
                        }
                    }
                    cx.notify()
                })
                .ok();
            })
            .detach();
            return Ok(());
        }
        if matches!(
            cmd,
            Cmd::Network | Cmd::New | Cmd::Section(_) | Cmd::Find | Cmd::Pause | Cmd::Lock
        ) {
            self.manual = None;
            self.focus_mode = false;
            if self.network_open && !matches!(cmd, Cmd::Pause) {
                self.setup = Setup::Choose;
                if !matches!(cmd, Cmd::Network | Cmd::Lock) {
                    self.credentials(w, cx);
                }
            }
        }
        match cmd {
            Cmd::Preview(id) => self.open_preview(id, w, cx)?,
            Cmd::ClosePreview => self.close_preview(w),
            Cmd::Zoom(direction) => {
                if let Some(viewer) = &mut self.gallery.viewer {
                    let factor = match direction {
                        0 => 0.,
                        1 => 1.5,
                        _ => 1. / 1.5,
                    };
                    viewer.adjust(preview::Viewer::viewport(w), factor, Point::default());
                }
            }
            Cmd::Encrypt | Cmd::ImportBackup => self.begin_operation(cmd, w, cx)?,
            Cmd::Lock => {
                if self.auth.encryption_mode != VaultEncryptionMode::Password {
                    return Ok(());
                }
                // Preserve a failed draft behind the password screen. Never let a failed write veto Lock.
                let _ = self.flush(cx);
                self.session += 1;
                if let Some(j) = self.job.take() {
                    j.abort()
                }
                self.auth = self.runtime.lock()?;
                self.sync_gallery(w, cx);
                self.items.clear();
                if !self.dirty {
                    self.editor = None
                }
                self.network_open = false;
                self.pending.clear();
                self.phone_approved = false;
                self.sync_message.clear();
                self.sync = None;
                self.host = None;
                self.section = "active";
                self.offset = 0;
                self.clear_search(w, cx);
                self.credentials(w, cx);
                focus(&self.password, w, cx);
            }
            Cmd::Network => {
                self.network_open = !self.network_open;
                self.credentials(w, cx);
                self.refresh(cx)?;
                if self.network_open && !self.sync.as_ref().is_some_and(|s| s.unlocked) {
                    focus(&self.password, w, cx);
                }
            }
            Cmd::Focus => {
                if self.editor.is_some() && !self.network_open {
                    self.focus_mode = !self.focus_mode;
                }
            }
            Cmd::Find => {
                self.network_open = false;
                focus(&self.search, w, cx)
            }
            Cmd::Manual => {
                if self.manual.take().is_none() && self.network_open {
                    let host = self.host.as_ref().ok_or(AppError::InvalidState)?;
                    let token = self.runtime.with_services(|s| {
                        s.sync.authentication_token_for(
                            host.vault_id.as_deref().ok_or(AppError::RelayIdentity)?,
                            host.certificate_sha256
                                .as_deref()
                                .ok_or(AppError::RelayIdentity)?,
                        )
                    })?;
                    self.manual = Some((Instant::now(), token));
                }
            }
            Cmd::Host
            | Cmd::RecoverHost
            | Cmd::Sync
            | Cmd::Approve(_)
            | Cmd::Reject(_)
            | Cmd::Pause
            | Cmd::UnlockSync => self.network(cmd, w, cx)?,
            Cmd::Section(s) => {
                self.flush(cx)?;
                self.section = s;
                self.offset = 0;
                self.editor = None;
                self.network_open = false;
                self.clear_search(w, cx);
                self.refresh(cx)?;
                if let Some(row) = self.items.first() {
                    self.show(row.id.clone(), w, cx)?
                }
            }
            Cmd::Page(o) => {
                self.offset = o;
                self.refresh(cx)?;
            }
            Cmd::New => {
                self.flush(cx)?;
                self.network_open = false;
                self.offset = 0;
                self.clear_search(w, cx);
                let packing = self.section == "packing";
                if !packing {
                    self.section = "active"
                }
                let n = self.runtime.with_services(|s| {
                    if packing {
                        s.vault.create_packing_list()
                    } else {
                        s.vault.create_note()
                    }
                })?;
                self.install(n, w, cx)?;
                self.refresh(cx)?;
                focus(&self.editor.as_ref().unwrap().title, w, cx)
            }
            Cmd::Open(id) => {
                self.flush(cx)?;
                self.network_open = false;
                self.show(id, w, cx)?;
            }
            Cmd::Save => self.flush(cx)?,
            _ => self.edit(cmd, w, cx)?,
        }
        Ok(())
    }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = std::env::var_os("VAULTNOTE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or(
            dirs::data_dir()
                .ok_or("Missing data directory")?
                .join("com.vaultnote.desktop"),
        );
    if !dir.is_absolute() {
        return Err("Use an absolute vault path".into());
    }
    let secure_directory = !dir.exists() || std::env::var_os("VAULTNOTE_DATA_DIR").is_none();
    fs::create_dir_all(&dir)?;
    if secure_directory {
        storage::harden_directory(&dir)?;
    }
    let guard = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("desktop.lock"))?;
    fs2::FileExt::try_lock_exclusive(&guard).map_err(|_| "VaultNote is already running")?;
    let pool = tokio::runtime::Runtime::new()?;
    let handle = pool.handle().clone();
    let rt = Arc::new(RuntimeState::new(dir.join("vaultnote.db"))?);
    let auth = rt.status()?;
    Application::new().with_assets(art::Artwork).run(move |cx| {
        gpui_component::init(cx);
        view::apply_theme(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1150.), px(762.)),
                cx,
            ))),
            window_min_size: Some(size(px(940.), px(570.))),
            titlebar: Some(if cfg!(target_os = "macos") {
                TitlebarOptions {
                    title: Some("VaultNote".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(16.), px(14.))),
                }
            } else {
                TitlebarOptions {
                    title: Some("VaultNote".into()),
                    ..Default::default()
                }
            }),
            ..Default::default()
        };
        cx.open_window(options, |w, cx| {
            let view = cx.new(|cx| Vault::new(rt, handle, auth, w, cx));
            cx.new(|cx| Root::new(view, w, cx))
        })
        .expect("Open VaultNote");
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.activate(true);
    });
    pool.shutdown_timeout(Duration::from_secs(2));
    Ok(())
}

#[cfg(test)]
mod tests;
