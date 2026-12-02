//! The BSDs: FreeBSD, OpenBSD, NetBSD and DragonFly.
//!
//! Everything comes from sysctl, the way `macos.rs` works, with one split:
//! OpenBSD has no `sysctlbyname`, so there every value is fetched through its
//! numeric MIB instead. Probes with no portable source across the four systems
//! (displays, GPUs, desktop theming) return `None`, and the shared code leaves
//! their line out rather than printing a guess.

use super::unix;
use super::*;
use std::ffi::{c_int, c_void, CStr, CString};
use std::mem::{size_of, zeroed, MaybeUninit};

// ---- sysctl ----

/// Reads a sysctl named by its numeric MIB. `len` carries the buffer size in
/// and the byte count out. OpenBSD declares `newp` as `*mut`, the others as
/// `*const`, which is the only reason this is written twice.
#[cfg(target_os = "openbsd")]
fn raw_mib(mib: &[c_int], out: *mut c_void, len: &mut usize) -> bool {
    unsafe { libc::sysctl(mib.as_ptr(), mib.len() as u32, out, len, std::ptr::null_mut(), 0) == 0 }
}
#[cfg(not(target_os = "openbsd"))]
fn raw_mib(mib: &[c_int], out: *mut c_void, len: &mut usize) -> bool {
    unsafe { libc::sysctl(mib.as_ptr(), mib.len() as u32, out, len, std::ptr::null(), 0) == 0 }
}

/// Reads a sysctl by its dotted name. Not available on OpenBSD.
#[cfg(not(target_os = "openbsd"))]
fn raw_name(name: &str, out: *mut c_void, len: &mut usize) -> bool {
    let Ok(c) = CString::new(name) else { return false };
    unsafe { libc::sysctlbyname(c.as_ptr(), out, len, std::ptr::null(), 0) == 0 }
}

/// A NUL-terminated sysctl string, trimmed; `None` when empty.
fn text(buf: &[u8]) -> Option<String> {
    let s = match CStr::from_bytes_until_nul(buf) {
        Ok(c) => c.to_string_lossy().into_owned(),
        Err(_) => String::from_utf8_lossy(buf).into_owned(),
    };
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Only OpenBSD needs string values by MIB; the others have them by name.
#[cfg(target_os = "openbsd")]
fn mib_str(mib: &[c_int]) -> Option<String> {
    let mut buf = [0u8; 256];
    let mut len = buf.len();
    if !raw_mib(mib, buf.as_mut_ptr().cast(), &mut len) {
        return None;
    }
    text(&buf[..len.min(buf.len())])
}

/// A fixed-size sysctl value, read into zeroed memory that is not yet a `T`.
/// The length check rejects a value whose width differs from `T`, so a 32-bit
/// kernel reading a 64-bit field drops the line instead of returning rubbish.
/// Some C structs hold enums with no zero value (DragonFly's kinfo_proc), which
/// `zeroed()` refuses at run time: those are read field by field from this.
fn mib_raw<T>(mib: &[c_int]) -> Option<MaybeUninit<T>> {
    let mut v = MaybeUninit::<T>::zeroed();
    let mut len = size_of::<T>();
    (raw_mib(mib, v.as_mut_ptr().cast(), &mut len) && len == size_of::<T>()).then_some(v)
}

/// A fixed-size sysctl value made only of integers and plain C structs.
#[cfg(not(target_os = "dragonfly"))]
fn mib_get<T>(mib: &[c_int]) -> Option<T> {
    // Filled by the kernel to its full size, so every field is set.
    mib_raw(mib).map(|v| unsafe { v.assume_init() })
}

/// Reads a sysctl structure as an array of `T` without describing all of it:
/// the buffer is larger than any version of the structure, and callers use only
/// leading fields, which these systems have kept in place across releases.
#[cfg(any(target_os = "openbsd", target_os = "netbsd"))]
fn mib_fields<T: Copy>(mib: &[c_int], needed: usize) -> Option<Vec<T>> {
    let mut buf: Vec<T> = vec![unsafe { zeroed() }; 1024];
    let mut len = buf.len() * size_of::<T>();
    if !raw_mib(mib, buf.as_mut_ptr().cast(), &mut len) || len < needed * size_of::<T>() {
        return None;
    }
    buf.truncate(len / size_of::<T>());
    Some(buf)
}

#[cfg(not(target_os = "openbsd"))]
fn name_str(name: &str) -> Option<String> {
    let mut buf = [0u8; 256];
    let mut len = buf.len();
    if !raw_name(name, buf.as_mut_ptr().cast(), &mut len) {
        return None;
    }
    text(&buf[..len.min(buf.len())])
}

#[cfg(not(target_os = "openbsd"))]
fn name_get<T>(name: &str) -> Option<T> {
    let mut v: T = unsafe { zeroed() };
    let mut len = size_of::<T>();
    (raw_name(name, (&mut v as *mut T).cast(), &mut len) && len == size_of::<T>()).then_some(v)
}

/// CTL_HW sub-identifiers from OpenBSD's `<sys/sysctl.h>`. The `libc` crate
/// stops at `HW_NCPU`, so the ones used here are spelled out.
#[cfg(target_os = "openbsd")]
mod hw {
    use std::ffi::c_int;
    pub const MODEL: c_int = 2;
    pub const CPUSPEED: c_int = 12;
    pub const VENDOR: c_int = 14;
    pub const PRODUCT: c_int = 15;
}

// ---- The handful of values every system exposes, each its own way ----

#[cfg(target_os = "openbsd")]
fn os_type() -> Option<String> {
    mib_str(&[libc::CTL_KERN, libc::KERN_OSTYPE])
}
#[cfg(not(target_os = "openbsd"))]
fn os_type() -> Option<String> {
    name_str("kern.ostype")
}

#[cfg(target_os = "openbsd")]
fn os_release() -> Option<String> {
    mib_str(&[libc::CTL_KERN, libc::KERN_OSRELEASE])
}
#[cfg(not(target_os = "openbsd"))]
fn os_release() -> Option<String> {
    name_str("kern.osrelease")
}

#[cfg(target_os = "openbsd")]
fn host_name() -> Option<String> {
    mib_str(&[libc::CTL_KERN, libc::KERN_HOSTNAME])
}
#[cfg(not(target_os = "openbsd"))]
fn host_name() -> Option<String> {
    name_str("kern.hostname")
}

/// Seconds since boot, from the boot wall-clock time.
fn uptime_secs() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    #[cfg(target_os = "openbsd")]
    let boot: Option<libc::timeval> = mib_get(&[libc::CTL_KERN, libc::KERN_BOOTTIME]);
    #[cfg(not(target_os = "openbsd"))]
    let boot: Option<libc::timeval> = name_get("kern.boottime");
    boot.map(|b| now.saturating_sub(b.tv_sec as u64)).unwrap_or(0)
}

/// The machine, not the processor. Each system keeps it somewhere different:
/// FreeBSD and DragonFly in the kernel environment, filled from SMBIOS by the
/// loader; the other two in sysctl.
#[cfg(target_os = "openbsd")]
fn host_model() -> Option<String> {
    model_text(mib_str(&[libc::CTL_HW, hw::VENDOR]), mib_str(&[libc::CTL_HW, hw::PRODUCT]), None)
}
#[cfg(target_os = "netbsd")]
fn host_model() -> Option<String> {
    model_text(name_str("machdep.dmi.system-vendor"), name_str("machdep.dmi.system-product"), None)
}
#[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
fn host_model() -> Option<String> {
    model_text(kenv_get("smbios.system.maker"), kenv_get("smbios.system.product"), None)
}

/// A value from the kernel environment (`kenv(2)`, `<sys/kenv.h>`).
#[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
fn kenv_get(name: &str) -> Option<String> {
    const KENV_GET: c_int = 0;
    const KENV_MVALLEN: usize = 128;
    let key = CString::new(name).ok()?;
    let mut buf = [0u8; KENV_MVALLEN + 1];
    let n = unsafe { libc::kenv(KENV_GET, key.as_ptr(), buf.as_mut_ptr().cast(), KENV_MVALLEN as c_int) };
    if n <= 0 {
        return None;
    }
    text(&buf)
}

// ---- Board and firmware (SMBIOS tables) ----

#[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
fn board() -> Option<String> {
    model_text(kenv_get("smbios.planar.maker"), kenv_get("smbios.planar.product"), kenv_get("smbios.planar.version"))
}
#[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
fn bios() -> Option<String> {
    // FreeBSD says how it booted ("UEFI" or "BIOS"); DragonFly does not.
    let kind = name_str("machdep.bootmethod").map(|m| if m == "UEFI" { "UEFI" } else { "Legacy" });
    bios_text(kenv_get("smbios.bios.vendor"), kenv_get("smbios.bios.version"), kenv_get("smbios.bios.reldate"), kind)
}

#[cfg(target_os = "netbsd")]
fn board() -> Option<String> {
    model_text(name_str("machdep.dmi.board-vendor"), name_str("machdep.dmi.board-product"), name_str("machdep.dmi.board-version"))
}
#[cfg(target_os = "netbsd")]
fn bios() -> Option<String> {
    bios_text(name_str("machdep.dmi.bios-vendor"), name_str("machdep.dmi.bios-version"), name_str("machdep.dmi.bios-date"), None)
}

// OpenBSD keeps the SMBIOS tables to itself (they only appear in dmesg).
#[cfg(target_os = "openbsd")]
fn board() -> Option<String> {
    None
}
#[cfg(target_os = "openbsd")]
fn bios() -> Option<String> {
    None
}

// ---- Processes ----

/// Number of entries, `elem` bytes each, in the process table read with
/// `mib`. Asked for its size alone, the kernel may leave room to spare, so the
/// table itself is read to get the exact count.
fn proc_count(mib: &[c_int], elem: usize) -> Option<String> {
    let mut len = 0usize;
    if !raw_mib(mib, std::ptr::null_mut(), &mut len) || len == 0 {
        return None;
    }
    // Processes may start between the two calls.
    len += len / 4 + elem * 16;
    let mut buf = vec![0u8; len];
    if !raw_mib(mib, buf.as_mut_ptr().cast(), &mut len) {
        return None;
    }
    let n = len / elem;
    (n > 0).then(|| n.to_string())
}

#[cfg(target_os = "freebsd")]
fn processes() -> Option<String> {
    // KERN_PROC_PROC lists each process once, not once per thread.
    proc_count(&[libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PROC], size_of::<libc::kinfo_proc>())
}
#[cfg(target_os = "dragonfly")]
fn processes() -> Option<String> {
    proc_count(&[libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL], size_of::<libc::kinfo_proc>())
}
#[cfg(target_os = "openbsd")]
fn processes() -> Option<String> {
    let size = size_of::<libc::kinfo_proc>();
    proc_count(&[libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL, 0, size as c_int, c_int::MAX], size)
}
#[cfg(target_os = "netbsd")]
fn processes() -> Option<String> {
    let size = size_of::<libc::kinfo_proc2>();
    proc_count(&[libc::CTL_KERN, libc::KERN_PROC2, libc::KERN_PROC_ALL, 0, size as c_int, c_int::MAX], size)
}

// ---- CPU ----

fn cpu() -> Option<String> {
    #[cfg(target_os = "openbsd")]
    let (name, threads, mhz) = (
        mib_str(&[libc::CTL_HW, hw::MODEL])?,
        mib_get::<c_int>(&[libc::CTL_HW, libc::HW_NCPU]).unwrap_or(1).max(1) as usize,
        mib_get::<c_int>(&[libc::CTL_HW, hw::CPUSPEED]).filter(|&m| m > 0).map(|m| m as u64),
    );
    #[cfg(not(target_os = "openbsd"))]
    let (name, threads, mhz) = (
        name_str("hw.model")?,
        name_get::<c_int>("hw.ncpu").unwrap_or(1).max(1) as usize,
        cpu_mhz(),
    );
    Some(cpu_text(&name, threads, mhz))
}

/// FreeBSD and DragonFly publish the clock in MHz; NetBSD has no portable
/// equivalent, so the speed is left off the line there.
#[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
fn cpu_mhz() -> Option<u64> {
    name_get::<c_int>("hw.clockrate").filter(|&m| m > 0).map(|m| m as u64)
}
#[cfg(target_os = "netbsd")]
fn cpu_mhz() -> Option<u64> {
    None
}

// ---- Memory ----

/// Used memory counts active, inactive and wired pages on OpenBSD and NetBSD,
/// as Fastfetch does; FreeBSD and DragonFly count everything that is not free,
/// inactive or cached.
#[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
fn memory() -> Option<Line> {
    let total: u64 = name_get("hw.physmem")?;
    let page: u32 = name_get("vm.stats.vm.v_page_size")?;
    let free: u32 = name_get("vm.stats.vm.v_free_count")?;
    let inactive: u32 = name_get("vm.stats.vm.v_inactive_count").unwrap_or(0);
    let cache: u32 = name_get("vm.stats.vm.v_cache_count").unwrap_or(0);
    let available = (free as u64 + inactive as u64 + cache as u64) * page as u64;
    Some(Line::usage("Memory", total.saturating_sub(available.min(total)), total))
}
#[cfg(target_os = "openbsd")]
fn memory() -> Option<Line> {
    let u = uvm()?;
    let page = u[uvm::PAGESIZE].max(0) as u64;
    let used = (u[uvm::ACTIVE] as u64 + u[uvm::INACTIVE] as u64 + u[uvm::WIRED] as u64) * page;
    let total = u[uvm::NPAGES].max(0) as u64 * page;
    (total > 0).then(|| Line::usage("Memory", used.min(total), total))
}
#[cfg(target_os = "netbsd")]
fn memory() -> Option<Line> {
    let u = uvm()?;
    let page = u[uvm::PAGESIZE].max(0) as u64;
    let used = (u[uvm::ACTIVE] + u[uvm::INACTIVE] + u[uvm::WIRED]).max(0) as u64 * page;
    let total = u[uvm::NPAGES].max(0) as u64 * page;
    (total > 0).then(|| Line::usage("Memory", used.min(total), total))
}

/// Positions in OpenBSD's `struct uvmexp` (`<uvm/uvmexp.h>`, plain `int`s) and
/// NetBSD's `struct uvmexp_sysctl` (`<uvm/uvm_extern.h>`, `int64_t`s). Both
/// open with the same nine fields. NetBSD's structure only grows at its end, so
/// its swap counters are safe to read too; OpenBSD has inserted fields before
/// its swap counters in the past, so swap is read with `swapctl` there instead.
#[cfg(any(target_os = "openbsd", target_os = "netbsd"))]
mod uvm {
    pub const PAGESIZE: usize = 0;
    pub const NPAGES: usize = 3;
    pub const ACTIVE: usize = 5;
    pub const INACTIVE: usize = 6;
    pub const WIRED: usize = 8;
    #[cfg(target_os = "netbsd")]
    pub const SWPAGES: usize = 17;
    #[cfg(target_os = "netbsd")]
    pub const SWPGINUSE: usize = 18;
}

#[cfg(target_os = "openbsd")]
fn uvm() -> Option<Vec<c_int>> {
    const VM_UVMEXP: c_int = 4;
    mib_fields(&[libc::CTL_VM, VM_UVMEXP], uvm::WIRED + 1)
}
#[cfg(target_os = "netbsd")]
fn uvm() -> Option<Vec<i64>> {
    const VM_UVMEXP2: c_int = 5;
    mib_fields(&[libc::CTL_VM, VM_UVMEXP2], uvm::SWPGINUSE + 1)
}

// ---- Swap ----

/// Swap in use and in total, summed over every enabled swap device.
#[cfg(target_os = "netbsd")]
fn swap() -> Option<Line> {
    let u = uvm()?;
    let page = u[uvm::PAGESIZE].max(0) as u64;
    let total = u[uvm::SWPAGES].max(0) as u64 * page;
    let used = u[uvm::SWPGINUSE].max(0) as u64 * page;
    (total > 0).then(|| Line::usage("Swap", used.min(total), total))
}

#[cfg(target_os = "openbsd")]
fn swap() -> Option<Line> {
    // <sys/swap.h> and <unistd.h>.
    #[repr(C)]
    struct SwapEnt {
        se_dev: libc::dev_t,
        se_flags: c_int,
        se_nblks: c_int,
        se_inuse: c_int,
        se_priority: c_int,
        se_path: [std::ffi::c_char; 1024],
    }
    const SWAP_NSWAP: c_int = 3;
    const SWAP_STATS: c_int = 4;
    const SWF_ENABLE: c_int = 0x2;
    const DEV_BSIZE: u64 = 512;
    extern "C" {
        fn swapctl(cmd: c_int, arg: *const c_void, misc: c_int) -> c_int;
    }
    let n = unsafe { swapctl(SWAP_NSWAP, std::ptr::null(), 0) };
    if n <= 0 {
        return None;
    }
    let mut devs: Vec<SwapEnt> = (0..n).map(|_| unsafe { zeroed() }).collect();
    let got = unsafe { swapctl(SWAP_STATS, devs.as_mut_ptr().cast(), n) };
    if got <= 0 {
        return None;
    }
    let (mut used, mut total) = (0u64, 0u64);
    for d in devs.iter().take(got as usize).filter(|d| d.se_flags & SWF_ENABLE != 0) {
        used += d.se_inuse.max(0) as u64 * DEV_BSIZE;
        total += d.se_nblks.max(0) as u64 * DEV_BSIZE;
    }
    (total > 0).then(|| Line::usage("Swap", used.min(total), total))
}

/// FreeBSD lists each swap device under `vm.swap_info.<n>`, as a versioned
/// `struct xswdev` (`<vm/vm_param.h>`); a version other than the one described
/// here is skipped rather than misread.
#[cfg(target_os = "freebsd")]
fn swap() -> Option<Line> {
    #[repr(C)]
    struct XswDev {
        xsw_version: u32,
        xsw_dev: libc::dev_t,
        xsw_flags: c_int,
        xsw_nblks: c_int,
        xsw_used: c_int,
    }
    const XSWDEV_VERSION: u32 = 2;
    let mut mib = [0 as c_int; 16];
    let mut len = mib.len();
    let name = CString::new("vm.swap_info").ok()?;
    if unsafe { libc::sysctlnametomib(name.as_ptr(), mib.as_mut_ptr(), &mut len) } != 0 {
        return None;
    }
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
    let (mut used, mut total) = (0u64, 0u64);
    for i in 0..64 {
        let mut full = mib[..len].to_vec();
        full.push(i);
        let Some(x) = mib_get::<XswDev>(&full) else { break };
        if x.xsw_version != XSWDEV_VERSION {
            return None;
        }
        used += x.xsw_used.max(0) as u64 * page;
        total += x.xsw_nblks.max(0) as u64 * page;
    }
    (total > 0).then(|| Line::usage("Swap", used.min(total), total))
}

/// DragonFly returns every device at once in `vm.swap_info_array`, with its
/// own versioned `struct xswdev` (`<vm/vm_param.h>`).
#[cfg(target_os = "dragonfly")]
fn swap() -> Option<Line> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct XswDev {
        xsw_size: usize,
        xsw_version: c_int,
        xsw_flags: c_int,
        xsw_dev: libc::dev_t,
        xsw_blksize: usize,
        xsw_nblks: usize,
        xsw_used: usize,
    }
    const XSWDEV_VERSION: c_int = 1;
    let mut devs: Vec<XswDev> = vec![unsafe { zeroed() }; 32];
    let mut len = devs.len() * size_of::<XswDev>();
    if !raw_name("vm.swap_info_array", devs.as_mut_ptr().cast(), &mut len) {
        return None;
    }
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
    let (mut used, mut total) = (0u64, 0u64);
    for x in devs.iter().take(len / size_of::<XswDev>()) {
        if x.xsw_version != XSWDEV_VERSION || x.xsw_size != size_of::<XswDev>() {
            return None;
        }
        used += x.xsw_used as u64 * page;
        total += x.xsw_nblks as u64 * page;
    }
    (total > 0).then(|| Line::usage("Swap", used.min(total), total))
}

// ---- Disk ----

/// The file system name of the mount holding `path`. NetBSD reports it through
/// `statvfs`, whose `f_fstypename` the `libc` crate does not expose, so the
/// name is left off there and only the usage is shown.
#[cfg(not(target_os = "netbsd"))]
fn fs_type(path: &str) -> Option<String> {
    let c = CString::new(path).ok()?;
    let mut s: libc::statfs = unsafe { zeroed() };
    (unsafe { libc::statfs(c.as_ptr(), &mut s) } == 0)
        .then(|| unsafe { CStr::from_ptr(s.f_fstypename.as_ptr()) }.to_string_lossy().to_ascii_uppercase())
        .filter(|t| !t.is_empty())
}
#[cfg(target_os = "netbsd")]
fn fs_type(_path: &str) -> Option<String> {
    None
}

fn disks() -> Vec<Line> {
    let Some((used, total)) = unix::disk("/") else { return Vec::new() };
    vec![disk_line("/", used, total, fs_type("/").as_deref())]
}

// ---- Packages ----

/// Only the package databases that are plain directories are counted. Modern
/// FreeBSD `pkg` keeps its catalogue in an SQLite file, which would need a
/// database driver to read, so a FreeBSD box without the old directory layout
/// reports no count at all rather than a wrong one.
fn packages() -> Option<String> {
    #[cfg(target_os = "openbsd")]
    let counts = [(count_dirs("/var/db/pkg", ""), "pkg_add")];
    #[cfg(target_os = "netbsd")]
    let counts = [(count_dirs("/usr/pkg/pkgdb", ""), "pkgsrc")];
    #[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
    let counts = [(count_dirs("/var/db/pkg", ""), "pkg")];
    package_list(&counts)
}

// ---- Battery ----

/// FreeBSD publishes the battery through ACPI. The other three use drivers with
/// no shared sysctl interface, so the line is left out there.
#[cfg(target_os = "freebsd")]
fn battery() -> Option<String> {
    let life: c_int = name_get("hw.acpi.battery.life")?;
    if !(0..=100).contains(&life) {
        return None;
    }
    let ac = name_get::<c_int>("hw.acpi.acline").map(|a| a == 1);
    // Bit 1 of the ACPI battery state means charging.
    let charging = name_get::<c_int>("hw.acpi.battery.state").unwrap_or(0) & 0x2 != 0;
    Some(battery_text(life as u32, ac, charging))
}
#[cfg(not(target_os = "freebsd"))]
fn battery() -> Option<String> {
    None
}

// ---- Desktop ----

/// The desktop, with the session type: the window manager line has no way
/// to tell it on the BSDs.
fn desktop() -> Option<String> {
    unix::desktop().map(|d| {
        match env("XDG_SESSION_TYPE").as_deref() {
            Some("wayland") => format!("{d} (Wayland)"),
            Some("x11") => format!("{d} (X11)"),
            _ => d,
        }
    })
}

fn window_manager() -> Option<String> {
    if env("WAYLAND_DISPLAY").is_some() {
        return env("XDG_CURRENT_DESKTOP").map(|d| format!("{d} (Wayland compositor)"));
    }
    env("WINDOWMANAGER").map(|p| p.rsplit('/').next().unwrap_or(&p).to_string())
}

// ---- Shell and terminal ----

/// Parent id and program name of a process, read from the kernel's process
/// table. The four systems disagree on both the MIB and the field names, which
/// is the whole of the difference below.
#[cfg(target_os = "freebsd")]
fn proc_parent(pid: u32) -> Option<(u32, String)> {
    let kp: libc::kinfo_proc = mib_get(&[libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid as c_int])?;
    let name = unsafe { CStr::from_ptr(kp.ki_comm.as_ptr()) }.to_string_lossy().into_owned();
    Some((kp.ki_ppid as u32, name))
}

// DragonFly's kinfo_proc holds enums (lwpstat, procstat) with no zero value,
// so it is never built whole: only the two fields needed are read.
#[cfg(target_os = "dragonfly")]
fn proc_parent(pid: u32) -> Option<(u32, String)> {
    let kp = mib_raw::<libc::kinfo_proc>(&[libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid as c_int])?;
    let p = kp.as_ptr();
    let ppid = unsafe { std::ptr::addr_of!((*p).kp_ppid).read() };
    let comm = unsafe { std::ptr::addr_of!((*p).kp_comm).read() };
    let name = unsafe { CStr::from_ptr(comm.as_ptr()) }.to_string_lossy().into_owned();
    Some((ppid as u32, name))
}

#[cfg(target_os = "openbsd")]
fn proc_parent(pid: u32) -> Option<(u32, String)> {
    // OpenBSD wants the struct size and the wanted count after the pid.
    let mib = [
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_PID,
        pid as c_int,
        size_of::<libc::kinfo_proc>() as c_int,
        1,
    ];
    let kp: libc::kinfo_proc = mib_get(&mib)?;
    let name = unsafe { CStr::from_ptr(kp.p_comm.as_ptr()) }.to_string_lossy().into_owned();
    Some((kp.p_ppid as u32, name))
}

#[cfg(target_os = "netbsd")]
fn proc_parent(pid: u32) -> Option<(u32, String)> {
    // NetBSD's KERN_PROC is the old layout; KERN_PROC2 is the stable one.
    let mib = [
        libc::CTL_KERN,
        libc::KERN_PROC2,
        libc::KERN_PROC_PID,
        pid as c_int,
        size_of::<libc::kinfo_proc2>() as c_int,
        1,
    ];
    let kp: libc::kinfo_proc2 = mib_get(&mib)?;
    let name = unsafe { CStr::from_ptr(kp.p_comm.as_ptr()) }.to_string_lossy().into_owned();
    Some((kp.p_ppid as u32, name))
}

// ---- Assembly ----

pub fn collect(want: &Want) -> (String, String, Vec<Line>, u64) {
    std::thread::scope(|s| {
        // The slow probes run on their own threads, and only for lines that
        // will be shown.
        let procs = want.any(&["Shell", "Terminal", "Terminal Font"]).then(|| s.spawn(|| walk_parents(proc_parent)));
        let net = want.has("Local IP").then(|| s.spawn(local_ip));
        let storage = want.any(&["Packages", "Disk"]).then(|| s.spawn(|| (when(want.has("Packages"), packages), when(want.has("Disk"), disks))));

        let user = unix::user();
        let host = host_name().unwrap_or_else(unix::hostname);
        let system = os_type();
        let release = os_release();
        let os = match (&system, &release) {
            (Some(s), Some(r)) => Some(format!("{s} {r} {}", std::env::consts::ARCH)),
            _ => None,
        };
        let kernel = match (&system, &release) {
            (Some(s), Some(r)) => Some(format!("{s} {r}")),
            _ => None,
        };
        let uptime_secs = uptime_secs();

        let (shell, term) = procs.and_then(|h| h.join().ok()).unwrap_or_default();
        let ip = net.and_then(|h| h.join().ok()).flatten();
        let (packages, disks) = storage.and_then(|h| h.join().ok()).unwrap_or_default();

        let term_font = when(want.has("Terminal Font"), || term.as_deref().and_then(crate::termfont::detect));
        let [theme, icons, font, cursor] = when(want.any(&["Theme", "Icons", "Font", "Cursor"]), unix::appearance);

        let mut lines = Vec::with_capacity(28);
        add(&mut lines, "OS", os);
        add(&mut lines, "Host", when(want.has("Host"), host_model));
        add(&mut lines, "Board", when(want.has("Board"), board));
        add(&mut lines, "BIOS", when(want.has("BIOS"), bios));
        add(&mut lines, "Kernel", kernel);
        lines.push(Line::uptime(uptime_secs));
        add(&mut lines, "Processes", when(want.has("Processes"), processes));
        add(&mut lines, "Packages", packages);
        add(&mut lines, "Shell", shell);
        add(&mut lines, "DE", desktop());
        add(&mut lines, "WM", window_manager());
        add(&mut lines, "Theme", theme);
        add(&mut lines, "Icons", icons);
        add(&mut lines, "Font", font);
        add(&mut lines, "Cursor", cursor);
        add(&mut lines, "Terminal", term);
        add(&mut lines, "Terminal Font", term_font);
        add(&mut lines, "CPU", when(want.has("CPU"), cpu));
        lines.extend(when(want.has("Memory"), memory));
        lines.extend(when(want.has("Swap"), swap));
        lines.extend(disks);
        add(&mut lines, "Local IP", ip);
        add(&mut lines, "Battery", when(want.has("Battery"), battery));
        add(&mut lines, "Locale", unix::locale());
        (user, host, lines, uptime_secs)
    })
}
