use super::{files, platform, Entry, Manifest, Result, Timeline};
use serde::Serialize;
use std::{collections::BTreeSet, fs::File, io::Read};

const TEXT_LIMIT: u64 = 128 * 1024;
const LINE_LIMIT: usize = 400;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    added: usize,
    changed: usize,
    removed: usize,
    unchanged: usize,
    files: Vec<Difference>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Difference {
    path: String,
    status: &'static str,
    before: Option<Entry>,
    after: Option<Entry>,
}

impl Comparison {
    pub fn scheduler_changes(self) -> crate::scheduler::ProjectChanges {
        let mut budget = 32_000usize;
        let mut files = Vec::new();
        let mut truncated = false;
        for item in self
            .files
            .into_iter()
            .filter(|item| item.status != "unchanged")
        {
            if files.len() == 100 || item.path.len() > budget {
                truncated = true;
                break;
            }
            budget -= item.path.len();
            files.push((item.status.into(), item.path));
        }
        crate::scheduler::ProjectChanges {
            added: self.added,
            changed: self.changed,
            removed: self.removed,
            files,
            truncated,
        }
    }
}

pub fn compare(mut before: Manifest, mut after: Manifest) -> Comparison {
    let paths: BTreeSet<_> = before.keys().chain(after.keys()).cloned().collect();
    let mut result = Comparison {
        added: 0,
        changed: 0,
        removed: 0,
        unchanged: 0,
        files: Vec::with_capacity(paths.len()),
    };
    for path in paths {
        let before = before.remove(&path);
        let after = after.remove(&path);
        let status = match (&before, &after) {
            (None, _) => {
                result.added += 1;
                "added"
            }
            (_, None) => {
                result.removed += 1;
                "removed"
            }
            (Some(a), Some(b)) if a == b => {
                result.unchanged += 1;
                "unchanged"
            }
            _ => {
                result.changed += 1;
                "changed"
            }
        };
        result.files.push(Difference {
            path,
            status,
            before,
            after,
        });
    }
    result
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDiff {
    kind: &'static str,
    lines: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    kind: &'static str,
    text: String,
}

pub fn text(
    timeline: &Timeline,
    project: &str,
    left: &str,
    right: Option<&str>,
    path: &str,
) -> Result<TextDiff> {
    files::relative(path)?;
    let snapshot = |id| -> Result<Option<File>> {
        timeline
            .manifest(project, id)?
            .get(path)
            .map(|entry| {
                let file = platform::regular(&timeline.object(&entry.hash)?, false)?;
                if entry.size <= TEXT_LIMIT {
                    files::verify(&file, entry)?;
                    use std::io::Seek;
                    (&file).rewind()?;
                }
                Ok(file)
            })
            .transpose()
    };
    let before = snapshot(left)?;
    let after = if let Some(id) = right {
        snapshot(id)?
    } else {
        let project = timeline.project(project)?;
        let root = Timeline::root(&project)?;
        if !files::allowed(&root, &project.exclusions, path)? {
            return Err("excluded".into());
        }
        match files::guarded_parent(&root, path, false) {
            Ok((_parent, path)) => match platform::regular(&path, false) {
                Ok(file) => Some(file),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            },
            Err(error) if error.missing() => None,
            Err(error) => return Err(error),
        }
    };
    fn contents(file: Option<File>) -> Result<Option<Vec<u8>>> {
        file.map(|file| {
            let mut data = Vec::new();
            file.take(TEXT_LIMIT + 1).read_to_end(&mut data)?;
            Ok(data)
        })
        .transpose()
    }
    let before = contents(before)?;
    let after = contents(after)?;
    let decode = |buffer: Option<Vec<u8>>| {
        let Some(buffer) = buffer else {
            return Ok(String::new());
        };
        if buffer.len() as u64 > TEXT_LIMIT {
            return Err("too_large");
        }
        if buffer
            .iter()
            .any(|byte| matches!(byte, 0..=8 | 11..=12 | 14..=31))
        {
            return Err("binary");
        }
        String::from_utf8(buffer).map_err(|_| "binary")
    };
    let (a, b) = match (decode(before), decode(after)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(kind), _) | (_, Err(kind)) => {
            return Ok(TextDiff {
                kind,
                lines: vec![],
            })
        }
    };
    Ok(lines(&a, &b))
}

fn lines(before: &str, after: &str) -> TextDiff {
    let split = |text: &str| {
        if text.is_empty() {
            Vec::new()
        } else {
            text.split('\n').map(str::to_owned).collect()
        }
    };
    let a = split(before);
    let b = split(after);
    if a.len() > LINE_LIMIT || b.len() > LINE_LIMIT {
        return TextDiff {
            kind: "too_large",
            lines: vec![],
        };
    }
    let width = b.len() + 1;
    let mut table = vec![0u16; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i * width + j] = if a[i] == b[j] {
                1 + table[(i + 1) * width + j + 1]
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    while i < a.len() || j < b.len() {
        let (kind, text) = if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
            ("same", &a[i - 1])
        } else if i < a.len()
            && (j == b.len() || table[(i + 1) * width + j] >= table[i * width + j + 1])
        {
            i += 1;
            ("removed", &a[i - 1])
        } else {
            j += 1;
            ("added", &b[j - 1])
        };
        lines.push(Line {
            kind,
            text: text.clone(),
        });
    }
    TextDiff {
        kind: "text",
        lines,
    }
}

#[cfg(test)]
#[test]
fn line_diff_marks_replacement_and_bounds_work() {
    let diff = lines("same\nold\n", "same\nnew\n");
    assert_eq!(
        diff.lines.iter().map(|line| line.kind).collect::<Vec<_>>(),
        ["same", "removed", "added", "same"]
    );
    assert_eq!(lines(&"line\n".repeat(401), "").kind, "too_large");
}
