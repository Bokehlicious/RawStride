//! T645, ADR 0035 FO5. Review only. Each test uses the real Recycle Bin once.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NO_UI, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
};

enum Kind {
    Folder,
    File(&'static [u8]),
    Junction(PathBuf),
}

struct Item {
    path: PathBuf,
    kind: Kind,
}

fn folder(path: PathBuf) -> Item {
    fs::create_dir(&path).unwrap();
    Item {
        path,
        kind: Kind::Folder,
    }
}

fn file(path: PathBuf, bytes: &'static [u8], attributes: u32) -> Item {
    // Set DOS attributes at creation. Leave permissions alone.
    let mut handle = OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(attributes)
        .open(&path)
        .unwrap();
    handle.write_all(bytes).unwrap();
    assert_eq!(
        handle.metadata().unwrap().file_attributes() & attributes,
        attributes
    );
    Item {
        path,
        kind: Kind::File(bytes),
    }
}

// Compare the whole subtree, including empty folders. Never descend into a junction.
fn intact(item: &Item, at: &Path, items: &[Item]) -> bool {
    let Ok(meta) = fs::symlink_metadata(at) else {
        return false;
    };
    let link = meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    match &item.kind {
        Kind::Junction(target) => link && fs::read_link(at).is_ok_and(|p| &p == target),
        Kind::File(bytes) => !link && meta.is_file() && fs::read(at).is_ok_and(|b| b == *bytes),
        Kind::Folder => {
            if link || !meta.is_dir() {
                return false;
            }
            let children: Vec<_> = items
                .iter()
                .filter(|child| child.path.parent() == Some(&item.path))
                .collect();
            fs::read_dir(at).is_ok_and(|entries| entries.count() == children.len())
                && children
                    .iter()
                    .all(|child| intact(child, &at.join(child.path.file_name().unwrap()), items))
        }
    }
}

struct WorkingFolder(Child);

impl Drop for WorkingFolder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn working_folder(inner: &Path) -> WorkingFolder {
    let mut guard = WorkingFolder(
        Command::new("cmd.exe")
            .args(["/D", "/K", "echo ready"])
            .current_dir(inner)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(guard.0.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "ready");
    assert!(guard.0.try_wait().unwrap().is_none());
    guard
}

fn exclusive_checks(root: &Path, items: &[Item], held: Option<&Path>) {
    for item in items.iter().filter(|i| i.path != root) {
        let mut options = OpenOptions::new();
        options.share_mode(0);
        let check = match item.kind {
            Kind::Folder => {
                options
                    .access_mode(FILE_LIST_DIRECTORY)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
                "exclusive list"
            }
            Kind::File(_) => {
                options.read(true);
                "exclusive read"
            }
            Kind::Junction(_) => continue,
        };
        let result = options.open(&item.path).map(drop);
        let report = match (held == Some(&item.path), result) {
            (true, Err(e)) => format!("held item detected ({e})"),
            (false, Err(e)) => format!("unheld item blocked ({e})"),
            (true, Ok(())) => "held item missed".into(),
            (false, Ok(())) => "unheld item opened".into(),
        };
        println!(
            "{check} {} — {report}",
            item.path.strip_prefix(root).unwrap().display()
        );
    }
}

fn old_path(bytes: &[u8]) -> Option<PathBuf> {
    if bytes.get(..8)? != 2u64.to_le_bytes() {
        return None;
    }
    let units = u32::from_le_bytes(bytes.get(24..28)?.try_into().ok()?) as usize;
    let data = bytes.get(28..)?.get(..units.checked_mul(2)?)?;
    let wide: Vec<_> = data
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    let path = wide.strip_suffix(&[0]).unwrap_or(&wide);
    (!path.contains(&0)).then(|| PathBuf::from(OsString::from_wide(path)))
}

// Keep only our own original paths. A partner still has to pass intact().
fn partners(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let bin = root.ancestors().last().unwrap().join("$Recycle.Bin");
    let mut found = Vec::new();
    for user in fs::read_dir(bin).into_iter().flatten().flatten() {
        for entry in fs::read_dir(user.path()).into_iter().flatten().flatten() {
            let mut name: Vec<_> = entry.file_name().encode_wide().collect();
            if !name.starts_with(&[u16::from(b'$'), u16::from(b'I')]) {
                continue;
            }
            let Some(old) = fs::read(entry.path()).ok().and_then(|b| old_path(&b)) else {
                continue;
            };
            if old.starts_with(root) {
                name[1] = u16::from(b'R');
                found.push((old, user.path().join(OsString::from_wide(&name))));
            }
        }
    }
    found
}

fn report(root: &Path, items: &[Item], suffix: &str) {
    let bin = partners(root);
    for item in items {
        let relative = item.path.strip_prefix(root.parent().unwrap()).unwrap();
        let state = match fs::symlink_metadata(&item.path) {
            Ok(_) => "left",
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let partner = item
                    .path
                    .ancestors()
                    .find_map(|ancestor| bin.iter().find(|(old, _)| old == ancestor));
                if partner.is_some_and(|(old, data)| {
                    let tail = item.path.strip_prefix(old).unwrap();
                    if tail.as_os_str().is_empty() {
                        intact(item, data, items)
                    } else {
                        intact(item, &data.join(tail), items)
                    }
                }) {
                    "gone, intact in the Recycle Bin"
                } else {
                    "gone, intact in the Recycle Bin not shown"
                }
            }
            Err(e) => {
                println!("{} — whereabouts unknown ({e}){suffix}", relative.display());
                continue;
            }
        };
        println!("{} — {state}{suffix}", relative.display());
    }
}

fn call(root: PathBuf, prefix: String, warning: bool) -> (i32, bool) {
    let mut from: Vec<_> = root.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut flags = FOF_ALLOWUNDO | FOF_NO_UI;
    if warning {
        flags |= FOF_WANTNUKEWARNING;
    }
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: flags.try_into().unwrap(),
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    let single = from.strip_suffix(&[0, 0]).unwrap();
    for forbidden in [0, u16::from(b'*'), u16::from(b'?')] {
        assert!(!single.contains(&forbidden));
    }
    assert_eq!(OsString::from_wide(single), root.as_os_str());
    assert!(root.is_absolute());
    assert_eq!(root.parent().unwrap(), std::env::temp_dir());
    assert!(
        root.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with(&prefix)
    );
    let meta = fs::symlink_metadata(&root).unwrap();
    assert!(meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
    // SAFETY: from owns the checked double-NUL list through the call. FO_DELETE
    // needs no destination, window, title or mapping buffer with these flags.
    let code = unsafe { SHFileOperationW(&mut operation) };
    (code, operation.fAnyOperationsAborted != 0)
}

#[derive(Clone, Copy, Debug)]
enum Trial {
    Ordinary,
    HeldFile,
    Watch,
    Working,
    Junction,
    Long,
    LongWarning,
}

fn trial(case: Trial) {
    let prefix = format!("RawStride-T645-{case:?}-");
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let name = format!("{prefix}{id}");
    let temp = std::env::temp_dir();
    let root = temp.join(&name);
    let outer = root.join("outer");
    let inner = outer.join("inner");
    let leaf = inner.join("leaf.txt");
    let mut items = vec![
        folder(root.clone()),
        file(
            root.join("photo.jpg"),
            include_bytes!("../tests/golden/empty.jpg"),
            0,
        ),
        file(
            root.join("photo.xmp"),
            b"<x:xmpmeta xmlns:x='adobe:ns:meta/'/>",
            0,
        ),
        file(root.join("notes.txt"), b"notes", 0),
        folder(outer.clone()),
        file(outer.join("outer.txt"), b"outer", 0),
        folder(inner.clone()),
        file(leaf.clone(), b"inner", 0),
        file(inner.join("other.txt"), b"other", 0),
    ];
    crate::recycle::drive_allows_delete(&root).unwrap();
    let mut outside = Vec::new();
    let mut handle: Option<File> = None;
    let mut child = None;
    match case {
        Trial::Ordinary => {
            items.push(file(
                root.join("hidden.txt"),
                b"hidden",
                FILE_ATTRIBUTE_HIDDEN,
            ));
            items.push(file(
                root.join("readonly.txt"),
                b"readonly",
                FILE_ATTRIBUTE_READONLY,
            ));
            items.push(folder(root.join("empty")));
            exclusive_checks(&root, &items, None);
        }
        Trial::HeldFile => {
            handle = Some(
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                    .open(&leaf)
                    .unwrap(),
            );
            exclusive_checks(&root, &items, Some(&leaf));
        }
        Trial::Watch => {
            handle = Some(
                OpenOptions::new()
                    .access_mode(FILE_LIST_DIRECTORY)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED)
                    .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
                    .open(&inner)
                    .unwrap(),
            );
            exclusive_checks(&root, &items, Some(&inner));
        }
        Trial::Working => {
            child = Some(working_folder(&inner));
            exclusive_checks(&root, &items, Some(&inner));
        }
        Trial::Junction => {
            let other = format!("{name}-outside");
            let target = temp.join(&other);
            outside.push(folder(target.clone()));
            outside.push(file(target.join("keep.txt"), b"keep", 0));
            let link = root.join("link");
            let status = Command::new("cmd.exe")
                .current_dir(&temp)
                .args(["/D", "/C", "mklink", "/J"])
                .arg(format!(r"{name}\link"))
                .arg(&other)
                .output()
                .unwrap();
            assert!(status.status.success());
            assert_eq!(
                fs::canonicalize(&link).unwrap(),
                fs::canonicalize(&target).unwrap()
            );
            items.push(Item {
                kind: Kind::Junction(fs::read_link(&link).unwrap()),
                path: link,
            });
        }
        Trial::Long | Trial::LongWarning => {
            let mut parent = root.clone();
            while parent.join("long.txt").as_os_str().encode_wide().count() < 260 {
                parent.push("long-folder-name");
                items.push(folder(parent.clone()));
            }
            items.push(file(parent.join("long.txt"), b"long", 0));
        }
    }

    println!("Trial folder {name}");
    let (sender, receiver) = mpsc::channel();
    let created = root.clone();
    std::thread::spawn(move || {
        let answer = call(created, prefix, matches!(case, Trial::LongWarning));
        let _ = sender.send(answer);
    });
    let suffix = match receiver.recv_timeout(Duration::from_secs(30)) {
        Ok((code, aborted)) => {
            println!("code {code}");
            println!("aborted {aborted}");
            ""
        }
        Err(RecvTimeoutError::Timeout) => {
            println!("no answer in 30 seconds");
            " (while the call was still running)"
        }
        Err(RecvTimeoutError::Disconnected) => panic!("worker ended without a shell answer"),
    };
    report(&root, &items, suffix);
    if let Some(target) = outside.first() {
        assert!(
            intact(target, &target.path, &outside),
            "junction target lost data{suffix}"
        );
        println!("junction target intact{suffix}");
    }
    drop(handle);
    drop(child);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_a_hidden_readonly_and_empty() {
    trial(Trial::Ordinary);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_b_held_file() {
    trial(Trial::HeldFile);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_c_watched_folder() {
    trial(Trial::Watch);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_d_working_folder() {
    trial(Trial::Working);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_e_junction() {
    trial(Trial::Junction);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_f_long_path() {
    trial(Trial::Long);
}

#[test]
#[ignore = "uses the real Recycle Bin and may open a window during review"]
fn folder_trial_f_long_path_with_warning() {
    trial(Trial::LongWarning);
}
