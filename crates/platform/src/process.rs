use std::{
    ffi::c_void,
    io,
    mem::{self, MaybeUninit},
    thread,
    time::{Duration, Instant},
};

const SIGTERM: i32 = 15;
const BASIC_DETAILS: i32 = 3;
const TIME_TO_CLEAN_UP: Duration = Duration::from_secs(10);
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
    fn proc_pidinfo(
        process_id: i32,
        kind: i32,
        argument: u64,
        details: *mut c_void,
        size: i32,
    ) -> i32;
}

pub fn terminate(process_id: u32) -> io::Result<()> {
    let process_id = i32::try_from(process_id).map_err(io::Error::other)?;
    match kill(process_id, SIGTERM) {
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

pub fn end(process_id: u32, started: u64) -> io::Result<()> {
    let is_running = || started_at(process_id) == Some(started);
    if is_running() {
        terminate(process_id).ok();
    }
    let deadline = Instant::now() + TIME_TO_CLEAN_UP;
    while is_running() {
        if Instant::now() > deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(BETWEEN_LOOKS);
    }
    Ok(())
}
