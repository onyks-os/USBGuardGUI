//! Whether this login session is locked, from logind's `LockedHint`.
//!
//! GNOME and Plasma report their lock screen to logind, so one system-bus
//! property covers both without a desktop-specific screensaver API. The
//! session is found through `/org/freedesktop/login1/session/auto` (logind's
//! alias for the caller's session), then watched at its real path, where
//! logind emits `PropertiesChanged`.
//!
//! Anything that fails — no logind, no session, a sandbox without access —
//! reports `None`, and the program announces devices as it did before 0.4.0.

#![allow(missing_docs)] // generated proxy items

use async_channel::Sender;
use futures_util::StreamExt;
use tracing::{debug, warn};
use zbus::{Connection, OwnedObjectPath, proxy};

use crate::model::UiEvent;
use crate::runtime::runtime;

const AUTO_SESSION: &str = "/org/freedesktop/login1/session/auto";

#[proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Manager {
    fn get_session(&self, session_id: &str) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "org.freedesktop.login1.Session",
    default_service = "org.freedesktop.login1"
)]
trait Session {
    #[zbus(property)]
    fn id(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn locked_hint(&self) -> zbus::Result<bool>;
}

/// The caller's session, at its real object path.
async fn own_session(connection: &Connection) -> zbus::Result<SessionProxy<'static>> {
    let auto = SessionProxy::builder(connection)
        .path(AUTO_SESSION)
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await?;
    let id = auto.id().await?;
    let path = ManagerProxy::new(connection)
        .await?
        .get_session(&id)
        .await?;
    SessionProxy::builder(connection).path(path).build().await
}

/// Reads the lock state once, for `--diagnose`.
pub async fn read_once(connection: &Connection) -> Option<bool> {
    own_session(connection).await.ok()?.locked_hint().await.ok()
}

/// Sends the lock state, then every change, until logind goes away.
///
/// # Errors
///
/// Whatever logind or the bus reports while finding or reading the session.
pub async fn watch(connection: &Connection, ui_tx: &Sender<UiEvent>) -> zbus::Result<()> {
    let session = own_session(connection).await?;
    let mut changes = session.receive_locked_hint_changed().await;
    let mut last = session.locked_hint().await?;
    let _ = ui_tx.send(UiEvent::SessionLocked(Some(last))).await;
    while let Some(change) = changes.next().await {
        let locked = change.get().await?;
        if locked != last {
            last = locked;
            let _ = ui_tx.send(UiEvent::SessionLocked(Some(locked))).await;
        }
    }
    Ok(())
}

/// Watches the system bus's logind for the life of the program. Ends by
/// reporting `None`, so a lost watcher never leaves devices held back.
pub fn start(ui_tx: Sender<UiEvent>) {
    runtime().spawn(async move {
        let result = match Connection::system().await {
            Ok(connection) => watch(&connection, &ui_tx).await,
            Err(e) => Err(e),
        };
        match result {
            Ok(()) => debug!("logind stopped reporting the session"),
            Err(e) => warn!("session lock state unavailable: {e}"),
        }
        let _ = ui_tx.send(UiEvent::SessionLocked(None)).await;
    });
}

#[cfg(test)]
#[path = "../../tests/unit/dbus_session_lock.rs"]
mod tests;
