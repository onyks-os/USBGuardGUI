use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::model::UiEvent;

struct Manager;
#[allow(clippy::unused_self, clippy::unnecessary_wraps)] // D-Bus method shape
#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Manager {
    fn get_session(&self, session_id: &str) -> zbus::fdo::Result<zbus::OwnedObjectPath> {
        assert_eq!(session_id, "1");
        Ok("/org/freedesktop/login1/session/_31".try_into().unwrap())
    }
}

struct Session(Arc<Mutex<bool>>);
#[allow(clippy::unused_self)] // D-Bus property shape
#[zbus::interface(name = "org.freedesktop.login1.Session")]
impl Session {
    #[zbus(property)]
    fn id(&self) -> String {
        "1".into()
    }
    #[zbus(property)]
    fn locked_hint(&self) -> bool {
        *self.0.lock().unwrap()
    }
}

const REAL: &str = "/org/freedesktop/login1/session/_31";

async fn fake_logind(connection: &zbus::Connection, locked: &Arc<Mutex<bool>>) {
    let server = connection.object_server();
    server.at("/org/freedesktop/login1", Manager).await.unwrap();
    for path in ["/org/freedesktop/login1/session/auto", REAL] {
        server.at(path, Session(locked.clone())).await.unwrap();
    }
    connection
        .request_name("org.freedesktop.login1")
        .await
        .unwrap();
}

async fn set(connection: &zbus::Connection, locked: &Arc<Mutex<bool>>, value: bool) {
    *locked.lock().unwrap() = value;
    let iface = connection
        .object_server()
        .interface::<_, Session>(REAL)
        .await
        .unwrap();
    iface
        .get()
        .await
        .locked_hint_changed(iface.signal_emitter())
        .await
        .unwrap();
}

async fn next(rx: &async_channel::Receiver<UiEvent>) -> Option<bool> {
    match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
        Ok(Ok(UiEvent::SessionLocked(state))) => state,
        other => panic!("expected a lock state, got {other:?}"),
    }
}

#[tokio::test]
async fn lock_cycles_are_reported_once_each() {
    let bus = crate::testsupport::PrivateBus::start();
    let connection = bus.connect().await;
    let locked = Arc::new(Mutex::new(false));
    fake_logind(&connection, &locked).await;
    assert_eq!(super::read_once(&connection).await, Some(false));

    let (tx, rx) = async_channel::bounded(16);
    let driver = async {
        assert_eq!(next(&rx).await, Some(false));
        for _ in 0..3 {
            set(&connection, &locked, true).await;
            assert_eq!(next(&rx).await, Some(true));
            set(&connection, &locked, false).await;
            assert_eq!(next(&rx).await, Some(false));
        }
        // A repeated value is not a change.
        set(&connection, &locked, false).await;
        set(&connection, &locked, true).await;
        assert_eq!(next(&rx).await, Some(true));
        assert_eq!(super::read_once(&connection).await, Some(true));
    };
    tokio::select! {
        result = super::watch(&connection, &tx) => panic!("watcher ended: {result:?}"),
        () = driver => {}
    }
}

#[tokio::test]
async fn missing_logind_is_an_error_not_a_lock_state() {
    let bus = crate::testsupport::PrivateBus::start();
    let connection = bus.connect().await;
    assert_eq!(super::read_once(&connection).await, None);
    let (tx, rx) = async_channel::bounded(4);
    assert!(super::watch(&connection, &tx).await.is_err());
    assert!(rx.is_empty(), "nothing is reported before the error");
}
