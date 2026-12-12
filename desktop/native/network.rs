use super::*;
use vaultnote_core::{
    hosting::{pair_with_embedded_relay, validate_sync_password},
    sync_engine::SyncRunReport,
};

pub(super) enum Completed {
    Hosting(EmbeddedRelayStatus),
    Paused,
    Synced(SyncRunReport),
    Approved,
    Rejected,
    Unlocked,
}

impl Vault {
    pub fn network(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) -> Result<()> {
        if self.job.is_some() {
            return Ok(());
        }
        let rt = self.runtime.clone();
        let sync = rt.with_services(|s| Ok(s.sync.clone()))?;
        let host = rt.embedded_relay();
        let password = Zeroizing::new(
            if matches!(cmd, Cmd::Host | Cmd::RecoverHost | Cmd::UnlockSync) {
                self.password.read(cx).value().to_string()
            } else {
                String::new()
            },
        );
        if matches!(cmd, Cmd::RecoverHost) || matches!(cmd, Cmd::Host) && !host.is_enabled() {
            validate_sync_password(&password)?;
            if password.as_str() != self.confirm.read(cx).value().as_str() {
                self.error = Some("Repeat the same sync password.".into());
                return Ok(());
            }
            if sync.status()?.configured {
                return Err(AppError::InvalidState);
            }
        }
        if matches!(cmd, Cmd::RecoverHost | Cmd::Host | Cmd::UnlockSync) {
            self.credentials(w, cx)
        }
        if matches!(cmd, Cmd::Sync) {
            self.last_sync = Instant::now();
            self.flush(cx)?;
        }
        let session = self.session;
        let task = self.pool.spawn(async move {
            match cmd {
                Cmd::Host | Cmd::RecoverHost => {
                    if matches!(cmd, Cmd::Host) && host.is_enabled() {
                        return Ok(Completed::Hosting(host.start_if_enabled().await?));
                    }
                    let started = if matches!(cmd, Cmd::RecoverHost) {
                        host.rotate_access().await?
                    } else {
                        host.enable().await?
                    };
                    let details = match pair_with_embedded_relay(&rt, started, &password).await {
                        Ok(details) => details,
                        Err(error) => {
                            let _ = host.stop().await;
                            return Err(error);
                        }
                    };
                    Ok(Completed::Hosting(details.status.clone()))
                }
                Cmd::Pause => {
                    host.stop().await?;
                    Ok(Completed::Paused)
                }
                Cmd::Approve(id) => {
                    let state = host.start_if_enabled().await?;
                    let secret = sync.nearby_pairing_secret_for(
                        state.vault_id.as_deref().ok_or(AppError::RelayIdentity)?,
                        state
                            .certificate_sha256
                            .as_deref()
                            .ok_or(AppError::RelayIdentity)?,
                    )?;
                    host.approve_pairing(&id, &secret).await?;
                    Ok(Completed::Approved)
                }
                Cmd::Reject(id) => {
                    host.reject_pairing(&id).await?;
                    Ok(Completed::Rejected)
                }
                Cmd::UnlockSync => {
                    sync.unlock_sync(&password)?;
                    Ok(Completed::Unlocked)
                }
                _ => Ok(Completed::Synced(sync.run_once().await?)),
            }
        });
        self.job = Some(task.abort_handle());
        cx.spawn_in(w, async move |this, cx| {
            let result = task.await.unwrap_or(Err(AppError::NetworkUnavailable));
            this.update_in(cx, |v, w, cx| {
                if v.session != session {
                    return;
                }
                v.job = None;
                if let Err(e) = result.and_then(|done| v.completed(done, w, cx)) {
                    v.sync_message = CommandError::from(e).message.to_string();
                    let _ = v.refresh(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
        Ok(())
    }

    pub(super) fn completed(&mut self, done: Completed, w: &mut Window, cx: &mut Cx) -> Result<()> {
        self.refresh(cx)?;
        match done {
            Completed::Hosting(s) => {
                self.host = Some(s);
                self.paused = false;
                self.sync_message = "Ready for nearby pairing".into();
            }
            Completed::Paused => {
                self.host = None;
                self.pending.clear();
                self.paused = true;
                self.sync_message = "Hosting paused for this session".into();
                return Ok(());
            }
            Completed::Approved => {
                self.pending.clear();
                self.phone_approved = true;
                self.sync_message = "Phone approved".into();
            }
            Completed::Rejected => {
                self.pending.clear();
                self.sync_message = "Request declined".into();
                return Ok(());
            }
            Completed::Unlocked => {}
            Completed::Synced(report) => {
                self.sync_message = format!(
                    "{}   ·   {} sent, {} received, {} conflict copies, {} deferred",
                    chrono::Local::now().format("%H:%M"),
                    report.uploaded_items,
                    report.pulled_changes,
                    report.conflict_copies,
                    report.deferred_items
                );
                if report.pulled_changes > 0 {
                    self.phone_approved = false;
                    if self.setup == Setup::Android
                        && self.network_open
                        && self.editor.is_none()
                        && !self.dirty
                    {
                        self.open_first_item(w, cx)?;
                    }
                }
                // Never replace live input widgets for an unsaved edit or a status-only update.
                if !self.dirty
                    && let Some(editor) = &mut self.editor
                {
                    let n = self
                        .runtime
                        .with_services(|s| s.vault.get_note(&editor.base.id))?;
                    if n.title != editor.base.title
                        || n.body != editor.base.body
                        || n.body_document != editor.base.body_document
                        || n.deleted_at_epoch_millis != editor.base.deleted_at_epoch_millis
                    {
                        self.install(n, w, cx)?;
                    } else {
                        editor.files = self.runtime.with_services(|s| s.attachments.list(&n.id))?;
                        editor.base = n;
                    }
                }
                return Ok(());
            }
        }
        if self.sync.as_ref().is_some_and(|s| s.unlocked) && !self.dirty {
            self.network(Cmd::Sync, w, cx)?
        }
        Ok(())
    }
    // A phone may have only packing lists or archived notes. Select an actual
    // local item after import, never a fabricated starter note or a relay record.
    pub(super) fn open_first_item(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        for section in ["active", "packing", "archived", "trash"] {
            let items = self
                .runtime
                .with_services(|s| s.vault.page(section, "", 0))?;
            if let Some(item) = items.first() {
                self.show(item.id.clone(), w, cx)?;
                self.section = section;
                self.items = items;
                break;
            }
        }
        Ok(())
    }
    pub fn poll_network(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.paused || self.job.is_some() {
            return;
        }
        if self.host.is_some() && self.last_poll.elapsed() > Duration::from_secs(1) {
            self.last_poll = Instant::now();
            let session = self.session;
            let host = self.runtime.embedded_relay();
            let task = self
                .pool
                .spawn(async move { host.pending_pairings().await });
            cx.spawn(async move |this, cx| {
                if let Ok(Ok(list)) = task.await {
                    this.update(cx, |v, cx| {
                        if v.session == session && v.host.is_some() && list != v.pending {
                            v.pending = list;
                            cx.notify()
                        }
                    })
                    .ok();
                }
            })
            .detach();
        }
        let interval = if self.network_open
            && (self.phone_approved || self.setup == Setup::Android && self.editor.is_none())
        {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(15)
        };
        if !self.dirty
            && self.sync.as_ref().is_some_and(|s| s.unlocked)
            && self.last_sync.elapsed() > interval
        {
            self.dispatch(Cmd::Sync, w, cx);
        }
    }
}
