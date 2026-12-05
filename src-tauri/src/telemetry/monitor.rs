use super::{collector::Collector, Sample};
use std::{
    io,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, RwLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

enum Control {
    Interval(Duration),
    RefreshProviders,
    Stop,
}

pub struct Monitor {
    latest: Arc<RwLock<Option<Arc<Sample>>>>,
    control: mpsc::Sender<Control>,
    worker: Mutex<Option<JoinHandle<()>>>,
    refresh_queued: Arc<AtomicBool>,
}

impl Monitor {
    pub fn start(
        interval: Duration,
        mut publish: impl FnMut(Arc<Sample>, bool) + Send + 'static,
    ) -> io::Result<Self> {
        let (control, commands) = mpsc::channel();
        let latest = Arc::new(RwLock::new(None));
        let shared_latest = Arc::clone(&latest);
        let refresh_queued = Arc::new(AtomicBool::new(false));
        let pending = Arc::clone(&refresh_queued);
        let worker = thread::Builder::new()
            .name("system-telemetry".into())
            .spawn(move || {
                // GPU handles and their buffers stay on the collecting thread.
                let mut collector = Collector::new();
                run(interval, commands, |revision| {
                    let Some(revision) = revision else {
                        pending.store(false, Ordering::Release);
                        let sample = shared_latest.read().ok().and_then(|sample| sample.clone());
                        if let Some(sample) = sample {
                            publish(sample, true);
                        }
                        return;
                    };
                    let sample = Arc::new(collector.sample(revision));
                    if let Ok(mut cached) = shared_latest.write() {
                        *cached = Some(Arc::clone(&sample));
                    }
                    publish(sample, false);
                });
            })?;
        Ok(Self {
            latest,
            control,
            worker: Mutex::new(Some(worker)),
            refresh_queued,
        })
    }

    pub fn latest(&self) -> Option<Arc<Sample>> {
        self.latest.read().ok()?.clone()
    }

    pub fn set_interval(&self, interval: Duration) {
        let _ = self.control.send(Control::Interval(interval));
    }

    pub fn refresh_providers(&self) -> bool {
        if self.refresh_queued.swap(true, Ordering::AcqRel) {
            return true;
        }
        if self.control.send(Control::RefreshProviders).is_ok() {
            return true;
        }
        self.refresh_queued.store(false, Ordering::Release);
        false
    }

    pub fn stop(&self) {
        let mut worker = self
            .worker
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(worker) = worker.take() {
            let _ = self.control.send(Control::Stop);
            if worker.join().is_err() {
                eprintln!("System telemetry stopped unexpectedly.");
            }
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    mut interval: Duration,
    commands: mpsc::Receiver<Control>,
    mut sample: impl FnMut(Option<u32>),
) {
    let mut revision = 1_u32;
    sample(Some(revision));
    let mut last = Instant::now();

    loop {
        match commands.recv_timeout(interval.saturating_sub(last.elapsed())) {
            Ok(Control::Interval(next)) => interval = next,
            Ok(Control::RefreshProviders) => sample(None),
            Ok(Control::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let Some(next) = revision.checked_add(1) else {
                    return;
                };
                revision = next;
                sample(Some(revision));
                last = Instant::now();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_interval_and_stops_without_waiting_for_the_next_sample() {
        let (send, receive) = mpsc::channel();
        let (sampled, samples) = mpsc::channel();
        let worker = thread::spawn(move || {
            run(Duration::from_secs(30), receive, |revision| {
                sampled.send(revision).unwrap();
            });
        });
        let wait = Duration::from_secs(3);
        assert_eq!(samples.recv_timeout(wait).unwrap(), Some(1));
        send.send(Control::RefreshProviders).unwrap();
        assert_eq!(samples.recv_timeout(wait).unwrap(), None);
        send.send(Control::Interval(Duration::from_millis(200)))
            .unwrap();
        assert_eq!(samples.recv_timeout(wait).unwrap(), Some(2));
        send.send(Control::Interval(Duration::from_secs(30)))
            .unwrap();
        send.send(Control::Stop).unwrap();
        assert_eq!(
            samples.recv_timeout(wait).unwrap_err(),
            mpsc::RecvTimeoutError::Disconnected
        );
        worker.join().unwrap();
    }
}
