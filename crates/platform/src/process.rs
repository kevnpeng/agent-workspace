use std::io;

const SIGTERM: i32 = 15;

unsafe extern "C" {
    safe fn kill(process_id: i32, signal: i32) -> i32;
}

pub fn terminate(process_id: u32) -> io::Result<()> {
    let process_id = i32::try_from(process_id).map_err(io::Error::other)?;
    match kill(process_id, SIGTERM) {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
