//! Hands physical memory back to Windows once a load is over. Loading touches
//! far more pages than a running game reads again (decode buffers, data used
//! once); without this they stay resident for as long as nothing else needs
//! the memory. A page still in use comes back at its next touch, without a
//! disk read. Here, not in the game crates, because this crate alone may call
//! the system directly (so the memory size and the Shift query for the
//! launcher are here too). Other systems have no such call here: nothing is
//! trimmed and the game runs the same.
#![allow(unsafe_code)]

#[cfg(windows)]
mod system {
    use std::ffi::c_void;

    // SAFETY: the signatures match the Win32 documentation of
    // GetCurrentProcess and K32EmptyWorkingSet (psapi.h).
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32EmptyWorkingSet(process: *mut c_void) -> i32;
    }

    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page: u64,
        avail_page: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended: u64,
    }

    // SAFETY: the signature and `MemoryStatusEx` (repr(C)) match the Win32
    // documentation of GlobalMemoryStatusEx and MEMORYSTATUSEX.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
    }

    pub fn physical() -> Option<u64> {
        let mut s = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            load: 0,
            total_phys: 0,
            avail_phys: 0,
            total_page: 0,
            avail_page: 0,
            total_virtual: 0,
            avail_virtual: 0,
            avail_extended: 0,
        };
        // SAFETY: `s` is a writable MEMORYSTATUSEX with its length set.
        let ok = unsafe { GlobalMemoryStatusEx(&mut s) } != 0;
        ok.then_some(s.total_phys)
    }

    // SAFETY: the signature matches the Win32 documentation of
    // GetAsyncKeyState (winuser.h).
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }

    pub fn shift_held() -> bool {
        const VK_SHIFT: i32 = 0x10;
        // SAFETY: a plain query of one key's state.
        unsafe { GetAsyncKeyState(VK_SHIFT) < 0 }
    }

    // SAFETY: the signatures match the Win32 documentation of
    // GetCurrentThread and SetThreadPriority (processthreadsapi.h).
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }

    /// THREAD_PRIORITY_LOWEST.
    pub fn lower_thread() -> bool {
        // SAFETY: the pseudo handle of the calling thread needs no closing.
        unsafe { SetThreadPriority(GetCurrentThread(), -2) != 0 }
    }

    pub fn trim() -> bool {
        // SAFETY: the pseudo handle needs no closing; the call only marks this
        // process's own pages as trimmable.
        unsafe { K32EmptyWorkingSet(GetCurrentProcess()) != 0 }
    }
}

std::thread_local! {
    static LOWERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs the calling thread below the game's own (work read ahead in the
/// background: the game's frames come first when every core is busy).
pub fn lower_this_thread() {
    LOWERED.with(|l| l.set(true));
    #[cfg(windows)]
    {
        system::lower_thread();
    }
}

/// Whether `lower_this_thread` ran on this thread (threads it starts for
/// the same work lower themselves too).
pub fn this_thread_lowered() -> bool {
    LOWERED.with(std::cell::Cell::get)
}

/// Lets go of this process's resident pages; whether the system did.
pub fn trim_working_set() -> bool {
    #[cfg(windows)]
    {
        system::trim()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The PC's physical memory, if the system says.
pub fn physical_memory() -> Option<u64> {
    #[cfg(windows)]
    {
        system::physical()
    }
    #[cfg(not(windows))]
    {
        let info = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = info
            .lines()
            .find_map(|l| l.strip_prefix("MemTotal:"))?
            .trim()
            .trim_end_matches("kB")
            .trim()
            .parse()
            .ok()?;
        Some(kb * 1024)
    }
}

/// Whether Shift is held now, asked of the system (a key held before a
/// window had the keyboard sends that window no key event). Here because
/// this crate alone may call the system; false elsewhere.
pub fn shift_held() -> bool {
    #[cfg(windows)]
    {
        system::shift_held()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
