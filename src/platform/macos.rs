//! macOS: sysctl, Mach, CoreGraphics and IOKit calls.

use super::unix;
use super::*;
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

fn sysctl_str(name: &str) -> Option<String> {
    let c = CString::new(name).ok()?;
    let mut buf = [0u8; 256];
    let mut len = buf.len();
    if unsafe { libc::sysctlbyname(c.as_ptr(), buf.as_mut_ptr().cast(), &mut len, null_mut(), 0) } != 0 {
        return None;
    }
    let s = CStr::from_bytes_until_nul(&buf[..len.min(buf.len())]).ok()?.to_string_lossy().trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// A fixed-size sysctl value (integers and plain structs).
fn sysctl_val<T: Copy>(name: &str) -> Option<T> {
    let c = CString::new(name).ok()?;
    let mut v: T = unsafe { zeroed() };
    let mut len = size_of::<T>();
    let rc = unsafe { libc::sysctlbyname(c.as_ptr(), (&mut v as *mut T).cast(), &mut len, null_mut(), 0) };
    (rc == 0 && len == size_of::<T>()).then_some(v)
}

fn os() -> Option<String> {
    let version = sysctl_str("kern.osproductversion")?;
    let codename = match version.split('.').next()?.parse::<u32>().ok()? {
        26 => " Tahoe",
        15 => " Sequoia",
        14 => " Sonoma",
        13 => " Ventura",
        12 => " Monterey",
        11 => " Big Sur",
        _ => "",
    };
    Some(format!("macOS {version}{codename} {}", std::env::consts::ARCH))
}

fn uptime_secs() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    sysctl_val::<libc::timeval>("kern.boottime").map(|b| now.saturating_sub(b.tv_sec as u64)).unwrap_or(0)
}

fn packages() -> Option<String> {
    let brew = ["/opt/homebrew", "/usr/local"].iter().map(|p| count_dirs(format!("{p}/Cellar"), "")).sum();
    let cask = ["/opt/homebrew", "/usr/local"].iter().map(|p| count_dirs(format!("{p}/Caskroom"), "")).sum();
    package_list(&[(brew, "brew"), (cask, "brew-cask"), (count_dirs("/opt/local/var/macports/software", ""), "macports")])
}

/// Parent id and program name of a process.
fn proc_parent(pid: u32) -> Option<(u32, String)> {
    let mut info: libc::proc_bsdinfo = unsafe { zeroed() };
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    let n = unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), size) };
    if n != size {
        return None;
    }
    let name = unsafe { CStr::from_ptr(info.pbi_name.as_ptr()) }.to_string_lossy().into_owned();
    let name = if name.is_empty() { unsafe { CStr::from_ptr(info.pbi_comm.as_ptr()) }.to_string_lossy().into_owned() } else { name };
    Some((info.pbi_ppid, name))
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayCopyDisplayMode(display: u32) -> *mut c_void;
    fn CGDisplayModeGetPixelWidth(mode: *mut c_void) -> usize;
    fn CGDisplayModeGetPixelHeight(mode: *mut c_void) -> usize;
    fn CGDisplayModeGetWidth(mode: *mut c_void) -> usize;
    fn CGDisplayModeGetRefreshRate(mode: *mut c_void) -> f64;
    fn CGDisplayModeRelease(mode: *mut c_void);
    fn CGDisplayIsMain(display: u32) -> u32;
    fn CGDisplayIsBuiltin(display: u32) -> u32;
}

fn displays() -> Vec<Line> {
    let mut ids = [0u32; 16];
    let mut count = 0u32;
    if unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) } != 0 {
        return Vec::new();
    }
    let many = count > 1;
    ids[..count as usize]
        .iter()
        .enumerate()
        .filter_map(|(n, &id)| unsafe {
            let mode = CGDisplayCopyDisplayMode(id);
            if mode.is_null() {
                return None;
            }
            let (w, h, points, hz) =
                (CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode), CGDisplayModeGetWidth(mode), CGDisplayModeGetRefreshRate(mode));
            CGDisplayModeRelease(mode);
            let mut v = format!("{w}x{h}");
            if hz > 0.0 {
                v.push_str(&format!(" @ {} Hz", hz.round()));
            }
            if points > 0 && points != w {
                v.push_str(&format!(" (scale {}%)", w * 100 / points));
            }
            if CGDisplayIsMain(id) != 0 {
                v.push_str(" [Primary]");
            }
            let name = if CGDisplayIsBuiltin(id) != 0 { "Built-in".to_string() } else if many { (n + 1).to_string() } else { String::new() };
            Some(display_line(&name, v))
        })
        .collect()
}

/// Light or dark appearance. The preference file is a binary plist; the
/// interface style key is only written when the look is not plain light.
fn theme() -> Option<String> {
    let prefs = std::fs::read(format!("{}/Library/Preferences/.GlobalPreferences.plist", unix::home())).ok()?;
    let has = |needle: &[u8]| prefs.windows(needle.len()).any(|w| w == needle);
    Some(
        if has(b"AppleInterfaceStyleSwitchesAutomatically") {
            "Auto"
        } else if has(b"AppleInterfaceStyle") {
            "Dark"
        } else {
            "Light"
        }
        .to_string(),
    )
    .map(|mode| format!("System: {mode}"))
}

fn cpu() -> Option<String> {
    let name = sysctl_str("machdep.cpu.brand_string")?;
    let threads = sysctl_val::<i32>("hw.logicalcpu").unwrap_or(1).max(1) as usize;
    let hz = sysctl_val::<u64>("hw.cpufrequency_max").or_else(|| sysctl_val::<u64>("hw.cpufrequency"));
    Some(cpu_text(&name, threads, hz.map(|h| h / 1_000_000)))
}

fn gpus() -> Vec<Line> {
    // Apple silicon carries its GPU on the same chip as the CPU.
    if cfg!(target_arch = "aarch64") {
        if let Some(chip) = sysctl_str("machdep.cpu.brand_string") {
            return gpu_lines(vec![(format!("{chip} (integrated)"), None)]);
        }
    }
    Vec::new()
}

/// `vm_statistics64` from <mach/vm_statistics.h>.
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct VmStats64 {
    free_count: u32,
    active_count: u32,
    inactive_count: u32,
    wire_count: u32,
    zero_fill_count: u64,
    reactivations: u64,
    pageins: u64,
    pageouts: u64,
    faults: u64,
    cow_faults: u64,
    lookups: u64,
    hits: u64,
    purges: u64,
    purgeable_count: u32,
    speculative_count: u32,
    decompressions: u64,
    compressions: u64,
    swapins: u64,
    swapouts: u64,
    compressor_page_count: u32,
    throttled_count: u32,
    external_page_count: u32,
    internal_page_count: u32,
    total_uncompressed_pages_in_compressor: u64,
}

/// `xsw_usage` from <sys/sysctl.h>.
#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct SwapUsage {
    total: u64,
    avail: u64,
    used: u64,
    pagesize: u32,
    encrypted: u32,
}

extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics64(host: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
}
const HOST_VM_INFO64: i32 = 4;

fn memory() -> (Option<Line>, Option<Line>) {
    let mem = sysctl_val::<u64>("hw.memsize").and_then(|total| {
        let mut vm = VmStats64::default();
        let mut count = (size_of::<VmStats64>() / size_of::<i32>()) as u32;
        let rc = unsafe { host_statistics64(mach_host_self(), HOST_VM_INFO64, (&mut vm as *mut VmStats64).cast(), &mut count) };
        if rc != 0 {
            return None;
        }
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
        // Same sum as Activity Monitor's "Memory Used": app memory + wired + compressed.
        let app = (vm.internal_page_count as u64).saturating_sub(vm.purgeable_count as u64);
        let used = (app + vm.wire_count as u64 + vm.compressor_page_count as u64) * page;
        Some(Line::usage("Memory", used.min(total), total))
    });
    let swap = sysctl_val::<SwapUsage>("vm.swapusage").filter(|s| s.total > 0).map(|s| Line::usage("Swap", s.used, s.total));
    (mem, swap)
}

fn disks() -> Vec<Line> {
    let Some((used, total)) = unix::disk("/") else { return Vec::new() };
    let fs_type = CString::new("/").ok().and_then(|c| {
        let mut s: libc::statfs = unsafe { zeroed() };
        (unsafe { libc::statfs(c.as_ptr(), &mut s) } == 0)
            .then(|| unsafe { CStr::from_ptr(s.f_fstypename.as_ptr()) }.to_string_lossy().to_ascii_uppercase())
    });
    vec![disk_line("/", used, total, fs_type.as_deref())]
}

// IOKit / CoreFoundation, just enough to read the battery's registry entry.
type CFTypeRef = *const c_void;
#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(main_port: u32, matching: *mut c_void) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: CFTypeRef, allocator: CFTypeRef, options: u32) -> CFTypeRef;
    fn IOObjectRelease(object: u32) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(allocator: CFTypeRef, s: *const c_char, encoding: u32) -> CFTypeRef;
    fn CFNumberGetValue(number: CFTypeRef, kind: i32, value: *mut c_void) -> u8;
    fn CFBooleanGetValue(boolean: CFTypeRef) -> u8;
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFRelease(cf: CFTypeRef);
}
const UTF8: u32 = 0x0800_0100;
const CF_NUMBER_SINT64: i32 = 4;

enum Prop {
    Num(i64),
    Bool(bool),
}

fn battery_prop(entry: u32, key: &str) -> Option<Prop> {
    let key_c = CString::new(key).ok()?;
    unsafe {
        let cf_key = CFStringCreateWithCString(std::ptr::null(), key_c.as_ptr(), UTF8);
        if cf_key.is_null() {
            return None;
        }
        let value = IORegistryEntryCreateCFProperty(entry, cf_key, std::ptr::null(), 0);
        CFRelease(cf_key);
        if value.is_null() {
            return None;
        }
        let out = if CFGetTypeID(value) == CFNumberGetTypeID() {
            let mut n: i64 = 0;
            (CFNumberGetValue(value, CF_NUMBER_SINT64, (&mut n as *mut i64).cast()) != 0).then_some(Prop::Num(n))
        } else if CFGetTypeID(value) == CFBooleanGetTypeID() {
            Some(Prop::Bool(CFBooleanGetValue(value) != 0))
        } else {
            None
        };
        CFRelease(value);
        out
    }
}

fn battery() -> Option<String> {
    let name = CString::new("AppleSmartBattery").ok()?;
    let entry = unsafe { IOServiceGetMatchingService(0, IOServiceMatching(name.as_ptr())) };
    if entry == 0 {
        return None;
    }
    let num = |k: &str| match battery_prop(entry, k) {
        Some(Prop::Num(n)) => Some(n),
        _ => None,
    };
    let flag = |k: &str| match battery_prop(entry, k) {
        Some(Prop::Bool(b)) => Some(b),
        _ => None,
    };
    let (current, max) = (num("CurrentCapacity"), num("MaxCapacity"));
    let (ac, charging) = (flag("ExternalConnected"), flag("IsCharging").unwrap_or(false));
    unsafe { IOObjectRelease(entry) };
    let (current, max) = (current?, max.filter(|&m| m > 0)?);
    Some(battery_text((current * 100 / max).clamp(0, 100) as u32, ac, charging))
}

/// Number of processes. Asked without a buffer, the system answers with room
/// to spare, so the list itself is read to get the exact count.
fn processes() -> Option<String> {
    let room = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if room <= 0 {
        return None;
    }
    let mut pids = vec![0 as libc::pid_t; room as usize + 32];
    let bytes = (pids.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    (n > 0).then(|| n.to_string())
}

pub fn collect(want: &Want) -> (String, String, Vec<Line>, u64) {
    std::thread::scope(|s| {
        // The slow probes run on their own threads, and only for lines that
        // will be shown.
        let procs = want.any(&["Shell", "Terminal", "Terminal Font"]).then(|| s.spawn(|| walk_parents(proc_parent)));
        let screens = want.has("Display").then(|| s.spawn(displays));
        let net = want.has("Local IP").then(|| s.spawn(local_ip));
        let storage = want.any(&["Packages", "Disk"]).then(|| s.spawn(|| (when(want.has("Packages"), packages), when(want.has("Disk"), disks))));

        let user = unix::user();
        let host = sysctl_str("kern.hostname").unwrap_or_else(unix::hostname);
        let kernel = sysctl_str("kern.osrelease").map(|r| format!("Darwin {r}"));
        let uptime_secs = uptime_secs();
        let (mem, swap) = when(want.any(&["Memory", "Swap"]), memory);
        let battery = when(want.has("Battery"), battery);

        let (shell, term) = procs.and_then(|h| h.join().ok()).unwrap_or_default();
        let displays = screens.and_then(|h| h.join().ok()).unwrap_or_default();
        let ip = net.and_then(|h| h.join().ok()).flatten();
        let (packages, disks) = storage.and_then(|h| h.join().ok()).unwrap_or_default();

        let term_font = when(want.has("Terminal Font"), || term.as_deref().and_then(crate::termfont::detect));

        let mut lines = Vec::with_capacity(28);
        add(&mut lines, "OS", when(want.has("OS"), os));
        add(&mut lines, "Host", sysctl_str("hw.model").filter(|m| !is_junk(m)));
        add(&mut lines, "Kernel", kernel);
        lines.push(Line::uptime(uptime_secs));
        add(&mut lines, "Processes", when(want.has("Processes"), processes));
        add(&mut lines, "Packages", packages);
        add(&mut lines, "Shell", shell);
        lines.extend(displays);
        add(&mut lines, "DE", Some("Aqua".into()));
        add(&mut lines, "WM", Some("Quartz Compositor".into()));
        add(&mut lines, "Theme", when(want.has("Theme"), theme));
        add(&mut lines, "Terminal", term);
        add(&mut lines, "Terminal Font", term_font);
        add(&mut lines, "CPU", when(want.has("CPU"), cpu));
        lines.extend(when(want.has("GPU"), gpus));
        lines.extend(mem);
        lines.extend(swap);
        lines.extend(disks);
        add(&mut lines, "Local IP", ip);
        add(&mut lines, "Battery", battery);
        add(&mut lines, "Locale", unix::locale());
        (user, host, lines, uptime_secs)
    })
}
