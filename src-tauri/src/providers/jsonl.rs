use std::{
    fs::{File, Metadata},
    io::{self, Read, Seek, SeekFrom},
    time::SystemTime,
};

const MAX_LINE: usize = 512 * 1024;
const APPEND_LIMIT: usize = 256 * 1024;
const HEAD_LIMIT: usize = 192 * 1024;

pub struct Backfill {
    cursor: u64,
    floor: u64,
}

impl Backfill {
    pub fn new(cursor: u64) -> Self {
        Self {
            cursor,
            floor: (HEAD_LIMIT as u64)
                .min(cursor)
                .max(cursor.saturating_sub(8 * 1024 * 1024)),
        }
    }

    pub fn has_work(&self) -> bool {
        self.cursor > self.floor
    }

    pub fn read(
        &mut self,
        file: &mut File,
        limit: u64,
        mut accept: impl FnMut(&[u8]),
    ) -> io::Result<()> {
        let start = self.cursor.saturating_sub(limit).max(self.floor);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        // The overlap completes lines that straddle the prior block boundary.
        file.take(self.cursor - start + 128 * 1024)
            .read_to_end(&mut bytes)?;
        let mut offset = start;
        for line in bytes.split_inclusive(|byte| *byte == b'\n') {
            if offset >= self.cursor {
                break;
            }
            if offset > start && line.ends_with(b"\n") && line.len() <= MAX_LINE {
                accept(line);
            }
            offset += line.len() as u64;
        }
        self.cursor = start;
        Ok(())
    }
}

#[derive(Default)]
pub struct Tail {
    offset: u64,
    pending: Vec<u8>,
    discarding: bool,
    identity: Option<(u64, u64)>,
    modified: Option<SystemTime>,
    anchor: Vec<u8>,
}

impl Tail {
    pub fn unchanged(&self, metadata: &Metadata) -> bool {
        self.offset == metadata.len()
            && self.modified.is_some()
            && self.modified == metadata.modified().ok()
    }

    pub fn update<T>(
        &mut self,
        file: &mut File,
        metadata: &Metadata,
        bootstrap: usize,
        context: &mut T,
        mut reset: impl FnMut(&mut T),
        mut accept: impl FnMut(&mut T, &[u8]),
    ) -> io::Result<Option<u64>> {
        let current = identity(file, metadata);
        let rotated = self.modified.is_none()
            || current != self.identity
            || metadata.len() < self.offset
            || !self.anchor_matches(file)?;
        let mut history_start = None;
        if rotated {
            history_start = Some(0);
            reset(context);
            *self = Self {
                identity: current,
                ..Self::default()
            };
            if metadata.len() > bootstrap as u64 {
                file.seek(SeekFrom::Start(0))?;
                let mut head = Vec::new();
                file.take(HEAD_LIMIT as u64).read_to_end(&mut head)?;
                for line in head.split_inclusive(|byte| *byte == b'\n') {
                    if line.ends_with(b"\n") {
                        accept(context, line);
                    }
                }
                self.offset = metadata.len() - bootstrap as u64;
                history_start = Some(self.offset);
                self.discarding = true;
            }
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        let limit = if rotated {
            bootstrap.max(APPEND_LIMIT)
        } else {
            APPEND_LIMIT
        };
        file.take(limit as u64).read_to_end(&mut bytes)?;
        self.offset += bytes.len() as u64;
        if !bytes.is_empty() {
            if bytes.len() < 64 {
                self.anchor.extend_from_slice(&bytes);
                let excess = self.anchor.len().saturating_sub(64);
                self.anchor.drain(..excess);
            } else {
                self.anchor = bytes[bytes.len() - 64..].to_vec();
            }
            self.consume(&bytes, |line| accept(context, line));
        }
        self.modified = metadata.modified().ok();
        Ok(history_start)
    }

    fn anchor_matches(&self, file: &mut File) -> io::Result<bool> {
        if self.anchor.is_empty() {
            return Ok(true);
        }
        file.seek(SeekFrom::Start(self.offset - self.anchor.len() as u64))?;
        let mut content = [0; 64];
        match file.read_exact(&mut content[..self.anchor.len()]) {
            Ok(()) => Ok(content[..self.anchor.len()] == self.anchor),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn consume(&mut self, bytes: &[u8], mut accept: impl FnMut(&[u8])) {
        for slice in bytes.split_inclusive(|byte| *byte == b'\n') {
            let complete = slice.ends_with(b"\n");
            if !self.discarding {
                if self.pending.len() + slice.len() <= MAX_LINE {
                    self.pending.extend_from_slice(slice);
                    if complete {
                        accept(&self.pending);
                    }
                } else {
                    self.discarding = true;
                    self.pending.clear();
                }
            }
            if complete {
                self.pending.clear();
                self.discarding = false;
            }
        }
    }
}

#[cfg(windows)]
fn identity(file: &File, _: &Metadata) -> Option<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
    };
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // The OS file handle is borrowed and stays open for this metadata query.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information) }.ok()?;
    Some((
        u64::from(information.dwVolumeSerialNumber),
        (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow),
    ))
}

#[cfg(unix)]
fn identity(_: &File, metadata: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(not(any(windows, unix)))]
fn identity(_: &File, metadata: &Metadata) -> Option<(u64, u64)> {
    let created = metadata
        .created()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?;
    Some((created.as_secs(), u64::from(created.subsec_nanos())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::{self, OpenOptions},
        io::Write,
    };

    #[test]
    fn waits_for_full_lines_and_resets_after_truncation_or_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rollout.jsonl");
        fs::write(&file, b"{\"a\":1}\n{\"b\":").unwrap();
        let mut tail = Tail::default();
        let mut events = Vec::new();
        let mut resets = 0;
        let mut poll =
            |path: &std::path::Path, tail: &mut Tail, events: &mut Vec<serde_json::Value>| {
                let mut handle = File::open(path).unwrap();
                let meta = handle.metadata().unwrap();
                tail.update(
                    &mut handle,
                    &meta,
                    4096,
                    events,
                    |_| resets += 1,
                    |events, raw| {
                        if let Ok(value) = serde_json::from_slice(raw) {
                            events.push(value);
                        }
                    },
                )
                .unwrap();
            };
        poll(&file, &mut tail, &mut events);
        assert_eq!(events.len(), 1);
        OpenOptions::new()
            .append(true)
            .open(&file)
            .unwrap()
            .write_all(b"2}\ninvalid\n")
            .unwrap();
        poll(&file, &mut tail, &mut events);
        poll(&file, &mut tail, &mut events);
        assert_eq!(events.len(), 2);
        fs::write(&file, b"{}\n").unwrap();
        poll(&file, &mut tail, &mut events);
        fs::rename(&file, dir.path().join("retired")).unwrap();
        fs::write(&file, b"{\"new\":true}\n").unwrap();
        poll(&file, &mut tail, &mut events);
        assert_eq!(events.len(), 4);
        assert_eq!(resets, 3);
    }
}
