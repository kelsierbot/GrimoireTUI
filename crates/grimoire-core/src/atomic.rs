//! Writing a file so that nothing — a crash, a sync client, another program —
//! ever sees half of it.
//!
//! The new bytes go into a hidden sibling first, are flushed to disk, and are
//! then renamed over the file in one step: whoever looks sees the old version
//! or the new one, never a torn mix. The sibling is named
//! `.~lock.<name>.<pid>.<n>.tmp`, a shape pCloud, Dropbox, Box, OneDrive and
//! iCloud all decline to upload (pCloud skips `.~lock.*`, Dropbox `.~*`, Box
//! dot-files and `.tmp`, OneDrive and iCloud `.tmp`), so the book's sync never
//! carries a half-saved scene to another device. Google Drive has no ignore
//! list; the rename is quick enough that it rarely sees one.
//!
//! A scene's save goes one step further: the two files trade places, so the
//! version that was there gets one more look before it's let go (see
//! [`crate::sync::save_guarded`]). Many USB sticks and network drives can't
//! trade. There the last look comes right before the rename, and a second
//! name for the old file keeps it within reach.
//!
//! On Windows, replacing a file fails while another program has it open — a
//! sync client uploading it, the indexer, antivirus. That clears in moments,
//! so the rename is retried with a short backoff. If it still can't happen,
//! the temporary copy is removed and the error returned; the caller keeps the
//! words (in memory, and in recovery) and tries again later.
//!
//! A file is written where it stands in one case only: it's another account's
//! (a scene in a folder two people share), and a new file in its place would
//! shut them out of it. The hidden copy then stays until the last byte is
//! down, so even a power cut in the middle leaves the new words whole.

use anyhow::{Context, Result, anyhow};
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// Waits between tries at the rename, in milliseconds: about a second and a
/// half in all, long enough for a sync client's upload of a scene to finish.
const BACKOFF_MS: [u64; 6] = [25, 50, 100, 200, 400, 800];

/// How much of a file's own name its hidden sibling carries, in bytes. With
/// the rest of its shape that's 143 at the most, the least any disk takes (an
/// encrypted home on Linux). The scene's own name may use up all it can.
const NAME_KEPT: usize = 100;

/// The hidden sibling a write goes through: `.~lock.<name>.<pid>.<n>.tmp`.
pub fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let mut end = name.len().min(NAME_KEPT);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    let name = &name[..end];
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

/// The name of the file a temporary sibling is for, or the start of it when
/// that's long. `None` for anything that isn't one.
pub(crate) fn temp_for(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    if let Some(name) = name.strip_prefix('.')?.strip_suffix(".saving") {
        return Some(name.into());
    }
    let mut name = name.strip_prefix(".~lock.")?.strip_suffix(".tmp")?;
    // ".<pid>.<n>", and only ".<pid>" in earlier versions.
    for _ in 0..2 {
        match name.rsplit_once('.') {
            Some((rest, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                name = rest
            }
            _ => break,
        }
    }
    Some(name.into())
}

/// The file itself when `path` is a link to it. A writer who keeps a scene
/// somewhere else and links it into the book means that file; a rename onto
/// the link would leave them with two.
pub(crate) fn real(path: &Path) -> PathBuf {
    let linked = |p: &Path| {
        p.symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
    };
    if !linked(path) {
        return path.to_path_buf();
    }
    if let Ok(file) = fs::canonicalize(path) {
        return file;
    }
    // The link is there and its file isn't yet. Forty steps is where a system
    // gives up on links that go round in a circle.
    let mut at = path.to_path_buf();
    for _ in 0..40 {
        if !linked(&at) {
            break;
        }
        let Ok(to) = fs::read_link(&at) else { break };
        at = at.parent().unwrap_or(Path::new("")).join(to);
    }
    at
}

/// Who may read a file Grimoire makes.
#[derive(Clone, Copy)]
enum Rights<'a> {
    /// The same people as the file it takes the place of. A file that's new
    /// is as open as any other program would make it in that folder.
    Same,
    /// Nobody who can't read this one: it's a copy of its words.
    Copy(&'a Path),
    /// This account alone: there's a password in it.
    Private,
}

/// Replace `path` with `bytes`, all at once. See the module notes.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_with(path, bytes, &replace, &pause)
}

/// [`write`] for text.
pub fn write_text(path: &Path, text: &str) -> Result<()> {
    write(path, text.as_bytes())
}

/// [`write`] for callers that speak `io::Result` (settings files).
pub fn write_io(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write(path, bytes).map_err(|e| io::Error::other(format!("{e:#}")))
}

/// [`write`] for a second copy of a scene's words: whoever can't read the
/// scene `like` can't read its copy.
pub(crate) fn write_copy(path: &Path, bytes: &[u8], like: &Path) -> Result<()> {
    write_as(path, bytes, Rights::Copy(like), &replace, &pause)
}

/// [`write`] for a file with a password or a token in it: only this account
/// can read it, from its first byte on.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    write_as(path, bytes, Rights::Private, &replace, &pause)
}

fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// [`write`] with the rename and the wait passed in, so tests can make the
/// rename fail the way Windows does without a second process holding the file.
pub(crate) fn write_with(
    path: &Path,
    bytes: &[u8],
    rename: &dyn Fn(&Path, &Path) -> io::Result<()>,
    wait: &dyn Fn(u64),
) -> Result<()> {
    write_as(path, bytes, Rights::Same, rename, wait)
}

fn write_as(
    path: &Path,
    bytes: &[u8],
    rights: Rights,
    rename: &dyn Fn(&Path, &Path) -> io::Result<()>,
    wait: &dyn Fn(u64),
) -> Result<()> {
    let path = &real(path);
    let (tmp, alike) = stage_as(path, bytes, rights)?;
    if !alike {
        return write_inside(path, bytes, &tmp, &|_| true).map(drop);
    }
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
    let e = last.unwrap_or_else(|| io::Error::other("the file couldn't be replaced"));
    if refused(&e) && path.exists() {
        return write_inside(path, bytes, &tmp, &|_| true).map(drop);
    }
    let _ = fs::remove_file(&tmp);
    Err(e).with_context(|| format!("replacing {}", path.display()))
}

/// Windows won't put a new file in the old one's place because it can't give
/// it the same rights (a shared folder that lets people change files, but not
/// who may use them).
fn refused(e: &io::Error) -> bool {
    cfg!(windows) && e.raw_os_error() == Some(5)
}

/// Write the bytes of a new file to a hidden sibling and close it, ready for
/// [`publish_new`].
pub(crate) fn stage(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    stage_as(path, bytes, Rights::Same).map(|(tmp, _)| tmp)
}

/// [`stage`] for a second copy of a scene's words: whoever can't read the
/// scene `like` can't read its copy.
pub(crate) fn stage_like(path: &Path, bytes: &[u8], like: &Path) -> Result<PathBuf> {
    stage_as(path, bytes, Rights::Copy(like)).map(|(tmp, _)| tmp)
}

/// Write `bytes` to a hidden sibling of `path`, with its rights settled before
/// the first word is in it. The bool says whether it may take the place of
/// what's at `path`: it's open to the same people.
fn stage_as(path: &Path, bytes: &[u8], rights: Rights) -> Result<(PathBuf, bool)> {
    let there = match rights {
        Rights::Same => path.exists(),
        Rights::Copy(like) => like.exists(),
        Rights::Private => false,
    };
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let new = matches!(rights, Rights::Same) && !there;
        options.mode(if new { 0o666 } else { 0o600 });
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
        let written = (|| -> io::Result<bool> {
            let alike = give_rights(&file, &tmp, path, rights, there);
            #[cfg(test)]
            if drive::cant().room {
                return Err(io::ErrorKind::StorageFull.into());
            }
            file.write_all(bytes)?;
            flush(&file)?;
            Ok(alike)
        })();
        drop(file);
        return match written {
            Ok(alike) => Ok((tmp, alike)),
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                Err(e).with_context(|| format!("writing {}", path.display()))
            }
        };
    }
}

/// Open a staged file to the people `rights` names, `there` being whether the
/// file it's measured by exists. False when this account can't make it the
/// same as the file it's meant to replace.
#[cfg(unix)]
fn give_rights(file: &fs::File, _tmp: &Path, path: &Path, rights: Rights, there: bool) -> bool {
    match rights {
        Rights::Same if there => {
            fs::File::open(path).is_ok_and(|old| preserve_access(&old, file).is_ok())
        }
        Rights::Copy(like) if there => {
            // When this fails the copy stays closed to everyone else.
            let _ = fs::File::open(like).and_then(|old| no_wider(&old, file));
            true
        }
        _ => true,
    }
}

#[cfg(windows)]
fn give_rights(_file: &fs::File, tmp: &Path, _path: &Path, rights: Rights, there: bool) -> bool {
    #[cfg(test)]
    if there && matches!(rights, Rights::Same) && drive::cant().own {
        return false;
    }
    // A scene keeps its own rights when it's replaced, so its staged words
    // can stay closed until then. A new file takes its folder's.
    let private = match rights {
        Rights::Same => there,
        Rights::Copy(like) => !there || has_own_rights(like),
        Rights::Private => true,
    };
    if private {
        // A drive without access lists has nobody to shut out.
        let _ = private_staging_acl(tmp);
    }
    true
}

#[cfg(not(any(unix, windows)))]
fn give_rights(_: &fs::File, _: &Path, _: &Path, _: Rights, _: bool) -> bool {
    true
}

/// Make the staged file open to exactly the people the old one is open to.
#[cfg(unix)]
fn preserve_access(source: &fs::File, staged: &fs::File) -> io::Result<()> {
    use std::os::{fd::AsRawFd, unix::fs::MetadataExt};
    #[cfg(test)]
    if drive::cant().own {
        return Err(io::Error::from_raw_os_error(libc::EPERM));
    }
    let old = source.metadata()?;
    let new = staged.metadata()?;
    if (old.uid(), old.gid()) != (new.uid(), new.gid()) {
        // A different owning group could give the same mode a different meaning.
        if unsafe { libc::fchown(staged.as_raw_fd(), old.uid(), old.gid()) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    copy_access_list(source, staged)?;
    // A drive that makes up one mode for every file won't be told another.
    if staged.metadata()?.mode() == old.mode() {
        return Ok(());
    }
    staged.set_permissions(old.permissions())
}

/// Open a copy to the people who can read the original, and to nobody else.
#[cfg(unix)]
fn no_wider(source: &fs::File, copy: &fs::File) -> io::Result<()> {
    use std::os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, PermissionsExt},
    };
    let old = source.metadata()?;
    let same_group = old.gid() == copy.metadata()?.gid()
        || unsafe { libc::fchown(copy.as_raw_fd(), libc::uid_t::MAX, old.gid()) } == 0;
    copy_access_list(source, copy)?;
    let mut mode = old.mode() & 0o666;
    if !same_group {
        // The copy's group are strangers to the original.
        mode = (mode & !0o070) | ((mode & 0o007) << 3);
    }
    copy.set_permissions(fs::Permissions::from_mode(mode))
}

#[cfg(unix)]
fn copy_access_list(source: &fs::File, staged: &fs::File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let (source, staged) = (source.as_raw_fd(), staged.as_raw_fd());
    #[cfg(any(target_os = "linux", target_os = "android"))]
    copy_access_acl(source, staged)?;
    #[cfg(target_vendor = "apple")]
    if unsafe { libc::fcopyfile(source, staged, std::ptr::null_mut(), libc::COPYFILE_ACL) } != 0 {
        let e = io::Error::last_os_error();
        // A drive without access lists has none to copy.
        if !matches!(e.raw_os_error(), Some(libc::ENOTSUP | libc::EOPNOTSUPP)) {
            return Err(e);
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
    let _ = (source, staged);
    Ok(())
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
        let gone = if unsafe { libc::fremovexattr(staged, name) } < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        };
        #[cfg(test)]
        let gone = if drive::cant().lists {
            Err(io::Error::from_raw_os_error(libc::EOPNOTSUPP))
        } else {
            gone
        };
        // None there, or (sshfs) a drive that has none to take off and says so
        // only now. Either way the file has no list.
        return match gone {
            Err(e)
                if !matches!(
                    e.raw_os_error(),
                    Some(libc::ENODATA | libc::EOPNOTSUPP | libc::ENOSYS)
                ) =>
            {
                Err(e)
            }
            _ => Ok(()),
        };
    }
    let mut acl = vec![0u8; len as usize];
    let n = unsafe { libc::fgetxattr(source, name, acl.as_mut_ptr().cast(), acl.len()) };
    if n < 0 || unsafe { libc::fsetxattr(staged, name, acl.as_ptr().cast(), n as usize, 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Does this file keep rights of its own, instead of taking its folder's? When
/// Windows won't say, yes: closed is the safe answer.
#[cfg(windows)]
fn has_own_rights(path: &Path) -> bool {
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, GetFileSecurityW, GetSecurityDescriptorControl,
        SE_DACL_PROTECTED,
    };
    let Ok(path) = wide(path) else { return true };
    let mut need = 0u32;
    unsafe {
        GetFileSecurityW(
            path.as_ptr(),
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            0,
            &mut need,
        );
    }
    // A u64 at a time, so that Windows finds its structure aligned.
    let mut about = vec![0u64; (need as usize).div_ceil(8).max(1)];
    let (mut control, mut revision) = (0u16, 0u32);
    let told = unsafe {
        GetFileSecurityW(
            path.as_ptr(),
            DACL_SECURITY_INFORMATION,
            about.as_mut_ptr().cast(),
            (about.len() * 8) as u32,
            &mut need,
        ) != 0
            && GetSecurityDescriptorControl(about.as_mut_ptr().cast(), &mut control, &mut revision)
                != 0
    };
    !told || control & SE_DACL_PROTECTED != 0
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

/// Put the words into the file that's there. Only for a file this account may
/// write in but can't replace with one that's open to the same people. `same`
/// looks at what's in it first; false means it said no, and nothing changed.
/// `tmp` holds all the new words until they're down.
fn write_inside(
    path: &Path,
    bytes: &[u8],
    tmp: &Path,
    same: &dyn Fn(&[u8]) -> bool,
) -> Result<bool> {
    let mut old = Vec::new();
    let opened = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .and_then(|mut file| file.read_to_end(&mut old).map(|_| file));
    let mut file = match opened {
        Ok(file) => file,
        Err(e) => {
            let _ = fs::remove_file(tmp);
            if e.kind() == io::ErrorKind::PermissionDenied {
                return Err(anyhow!(
                    "it belongs to another account, and only they can change it"
                ));
            }
            return Err(e).with_context(|| format!("opening {}", path.display()));
        }
    };
    if !same(&old) {
        let _ = fs::remove_file(tmp);
        return Ok(false);
    }
    let mut put = |bytes: &[u8]| -> io::Result<()> {
        file.seek(SeekFrom::Start(0))?;
        file.write_all(bytes)?;
        file.set_len(bytes.len() as u64)?;
        flush(&file)
    };
    let done = put(bytes);
    // When it stopped half-way, the old words go back. If they won't, the
    // hidden copy stays: it has every new word.
    if done.is_ok() || put(&old).is_ok() {
        let _ = fs::remove_file(tmp);
    }
    done.map(|()| true)
        .with_context(|| format!("writing {}", path.display()))
}

/// Get the bytes onto the disk itself, not only into the system's memory. A
/// drive that doesn't know the order (some network drives do not) has done
/// what it can, and that alone doesn't make a save fail.
pub fn flush(file: &fs::File) -> io::Result<()> {
    let done = file.sync_all();
    #[cfg(test)]
    let done = if drive::cant().flush {
        Err(drive::no())
    } else {
        done
    };
    // On a Mac that asks for more than every drive can give. This is the most
    // the others have.
    #[cfg(target_vendor = "apple")]
    let done = done.or_else(|_| {
        use std::os::fd::AsRawFd;
        if unsafe { libc::fsync(file.as_raw_fd()) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    });
    match done {
        Err(e) if cannot(&e) => Ok(()),
        done => done,
    }
}

/// The drive doesn't know this kind of order at all, as opposed to having
/// tried it and failed.
fn cannot(e: &io::Error) -> bool {
    #[cfg(unix)]
    let codes = [libc::EINVAL, libc::ENOSYS, libc::EOPNOTSUPP, libc::ENOTSUP];
    // Invalid function, not supported, invalid parameter, not implemented.
    #[cfg(windows)]
    let codes = [1, 50, 87, 120];
    #[cfg(not(any(unix, windows)))]
    let codes: [i32; 0] = [];
    e.kind() == io::ErrorKind::Unsupported || e.raw_os_error().is_some_and(|c| codes.contains(&c))
}

/// When this came to be here under this name, or the latest it can have been:
/// its words may be far older. For telling what's under way from what's left
/// over.
pub(crate) fn here_since(path: &Path) -> Option<SystemTime> {
    let meta = path.symlink_metadata().ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let secs = Duration::from_secs(meta.ctime().try_into().ok()?);
        SystemTime::UNIX_EPOCH.checked_add(secs)
    }
    // A folder's own time is the last coming or going in it.
    #[cfg(not(unix))]
    {
        let folder = path.parent()?.metadata().ok()?.modified().ok()?;
        Some(meta.modified().ok()?.max(folder))
    }
}

/// Give a file a second name.
fn link(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(test)]
    if drive::cant().link {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    fs::hard_link(from, to)
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    if !to.exists() {
        return publish_new(from, to);
    }
    let keep = temp_path(to);
    match windows_swap(from, to, &keep) {
        Ok(()) => {
            let _ = fs::remove_file(keep);
            Ok(())
        }
        Err(e) if cannot(&e) => fs::rename(from, to),
        Err(e) => Err(e),
    }
}

/// A path the way Windows' own calls take it. Past 260 characters they want
/// the long form, which Rust's file functions use without being asked.
#[cfg(windows)]
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let units = |p: &Path| p.as_os_str().encode_wide().collect::<Vec<u16>>();
    let of = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let mut name = units(path);
    if name.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let full = units(&std::path::absolute(path)?);
    if full.len() >= 240 && !full.starts_with(&of(r"\\?\")) {
        name = match full.strip_prefix(&of(r"\\")[..]) {
            Some(share) => [&of(r"\\?\UNC\"), share].concat(),
            None => [of(r"\\?\"), full].concat(),
        };
    }
    name.push(0);
    Ok(name)
}

/// Put `from` in the place of `to`, and leave the version that was there under
/// the name `keep`. If Windows stops half-way, with the old name empty, that's
/// put right before this returns.
#[cfg(windows)]
fn windows_swap(from: &Path, to: &Path, keep: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    #[cfg(test)]
    if drive::cant().swap {
        return Err(drive::no());
    }
    let (a, b, c) = (wide(from)?, wide(to)?, wide(keep)?);
    // Each wide string is terminated and lives through the call.
    let ok = unsafe {
        ReplaceFileW(
            b.as_ptr(),
            a.as_ptr(),
            c.as_ptr(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok != 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    for ms in [0, 25, 100, 400] {
        if to.exists() || !keep.exists() {
            break;
        }
        pause(ms);
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        if fs::rename(keep, to).is_ok() {
            break;
        }
    }
    Err(e)
}

/// Give `from` the name `to` only if that name is free: never over another
/// file, whatever the drive. For files and folders.
pub fn publish_new(from: &Path, to: &Path) -> io::Result<()> {
    match claim(from, to) {
        Err(e) if cannot(&e) => claim_by_hand(from, to),
        done => done,
    }
}

/// [`publish_new`] in one step, on a drive that can.
fn claim(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    {
        rename_flagged(from, to, false)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::MoveFileW;
        #[cfg(test)]
        if drive::cant().claim {
            return Err(drive::no());
        }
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
        let _ = (from, to);
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// [`publish_new`] on a drive that can't check and rename in one step (sshfs,
/// many network drives): take the name first, with a second name for the same
/// file or with something empty, and then move in.
fn claim_by_hand(from: &Path, to: &Path) -> io::Result<()> {
    if from.symlink_metadata()?.is_dir() {
        fs::create_dir(to)?;
        return fs::rename(from, to).or_else(|_| {
            // Not every drive moves a folder onto an empty one.
            let _ = fs::remove_dir(to);
            fs::rename(from, to)
        });
    }
    match link(from, to) {
        Ok(()) => {
            return fs::remove_file(from).inspect_err(|_| {
                let _ = fs::remove_file(to);
            });
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
        // A file has one name here, or this one is on another drive.
        Err(_) => {}
    }
    drop(fs::File::create_new(to)?);
    fs::rename(from, to).inspect_err(|_| {
        // Only the empty one that was made to hold the name.
        if to.metadata().is_ok_and(|m| m.len() == 0) {
            let _ = fs::remove_file(to);
        }
    })
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn rename_flagged(from: &Path, to: &Path, exchange: bool) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    #[cfg(test)]
    if (exchange && drive::cant().swap) || (!exchange && drive::cant().claim) {
        return Err(drive::no());
    }
    // Before Android 11 an app that makes this call is ended on the spot. A
    // phone whose C library has it by name is one that allows it.
    #[cfg(target_os = "android")]
    {
        static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let has = HAS.get_or_init(|| unsafe {
            !libc::dlsym(libc::RTLD_DEFAULT, c"renameat2".as_ptr()).is_null()
        });
        if !has {
            return Err(io::Error::from_raw_os_error(libc::ENOSYS));
        }
    }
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

/// What became of a scene's save.
pub(crate) enum Replaced {
    /// The new words are in. The version they took the place of is in this
    /// hidden file, for one more look.
    Kept(PathBuf),
    /// The new words are in, right after a look at what was there.
    Done,
    /// The file had other words in it by then. Nothing was written.
    Changed,
}

/// Replace a file only while `same` says yes to what's in it, and keep the
/// displaced version within reach where the drive allows it.
pub(crate) fn replace_keep(
    path: &Path,
    bytes: &[u8],
    same: &dyn Fn(&[u8]) -> bool,
) -> Result<Replaced> {
    let inside = |tmp: &Path| {
        write_inside(path, bytes, tmp, same).map(|wrote| {
            if wrote {
                Replaced::Done
            } else {
                Replaced::Changed
            }
        })
    };
    let (tmp, alike) = stage_as(path, bytes, Rights::Same)?;
    if !alike {
        return inside(&tmp);
    }
    let done = swap(&tmp, path, same);
    match &done {
        Ok(Replaced::Kept(_) | Replaced::Done) => {}
        Err(e) if refused(e) => return inside(&tmp),
        _ => {
            let _ = fs::remove_file(&tmp);
        }
    }
    done.with_context(|| format!("replacing {}", path.display()))
}

/// Trade places with the file at `path`, in one step where the drive can.
fn swap(tmp: &Path, path: &Path, same: &dyn Fn(&[u8]) -> bool) -> io::Result<Replaced> {
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    match rename_flagged(tmp, path, true) {
        Ok(()) => return Ok(Replaced::Kept(tmp.to_path_buf())),
        Err(e) if cannot(&e) => {}
        Err(e) => return Err(e),
    }
    #[cfg(windows)]
    {
        let keep = temp_path(path);
        match windows_swap(tmp, path, &keep) {
            Ok(()) => return Ok(Replaced::Kept(keep)),
            Err(e) if cannot(&e) => {}
            Err(e) => return Err(e),
        }
    }
    swap_by_hand(tmp, path, same)
}

/// [`swap`] on a drive that can't: a second name for the old file, a last
/// look, and the rename right behind it.
fn swap_by_hand(tmp: &Path, path: &Path, same: &dyn Fn(&[u8]) -> bool) -> io::Result<Replaced> {
    let keep = temp_path(path);
    let kept = link(path, &keep).is_ok();
    let done = fs::read(path).and_then(|now| {
        if !same(&now) {
            return Ok(Replaced::Changed);
        }
        fs::rename(tmp, path)?;
        Ok(Replaced::Done)
    });
    match done {
        Ok(Replaced::Done) if kept => Ok(Replaced::Kept(keep)),
        done => {
            if kept {
                let _ = fs::remove_file(&keep);
            }
            done
        }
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

/// What the drive under a test can't do, so that one machine can stand in for
/// a USB stick, a network drive and another account's folder. Per thread, and
/// back to normal when it's dropped.
#[cfg(test)]
pub(crate) mod drive {
    use std::cell::Cell;
    use std::io;

    #[derive(Clone, Copy, Default)]
    pub(crate) struct Cant {
        /// Trade two files' places in one step (exFAT, SMB, NFS, sshfs).
        pub swap: bool,
        /// Rename only when the new name is free (NFS, sshfs, 9p).
        pub claim: bool,
        /// Give one file two names (exFAT, FAT, many cloud drives).
        pub link: bool,
        /// Hand a file to another owner (every account but root).
        pub own: bool,
        /// Take an access list off a file (sshfs). Only Linux has to.
        #[cfg_attr(not(any(target_os = "linux", target_os = "android")), allow(dead_code))]
        pub lists: bool,
        /// Get a file onto the disk on demand (network drives, from a Mac).
        pub flush: bool,
        /// Lock a file for one program at a time (some network drives).
        pub lock: bool,
        /// Hold one more word (a full disk).
        pub room: bool,
    }

    thread_local! {
        static CANT: Cell<Cant> = const {
            Cell::new(Cant { swap: false, claim: false, link: false, own: false, lists: false, flush: false, lock: false, room: false })
        };
    }

    pub(crate) fn cant() -> Cant {
        CANT.get()
    }

    pub(crate) struct Back;

    impl Drop for Back {
        fn drop(&mut self) {
            CANT.set(Cant::default());
        }
    }

    #[must_use]
    pub(crate) fn that_cant(what: Cant) -> Back {
        CANT.set(what);
        Back
    }

    /// What this system says when a drive can't do something.
    pub(crate) fn no() -> io::Error {
        #[cfg(unix)]
        return io::Error::from_raw_os_error(libc::EINVAL);
        #[cfg(not(unix))]
        return io::Error::from_raw_os_error(50);
    }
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

    /// The names in a folder, sorted.
    fn names(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        out.sort();
        out
    }

    /// Every kind of drive a book lives on: a plain disk, one that can't trade
    /// two files (exFAT, SMB), one that can't check a name is free either
    /// (NFS, sshfs, an older ZFS), and one with no second names for a file.
    fn drives() -> Vec<(&'static str, drive::Cant)> {
        let cant = drive::Cant::default();
        vec![
            ("a disk", cant),
            ("no swap", drive::Cant { swap: true, ..cant }),
            (
                "no claim",
                drive::Cant {
                    swap: true,
                    claim: true,
                    ..cant
                },
            ),
            (
                "no links",
                drive::Cant {
                    swap: true,
                    claim: true,
                    link: true,
                    ..cant
                },
            ),
        ]
    }

    #[test]
    fn a_new_name_is_taken_only_when_its_free_on_every_kind_of_drive() {
        for (what, cant) in drives() {
            let d = scratch("claim");
            let _back = drive::that_cant(cant);
            fs::write(d.join("mine"), "my words").unwrap();
            publish_new(&d.join("mine"), &d.join("free.md"))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(names(&d), ["free.md"], "{what}");
            assert_eq!(fs::read_to_string(d.join("free.md")).unwrap(), "my words");

            fs::write(d.join("mine"), "other words").unwrap();
            let e = publish_new(&d.join("mine"), &d.join("free.md")).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{what}: {e}");
            assert_eq!(fs::read_to_string(d.join("free.md")).unwrap(), "my words");
            assert_eq!(fs::read_to_string(d.join("mine")).unwrap(), "other words");
        }
    }

    #[test]
    fn a_folder_takes_a_new_name_on_every_kind_of_drive() {
        for (what, cant) in drives() {
            let d = scratch("claim-folder");
            let _back = drive::that_cant(cant);
            fs::create_dir_all(d.join("mine/01-One")).unwrap();
            fs::write(d.join("mine/01-One/01-A.md"), "words").unwrap();
            publish_new(&d.join("mine"), &d.join("Book")).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(names(&d), ["Book"], "{what}");
            assert!(d.join("Book/01-One/01-A.md").exists(), "{what}");

            fs::create_dir_all(d.join("mine")).unwrap();
            let e = publish_new(&d.join("mine"), &d.join("Book")).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{what}: {e}");
            assert_eq!(names(&d), ["Book", "mine"], "{what}");
        }
    }

    #[test]
    fn a_drive_without_access_lists_still_saves() {
        let d = scratch("nolists");
        let f = d.join("scene.md");
        fs::write(&f, "old").unwrap();
        let _back = drive::that_cant(drive::Cant {
            lists: true,
            ..drive::Cant::default()
        });
        write_text(&f, "new").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(names(&d), ["scene.md"]);
    }

    /// Some network drives can't say whether the words have landed. The words
    /// are written all the same.
    #[test]
    fn a_drive_that_cant_say_its_done_still_saves() {
        let d = scratch("noflush");
        let f = d.join("scene.md");
        fs::write(&f, "old").unwrap();
        let _back = drive::that_cant(drive::Cant {
            flush: true,
            ..drive::Cant::default()
        });
        write_text(&f, "new").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(names(&d), ["scene.md"]);
    }

    /// Another program can give a scene any name the disk takes: 255 bytes on
    /// most. The hidden copy a save goes through has to fit as well.
    #[test]
    fn a_name_as_long_as_the_disk_allows_can_be_saved() {
        let d = scratch("long");
        for name in [
            format!("{}.md", "a long title ".repeat(30).get(..252).unwrap()),
            format!("{}.md", "\u{66f8}".repeat(84)),
        ] {
            assert_eq!(name.len(), 255);
            let f = d.join(&name);
            write_text(&f, "first").unwrap();
            write_text(&f, "second").unwrap();
            assert_eq!(fs::read_to_string(&f).unwrap(), "second");
            assert_eq!(names(&d), [name]);
            fs::remove_file(&f).unwrap();
        }
    }

    /// A file kept as a link (settings in a dotfiles folder, a scene shared by
    /// two books): the words belong in the real file, not in place of the link.
    #[cfg(unix)]
    #[test]
    fn a_linked_file_is_written_where_it_really_is() {
        let d = scratch("linked");
        fs::create_dir_all(d.join("real")).unwrap();
        fs::create_dir_all(d.join("book")).unwrap();
        fs::write(d.join("real/scene.md"), "old").unwrap();
        let link = d.join("book/scene.md");
        std::os::unix::fs::symlink("../real/scene.md", &link).unwrap();
        write_text(&link, "new").unwrap();
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(fs::read_to_string(d.join("real/scene.md")).unwrap(), "new");
        assert_eq!(names(&d.join("real")), ["scene.md"]);
        assert_eq!(names(&d.join("book")), ["scene.md"]);

        // One whose file isn't there yet makes it, as any other program would.
        let later = d.join("book/later.md");
        std::os::unix::fs::symlink("../real/later.md", &later).unwrap();
        write_text(&later, "made").unwrap();
        assert!(later.symlink_metadata().unwrap().is_symlink());
        assert_eq!(fs::read_to_string(d.join("real/later.md")).unwrap(), "made");
    }

    /// A scene in a folder two accounts share belongs to the other one. This
    /// account can write in it but can't give a new file away, so the words go
    /// into the file that's there.
    #[cfg(unix)]
    #[test]
    fn a_file_of_another_account_is_saved_and_stays_theirs() {
        use std::os::unix::fs::MetadataExt;
        let d = scratch("theirs");
        let f = d.join("scene.md");
        fs::write(&f, "a longer old version").unwrap();
        let before = fs::metadata(&f).unwrap().ino();
        let _back = drive::that_cant(drive::Cant {
            own: true,
            ..drive::Cant::default()
        });
        write_text(&f, "new").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(fs::metadata(&f).unwrap().ino(), before, "still their file");
        assert_eq!(names(&d), ["scene.md"]);
    }

    /// A new scene is as open as a file any other program makes there, so the
    /// other account of a shared folder can read it.
    #[cfg(unix)]
    #[test]
    fn a_new_file_has_the_rights_any_program_would_give_it() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("rights");
        fs::write(d.join("other.md"), "another program").unwrap();
        write_text(&d.join("scene.md"), "Grimoire").unwrap();
        let mode = |n: &str| fs::metadata(d.join(n)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode("scene.md"), mode("other.md"));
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
