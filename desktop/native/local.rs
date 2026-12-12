use super::*;
use vaultnote_core::backup::BackupProtection;

#[derive(Clone)]
pub(super) enum Operation {
    Encrypt,
    Recovery,
    Import(PathBuf, BackupProtection),
}

impl Vault {
    pub(super) fn begin_operation(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) -> Result<()> {
        if self.job.is_some() {
            self.error = Some("Wait for the current sync to finish, then try again.".into());
            return Ok(());
        }
        self.flush(cx)?;
        let operation = match cmd {
            Cmd::Encrypt if self.auth.encryption_mode == VaultEncryptionMode::Unencrypted => {
                Operation::Encrypt
            }
            Cmd::ImportBackup if !self.sync.as_ref().is_some_and(|s| s.configured) => {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a VaultNote backup")
                    .add_filter("VaultNote backup", &["vnb"])
                    .pick_file()
                else {
                    return Ok(());
                };
                let info = self.runtime.with_services(|s| s.backup.inspect(&path))?;
                Operation::Import(path, info.protection)
            }
            _ => return Err(AppError::InvalidState),
        };
        self.manual = None;
        self.network_open = false;
        self.setup = Setup::Choose;
        self.operation = Some(operation);
        self.credentials(w, cx);
        if !matches!(
            self.operation,
            Some(Operation::Import(_, BackupProtection::Plaintext))
        ) {
            focus(&self.password, w, cx);
        }
        Ok(())
    }

    pub(super) fn run_operation(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let operation = self.operation.clone().ok_or(AppError::InvalidState)?;
        let pass = Zeroizing::new(self.password.read(cx).value().to_string());
        if matches!(operation, Operation::Encrypt) {
            vaultnote_core::validation::validate_password(&pass)?;
            if pass.as_str() != self.confirm.read(cx).value().as_str() {
                self.error = Some("The passwords don’t match.".into());
                return Ok(());
            }
        }
        self.credentials(w, cx);
        let rt = self.runtime.clone();
        let job = self.pool.spawn_blocking(move || match operation {
            Operation::Recovery => Err(AppError::InvalidState),
            Operation::Encrypt => rt.encrypt_vault(&pass).map(|auth| (auth, None)),
            Operation::Import(path, protection) => {
                let summary = rt.with_services(|s| match protection {
                    BackupProtection::Encrypted => s.backup.restore_from(&pass, &path),
                    BackupProtection::Plaintext => s.backup.restore_auto(None, &path),
                })?;
                Ok((rt.status()?, Some(summary)))
            }
        });
        self.job = Some(job.abort_handle());
        cx.spawn_in(w, async move |this, cx| {
            let result = job.await.unwrap_or(Err(AppError::StateLock));
            this.update_in(cx, |v, w, cx| {
                v.job = None;
                match result {
                    Ok((auth, summary)) => {
                        if let Err(e) = v.operation_finished(auth, summary, w, cx) {
                            v.fail(e);
                        }
                    }
                    Err(e) => {
                        if matches!(v.operation, Some(Operation::Encrypt))
                            && !v.runtime.status().is_ok_and(|a| a.unlocked)
                        {
                            v.operation = Some(Operation::Recovery);
                        } else {
                            v.fail(e);
                            focus(&v.password, w, cx);
                        }
                    }
                }
                cx.notify()
            })
            .ok();
        })
        .detach();
        Ok(())
    }

    fn operation_finished(
        &mut self,
        auth: AuthStatus,
        summary: Option<RestoreSummary>,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Result<()> {
        self.auth = auth;
        self.operation = None;
        self.credentials(w, cx);
        self.setup = Setup::Choose;
        if let Some(summary) = summary {
            self.clear_search(w, cx);
            self.offset = 0;
            self.refresh(cx)?;
            self.open_first_item(w, cx)?;
            self.notice = format!(
                "Imported {} items and {} files",
                summary.restored_item_count, summary.restored_attachment_count
            );
        } else {
            self.refresh(cx)?;
            self.notice = "Vault encrypted".into();
            if self.sync.as_ref().is_some_and(|s| s.requires_password) {
                self.dispatch(Cmd::Network, w, cx);
            }
        }
        Ok(())
    }
}
