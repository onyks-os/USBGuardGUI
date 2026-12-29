//! StatusNotifierItem and its fixed D-Bus menu on the application's zbus stack.
//!
//! Only immutable counts and channel commands cross the Tokio/GTK boundary.
//! Registration fails explicitly when no watcher/host is available, preserving
//! background mode without an invisible icon. No second D-Bus stack is needed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, RwLock};

use async_channel::Sender;
use futures_util::StreamExt;
use gettextrs::{gettext, ngettext};
use gtk::{gdk_pixbuf, gio, glib};
use serde::{Deserialize, Serialize};
use zbus::{Connection, ObjectPath, OwnedVariant, Type, Variant, fdo};

use super::i18n::fill;
use super::{APP_ID, APP_NAME};
use crate::runtime::runtime;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
/// The menu item that names the devices waiting for a decision.
const WAITING_ITEM: i32 = 4;
type Properties = HashMap<String, OwnedVariant>;
type Pixmaps = Vec<(i32, i32, Vec<u8>)>;
type ToolTip = (String, Pixmaps, String, String);
type MenuEvent = (i32, String, OwnedVariant, u32);

const ICON_SVG: &[u8] =
    include_bytes!("../../data/icons/hicolor/scalable/apps/io.github.onyks_os.UsbguardGui.svg");
/// The full-colour icon, for hosts that cannot find `IconName` in their theme
/// (a theme without it, or the icon installed only in the user's data dir).
static ICON_PIXMAPS: LazyLock<Pixmaps> = LazyLock::new(icon_pixmaps);
/// The `IconName` sent to the tray host, chosen once from the desktop.
static ICON_NAME: LazyLock<String> =
    LazyLock::new(|| icon_name_for(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref()));

/// GNOME (AppIndicator extension) and KDE Plasma recolour a `-symbolic` icon
/// to the panel's foreground. Other hosts, such as quickshell or other
/// Wayland bars, draw it as shipped, dark ink that vanishes on a dark bar,
/// and some never read `IconPixmap` while a name is set: there the
/// full-colour icon, readable on any background, is the safer name.
fn icon_name_for(desktops: Option<&str>) -> String {
    let recolours = desktops.is_some_and(|desktops| {
        desktops.split(':').any(|desktop| {
            ["GNOME", "KDE"]
                .iter()
                .any(|d| d.eq_ignore_ascii_case(desktop))
        })
    });
    if recolours {
        format!("{APP_ID}-symbolic")
    } else {
        APP_ID.to_owned()
    }
}

fn icon_pixmaps() -> Pixmaps {
    [22, 48]
        .into_iter()
        .filter_map(|size| {
            let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(ICON_SVG));
            gdk_pixbuf::Pixbuf::from_stream_at_scale(
                &stream,
                size,
                size,
                true,
                None::<&gio::Cancellable>,
            )
            .ok()
        })
        .map(|pixbuf| argb32(&pixbuf))
        .collect()
}

/// A pixbuf as the protocol's ARGB32 in network byte order.
fn argb32(pixbuf: &gdk_pixbuf::Pixbuf) -> (i32, i32, Vec<u8>) {
    let (width, height) = (pixbuf.width(), pixbuf.height());
    let stride = usize::try_from(pixbuf.rowstride()).unwrap_or(0);
    let channels = usize::try_from(pixbuf.n_channels()).unwrap_or(0);
    let bytes = pixbuf.read_pixel_bytes();
    let mut argb = Vec::new();
    for y in 0..usize::try_from(height).unwrap_or(0) {
        for x in 0..usize::try_from(width).unwrap_or(0) {
            let p = &bytes[y * stride + x * channels..][..channels];
            let alpha = if pixbuf.has_alpha() { p[3] } else { u8::MAX };
            argb.extend([alpha, p[0], p[1], p[2]]);
        }
    }
    (width, height, argb)
}

/// What the tray asks the GTK side to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TrayCommand {
    Show,
    /// Open the device list on the first device waiting for a decision.
    ShowWaiting,
    Quit,
}

/// What the icon reports: connected devices, those not allowed, and those
/// that arrived during this run and still wait for a decision.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Counts {
    pub(super) total: usize,
    pub(super) blocked: usize,
    pub(super) waiting: usize,
}

struct State {
    commands: Sender<TrayCommand>,
    counts: RwLock<Counts>,
    /// The D-Bus menu layout revision, bumped when the waiting item changes.
    revision: AtomicU32,
    show: String,
    quit: String,
}

/// "1 device waiting", for the menu item.
fn waiting_label(waiting: usize) -> String {
    let count = u32::try_from(waiting).unwrap_or(u32::MAX);
    fill(
        &ngettext("{count} device waiting", "{count} devices waiting", count),
        &[("count", &waiting.to_string())],
    )
}

impl State {
    fn command(&self, command: TrayCommand) {
        let _ = self.commands.try_send(command);
    }

    fn counts(&self) -> Counts {
        // A poisoned lock still holds plain numbers: read them anyway.
        *self
            .counts
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The menu items under the root, in order: the waiting item first, and
    /// only while something waits.
    fn children(&self) -> Vec<i32> {
        if self.counts().waiting > 0 {
            vec![WAITING_ITEM, 1, 2, 3]
        } else {
            vec![1, 2, 3]
        }
    }

    fn known(id: i32) -> bool {
        (0..=WAITING_ITEM).contains(&id)
    }

    fn properties(&self, id: i32, requested: &[String]) -> fdo::Result<Properties> {
        let text = |value: &str| OwnedVariant::from(zbus::Str::from(value.to_owned()));
        let mut properties = Properties::new();
        match id {
            0 => {
                properties.insert("children-display".into(), text("submenu"));
            }
            1 | 3 => {
                properties.insert(
                    "label".into(),
                    text(if id == 1 { &self.show } else { &self.quit }),
                );
                properties.insert("enabled".into(), true.into());
                properties.insert("visible".into(), true.into());
                if id == 3 {
                    properties.insert("icon-name".into(), text("application-exit"));
                }
            }
            2 => {
                properties.insert("type".into(), text("separator"));
            }
            WAITING_ITEM => {
                let waiting = self.counts().waiting;
                properties.insert("label".into(), text(&waiting_label(waiting)));
                properties.insert("enabled".into(), true.into());
                properties.insert("visible".into(), (waiting > 0).into());
                properties.insert("icon-name".into(), text("dialog-warning-symbolic"));
            }
            _ => return Err(fdo::Error::InvalidArgs("Unknown menu item".into())),
        }
        if !requested.is_empty() {
            properties.retain(|name, _| requested.contains(name));
        }
        Ok(properties)
    }

    fn event(&self, id: i32, event: &str) -> fdo::Result<()> {
        if !Self::known(id) {
            return Err(fdo::Error::InvalidArgs("Unknown menu item".into()));
        }
        if event == "clicked" {
            match id {
                1 => self.command(TrayCommand::Show),
                WAITING_ITEM => self.command(TrayCommand::ShowWaiting),
                3 => self.command(TrayCommand::Quit),
                _ => (),
            }
        }
        Ok(())
    }
}

struct Item(Arc<State>);

// The protocol requires instance methods even for immutable properties.
#[allow(clippy::unused_self)]
#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, x: i32, y: i32) {
        let _ = (x, y);
        // While a device waits, the click goes to it, as the attention
        // state invites.
        self.0.command(if self.0.counts().waiting > 0 {
            TrayCommand::ShowWaiting
        } else {
            TrayCommand::Show
        });
    }
    fn secondary_activate(&self, x: i32, y: i32) {
        let _ = (x, y);
    }
    fn context_menu(&self, x: i32, y: i32) -> fdo::Result<()> {
        let _ = (x, y);
        Err(fdo::Error::UnknownMethod(
            "Use the exported D-Bus menu".into(),
        ))
    }
    fn scroll(&self, delta: i32, orientation: &str) -> fdo::Result<()> {
        let _ = delta;
        if matches!(orientation, "vertical" | "horizontal") {
            Ok(())
        } else {
            Err(fdo::Error::InvalidArgs("Unknown scroll orientation".into()))
        }
    }
    #[zbus(property)]
    fn category(&self) -> &'static str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &'static str {
        APP_ID
    }
    #[zbus(property)]
    fn title(&self) -> &'static str {
        APP_NAME
    }
    #[zbus(property)]
    fn status(&self) -> &'static str {
        if self.0.counts().waiting > 0 {
            "NeedsAttention"
        } else {
            "Active"
        }
    }
    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn icon_name(&self) -> String {
        ICON_NAME.clone()
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> &'static str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Pixmaps {
        ICON_PIXMAPS.clone()
    }
    #[zbus(property)]
    fn overlay_icon_name(&self) -> &'static str {
        ""
    }
    #[zbus(property)]
    fn overlay_icon_pixmap(&self) -> Pixmaps {
        Vec::new()
    }
    /// The application icon: hosts that draw the attention icon instead of
    /// the normal one must not show an empty slot.
    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        ICON_NAME.clone()
    }
    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Pixmaps {
        ICON_PIXMAPS.clone()
    }
    #[zbus(property)]
    fn attention_movie_name(&self) -> &'static str {
        ""
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str_unchecked(MENU_PATH)
    }
    #[zbus(property)]
    fn tool_tip(&self) -> ToolTip {
        let counts = self.0.counts();
        let mut text = fill(
            &gettext("{total} USB devices, {blocked} not authorized"),
            &[
                ("total", &counts.total.to_string()),
                ("blocked", &counts.blocked.to_string()),
            ],
        );
        if counts.waiting > 0 {
            let waiting = u32::try_from(counts.waiting).unwrap_or(u32::MAX);
            text.push('\n');
            text.push_str(&fill(
                &ngettext(
                    "{count} device waiting for a decision",
                    "{count} devices waiting for a decision",
                    waiting,
                ),
                &[("count", &counts.waiting.to_string())],
            ));
        }
        (self.icon_name(), Vec::new(), APP_NAME.into(), text)
    }
    #[zbus(signal)]
    async fn new_tool_tip(emitter: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn new_status(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        status: &str,
    ) -> zbus::Result<()>;
}

#[derive(Debug, Serialize, Deserialize, Type)]
struct Layout {
    id: i32,
    properties: Properties,
    children: Vec<OwnedVariant>,
}

struct Menu(Arc<State>);

// The macro decodes owned arrays for D-Bus arguments.
#[allow(clippy::unused_self, clippy::needless_pass_by_value)]
#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> fdo::Result<(u32, Layout)> {
        let properties = self.0.properties(parent_id, &property_names)?;
        let mut children = Vec::new();
        if parent_id == 0 && recursion_depth != 0 {
            for id in self.0.children() {
                let child = Layout {
                    id,
                    properties: self.0.properties(id, &property_names)?,
                    children: Vec::new(),
                };
                children.push(
                    OwnedVariant::try_from(Variant::new((
                        child.id,
                        child.properties,
                        child.children,
                    )))
                    .map_err(|error| fdo::Error::Failed(error.to_string()))?,
                );
            }
        }
        Ok((
            self.0.revision.load(Ordering::Relaxed),
            Layout {
                id: parent_id,
                properties,
                children,
            },
        ))
    }
    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, Properties)> {
        let ids = if ids.is_empty() {
            let mut all = vec![0];
            all.extend(self.0.children());
            all
        } else {
            ids
        };
        ids.into_iter()
            .filter_map(|id| {
                self.0
                    .properties(id, &property_names)
                    .ok()
                    .map(|properties| (id, properties))
            })
            .collect()
    }
    fn get_property(&self, id: i32, name: &str) -> fdo::Result<OwnedVariant> {
        self.0
            .properties(id, &[])?
            .remove(name)
            .ok_or_else(|| fdo::Error::InvalidArgs("Unknown menu property".into()))
    }
    fn event(
        &self,
        id: i32,
        event_id: &str,
        data: OwnedVariant,
        timestamp: u32,
    ) -> fdo::Result<()> {
        let _ = (data, timestamp);
        self.0.event(id, event_id)
    }
    fn event_group(&self, events: Vec<MenuEvent>) -> Vec<i32> {
        events
            .into_iter()
            .filter_map(|(id, event, _, _)| self.0.event(id, &event).err().map(|_| id))
            .collect()
    }
    fn about_to_show(&self, id: i32) -> fdo::Result<bool> {
        self.0.properties(id, &[]).map(|_| false)
    }
    fn about_to_show_group(&self, ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (
            Vec::new(),
            ids.into_iter().filter(|id| !State::known(*id)).collect(),
        )
    }
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &'static str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &'static str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }
    #[zbus(signal)]
    async fn layout_updated(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

/// Owns the tray connection and the state behind its exported interfaces.
#[derive(Clone)]
pub(super) struct TrayHandle {
    connection: Connection,
    state: Arc<State>,
}

/// The running tray, or why there is none.
pub(super) type TrayResult = Result<TrayHandle, String>;

async fn register(
    connection: Connection,
    commands: Sender<TrayCommand>,
    sandboxed: bool,
) -> zbus::Result<TrayHandle> {
    let bus = zbus::fdo::DBusProxy::new(&connection).await?;
    let mut changes = bus
        .receive_name_owner_changed_with_args(&[(0, WATCHER)])
        .await?;
    if !bus
        .name_has_owner(zbus::names::BusName::try_from(WATCHER)?)
        .await?
    {
        return Err(fdo::Error::Failed("No status notifier watcher".into()).into());
    }
    let watcher = zbus::Proxy::new(&connection, WATCHER, "/StatusNotifierWatcher", WATCHER).await?;
    if !watcher
        .get_property::<bool>("IsStatusNotifierHostRegistered")
        .await?
    {
        return Err(fdo::Error::Failed("No status notifier host".into()).into());
    }
    let state = Arc::new(State {
        commands,
        counts: RwLock::default(),
        revision: AtomicU32::new(1),
        show: fill(&gettext("Show {app}"), &[("app", APP_NAME)]),
        quit: gettext("Quit"),
    });
    connection
        .object_server()
        .at(ITEM_PATH, Item(state.clone()))
        .await?;
    connection
        .object_server()
        .at(MENU_PATH, Menu(state.clone()))
        .await?;
    let service = if sandboxed {
        connection
            .unique_name()
            .ok_or_else(|| fdo::Error::Failed("Tray needs a bus connection".into()))?
            .to_string()
    } else {
        let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
        connection.request_name(name.as_str()).await?;
        name
    };
    watcher
        .call::<_, _, ()>("RegisterStatusNotifierItem", &(service.as_str(),))
        .await?;
    // A restarted desktop watcher loses its item list. Register the same
    // exported objects again, without polling or touching GTK from this task.
    let connection_for_watch = connection.clone();
    runtime().spawn(async move {
        while let Some(signal) = changes.next().await {
            if signal.args().is_ok_and(|args| args.new_owner().is_some())
                && let Ok(watcher) = zbus::Proxy::new(
                    &connection_for_watch,
                    WATCHER,
                    "/StatusNotifierWatcher",
                    WATCHER,
                )
                .await
            {
                let _ = watcher
                    .call::<_, _, ()>("RegisterStatusNotifierItem", &(service.as_str(),))
                    .await;
            }
        }
    });
    drop(watcher);
    drop(bus);
    Ok(TrayHandle { connection, state })
}

/// Registers the icon. The answer arrives on `reply`.
pub(super) fn start(commands: Sender<TrayCommand>, reply: Sender<TrayResult>) {
    runtime().spawn(async move {
        let result = match Connection::session().await {
            Ok(connection) => register(connection, commands, super::autostart::sandboxed()).await,
            Err(error) => Err(error),
        };
        let _ = reply.send(result.map_err(|error| error.to_string())).await;
    });
}

async fn update_counts(handle: &TrayHandle, counts: Counts) -> zbus::Result<()> {
    let previous = {
        let mut stored = handle
            .state
            .counts
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::replace(&mut *stored, counts)
    };
    let emitter = zbus::object_server::SignalEmitter::new(&handle.connection, ITEM_PATH)?;
    Item::new_tool_tip(&emitter).await?;
    let item = handle
        .connection
        .object_server()
        .interface::<_, Item>(ITEM_PATH)
        .await?;
    item.get().await.tool_tip_changed(&emitter).await?;
    if (previous.waiting > 0) != (counts.waiting > 0) {
        let status = item.get().await.status();
        Item::new_status(&emitter, status).await?;
        item.get().await.status_changed(&emitter).await?;
    }
    if previous.waiting != counts.waiting {
        // The waiting item appeared, left or changed its label.
        let revision = handle.state.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let menu = zbus::object_server::SignalEmitter::new(&handle.connection, MENU_PATH)?;
        Menu::layout_updated(&menu, revision, 0).await?;
    }
    Ok(())
}

/// Updates the tooltip, status and menu, and notifies the watcher.
pub(super) fn update(handle: &TrayHandle, counts: Counts) {
    let handle = handle.clone();
    runtime().spawn(async move {
        let _ = update_counts(&handle, counts).await;
    });
}

/// Removes the icon and closes its dedicated connection.
pub(super) fn stop(handle: &TrayHandle) {
    let handle = handle.clone();
    runtime().spawn(async move {
        let _ = handle.connection.close().await;
    });
}

#[cfg(test)]
#[path = "../../tests/unit/ui_tray.rs"]
mod tests;
