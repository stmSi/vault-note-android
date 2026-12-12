use crate::{
    embedded_relay::{EmbeddedRelayStart, EmbeddedRelayStatus},
    runtime::RuntimeState,
    sync_engine::PairRelayParameters,
};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(serde::Serialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedRelayPairingDetails {
    #[zeroize(skip)]
    pub status: EmbeddedRelayStatus,
    pub authentication_token: String,
}

pub async fn pair_with_embedded_relay(
    state: &RuntimeState,
    mut started: EmbeddedRelayStart,
    password: &str,
) -> Result<EmbeddedRelayPairingDetails, crate::error::AppError> {
    let vault_id = started
        .status
        .vault_id
        .as_deref()
        .ok_or(crate::error::AppError::EmbeddedRelayUnavailable)?;
    let certificate_sha256 = started
        .status
        .certificate_sha256
        .as_deref()
        .ok_or(crate::error::AppError::EmbeddedRelayUnavailable)?;
    let port = started
        .status
        .port
        .ok_or(crate::error::AppError::EmbeddedRelayUnavailable)?;
    let sync = state.with_services(|services| Ok(services.sync.clone()))?;
    let token = match started.authentication_token.take() {
        Some(token) => token,
        None => token_for_embedded_relay(&sync, &started.status, password)?,
    };
    sync.pair(PairRelayParameters {
        host_address: "127.0.0.1".to_owned(),
        port,
        certificate_sha256: certificate_sha256.to_owned(),
        authentication_token: token.to_string(),
        sync_password: password.to_owned(),
        expected_vault_id: Some(vault_id.to_owned()),
        fingerprint_confirmed: true,
    })
    .await?;
    Ok(EmbeddedRelayPairingDetails {
        status: started.status,
        authentication_token: token.to_string(),
    })
}

pub fn token_for_embedded_relay(
    sync: &crate::sync_engine::LanSyncService,
    status: &EmbeddedRelayStatus,
    password: &str,
) -> Result<zeroize::Zeroizing<String>, crate::error::AppError> {
    let vault_id = status
        .vault_id
        .as_deref()
        .ok_or(crate::error::AppError::EmbeddedRelayUnavailable)?;
    let certificate_sha256 = status
        .certificate_sha256
        .as_deref()
        .ok_or(crate::error::AppError::EmbeddedRelayUnavailable)?;
    match sync.authentication_token_for(vault_id, certificate_sha256) {
        Ok(token) => Ok(token),
        Err(crate::error::AppError::SyncLocked) if !password.is_empty() => {
            sync.unlock_sync(password)?;
            sync.authentication_token_for(vault_id, certificate_sha256)
        }
        Err(error) => Err(error),
    }
}

pub fn validate_sync_password(password: &str) -> Result<(), crate::error::AppError> {
    if (8..=1024).contains(&password.chars().count()) {
        Ok(())
    } else {
        Err(crate::error::AppError::InvalidInput {
            field: "sync_password",
            reason: "sync password must contain 8 to 1024 characters".to_owned(),
        })
    }
}
