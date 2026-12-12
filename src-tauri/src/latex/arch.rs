use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, OpenOptions, Permissions},
    io::{self, Read, Write},
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use rustix::{
    fs::OFlags,
    process::{geteuid, getuid},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{Error, MAX_PDF, Phase};

const ENGINE_HASH: &str = "8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2";
const BUNDLE: &str = include_str!("../../../tools/latex-pl-en/profile.json");
const RUNTIME: &str = include_str!("../../../tools/tectonic-build/arch-runtime-v7.json");
const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mathnotes-tex-helper"));
const BWRAP: &str = "/usr/bin/bwrap";
const SYSTEMD_RUN: &str = "/usr/bin/systemd-run";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
const DIAGNOSTIC_LIMIT: usize = 32 * 1024;
const TYPESETTING_EXIT: i32 = 65; // EX_DATAERR from the sandbox helper
const POLL: Duration = Duration::from_millis(40);

#[derive(Deserialize)]
struct Bundle {
    files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Runtime {
    source: PathBuf,
    target: String,
    sha256: String,
}

pub(super) struct Profile {
    source: PathBuf,
    bus: PathBuf,
    cgroup: PathBuf,
}

pub(super) fn profile() -> Result<Profile, Error> {
    if getuid().is_root() || getuid() != geteuid() {
        return Err(Error::Unavailable);
    }
    let uid = getuid().as_raw();
    let os = fs::read_to_string("/etc/os-release").map_err(|_| Error::Unavailable)?;
    let source = std::env::var_os("MATHNOTES_LOCAL_LATEX_PROFILE")
        .map(PathBuf::from)
        .ok_or(Error::Unavailable)?;
    if !os
        .lines()
        .any(|line| matches!(line, "ID=arch" | "ID=\"arch\""))
        || !source.is_absolute()
        || !source.is_dir()
    {
        return Err(Error::Unavailable);
    }
    for path in [BWRAP, SYSTEMD_RUN, SYSTEMCTL] {
        let data = fs::symlink_metadata(path).map_err(|_| Error::Unavailable)?;
        if !data.is_file() || data.uid() != 0 || data.mode() & 0o6022 != 0 {
            return Err(Error::Unavailable);
        }
    }
    let bus = PathBuf::from(format!("/run/user/{uid}/bus"));
    let bus_meta = fs::symlink_metadata(&bus).map_err(|_| Error::Unavailable)?;
    if !bus_meta.file_type().is_socket() || bus_meta.uid() != uid {
        return Err(Error::Unavailable);
    }
    let cgroup = PathBuf::from(format!(
        "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service"
    ));
    let controllers =
        fs::read_to_string(cgroup.join("cgroup.controllers")).map_err(|_| Error::Unavailable)?;
    if !["cpu", "memory", "pids"]
        .iter()
        .all(|name| controllers.split_whitespace().any(|entry| entry == *name))
    {
        return Err(Error::Unavailable);
    }
    Ok(Profile {
        source,
        bus,
        cgroup,
    })
}

fn mount(command: &mut Command, source: &Path, target: &str) {
    command.arg("--ro-bind").arg(source).arg(target);
}

fn checked_copy(
    source: &Path,
    destination: &Path,
    hash: &str,
    max_bytes: u64,
    mode: u32,
) -> Result<(), Error> {
    let mut source = OpenOptions::new()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(source)
        .map_err(|_| Error::Unavailable)?;
    let metadata = source.metadata().map_err(|_| Error::Unavailable)?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return Err(Error::Unavailable);
    }
    let mut destination = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(mode)
        .open(destination)
        .map_err(|_| Error::Unavailable)?;
    let mut digest = Sha256::new();
    let mut size = 0;
    let mut buffer = [0; 65536];
    loop {
        let count = source.read(&mut buffer).map_err(|_| Error::Unavailable)?;
        if count == 0 {
            break;
        }
        size += count as u64;
        if size > max_bytes {
            return Err(Error::Unavailable);
        }
        digest.update(&buffer[..count]);
        destination
            .write_all(&buffer[..count])
            .map_err(|_| Error::Unavailable)?;
    }
    let hex: String = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if hex != hash {
        return Err(Error::Unavailable);
    }
    Ok(())
}

fn stage(
    profile: &Profile,
    path: &Path,
    cancelled: &AtomicBool,
) -> Result<Vec<(PathBuf, String)>, Error> {
    let bundle: Bundle = serde_json::from_str(BUNDLE).map_err(|_| Error::Unavailable)?;
    let runtime: Vec<Runtime> = serde_json::from_str(RUNTIME).map_err(|_| Error::Unavailable)?;
    let bundle_from = profile.source.join("bundle");
    let bundle_path = path.join("bundle");
    fs::create_dir(&bundle_path).map_err(|_| Error::Unavailable)?;
    for (name, hash) in bundle.files {
        check_cancelled(cancelled)?;
        checked_copy(
            &bundle_from.join(&name),
            &bundle_path.join(name),
            &hash,
            8 << 20,
            0o400,
        )?;
    }
    let engine = path.join("tectonic");
    checked_copy(
        &profile.source.join("tectonic"),
        &engine,
        ENGINE_HASH,
        32 << 20,
        0o500,
    )?;
    let helper = path.join("helper");
    fs::write(&helper, HELPER).map_err(|_| Error::Unavailable)?;
    fs::set_permissions(&helper, Permissions::from_mode(0o500)).map_err(|_| Error::Unavailable)?;
    let mut mounts = vec![
        (bundle_path, "/resources/bundle".into()),
        (engine, "/resources/tectonic".into()),
        (helper, "/bin/p1-probe".into()),
    ];
    for (index, library) in runtime.into_iter().enumerate() {
        check_cancelled(cancelled)?;
        let host_path = library
            .source
            .canonicalize()
            .map_err(|_| Error::Unavailable)?;
        if !host_path.starts_with("/usr/lib")
            || fs::metadata(&host_path)
                .map_err(|_| Error::Unavailable)?
                .uid()
                != 0
        {
            return Err(Error::Unavailable);
        }
        let local_library = path.join(format!("lib-{index}"));
        let mode = if library.target == "/lib64/ld-linux-x86-64.so.2" {
            0o500
        } else {
            0o400
        };
        checked_copy(&host_path, &local_library, &library.sha256, 64 << 20, mode)?;
        mounts.push((local_library, library.target));
    }
    Ok(mounts)
}

fn check_cancelled(cancelled: &AtomicBool) -> Result<(), Error> {
    if cancelled.load(Ordering::Acquire) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn manager(tool: &str, profile: &Profile) -> Command {
    let mut command = Command::new(tool);
    let mut address = OsStr::new("unix:path=").to_os_string();
    address.push(&profile.bus);
    command
        .env_clear()
        .env("LC_ALL", "C")
        .env("DBUS_SESSION_BUS_ADDRESS", address)
        .arg("--user")
        .arg("--no-ask-password")
        .stdin(Stdio::null());
    command
}

fn start(
    profile: &Profile,
    unit: &str,
    work: &Path,
    mounts: &[(PathBuf, String)],
) -> Result<Child, Error> {
    let mut command = manager(SYSTEMD_RUN, profile);
    command.args([
        "--wait",
        "--pipe",
        "--collect",
        "--expand-environment=no",
        "--unit",
        unit,
        "-p",
        "MemoryMax=512M",
        "-p",
        "MemorySwapMax=0",
        "-p",
        "TasksMax=32",
        "-p",
        "LimitCORE=0",
        "-p",
        "CPUQuota=100%",
        "-p",
        "RuntimeMaxSec=30s",
        "-p",
        "TimeoutStartSec=5s",
        "-p",
        "TimeoutStopSec=1s",
        "-p",
        "KillMode=control-group",
        "-p",
        "OOMPolicy=kill",
        "-p",
        "Delegate=no",
        "-p",
        "NoNewPrivileges=yes",
        "-p",
        "Slice=app.slice",
        "-p",
        "UnsetEnvironment=LD_PRELOAD LD_LIBRARY_PATH LD_AUDIT GLIBC_TUNABLES",
    ]);
    command.arg("-p").arg(format!(
        "ExecStartPre={} check-limits {unit}",
        work.join("helper").display()
    ));
    command.args([
        "--",
        BWRAP,
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--die-with-parent",
        "--new-session",
        "--clearenv",
        "--dev",
        "/dev",
        "--size",
        "67108864",
        "--tmpfs",
        "/work",
        "--chdir",
        "/work",
        "--setenv",
        "HOME",
        "/work",
        "--setenv",
        "XDG_CACHE_HOME",
        "/work/cache",
        "--setenv",
        "TMPDIR",
        "/work",
        "--setenv",
        "TECTONIC_UNTRUSTED_MODE",
        "1",
    ]);
    for (source, target) in mounts {
        mount(&mut command, source, target);
    }
    command
        .args(["--", "/bin/p1-probe", "compile-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command.spawn().map_err(|_| Error::Isolation)
}

fn stop(profile: &Profile, unit: &str) {
    let stopper = manager(SYSTEMCTL, profile)
        .args(["stop", unit])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = stopper {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(POLL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn empty(profile: &Profile, unit: &str) -> bool {
    match fs::read_to_string(
        profile
            .cgroup
            .join("app.slice")
            .join(unit)
            .join("cgroup.events"),
    ) {
        Ok(body) => body.lines().any(|line| line == "populated 0"),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

fn wait(
    child: &mut Child,
    profile: &Profile,
    unit: &str,
    cancelled: &AtomicBool,
) -> Result<ExitStatus, Error> {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !empty(profile, unit) {
                    stop(profile, unit);
                    if !empty(profile, unit) {
                        return Err(Error::Isolation);
                    }
                }
                check_cancelled(cancelled)?;
                return Ok(status);
            }
            Ok(None) if Instant::now() < deadline => {
                if cancelled.load(Ordering::Acquire) {
                    stop(profile, unit);
                }
            }
            Ok(None) | Err(_) => {
                // A failed control command still leaves RuntimeMaxSec in force.
                // Stop both the invocation client and the named worker.
                let _ = child.kill();
                let _ = child.wait();
                stop(profile, unit);
                return if empty(profile, unit) {
                    Err(Error::Timeout)
                } else {
                    Err(Error::Isolation)
                };
            }
        }
        thread::sleep(POLL);
    }
}

fn take_bytes(mut stream: impl Read, limit: usize) -> io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    stream
        .by_ref()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    if truncated {
        io::copy(&mut stream, &mut io::sink())?;
    }
    Ok((bytes, truncated))
}

fn diagnostic(bytes: &[u8], truncated: bool) -> String {
    let mut log: String = String::from_utf8_lossy(bytes)
        .chars()
        .filter(|value| !value.is_control() || matches!(value, '\n' | '\t'))
        .collect();
    if truncated {
        log.push_str("\n[Dalsza część komunikatu pominięta.]\n");
    }
    log
}

fn compile_failure(status: ExitStatus, log: &[u8], truncated: bool) -> Error {
    let log = diagnostic(log, truncated);
    if status.code() == Some(TYPESETTING_EXIT) {
        Error::Typesetting(log)
    } else if log.contains("result: timeout") {
        Error::Timeout
    } else {
        Error::Unavailable
    }
}

pub(super) fn compile(
    source: &str,
    cancelled: &AtomicBool,
    report: &impl Fn(Phase),
) -> Result<Vec<u8>, Error> {
    let profile = profile()?;
    check_cancelled(cancelled)?;
    let work = tempfile::Builder::new()
        .prefix("mathnotes-tex-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(profile.bus.parent().ok_or(Error::Unavailable)?)
        .map_err(|_| Error::Unavailable)?;
    let mounts = stage(&profile, work.path(), cancelled)?;
    check_cancelled(cancelled)?;
    let unit = format!("mathnotes-tex-{}.service", Uuid::new_v4());
    let mut child = start(&profile, &unit, work.path(), &mounts)?;
    report(Phase::Compiling);
    let stdout = child.stdout.take().ok_or(Error::Isolation)?;
    let stderr = child.stderr.take().ok_or(Error::Isolation)?;
    let mut stdin = child.stdin.take().ok_or(Error::Isolation)?;
    let document = source.as_bytes().to_vec();
    let out = thread::spawn(move || take_bytes(stdout, MAX_PDF));
    let err = thread::spawn(move || take_bytes(stderr, DIAGNOSTIC_LIMIT));
    let input = thread::spawn(move || stdin.write_all(&document));
    let status = wait(&mut child, &profile, &unit, cancelled);
    if matches!(status, Err(Error::Isolation)) {
        return Err(Error::Isolation);
    }
    let (pdf, oversized) = out
        .join()
        .map_err(|_| Error::Isolation)?
        .map_err(|_| Error::Isolation)?;
    let (log, truncated) = err
        .join()
        .map_err(|_| Error::Isolation)?
        .map_err(|_| Error::Isolation)?;
    let written = input.join().map_err(|_| Error::Isolation)?;
    let status = status?;
    if !status.success() {
        return Err(compile_failure(status, &log, truncated));
    }
    written.map_err(|_| Error::Isolation)?;
    if oversized {
        return Err(Error::InvalidInput);
    }
    Ok(pdf)
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;
    use crate::latex_commands::CompileError;

    #[test]
    fn reports_refused_preflight_separately_from_document_errors() {
        for (status, log, code) in [
            (1, "Finished with result: exit-code", "compileUnavailable"),
            (125, "", "compileUnavailable"),
            (
                65,
                "document.tex:1: Undefined control sequence",
                "typesetting",
            ),
            (65, "Finished with result: timeout", "typesetting"),
            (1, "Finished with result: timeout", "compileTimeout"),
        ] {
            let error = compile_failure(ExitStatus::from_raw(status << 8), log.as_bytes(), false);
            assert_eq!(
                serde_json::to_value(CompileError::from(error)).unwrap()["code"],
                code
            );
        }
    }
}
