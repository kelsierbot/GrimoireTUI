//! Writing a file so that nothing — a crash, a sync client, another program —
//! ever sees half of it.
//!
//! The new bytes go into a hidden sibling first, are flushed to disk, and are
//! then renamed over the file in one step: whoever looks sees the old version
//! or the new one, never a torn mix. The sibling is named
//! `.~lock.<name>.<pid>.tmp`, a shape pCloud, Dropbox, Box, OneDrive and
//! iCloud all decline to upload (pCloud skips `.~lock.*`, Dropbox `.~*`, Box
//! dot-files and `.tmp`, OneDrive and iCloud `.tmp`), so the book's sync never
//! carries a half-saved scene to another device. Google Drive has no ignore
//! list; the rename is quick enough that it rarely sees one.
//!
//! On Windows, replacing a file fails while another program has it open — a
//! sync client uploading it, the indexer, antivirus. That clears in moments,
//! so the rename is retried with a short backoff. What it never does is fall
//! back to writing the file in place: a sync client could then upload the
//! half-written file to every device. If the rename still can't happen, the
//! temporary copy is removed and the error returned; the caller keeps the
//! words (in memory, and in recovery) and tries again later.

use anyhow::{Context, Result};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Waits between tries at the rename, in milliseconds: about a second and a
/// half in all, long enough for a sync client's upload of a scene to finish.
const BACKOFF_MS: [u64; 6] = [25, 50, 100, 200, 400, 800];

/// The hidden sibling a write goes through: `.~lock.<name>.<pid>.tmp`.
pub fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".~lock.{name}.{}.{n}.tmp", std::process::id()))
}

/// Is this one of Grimoire's temporary siblings (from this or an earlier
/// version)? Never shown in the tree, never taken for a scene.
pub fn is_temp(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    (name.starts_with(".~lock.") && name.ends_with(".tmp"))
        || (name.starts_with('.') && name.ends_with(".saving"))
}

/// Replace `path` with `bytes`, all at once. See the module notes.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_with(path, bytes, &replace, &|ms| {
        std::thread::sleep(Duration::from_millis(ms))
    })
}

/// [`write`] for text.
pub fn write_text(path: &Path, text: &str) -> Result<()> {
    write(path, text.as_bytes())
}

/// [`write`] for callers that speak `io::Result` (settings files).
pub fn write_io(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write(path, bytes).map_err(|e| io::Error::other(format!("{e:#}")))
}

/// [`write`] with the rename and the wait passed in, so tests can make the
/// rename fail the way Windows does without a second process holding the file.
pub(crate) fn write_with(
    path: &Path,
    bytes: &[u8],
    rename: &dyn Fn(&Path, &Path) -> io::Result<()>,
    wait: &dyn Fn(u64),
) -> Result<()> {
    let tmp = stage(path, bytes)?;
    let mut last = None;
    for pause in std::iter::once(0).chain(BACKOFF_MS) {
        if pause > 0 {
            wait(pause);
        }
        match rename(&tmp, path) {
            Ok(()) => {
                sync_parent(path);
                return Ok(());
            }
            // The folder itself went away: waiting won't bring it back.
            Err(e) if e.kind() == io::ErrorKind::NotFound && !tmp.exists() => {
                last = Some(e);
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    let _ = fs::remove_file(&tmp);
    let e = last.unwrap_or_else(|| io::Error::other("the file couldn't be replaced"));
    Err(e).with_context(|| format!("replacing {}", path.display()))
}

/// Write a private, exclusive staging file and close it before publication.
pub(crate) fn stage(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    loop {
        let tmp = temp_path(path);
        let mut file = match options.open(&tmp) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).context("creating the temporary file"),
        };
        let written = (|| -> io::Result<()> {
            #[cfg(unix)]
            match fs::File::open(path) {
                Ok(source) => preserve_access(&source, &file)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            #[cfg(windows)]
            private_staging_acl(&tmp)?;
            file.write_all(bytes)?;
            file.sync_all()
        })();
        if let Err(e) = written {
            drop(file);
            let _ = fs::remove_file(&tmp);
            return Err(e).with_context(|| format!("writing {}", path.display()));
        }
        return Ok(tmp);
    }
}

#[cfg(unix)]
fn preserve_access(source: &fs::File, staged: &fs::File) -> io::Result<()> {
    use std::os::{fd::AsRawFd, unix::fs::MetadataExt};
    let old = source.metadata()?;
    let new = staged.metadata()?;
    if (old.uid(), old.gid()) != (new.uid(), new.gid()) {
        // A different owning group could give the same mode a different meaning.
        if unsafe { libc::fchown(staged.as_raw_fd(), old.uid(), old.gid()) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    copy_access_acl(source.as_raw_fd(), staged.as_raw_fd())?;
    #[cfg(target_vendor = "apple")]
    if unsafe {
        libc::fcopyfile(
            source.as_raw_fd(),
            staged.as_raw_fd(),
            std::ptr::null_mut(),
            libc::COPYFILE_ACL,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    staged.set_permissions(old.permissions())
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn copy_access_acl(source: libc::c_int, staged: libc::c_int) -> io::Result<()> {
    let name = c"system.posix_acl_access".as_ptr();
    // Use the open file descriptors so a rename cannot change which ACL is copied.
    let len = unsafe { libc::fgetxattr(source, name, std::ptr::null_mut(), 0) };
    if len < 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::EOPNOTSUPP) {
            return Ok(());
        }
        if e.raw_os_error() != Some(libc::ENODATA) {
            return Err(e);
        }
        // The directory may have supplied a default ACL even when the old file had none.
        if unsafe { libc::fremovexattr(staged, name) } < 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::ENODATA) {
                return Err(e);
            }
        }
        return Ok(());
    }
    let mut acl = vec![0u8; len as usize];
    let n = unsafe { libc::fgetxattr(source, name, acl.as_mut_ptr().cast(), acl.len()) };
    if n < 0 || unsafe { libc::fsetxattr(staged, name, acl.as_ptr().cast(), n as usize, 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn private_staging_acl(path: &Path) -> io::Result<()> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
            DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, SetFileSecurityW,
        },
    };
    let path = wide(path)?;
    // An owner-only DACL protects the staging file. ReplaceFileW keeps the
    // existing destination's ACL when publishing the final scene.
    let sddl: Vec<u16> = "D:P(A;;FA;;;OW)".encode_utf16().chain(Some(0)).collect();
    let mut acl = std::ptr::null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut acl,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let ok = unsafe {
        SetFileSecurityW(
            path.as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            acl,
        )
    };
    let result = if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    };
    unsafe {
        LocalFree(acl);
    }
    result
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        windows_replace(from, to, None)
    } else {
        publish_new(from, to)
    }
}

#[cfg(windows)]
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut units: Vec<_> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    units.push(0);
    Ok(units)
}

#[cfg(windows)]
fn windows_replace(from: &Path, to: &Path, backup: Option<&Path>) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let (from, to) = (wide(from)?, wide(to)?);
    let backup = backup.map(wide).transpose()?;
    // Each wide string is terminated and lives through the call.
    let ok = unsafe {
        ReplaceFileW(
            to.as_ptr(),
            from.as_ptr(),
            backup.as_ref().map_or(std::ptr::null(), |b| b.as_ptr()),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Publish only if the destination name is free.
pub fn publish_new(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    {
        rename_flagged(from, to, false)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::MoveFileW;
        let (from, to) = (wide(from)?, wide(to)?);
        if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_vendor = "apple",
        windows
    )))]
    {
        fs::hard_link(from, to)?;
        fs::remove_file(from)
    }
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn rename_flagged(from: &Path, to: &Path, exchange: bool) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let (a, b) = (
        CString::new(from.as_os_str().as_bytes())?,
        CString::new(to.as_os_str().as_bytes())?,
    );
    // Both names are terminated. The kernel resolves them in one filesystem operation.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            if exchange {
                libc::RENAME_EXCHANGE
            } else {
                libc::RENAME_NOREPLACE
            },
        )
    };
    #[cfg(target_vendor = "apple")]
    let rc = unsafe {
        libc::renameatx_np(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            if exchange {
                libc::RENAME_SWAP
            } else {
                libc::RENAME_EXCL
            },
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Replace an existing file while keeping the exact displaced version at `backup`.
pub(crate) fn replace_keep(staged: &Path, path: &Path, backup: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    {
        publish_new(staged, backup)?;
        // A failed exchange leaves the new draft safely parked.
        rename_flagged(backup, path, true)
    }
    #[cfg(windows)]
    {
        fs::File::create_new(backup)?;
        windows_replace(staged, path, Some(backup))
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_vendor = "apple",
        windows
    )))]
    {
        let _ = (staged, path, backup);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this filesystem cannot preserve the displaced draft",
        ))
    }
}

/// Make the rename itself durable, where the platform allows: a crash just
/// after saving then can't bring the old version back.
pub(crate) fn sync_parent(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent()
        && let Ok(d) = fs::File::open(if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        })
    {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-atomic-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn review_replacement_preserves_the_scene_acl() {
        use std::process::Command;
        let dir = scratch("acl");
        let path = dir.join("scene.md");
        fs::write(&path, "private").unwrap();
        // Make the folder grant access to one user. The scene grants it to a different user.
        let acl = |path: &Path, spec: &str| {
            Command::new("setfacl")
                .args(["-m", spec])
                .arg(path)
                .status()
        };
        let Ok(status) = acl(&dir, "d:u:65534:r--") else {
            return;
        };
        if !status.success() {
            return;
        }
        assert!(acl(&path, "u:65533:r--").unwrap().success());
        let read = || {
            Command::new("getfacl")
                .args(["-cn"])
                .arg(&path)
                .output()
                .unwrap()
                .stdout
        };
        let before = read();
        write_text(&path, "new draft").unwrap();
        assert_eq!(read(), before);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn review_private_scene_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch("mode").join("scene.md");
        fs::write(&path, "private").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        write_text(&path, "still private").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn the_temporary_copy_is_one_every_sync_client_ignores() {
        let t = temp_path(Path::new("/book/01-Scene-One.md"));
        let name = t.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with(".~lock.01-Scene-One.md."), "{name}");
        assert!(name.ends_with(".tmp"), "{name}");
        assert!(is_temp(&t));
        assert!(
            is_temp(Path::new("/book/.01-Scene-One.md.saving")),
            "the old shape too"
        );
        assert!(!is_temp(Path::new("/book/01-Scene-One.md")));
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_nothing_behind() {
        let d = scratch("replace");
        let f = d.join("scene.md");
        fs::write(&f, "old").unwrap();
        write_text(&f, "new").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(
            fs::read_dir(&d).unwrap().count(),
            1,
            "no temporary copy left"
        );
    }

    #[test]
    fn a_rename_refused_for_a_moment_is_retried() {
        let d = scratch("busy");
        let f = d.join("scene.md");
        fs::write(&f, "old").unwrap();
        let tries = Cell::new(0);
        write_with(
            &f,
            b"new",
            &|a, b| {
                tries.set(tries.get() + 1);
                if tries.get() < 3 {
                    Err(io::Error::from(io::ErrorKind::PermissionDenied))
                } else {
                    fs::rename(a, b)
                }
            },
            &|_| {},
        )
        .unwrap();
        assert_eq!(tries.get(), 3);
        assert_eq!(fs::read_to_string(&f).unwrap(), "new");
    }

    /// Windows holding the file for good: the save fails, and the file is
    /// left exactly as it was — never half-written in place.
    #[test]
    fn a_rename_that_never_succeeds_leaves_the_file_untouched() {
        let d = scratch("stuck");
        let f = d.join("scene.md");
        fs::write(&f, "the version on disk").unwrap();
        let tries = Cell::new(0);
        let r = write_with(
            &f,
            b"the new words",
            &|_, _| {
                tries.set(tries.get() + 1);
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            },
            &|_| {},
        );
        assert!(r.is_err());
        assert_eq!(tries.get(), 1 + BACKOFF_MS.len(), "tried, then tried again");
        assert_eq!(fs::read_to_string(&f).unwrap(), "the version on disk");
        assert_eq!(
            fs::read_dir(&d).unwrap().count(),
            1,
            "the temporary copy is gone"
        );
    }
}
