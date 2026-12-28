//! Keeps the app's share of physical memory small while something else needs it.
//!
//! An embedded player touches far more memory than it goes on using. Every so often the
//! app and its WebView2 processes hand their pages back to Windows; the ones still in use
//! return at once, and the rest stay available to whatever else is running.

#[cfg(windows)]
pub fn keep_small() {
    std::thread::spawn(|| loop {
        std::thread::sleep(CHECK_EVERY);
        let processes = windows::family();
        if processes
            .iter()
            .map(windows::Process::private_memory)
            .sum::<usize>()
            > ENOUGH
        {
            processes.iter().for_each(windows::Process::trim);
        }
    });
}

#[cfg(not(windows))]
pub fn keep_small() {}

/// With the limit below, a playing video is trimmed every few seconds. That never made
/// playback wait, but pages coming back cost some CPU: see docs/benchmarks.md.
#[cfg(windows)]
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(3);

/// The most to keep between checks. What is really in use while playing is less than this.
#[cfg(windows)]
const ENOUGH: usize = 50 * 1024 * 1024;

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};

    type Handle = *mut c_void;

    const SNAPSHOT_PROCESSES: u32 = 0x2;
    const INVALID_HANDLE: Handle = -1isize as Handle;
    /// PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ
    const ACCESS: u32 = 0x0100 | 0x1000 | 0x0010;

    #[repr(C)]
    struct ProcessEntry {
        size: u32,
        usage: u32,
        id: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        name: [u16; 260],
    }

    /// PROCESS_MEMORY_COUNTERS_EX2, which Windows 10 22H2 and later fill in.
    #[repr(C)]
    struct MemoryCounters {
        size: u32,
        page_faults: u32,
        sizes: [usize; 9],
        private_working_set: usize,
        shared_commit: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, id: u32) -> Handle;
        fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
        fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
        fn OpenProcess(access: u32, inherit: i32, id: u32) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn K32EmptyWorkingSet(process: Handle) -> i32;
        fn K32GetProcessMemoryInfo(
            process: Handle,
            counters: *mut MemoryCounters,
            size: u32,
        ) -> i32;
    }

    pub struct Process(Handle);

    impl Process {
        fn open(id: u32) -> Option<Self> {
            let handle = unsafe { OpenProcess(ACCESS, 0, id) };
            (!handle.is_null()).then_some(Self(handle))
        }

        /// What Task Manager shows as the process's memory, or the most possible if Windows cannot tell.
        pub fn private_memory(&self) -> usize {
            let size = size_of::<MemoryCounters>() as u32;
            let mut counters: MemoryCounters = unsafe { zeroed() };
            let known = unsafe { K32GetProcessMemoryInfo(self.0, &mut counters, size) } != 0;
            if known {
                counters.private_working_set
            } else {
                super::ENOUGH
            }
        }

        pub fn trim(&self) {
            unsafe { K32EmptyWorkingSet(self.0) };
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    /// This process and the WebView2 processes below it.
    pub fn family() -> Vec<Process> {
        let all = running();
        let mut ids = vec![std::process::id()];
        let mut next = 0;
        while next < ids.len() {
            let parent = ids[next];
            // The name guards against ids that Windows has given to somebody else since.
            let children = all.iter().filter(|p| p.parent == parent && p.webview);
            for child in children {
                if !ids.contains(&child.id) {
                    ids.push(child.id);
                }
            }
            next += 1;
        }
        ids.into_iter().filter_map(Process::open).collect()
    }

    struct Running {
        id: u32,
        parent: u32,
        webview: bool,
    }

    fn running() -> Vec<Running> {
        let mut found = Vec::new();
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(SNAPSHOT_PROCESSES, 0);
            if snapshot == INVALID_HANDLE {
                return found;
            }
            let mut entry: ProcessEntry = zeroed();
            entry.size = size_of::<ProcessEntry>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry);
            while more != 0 {
                let name = "msedgewebview2.exe\0".encode_utf16();
                found.push(Running {
                    id: entry.id,
                    parent: entry.parent,
                    webview: name.zip(entry.name).all(|(a, b)| a == b),
                });
                more = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
        }
        found
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_and_measures_this_process() {
            let family = family();
            assert!(!family.is_empty());
            let memory = family[0].private_memory();
            assert!(
                memory > 100 * 1024 && memory < 1024 * 1024 * 1024,
                "{memory}"
            );
        }

        #[test]
        fn trimming_hands_unused_memory_back() {
            let unused = vec![1u8; 32 * 1024 * 1024];
            let process = Process::open(std::process::id()).unwrap();
            let before = process.private_memory();
            process.trim();
            assert!(process.private_memory() + 24 * 1024 * 1024 < before);
            assert_eq!(
                unused[unused.len() / 2],
                1,
                "and it is still there when wanted"
            );
        }
    }
}
