#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::Adapter;

#[cfg(not(windows))]
pub struct Adapter;

#[cfg(not(windows))]
impl Adapter {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self) -> super::Metric<Vec<super::Gpu>> {
        super::Metric::Unavailable
    }
}
