#![allow(non_snake_case)]

use std::collections::HashSet;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn DisableThreadLibraryCalls(h: Handle) -> i32;
    fn CreateThread(
        attrs: *mut c_void,
        stack: usize,
        start: unsafe extern "system" fn(*mut c_void) -> u32,
        param: *mut c_void,
        flags: u32,
        tid: *mut u32,
    ) -> Handle;
    fn CloseHandle(h: Handle) -> i32;
    fn GetModuleFileNameW(m: Handle, buf: *mut u16, size: u32) -> u32;
    fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
    fn LoadLibraryW(path: *const u16) -> Handle;
    fn GetProcAddress(m: Handle, name: *const u8) -> *mut c_void;
}

static REAL_AVRT: AtomicUsize = AtomicUsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ensure_real_avrt() -> Handle {
    let cur = REAL_AVRT.load(Ordering::Acquire);
    if cur != 0 {
        return cur as Handle;
    }
    let mut sys = vec![0u16; 512];
    let n = unsafe { GetSystemDirectoryW(sys.as_mut_ptr(), sys.len() as u32) } as usize;
    let dir = if n > 0 {
        String::from_utf16_lossy(&sys[..n])
    } else {
        r"C:\Windows\System32".to_string()
    };
    let path = wide(&format!(r"{dir}\avrt.dll"));
    let h = unsafe { LoadLibraryW(path.as_ptr()) };
    if !h.is_null() {
        let _ = REAL_AVRT.compare_exchange(0, h as usize, Ordering::AcqRel, Ordering::Acquire);
    }
    REAL_AVRT.load(Ordering::Acquire) as Handle
}

#[no_mangle]
extern "C" fn resolve_export(slot: &AtomicUsize, name: *const u8) -> usize {
    let cur = slot.load(Ordering::Acquire);
    if cur != 0 {
        return cur;
    }
    let real = ensure_real_avrt();
    if real.is_null() {
        return 0;
    }
    let addr = unsafe { GetProcAddress(real, name) } as usize;
    if addr != 0 {
        slot.store(addr, Ordering::Release);
    }
    addr
}

#[repr(transparent)]
struct SyncPtr(*const u8);
unsafe impl Sync for SyncPtr {}

macro_rules! forward_exports {
    ($($name:ident),* $(,)?) => {
        $(
            mod $name {
                use super::*;
                static TARGET: AtomicUsize = AtomicUsize::new(0);
                static NAME: SyncPtr = SyncPtr(concat!(stringify!($name), "\0").as_ptr());

                #[no_mangle]
                #[unsafe(naked)]
                pub unsafe extern "system" fn $name() {
                    std::arch::naked_asm!(
                        "mov rax, qword ptr [rip + {target}]",
                        "test rax, rax",
                        "jnz 2f",
                        // Save volatile arg registers + 32-byte shadow space (rsp becomes 16-byte aligned)
                        "sub rsp, 0x48",
                        "mov [rsp + 0x20], rcx",
                        "mov [rsp + 0x28], rdx",
                        "mov [rsp + 0x30], r8",
                        "mov [rsp + 0x38], r9",
                        "lea rcx, [rip + {target}]",
                        "mov rdx, qword ptr [rip + {name}]",
                        "call {resolve}",
                        "mov rcx, [rsp + 0x20]",
                        "mov rdx, [rsp + 0x28]",
                        "mov r8,  [rsp + 0x30]",
                        "mov r9,  [rsp + 0x38]",
                        "add rsp, 0x48",
                        "test rax, rax",
                        "jz 3f",
                        "2:",
                        "jmp rax",
                        "3:",
                        "xor eax, eax",
                        "ret",
                        target = sym TARGET,
                        name = sym NAME,
                        resolve = sym resolve_export,
                    );
                }
            }
        )*
    };
}

forward_exports!(
    AvCreateTaskIndex,
    AvQuerySystemResponsiveness,
    AvQueryTaskIndexValue,
    AvRevertMmThreadCharacteristics,
    AvRtCreateThreadOrderingGroup,
    AvRtCreateThreadOrderingGroupExA,
    AvRtCreateThreadOrderingGroupExW,
    AvRtDeleteThreadOrderingGroup,
    AvRtJoinThreadOrderingGroup,
    AvRtLeaveThreadOrderingGroup,
    AvRtWaitOnThreadOrderingGroup,
    AvSetMmMaxThreadCharacteristicsA,
    AvSetMmMaxThreadCharacteristicsW,
    AvSetMmThreadCharacteristicsA,
    AvSetMmThreadCharacteristicsW,
    AvSetMmThreadPriority,
    AvSetMultimediaMode,
    AvTaskIndexYield,
    AvTaskIndexYieldCancel,
    AvThreadOpenTaskIndex,
);

fn host_exe_path() -> Option<PathBuf> {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

fn mods_disabled() -> bool {
    match std::env::var("LARP_NO_MODS") {
        Ok(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        Err(_) => false,
    }
}

fn is_target_larp_exe(exe: &PathBuf) -> bool {
    let Some(name) = exe.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.starts_with("larp") && !lower.contains("launcher") && lower.ends_with(".exe")
}

unsafe extern "system" fn load_mods_thread(_: *mut c_void) -> u32 {
    if mods_disabled() {
        return 0;
    }
    let Some(exe) = host_exe_path() else {
        return 0;
    };
    if !is_target_larp_exe(&exe) {
        return 0;
    }
    let Some(bin_dir) = exe.parent() else {
        return 0;
    };

    let mut search_dirs = vec![bin_dir.join("mods")];
    if let Some(root_dir) = bin_dir.parent() {
        search_dirs.push(root_dir.join("mods"));
    }

    let mut loaded_names: HashSet<String> = HashSet::new();
    for dir in search_dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut dlls: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
            })
            .collect();
        dlls.sort();

        for dll in dlls {
            let key = dll
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if key.is_empty() || key == "avrt.dll" || !loaded_names.insert(key) {
                continue;
            }
            let w = wide(&dll.to_string_lossy());
            let _ = LoadLibraryW(w.as_ptr());
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(hinst: Handle, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == 1 {
        let _ = DisableThreadLibraryCalls(hinst);
        let thread = CreateThread(
            std::ptr::null_mut(),
            0,
            load_mods_thread,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        );
        if !thread.is_null() {
            let _ = CloseHandle(thread);
        }
    }
    1
}
