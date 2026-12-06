use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
};

#[cfg(windows)]
mod windows_fs {
    use super::*;
    use std::{
        fs::OpenOptions,
        mem::{offset_of, size_of},
        os::windows::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawHandle,
        },
    };
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{
                FileDispositionInfo, FileRenameInfo, GetDiskFreeSpaceExW, GetDriveTypeW,
                GetFileInformationByHandle, SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
                DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO,
                FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_RENAME_INFO,
                FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            },
        },
    };

    fn handle(file: &File) -> HANDLE {
        HANDLE(file.as_raw_handle())
    }

    fn info(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(handle(file), &mut info) }?;
        Ok(info)
    }

    pub fn identity(file: &File) -> io::Result<String> {
        let info = info(file)?;
        Ok(format!(
            "{:08x}{:08x}{:08x}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        ))
    }

    fn reparse(meta: &std::fs::Metadata) -> bool {
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    }

    pub fn ignored_entry(meta: &std::fs::Metadata) -> bool {
        reparse(meta)
    }

    fn open(path: &Path, directory: bool, moving: bool) -> io::Result<File> {
        let mut options = OpenOptions::new();
        options
            .read(true)
            .custom_flags(
                FILE_FLAG_OPEN_REPARSE_POINT.0
                    | if directory {
                        FILE_FLAG_BACKUP_SEMANTICS.0
                    } else {
                        0
                    },
            )
            .share_mode(if directory || moving {
                FILE_SHARE_READ.0
            } else {
                FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0
            });
        if directory {
            options.access_mode(0);
        } else if moving {
            options.access_mode(0x8000_0000 | DELETE.0);
        }
        let file = options.open(path)?;
        let meta = file.metadata()?;
        if reparse(&meta)
            || (directory && !meta.is_dir())
            || (!directory && (!meta.is_file() || info(&file)?.nNumberOfLinks != 1))
        {
            return Err(io::Error::other("unsafe_path"));
        }
        Ok(file)
    }

    pub fn directory(path: &Path) -> io::Result<File> {
        open(path, true, false)
    }
    pub fn regular(path: &Path, moving: bool) -> io::Result<File> {
        open(path, false, moving)
    }

    pub fn fixed_local(path: &Path) -> bool {
        let Some(root) = path.ancestors().last() else {
            return false;
        };
        let name: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
        // DRIVE_FIXED. UNC, mapped network drives, and device namespaces are out of scope.
        unsafe { GetDriveTypeW(PCWSTR(name.as_ptr())) == 3 }
    }

    pub fn free_space(path: &Path) -> io::Result<u64> {
        let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut available = 0;
        unsafe { GetDiskFreeSpaceExW(PCWSTR(name.as_ptr()), Some(&mut available), None, None) }?;
        Ok(available)
    }

    pub fn move_open(file: &File, destination: &Path) -> io::Result<()> {
        let name: Vec<_> = destination.as_os_str().encode_wide().chain([0]).collect();
        let size = (offset_of!(FILE_RENAME_INFO, FileName) + name.len() * 2)
            .max(size_of::<FILE_RENAME_INFO>());
        // The zeroed, aligned buffer leaves ReplaceIfExists false and RootDirectory null.
        let mut buffer = vec![0u64; size.div_ceil(size_of::<u64>())];
        let raw = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        unsafe {
            (*raw).FileNameLength = ((name.len() - 1) * 2) as u32;
            std::ptr::copy_nonoverlapping(
                name.as_ptr(),
                std::ptr::addr_of_mut!((*raw).FileName).cast(),
                name.len(),
            );
            SetFileInformationByHandle(handle(file), FileRenameInfo, raw.cast(), size as u32)?;
        }
        Ok(())
    }

    pub fn remove_open(file: &File) -> io::Result<()> {
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        unsafe {
            SetFileInformationByHandle(
                handle(file),
                FileDispositionInfo,
                (&info as *const FILE_DISPOSITION_INFO).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )?;
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use windows_fs::*;

#[cfg(not(windows))]
pub fn fixed_local(_: &Path) -> bool {
    false
}
#[cfg(not(windows))]
pub fn ignored_entry(meta: &std::fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}
#[cfg(not(windows))]
pub fn directory(_: &Path) -> io::Result<File> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
pub fn regular(_: &Path, _: bool) -> io::Result<File> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
pub fn identity(_: &File) -> io::Result<String> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
pub fn free_space(_: &Path) -> io::Result<u64> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
pub fn move_open(_: &File, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
pub fn remove_open(_: &File) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub struct Directory {
    pub path: PathBuf,
    locks: Vec<File>,
}

impl Directory {
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut result = Self {
            path: path.into(),
            locks: Vec::new(),
        };
        let ancestors: Vec<_> = path.ancestors().collect();
        for ancestor in ancestors.into_iter().rev() {
            result.locks.push(directory(ancestor)?);
        }
        Ok(result)
    }

    pub fn id(&self) -> io::Result<String> {
        identity(
            self.locks
                .last()
                .ok_or_else(|| io::Error::other("unsafe_path"))?,
        )
    }
}
