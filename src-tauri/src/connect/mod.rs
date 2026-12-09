mod auth;
mod feed;
mod http;
mod store;
#[cfg(test)]
mod tests;

use crate::{providers::ProviderSnapshot, scheduler::Summary, telemetry::Sample};
use auth::{Access, DeviceView, PendingView, INVITE_TTL};
use base64::{engine::general_purpose::STANDARD, Engine};
use feed::Feed;
use serde::Serialize;
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    path::Path,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex, MutexGuard, RwLock,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use store::Store;
use tokio::{
    net::TcpListener,
    sync::{watch, Semaphore},
    task::JoinHandle,
};

pub const DEFAULT_PORT: u16 = 45827;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    name: String,
    ip: Ipv4Addr,
    #[serde(skip)]
    mask: Ipv4Addr,
    loopback: bool,
}

pub fn networks() -> Result<Vec<Network>, &'static str> {
    let interfaces = if_addrs::get_if_addrs().map_err(|_| "interfaces")?;
    let mut list: Vec<_> = interfaces
        .into_iter()
        .filter_map(|interface| {
            let if_addrs::IfAddr::V4(address) = interface.addr else {
                return None;
            };
            let ip = address.ip;
            if !(ip.is_private() || ip.is_loopback() || ip.is_link_local())
                || address.netmask.is_unspecified()
            {
                return None;
            }
            Some(Network {
                name: interface.name,
                ip,
                mask: address.netmask,
                loopback: ip.is_loopback(),
            })
        })
        .collect();
    list.sort_by_key(|item| {
        (
            item.loopback,
            item.ip.is_link_local(),
            item.name.clone(),
            item.ip,
        )
    });
    list.dedup_by_key(|item| item.ip);
    Ok(list)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectStatus {
    running: bool,
    address: Option<String>,
    port: Option<u16>,
    preferred_ip: Option<String>,
    preferred_port: u16,
    invite_available: bool,
    pending: Vec<PendingView>,
    devices: Vec<DeviceView>,
    active_sessions: usize,
    storage_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pairing {
    qr: String,
    link: String,
    expires_at: u64,
}

struct Runtime {
    shared: Arc<Shared>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

struct Shared {
    host: String,
    origin: String,
    port: u16,
    network: Network,
    access: Mutex<Access>,
    store: Arc<Mutex<Option<Store>>>,
    frames: watch::Sender<Option<Arc<str>>>,
    auth_changed: watch::Sender<()>,
    feed: Mutex<Feed>,
    streams: Arc<Semaphore>,
    notifier: Arc<RwLock<Option<Arc<crate::notices::Sink>>>>,
}

struct Inner {
    running: RwLock<Option<Runtime>>,
    lifecycle: tokio::sync::Mutex<()>,
    store: Arc<Mutex<Option<Store>>>,
    interval: AtomicU32,
    scheduler: Mutex<Summary>,
    passport: Mutex<Option<crate::passport::MobileSummary>>,
    doctor: Mutex<Option<crate::doctor::MobileSummary>>,
    last_bind_error: Mutex<Option<&'static str>>,
    notifier: Arc<RwLock<Option<Arc<crate::notices::Sink>>>>,
}

#[derive(Clone)]
pub struct Connect(Arc<Inner>);

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or_default()
}

impl Connect {
    pub fn new(path: Option<&Path>, interval: u32) -> Self {
        let store = path.and_then(|path| Store::open(path).ok());
        Self(Arc::new(Inner {
            running: RwLock::new(None),
            lifecycle: tokio::sync::Mutex::new(()),
            store: Arc::new(Mutex::new(store)),
            interval: AtomicU32::new(interval),
            scheduler: Mutex::new(Summary::default()),
            passport: Mutex::new(None),
            doctor: Mutex::new(None),
            last_bind_error: Mutex::new(None),
            notifier: Arc::default(),
        }))
    }

    fn shared(&self) -> Option<Arc<Shared>> {
        self.0
            .running
            .read()
            .ok()?
            .as_ref()
            .filter(|runtime| !runtime.task.is_finished())
            .map(|runtime| runtime.shared.clone())
    }

    pub fn status(&self) -> ConnectStatus {
        let shared = self.shared();
        // Pairing, revocation and status all observe the same access -> store lock order.
        let mut access = shared.as_ref().map(|shared| lock(&shared.access));
        let (invite_available, pending, live) = access
            .as_mut()
            .map(|access| {
                access.prune(Instant::now());
                (access.has_invite(), access.pending(), access.devices())
            })
            .unwrap_or_default();
        let active_sessions = live.len();
        let store = lock(&self.0.store);
        let (preferred_ip, preferred_port) = store
            .as_ref()
            .and_then(|store| store.settings().ok())
            .unwrap_or((None, DEFAULT_PORT));
        let mut devices = live;
        if let Some(history) = store.as_ref().and_then(|store| store.devices().ok()) {
            for entry in history {
                if !devices.iter().any(|device| device.id == entry.id) {
                    devices.push(entry);
                }
            }
        }
        devices.sort_by_key(|entry| std::cmp::Reverse(entry.last_seen_at));
        ConnectStatus {
            running: shared.is_some(),
            port: shared.as_ref().map(|shared| shared.port),
            address: shared.as_ref().map(|shared| shared.origin.clone()),
            preferred_ip,
            preferred_port,
            invite_available,
            pending,
            devices,
            active_sessions,
            storage_available: store.is_some(),
        }
    }

    pub async fn start(&self, ip: Ipv4Addr, port: u16, consent: bool) -> Result<(), &'static str> {
        if !consent {
            return Err("consent");
        }
        let _lifecycle = self.0.lifecycle.lock().await;
        if self.shared().is_some() {
            return Err("already_running");
        }
        if http::asset("/").is_none() {
            return Err("assets");
        }
        let network = networks()?
            .into_iter()
            .find(|item| item.ip == ip)
            .ok_or("interfaces")?;
        self.start_on(network, port).await
    }

    async fn start_on(&self, network: Network, port: u16) -> Result<(), &'static str> {
        let listener = TcpListener::bind(SocketAddrV4::new(network.ip, port))
            .await
            .map_err(|error| {
                let code = if error.kind() == std::io::ErrorKind::AddrInUse {
                    "port_busy"
                } else {
                    "bind"
                };
                *lock(&self.0.last_bind_error) = Some(code);
                code
            })?;
        *lock(&self.0.last_bind_error) = None;
        let std::net::SocketAddr::V4(address) = listener.local_addr().map_err(|_| "bind")? else {
            return Err("bind");
        };
        lock(&self.0.store)
            .as_ref()
            .ok_or("storage")?
            .save_settings(&address.ip().to_string(), port)
            .map_err(|_| "storage")?;
        let (frames, _) = watch::channel(None);
        let (auth_changed, _) = watch::channel(());
        let (stop, stop_rx) = watch::channel(false);
        let instance = auth::secret()?;
        let instance = instance[..16].to_owned();
        let host = if address.port() == 80 {
            address.ip().to_string()
        } else {
            address.to_string()
        };
        let shared = Arc::new(Shared {
            origin: format!("http://{host}"),
            port: address.port(),
            host,
            network,
            access: Mutex::new(Access::default()),
            store: self.0.store.clone(),
            frames,
            auth_changed,
            feed: Mutex::new(Feed::new(instance, now_ms())),
            streams: Arc::new(Semaphore::new(8)),
            notifier: self.0.notifier.clone(),
        });
        lock(&shared.feed).publish(
            None,
            None,
            self.0.interval.load(Ordering::Relaxed),
            now_ms(),
            &shared.frames,
        );
        let task = tokio::spawn(http::serve(listener, shared.clone(), stop_rx));
        *self.0.running.write().map_err(|_| "internal")? = Some(Runtime { shared, stop, task });
        Ok(())
    }

    pub async fn stop(&self) {
        let _lifecycle = self.0.lifecycle.lock().await;
        let old = self.0.running.write().ok().and_then(|mut slot| slot.take());
        if let Some(runtime) = old {
            runtime.stop.send_replace(true);
            let _ = runtime.task.await;
            let live = lock(&runtime.shared.access).devices();
            if let Some(store) = lock(&self.0.store).as_ref() {
                for device in live {
                    let _ = store.update(&device);
                }
            }
        }
    }

    pub fn set_interval(&self, secs: u32) {
        self.0.interval.store(secs, Ordering::Relaxed);
    }

    pub fn publish(&self, system: Option<&Sample>, providers: Option<&ProviderSnapshot>) {
        if system.is_none() && providers.is_none() {
            return;
        }
        if let Some(shared) = self.shared() {
            let summary = lock(&self.0.scheduler);
            let passport = lock(&self.0.passport);
            let mut feed = lock(&shared.feed);
            feed.scheduler(*summary);
            feed.passport(*passport);
            feed.publish(
                system,
                providers,
                self.0.interval.load(Ordering::Relaxed),
                now_ms(),
                &shared.frames,
            );
        }
    }

    pub fn seed(&self, system: Option<&Sample>, providers: Option<&ProviderSnapshot>) {
        if let Some(shared) = self.shared() {
            let summary = lock(&self.0.scheduler);
            let passport = lock(&self.0.passport);
            let doctor = lock(&self.0.doctor);
            let mut feed = lock(&shared.feed);
            feed.scheduler(*summary);
            feed.passport(*passport);
            feed.seed(
                system,
                providers,
                *doctor,
                self.0.interval.load(Ordering::Relaxed),
                now_ms(),
                &shared.frames,
            );
        }
    }

    pub fn publish_scheduler(&self, summary: Summary) {
        let mut current = lock(&self.0.scheduler);
        *current = summary;
        if let Some(shared) = self.shared() {
            let mut feed = lock(&shared.feed);
            feed.scheduler(summary);
            feed.publish(
                None,
                None,
                self.0.interval.load(Ordering::Relaxed),
                now_ms(),
                &shared.frames,
            );
        }
    }

    pub fn publish_passport(&self, summary: crate::passport::MobileSummary) {
        let mut current = lock(&self.0.passport);
        if *current == Some(summary) {
            return;
        }
        *current = Some(summary);
        if let Some(shared) = self.shared() {
            let mut feed = lock(&shared.feed);
            feed.passport(Some(summary));
            feed.publish(
                None,
                None,
                self.0.interval.load(Ordering::Relaxed),
                now_ms(),
                &shared.frames,
            );
        }
    }

    pub fn publish_doctor(&self, summary: Option<crate::doctor::MobileSummary>) {
        let mut current = lock(&self.0.doctor);
        *current = summary;
        if let Some(shared) = self.shared() {
            let mut feed = lock(&shared.feed);
            feed.doctor(summary);
            feed.publish(
                None,
                None,
                self.0.interval.load(Ordering::Relaxed),
                now_ms(),
                &shared.frames,
            );
        }
    }

    pub fn doctor_checks(&self) -> Vec<crate::doctor::Check> {
        use crate::doctor::{Category::Application, Check, Rule, Status};
        let current = self.status();
        let error = *lock(&self.0.last_bind_error);
        let (rule, status) = match (current.running, current.storage_available, error) {
            (true, _, _) => (Rule::Connect, Status::Healthy),
            (_, _, Some("port_busy")) => (Rule::Port, Status::Error),
            (_, false, _) | (_, _, Some(_)) => (Rule::Connect, Status::Warning),
            _ => (Rule::Connect, Status::NotChecked),
        };
        let mut check = Check::new("connect", Application, rule, status, "connect")
            .number("pending", current.pending.len() as u64)
            .number("sessions", current.active_sessions as u64)
            .number(
                "configuredInterface",
                u64::from(current.preferred_ip.is_some()),
            );
        if let Some(port) = current.port {
            check = check.number("port", u64::from(port));
        }
        vec![check]
    }

    pub fn set_notifier(&self, notifier: Arc<crate::notices::Sink>) {
        if let Ok(mut slot) = self.0.notifier.write() {
            *slot = Some(notifier);
        }
    }

    pub fn publish_notice(&self, event: crate::notices::MobileNotice) {
        if !event.kind.mobile() {
            return;
        }
        if let Some(shared) = self.shared() {
            let mut feed = lock(&shared.feed);
            feed.notice(event);
            feed.publish(
                None,
                None,
                self.0.interval.load(Ordering::Relaxed),
                now_ms(),
                &shared.frames,
            );
        }
    }

    pub fn pairing(&self) -> Result<Pairing, &'static str> {
        let shared = self.shared().ok_or("off")?;
        let code = lock(&shared.access).invite(Instant::now())?;
        let url = format!("{}/#pair={code}", shared.origin);
        Ok(Pairing {
            qr: qr(&url)?,
            link: url,
            expires_at: now_ms() + INVITE_TTL.as_millis() as u64,
        })
    }

    pub fn decide(&self, id: &str, approve: bool) -> Result<(), &'static str> {
        let shared = self.shared().ok_or("off")?;
        let changed = lock(&shared.access).approve(id, approve, Instant::now());
        changed.then_some(()).ok_or("expired")
    }

    pub async fn revoke(&self, id: Option<String>) -> Result<(), &'static str> {
        let service = self.clone();
        tokio::task::spawn_blocking(move || service.revoke_locked(id.as_deref()))
            .await
            .map_err(|_| "internal")?
    }

    fn revoke_locked(&self, id: Option<&str>) -> Result<(), &'static str> {
        let _lifecycle = self.0.lifecycle.blocking_lock();
        if let Some(shared) = self.shared() {
            let mut access = lock(&shared.access);
            if let Some(id) = id {
                access.revoke(id);
            } else {
                access.revoke_all();
            }
            shared.auth_changed.send_replace(());
            let store = lock(&self.0.store);
            let store = store.as_ref().ok_or("storage")?;
            return store.revoke(id).map_err(|_| "storage");
        }
        lock(&self.0.store)
            .as_ref()
            .ok_or("storage")?
            .revoke(id)
            .map_err(|_| "storage")
    }
}

fn qr(url: &str) -> Result<String, &'static str> {
    let code = qrcode::QrCode::new(url.as_bytes()).map_err(|_| "qr")?;
    let width = code.width();
    let module = 6;
    let side = (width + 8) * module;
    let mut pixels = vec![255; side * side];
    for (index, color) in code.to_colors().into_iter().enumerate() {
        if color == qrcode::Color::Dark {
            let x = (index % width + 4) * module;
            let y = (index / width + 4) * module;
            for offset in 0..module {
                pixels[(y + offset) * side + x..(y + offset) * side + x + module].fill(0);
            }
        }
    }
    let mut image = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut image, side as u32, side as u32);
        encoder.set_color(png::ColorType::Grayscale);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&pixels))
            .map_err(|_| "qr")?;
    }
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(image)))
}
