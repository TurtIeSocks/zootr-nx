//! The game's memory read directly through Mach, and a stub elsewhere.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;
    use std::process::Command;

    use anyhow::{Result, bail};

    pub fn pids(app: &Path) -> Result<Vec<i32>> {
        let out = Command::new("ps").args(["-axo", "pid=,comm="]).output()?;
        let app = app.canonicalize().unwrap_or_else(|_| app.to_path_buf());
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| {
                let (pid, exe) = l.trim().split_once(' ')?;
                Path::new(exe.trim())
                    .starts_with(&app)
                    .then(|| pid.parse().ok())?
            })
            .collect())
    }

    /// Whether any of `pids` was started with `line` (`NAME=VALUE`) in its
    /// environment, as `ps` shows it for a process of this user.
    pub fn started_with(pids: &[i32], line: &str) -> Result<bool> {
        if pids.is_empty() {
            return Ok(false);
        }
        let list: Vec<_> = pids.iter().map(i32::to_string).collect();
        let out = (Command::new("ps"))
            .args(["eww", "-o", "command=", "-p", &list.join(",")])
            .output()?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .any(|word| word == line))
    }

    type Port = u32;
    const BASIC_INFO_64: i32 = 9;

    unsafe extern "C" {
        static mach_task_self_: Port;
        fn task_for_pid(target: Port, pid: i32, task: *mut Port) -> i32;
        fn mach_vm_read_overwrite(task: Port, at: u64, size: u64, data: u64, got: *mut u64) -> i32;
        fn mach_vm_write(task: Port, at: u64, data: usize, count: u32) -> i32;
        fn mach_vm_region(
            task: Port,
            at: *mut u64,
            size: *mut u64,
            flavor: i32,
            info: *mut i32,
            count: *mut u32,
            object: *mut Port,
        ) -> i32;
    }

    pub fn task(pid: i32) -> Option<Port> {
        let mut task = 0;
        let kr = unsafe { task_for_pid(mach_task_self_, pid, &mut task) };
        (kr == 0).then_some(task)
    }

    pub fn read(task: Port, at: u64, len: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0; len];
        if len == 0 {
            return Ok(buf);
        }
        let mut got = 0;
        let kr = unsafe {
            mach_vm_read_overwrite(task, at, len as u64, buf.as_mut_ptr() as u64, &mut got)
        };
        if kr != 0 || got != len as u64 {
            bail!("reading {len} bytes at {at:#x} failed ({kr})");
        }
        Ok(buf)
    }

    pub fn write(task: Port, at: u64, data: &[u8]) -> Result<()> {
        let kr = unsafe { mach_vm_write(task, at, data.as_ptr() as usize, data.len() as u32) };
        if kr != 0 {
            bail!("writing {} bytes at {at:#x} failed ({kr})", data.len());
        }
        Ok(())
    }

    /// Every mapped region, lowest first: its start, size and protection
    /// (read 1, write 2, execute 4).
    pub fn regions(task: Port) -> Vec<(u64, usize, i32)> {
        let mut out = Vec::new();
        let mut at = 0;
        loop {
            let (mut size, mut info, mut count, mut object) = (0, [0i32; 9], 9, 0);
            let kr = unsafe {
                mach_vm_region(
                    task,
                    &mut at,
                    &mut size,
                    BASIC_INFO_64,
                    info.as_mut_ptr(),
                    &mut count,
                    &mut object,
                )
            };
            if kr != 0 {
                return out;
            }
            out.push((at, size as usize, info[0]));
            at += size;
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    use anyhow::Result;

    pub fn pids(_: &Path) -> Result<Vec<i32>> {
        Err(crate::live::Unsupported.into())
    }

    /// Whether any of `pids` was started with `line` (`NAME=VALUE`) in its
    /// environment, which Linux shows for a process of this user.
    pub fn started_with(pids: &[i32], line: &str) -> Result<bool> {
        Ok(cfg!(target_os = "linux")
            && pids.iter().any(|pid| {
                std::fs::read(format!("/proc/{pid}/environ"))
                    .is_ok_and(|env| env.split(|b| *b == 0).any(|l| l == line.as_bytes()))
            }))
    }

    pub fn task(_: i32) -> Option<u32> {
        None
    }

    pub fn read(_: u32, _: u64, _: usize) -> Result<Vec<u8>> {
        Err(crate::live::Unsupported.into())
    }

    pub fn write(_: u32, _: u64, _: &[u8]) -> Result<()> {
        Err(crate::live::Unsupported.into())
    }

    pub fn regions(_: u32) -> Vec<(u64, usize, i32)> {
        Vec::new()
    }
}

pub use imp::*;

/// Readable, executable regions, lowest first.
pub fn code(task: u32) -> Vec<(u64, usize)> {
    (regions(task).into_iter())
        .filter(|&(_, _, prot)| prot & 5 == 5)
        .map(|(at, size, _)| (at, size))
        .collect()
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::process::{Child, Command};

    use super::*;

    /// Not a test: what the test below starts, a process of this binary
    /// (macOS shows no environment for its own binaries, like `sleep`).
    #[test]
    #[ignore = "started by a_process_started_with_an_env_line_says_so"]
    fn fake_process_sleeps() {
        std::thread::sleep(std::time::Duration::from_secs(30));
    }

    fn spawned(mark: bool) -> Child {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--ignored",
            "--exact",
            "live::mach::tests::fake_process_sleeps",
        ]);
        if mark {
            cmd.env("ZOOTR_FAKE_MARK", "1");
        }
        (cmd.stdout(std::process::Stdio::null()).spawn()).unwrap()
    }

    #[test]
    fn a_process_started_with_an_env_line_says_so() {
        let (mut marked, mut bare) = (spawned(true), spawned(false));
        let ids = |c: &Child| vec![c.id() as i32];
        // A child read before its exec still shows this process's env.
        let seen = |c: &Child| {
            (0..40).any(|_| {
                let found = started_with(&ids(c), "ZOOTR_FAKE_MARK=1").unwrap_or(false);
                found || {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    false
                }
            })
        };
        let found = (
            Ok::<_, anyhow::Error>(seen(&marked)),
            started_with(&ids(&bare), "ZOOTR_FAKE_MARK=1"),
            started_with(&[], "ZOOTR_FAKE_MARK=1"),
        );
        for kid in [&mut marked, &mut bare] {
            kid.kill().unwrap();
            kid.wait().unwrap();
        }
        assert!(found.0.unwrap(), "the marked process");
        assert!(!found.1.unwrap(), "the bare process");
        assert!(!found.2.unwrap(), "no process");
    }
}
