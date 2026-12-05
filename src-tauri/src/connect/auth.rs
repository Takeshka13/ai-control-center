use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    net::Ipv4Addr,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

pub const INVITE_TTL: Duration = Duration::from_secs(90);
pub const CLAIM_TTL: Duration = Duration::from_secs(120);
pub const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);
const MAX_PENDING: usize = 4;
const MAX_DEVICES: usize = 8;
const MAX_INVITE_ATTEMPTS: u8 = 5;

pub type Hash = [u8; 32];

pub fn secret() -> Result<String, &'static str> {
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|_| "randomness")?;
    Ok(URL_SAFE_NO_PAD.encode(random))
}

pub fn hash(secret: &str) -> Option<Hash> {
    if secret.len() != 43
        || !secret
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return None;
    }
    let mut bytes = [0u8; 33];
    if URL_SAFE_NO_PAD.decode_slice(secret, &mut bytes).ok()? != 32 {
        return None;
    }
    Some(Sha256::digest(&bytes[..32]).into())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    pub id: String,
    pub paired_at: u64,
    pub last_seen_at: u64,
    pub connected: bool,
    pub revoked: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    pub id: String,
    pub verification: String,
    pub requested_at: u64,
}

struct Invite {
    digest: Hash,
    expires: Instant,
    attempts: u8,
}
struct Pending {
    view: PendingView,
    expires: Instant,
    approval: Option<bool>,
}
struct Device {
    view: DeviceView,
    expires: Instant,
}

#[derive(Default)]
pub struct Access {
    invite: Option<Invite>,
    pending: HashMap<Hash, Pending>,
    devices: HashMap<Hash, Device>,
    attempts: VecDeque<(Instant, Ipv4Addr)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Invalid,
    Rate,
    Capacity,
    Waiting,
    Rejected,
    Random,
}

impl Access {
    pub fn prune(&mut self, now: Instant) {
        if self
            .invite
            .as_ref()
            .is_some_and(|invite| now >= invite.expires)
        {
            self.invite = None;
        }
        self.pending.retain(|_, entry| now < entry.expires);
        self.devices.retain(|_, entry| now < entry.expires);
        while self
            .attempts
            .front()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) >= Duration::from_secs(60))
        {
            self.attempts.pop_front();
        }
    }

    pub fn invite(&mut self, now: Instant) -> Result<String, &'static str> {
        let code = secret()?;
        self.invite = Some(Invite {
            digest: hash(&code).ok_or("randomness")?,
            expires: now + INVITE_TTL,
            attempts: 0,
        });
        Ok(code)
    }

    pub fn has_invite(&self) -> bool {
        self.invite.is_some()
    }

    pub fn request(
        &mut self,
        code: &str,
        peer: Ipv4Addr,
        now: Instant,
        wall: u64,
    ) -> Result<(String, String), Failure> {
        self.prune(now);
        if self.attempts.len() >= 24
            || self.attempts.iter().filter(|(_, ip)| *ip == peer).count() >= 8
        {
            return Err(Failure::Rate);
        }
        self.attempts.push_back((now, peer));
        if self.pending.len() >= MAX_PENDING || self.devices.len() >= MAX_DEVICES {
            return Err(Failure::Capacity);
        }
        let invite = self.invite.as_mut().ok_or(Failure::Invalid)?;
        invite.attempts += 1;
        if !hash(code).is_some_and(|digest| bool::from(digest.ct_eq(&invite.digest))) {
            if invite.attempts >= MAX_INVITE_ATTEMPTS {
                self.invite = None;
            }
            return Err(Failure::Invalid);
        }
        let claim = secret().map_err(|_| Failure::Random)?;
        let digest = hash(&claim).ok_or(Failure::Random)?;
        let verification = format!(
            "{:06}",
            u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 1_000_000
        );
        let id = short_id(&digest);
        self.invite = None;
        self.pending.insert(
            digest,
            Pending {
                view: PendingView {
                    id,
                    verification: verification.clone(),
                    requested_at: wall,
                },
                expires: now + CLAIM_TTL,
                approval: None,
            },
        );
        Ok((claim, verification))
    }

    pub fn pending(&self) -> Vec<PendingView> {
        let mut items: Vec<_> = self
            .pending
            .values()
            .filter(|entry| entry.approval.is_none())
            .map(|entry| entry.view.clone())
            .collect();
        items.sort_by_key(|item| item.requested_at);
        items
    }

    pub fn approve(&mut self, id: &str, approve: bool, now: Instant) -> bool {
        self.prune(now);
        let Some(entry) = self
            .pending
            .values_mut()
            .find(|entry| entry.view.id == id && entry.approval.is_none())
        else {
            return false;
        };
        entry.approval = Some(approve);
        true
    }

    pub fn claim(
        &mut self,
        claim: &str,
        now: Instant,
        wall: u64,
    ) -> Result<(String, DeviceView), Failure> {
        self.prune(now);
        let digest = hash(claim).ok_or(Failure::Invalid)?;
        let entry = self.pending.get(&digest).ok_or(Failure::Invalid)?;
        match entry.approval {
            None => return Err(Failure::Waiting),
            Some(false) => {
                self.pending.remove(&digest);
                return Err(Failure::Rejected);
            }
            Some(true) => {}
        }
        if self.devices.len() >= MAX_DEVICES {
            return Err(Failure::Capacity);
        }
        let token = secret().map_err(|_| Failure::Random)?;
        let key = hash(&token).ok_or(Failure::Random)?;
        let id = short_id(&hash(&secret().map_err(|_| Failure::Random)?).ok_or(Failure::Random)?);
        let view = DeviceView {
            id,
            paired_at: wall,
            last_seen_at: wall,
            connected: false,
            revoked: false,
        };
        self.pending.remove(&digest);
        self.devices.insert(
            key,
            Device {
                view: view.clone(),
                expires: now + SESSION_TTL,
            },
        );
        Ok((token, view))
    }

    pub fn authorized(&mut self, key: &Hash, now: Instant, wall: u64) -> bool {
        let Some(device) = self
            .devices
            .get_mut(key)
            .filter(|device| now < device.expires)
        else {
            return false;
        };
        device.view.last_seen_at = wall;
        true
    }

    pub fn begin_stream(&mut self, key: &Hash) -> bool {
        let Some(device) = self
            .devices
            .get_mut(key)
            .filter(|device| !device.view.connected)
        else {
            return false;
        };
        device.view.connected = true;
        true
    }

    pub fn end_stream(&mut self, key: &Hash) {
        if let Some(device) = self.devices.get_mut(key) {
            device.view.connected = false;
        }
    }

    pub fn devices(&self) -> Vec<DeviceView> {
        self.devices
            .values()
            .map(|device| device.view.clone())
            .collect()
    }
    pub fn revoke(&mut self, id: &str) {
        self.devices.retain(|_, device| device.view.id != id);
    }
    pub fn revoke_all(&mut self) {
        self.devices.clear();
        self.pending.clear();
        self.invite = None;
    }
}

fn short_id(key: &Hash) -> String {
    URL_SAFE_NO_PAD.encode(&key[..12])
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;

    #[test]
    fn pairing_requires_approval_and_consumes_both_secrets() {
        let now = Instant::now();
        let mut a = Access::default();
        let code = a.invite(now).unwrap();
        let (claim, check) = a.request(&code, LOCAL, now, 10).unwrap();
        assert_eq!(
            a.request(&code, LOCAL, now, 10).unwrap_err(),
            Failure::Invalid
        );
        assert!(matches!(a.claim(&claim, now, 10), Err(Failure::Waiting)));
        let pending = &a.pending()[0];
        assert_eq!(pending.verification, check);
        assert!(a.approve(&pending.id, true, now));
        let (token, device) = a.claim(&claim, now, 11).unwrap();
        assert!(matches!(a.claim(&claim, now, 12), Err(Failure::Invalid)));
        let key = hash(&token).unwrap();
        assert!(a.authorized(&key, now, 12));
        assert!(a.begin_stream(&key));
        assert!(!a.begin_stream(&key));
        a.end_stream(&key);
        assert!(a.begin_stream(&key));
        a.revoke(&device.id);
        assert!(!a.authorized(&key, now, 12));
    }

    #[test]
    fn invitations_expire_and_attempts_are_bounded() {
        let now = Instant::now();
        let mut a = Access::default();
        let expired = a.invite(now).unwrap();
        assert_eq!(
            a.request(&expired, LOCAL, now + INVITE_TTL, 1).unwrap_err(),
            Failure::Invalid
        );
        let valid = a.invite(now).unwrap();
        for _ in 0..MAX_INVITE_ATTEMPTS {
            assert_eq!(
                a.request("wrong", LOCAL, now, 1).unwrap_err(),
                Failure::Invalid
            );
        }
        assert_eq!(
            a.request(&valid, LOCAL, now, 1).unwrap_err(),
            Failure::Invalid
        );
    }
}
