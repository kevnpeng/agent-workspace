use std::{
    ffi::c_void,
    io,
    mem::{self, MaybeUninit},
    os::unix::process::CommandExt,
    process::Command,
    ptr, thread,
    time::{Duration, Instant},
};

const SIGTERM: i32 = 15;
const REPLACE_THE_BLOCKED: i32 = 3;
const NONE: u32 = 0;
const BASIC_DETAILS: i32 = 3;
const BETWEEN_LOOKS: Duration = Duration::from_millis(10);

// https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/proc_info.h
#[repr(C)]
struct BasicDetails {
    status_owner_and_name: [u32; 24],
    files_terminal_and_priority: [u32; 6],
    start_seconds: u64,
    start_microseconds: u64,
}

unsafe extern "C" {
    safe fn kill(process_id: i32, signal: i32) -> i32;
    fn pthread_sigmask(how: i32, signals: *const u32, before: *mut u32) -> i32;
    fn proc_pidinfo(
        process_id: i32,
        kind: i32,
        argument: u64,
        details: *mut c_void,
        size: i32,
    ) -> i32;
}

pub fn block_no_signals(command: &mut Command) {
    let unblock = || match unsafe { pthread_sigmask(REPLACE_THE_BLOCKED, &NONE, ptr::null_mut()) } {
        0 => Ok(()),
        error => Err(io::Error::from_raw_os_error(error)),
    };
    unsafe { command.pre_exec(unblock) };
}

pub fn terminate(process_id: u32) -> io::Result<()> {
    send(
        SIGTERM,
        i32::try_from(process_id).map_err(io::Error::other)?,
    )
}

pub fn terminate_group(leader: u32) -> io::Result<()> {
    let leader = i32::try_from(leader).map_err(io::Error::other)?;
    send(SIGTERM, -leader)
}

fn send(signal: i32, target: i32) -> io::Result<()> {
    match kill(target, signal) {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

pub fn started_at(process_id: u32) -> Option<u64> {
    let process_id = i32::try_from(process_id).ok()?;
    let size = i32::try_from(mem::size_of::<BasicDetails>()).ok()?;
    let mut details = MaybeUninit::<BasicDetails>::uninit();
    let written = unsafe {
        proc_pidinfo(
            process_id,
            BASIC_DETAILS,
            0,
            details.as_mut_ptr().cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    let details = unsafe { details.assume_init() };
    Some(details.start_seconds * 1_000_000 + details.start_microseconds)
}

pub fn ask_to_end(process_id: u32, started: u64) {
    if is_running(process_id, started) {
        terminate(process_id).ok();
    }
}

pub fn wait_for_end(process_id: u32, started: u64, deadline: Instant) -> io::Result<()> {
    while is_running(process_id, started) {
        if Instant::now() > deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(BETWEEN_LOOKS);
    }
    Ok(())
}

pub fn is_running(process_id: u32, started: u64) -> bool {
    started_at(process_id) == Some(started)
}
