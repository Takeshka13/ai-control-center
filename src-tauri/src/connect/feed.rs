use crate::{
    providers::{MobileProviders, ProviderSnapshot, Status, ToolId},
    telemetry::{MobileSample, Sample},
};
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
use tokio::sync::watch;

pub const MAX_FRAME: usize = 48 * 1024;
const MAX_EVENTS: usize = 32;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MobileEvent {
    id: u64,
    kind: &'static str,
    at: u64,
    tool: ToolId,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Frame<'a> {
    schema_version: u32,
    instance: &'a str,
    revision: u64,
    sent_at: u64,
    interval_seconds: u32,
    system: &'a Option<MobileSample>,
    providers: &'a Option<MobileProviders>,
    scheduler: crate::scheduler::Summary,
    #[serde(skip_serializing_if = "Option::is_none")]
    passport: Option<crate::passport::MobileSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    doctor: Option<crate::doctor::MobileSummary>,
    events: &'a VecDeque<MobileEvent>,
    notices: &'a VecDeque<crate::notices::MobileNotice>,
}

pub struct Feed {
    instance: String,
    revision: u64,
    next_event: u64,
    started_at: u64,
    system: Option<MobileSample>,
    providers: Option<MobileProviders>,
    scheduler: crate::scheduler::Summary,
    passport: Option<crate::passport::MobileSummary>,
    doctor: Option<crate::doctor::MobileSummary>,
    states: HashMap<ToolId, (Status, Status)>,
    events: VecDeque<MobileEvent>,
    notices: VecDeque<crate::notices::MobileNotice>,
    seen: VecDeque<String>,
}

impl Feed {
    pub fn new(instance: String, started_at: u64) -> Self {
        Self {
            instance,
            started_at,
            revision: 0,
            next_event: 1,
            system: None,
            providers: None,
            scheduler: crate::scheduler::Summary::default(),
            passport: None,
            doctor: None,
            states: HashMap::new(),
            events: VecDeque::new(),
            notices: VecDeque::new(),
            seen: VecDeque::new(),
        }
    }

    pub fn scheduler(&mut self, summary: crate::scheduler::Summary) {
        self.scheduler = summary;
    }

    pub fn passport(&mut self, summary: Option<crate::passport::MobileSummary>) {
        self.passport = summary;
    }

    pub fn doctor(&mut self, summary: Option<crate::doctor::MobileSummary>) {
        self.doctor = summary;
    }

    pub fn notice(&mut self, event: crate::notices::MobileNotice) {
        self.notices.push_back(event);
        if self.notices.len() > 16 {
            self.notices.pop_front();
        }
    }

    pub fn publish(
        &mut self,
        system: Option<&Sample>,
        providers: Option<&ProviderSnapshot>,
        interval: u32,
        now: u64,
        latest: &watch::Sender<Option<Arc<str>>>,
    ) {
        if let Some(system) = system {
            self.system = Some(system.for_mobile());
        }
        if let Some(providers) = providers {
            self.providers = Some(providers.for_mobile());
            for entry in providers.mobile_events() {
                if entry.at < self.started_at || self.seen.contains(&entry.key) {
                    continue;
                }
                self.seen.push_back(entry.key);
                if self.seen.len() > MAX_EVENTS * 8 {
                    self.seen.pop_front();
                }
                self.event(entry.kind, entry.at, entry.tool);
            }
            for (id, process, task) in providers.mobile_states() {
                if self
                    .states
                    .insert(id, (process, task))
                    .is_some_and(|previous| previous != (process, task))
                {
                    self.event("state_changed", now, id);
                }
            }
        }
        let Some(revision) = self.revision.checked_add(1) else {
            return;
        };
        let frame = Frame {
            schema_version: 1,
            instance: &self.instance,
            revision,
            sent_at: now,
            interval_seconds: interval,
            system: &self.system,
            providers: &self.providers,
            scheduler: self.scheduler,
            passport: self.passport,
            doctor: self.doctor,
            events: &self.events,
            notices: &self.notices,
        };
        if let Ok(data) = serde_json::to_string(&frame) {
            if data.len() <= MAX_FRAME {
                self.revision = revision;
                latest.send_replace(Some(Arc::from(data)));
            }
        }
    }

    pub fn seed(
        &mut self,
        system: Option<&Sample>,
        providers: Option<&ProviderSnapshot>,
        doctor: Option<crate::doctor::MobileSummary>,
        interval: u32,
        now: u64,
        latest: &watch::Sender<Option<Arc<str>>>,
    ) {
        let system = system.filter(|_| self.system.is_none());
        let providers = providers.filter(|_| self.providers.is_none());
        let changed = self.doctor != doctor;
        self.doctor = doctor;
        if system.is_some() || providers.is_some() || changed {
            self.publish(system, providers, interval, now, latest);
        }
    }

    fn event(&mut self, kind: &'static str, at: u64, tool: ToolId) {
        self.events.push_back(MobileEvent {
            id: self.next_event,
            kind,
            at,
            tool,
        });
        self.next_event = self.next_event.saturating_add(1);
        if self.events.len() > MAX_EVENTS {
            self.events.pop_front();
        }
    }
}
