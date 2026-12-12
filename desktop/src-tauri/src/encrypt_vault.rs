// Stage a complete encrypted copy beside the live vault. Publishing the
// staging directory is the commit point. A restart can finish each rename
// without the password, including a crash between moving out and installing.
use super::{RuntimeState, VaultEncryptionMode};
use crate::{
    crypto::AttachmentCrypto,
    database::{self, Database, sync_directory},
    error::AppError,
    models::AuthStatus,
    storage,
    vault_key::VaultKeyStore,
};
use std::{fs, path::Path, sync::Arc};

const READY: &str = ".vaultnote-encryption-ready";
const DB: &str = "vaultnote.db";
const FILES: &str = "attachments";
const KEY: &str = "vault-key.json";

impl RuntimeState {
    /// Called by the native client only after all editor and sync jobs finish.
    pub fn encrypt_vault(&self, password: &str) -> Result<AuthStatus, AppError> {
        crate::validation::validate_password(password)?;
        let mut services = self.services.write().map_err(|_| AppError::StateLock)?;
        if self.configured_mode()? != VaultEncryptionMode::Unencrypted
            || services.is_none()
            || !self.database_path.is_file()
            || self.database_path.file_name() != Some(DB.as_ref())
        {
            return Err(AppError::InvalidState);
        }
        let root = &self.app_data_directory;
        let ready = root.join(READY);
        if ready.try_exists()? {
            return Err(AppError::VaultConfiguration);
        }
        let stage = root.join(format!(".vaultnote-stage-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&stage)?;
        storage::harden_directory(&stage)?;
        if !self.database_path.symlink_metadata()?.is_file() {
            fs::remove_dir(&stage)?;
            return Err(AppError::VaultConfiguration);
        }
        // Close SQLite before checkpointing. The embedded relay has independent
        // storage and the sync password envelope stays in place.
        drop(services.take());
        if let Err(err) =
            prepare(root, &stage, password).and_then(|()| Ok(fs::rename(&stage, &ready)?))
        {
            let _ = fs::remove_dir_all(&stage);
            *services = Some(self.open_unencrypted_services()?);
            return Err(err);
        }
        sync_directory(Some(root))?;
        finish(&self.database_path)?;
        drop(services);
        self.unlock(password)
    }
}

fn prepare(root: &Path, stage: &Path, password: &str) -> Result<(), AppError> {
    let key = Arc::new(VaultKeyStore::new(stage).initialize(password)?);
    let db = stage.join(DB);
    database::export_encrypted_copy(&root.join(DB), &db, key.as_bytes())?;
    storage::harden_database_file(&db)?;
    if !root.join(FILES).symlink_metadata()?.is_dir() {
        return Err(AppError::VaultConfiguration);
    }
    let source = AttachmentCrypto::new_unencrypted(root)?;
    let target = AttachmentCrypto::new(key.clone(), stage)?;
    {
        let encrypted = Database::open(&db, key.as_bytes())?;
        encrypted.with_connection(|conn| {
            let transaction = conn.transaction()?;
            let files = transaction.prepare(
                "SELECT id, encrypted_relative_path, display_name, mime_type, file_size, sha256 FROM attachments"
            )?.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?,
                r.get::<_,String>(2)?, r.get::<_,String>(3)?, r.get::<_,u32>(4)?, r.get::<_,String>(5)?)))?
                .collect::<Result<Vec<_>,_>>()?;
            // Refuse to discard unaccounted files or follow links.
            if fs::read_dir(root.join(FILES))?.collect::<Result<Vec<_>,_>>()?.len() != files.len()
            {
                return Err(AppError::VaultConfiguration);
            }
            for (id, path, name, mime, size, hash) in files {
                if !crate::sync_wire::valid_id(&id) || path != format!("{id}.vnp")
                    || !root.join(FILES).join(&path).symlink_metadata()?.is_file()
                {
                    return Err(AppError::VaultConfiguration);
                }
                let stored = target.import_remote_from_producer(&id, &name, &mime, size.into(), &hash,
                    |writer| source.write_plaintext_to(&path, &id, writer))?;
                target.write_plaintext_to(&stored.relative_path, &id, &mut std::io::sink())?;
                transaction.execute("UPDATE attachments SET encrypted_relative_path=?1 WHERE id=?2",
                    rusqlite::params![stored.relative_path,id])?;
            }
            transaction.commit()?;
            let check: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
            if check != "ok" { return Err(AppError::VaultConfiguration); }
            Ok(())
        })?;
    }
    for dir in [root, stage] {
        for suffix in ["-wal", "-shm", "-journal"] {
            if dir.join(format!("{DB}{suffix}")).try_exists()? {
                return Err(AppError::DatabaseLock);
            }
        }
    }
    fs::create_dir(stage.join("previous"))?;
    fs::File::create(stage.join("verified"))?.sync_all()?;
    sync_directory(Some(stage))?;
    Ok(())
}

pub(super) fn finish(path: &Path) -> Result<(), AppError> {
    let root = path.parent().ok_or(AppError::VaultConfiguration)?;
    let ready = root.join(READY);
    if !ready.try_exists()? {
        return Ok(());
    }
    if !ready.symlink_metadata()?.is_dir() || path.file_name() != Some(DB.as_ref()) {
        return Err(AppError::VaultConfiguration);
    }
    let verified = ready.join("verified");
    let previous = ready.join("previous");
    if previous.try_exists()? {
        if !previous.symlink_metadata()?.is_dir()
            || !verified.is_file()
            || !(ready.join(KEY).is_file() || root.join(KEY).is_file())
        {
            return Err(AppError::VaultConfiguration);
        }
        for name in [DB, FILES, KEY] {
            let staged = ready.join(name);
            let live = root.join(name);
            if staged.try_exists()? {
                if live.try_exists()? {
                    if name == KEY || previous.join(name).try_exists()? {
                        return Err(AppError::VaultConfiguration);
                    }
                    fs::rename(&live, previous.join(name))?;
                    sync_directory(Some(&previous))?;
                }
                fs::rename(staged, &live)?;
            }
            if !live.try_exists()? {
                return Err(AppError::VaultConfiguration);
            }
        }
        let marker = root.join("vault-plaintext.json");
        if marker.try_exists()? {
            fs::rename(marker, previous.join("vault-plaintext.json"))?;
        }
        sync_directory(Some(root))?;
        sync_directory(Some(&ready))?;
        fs::remove_dir_all(previous)?;
    }
    if verified.try_exists()? {
        fs::remove_file(verified)?;
    }
    fs::remove_dir(ready)?;
    sync_directory(Some(root))
}

#[cfg(test)]
mod tests {
    use super::*;
    const PASS: &str = "only a disposable test passphrase";

    #[test]
    fn conversion_preserves_search_files_and_queue_and_recovers_after_rename() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join(DB);
        let rt = RuntimeState::new(path.clone()).unwrap();
        rt.initialize_unencrypted().unwrap();
        let source = root.join("test.txt");
        fs::write(&source, "file payload").unwrap();
        let (note, file, queue) = rt
            .with_services(|s| {
                let note = s.vault.create_note()?;
                s.vault.save_note(&note.id, "journal", "a secret")?;
                let file = s.attachments.import_from(&note.id, &source)?;
                Ok((note.id, file.id, s.sync.status()?.pending_count))
            })
            .unwrap();
        drop(rt);
        let stage = root.join(READY);
        fs::create_dir(&stage).unwrap();
        prepare(root, &stage, PASS).unwrap();
        fs::rename(&path, stage.join("previous").join(DB)).unwrap();
        let rt = RuntimeState::new(path.clone()).unwrap();
        assert!(!rt.status().unwrap().unlocked);
        assert!(rt.unlock("wrong test password").is_err());
        rt.unlock(PASS).unwrap();
        assert!(!stage.exists());
        assert!(!root.join("vault-plaintext.json").exists());
        assert!(!root.join(FILES).join(format!("{file}.vnp")).exists());
        assert!(!fs::read(&path).unwrap().starts_with(b"SQLite format 3"));
        rt.with_services(|s| {
            assert_eq!(s.vault.page("active", "secret", 0)?[0].id, note);
            assert_eq!(s.sync.status()?.pending_count, queue);
            s.attachments.export_to(&file, &root.join("readback.txt"))?;
            Ok(())
        })
        .unwrap();
        assert_eq!(
            fs::read(root.join("readback.txt")).unwrap(),
            b"file payload"
        );
    }

    #[tokio::test]
    async fn sync_survives_local_encryption_without_another_pairing() {
        use crate::{hosting::pair_with_embedded_relay, sync_credentials::CredentialProtection};
        let dir = tempfile::tempdir().unwrap();
        let rt = RuntimeState::for_tests(dir.path().join(DB)).unwrap();
        rt.initialize_unencrypted().unwrap();
        let host = rt.embedded_relay();
        let started = host.enable().await.unwrap();
        pair_with_embedded_relay(&rt, started, "separate sync password")
            .await
            .unwrap();
        rt.with_services(|s| s.vault.create_note()).unwrap();
        rt.encrypt_vault(PASS).unwrap();
        {
            let sync = rt.with_services(|s| Ok(s.sync.clone())).unwrap();
            assert!(sync.status().unwrap().requires_password);
            sync.unlock_sync("separate sync password").unwrap();
            assert_eq!(
                sync.status().unwrap().protection,
                Some(CredentialProtection::LocalVault)
            );
            assert_eq!(sync.run_once().await.unwrap().uploaded_items, 1);
        }
        rt.lock().unwrap();
        rt.unlock(PASS).unwrap();
        assert!(rt.with_services(|s| s.sync.status()).unwrap().unlocked);
        host.stop().await.unwrap();
    }

    #[test]
    fn failed_conversion_keeps_original_readable_and_can_retry() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let rt = RuntimeState::new(root.join(DB)).unwrap();
        rt.initialize_unencrypted().unwrap();
        let note = rt.with_services(|s| s.vault.create_packing_list()).unwrap();
        let other = root.join(FILES).join("untracked");
        fs::write(&other, b"keep").unwrap();
        assert!(rt.encrypt_vault(PASS).is_err());
        assert!(rt.status().unwrap().unlocked);
        assert_eq!(
            rt.with_services(|s| s.vault.get_note(&note.id)).unwrap().id,
            note.id
        );
        assert!(!root.join(KEY).exists());
        fs::remove_file(other).unwrap();
        assert_eq!(
            rt.encrypt_vault(PASS).unwrap().encryption_mode,
            VaultEncryptionMode::Password
        );
        rt.lock().unwrap();
        rt.unlock(PASS).unwrap();
        assert_eq!(
            rt.with_services(|s| s.vault.get_note(&note.id)).unwrap().id,
            note.id
        );
    }
}
