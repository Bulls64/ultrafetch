//! Windows: direct Win32 calls and registry reads.

use super::*;
use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::WindowsProgramming::{GetUserNameW, DRIVE_FIXED};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const GPU_CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn from_wide(b: &[u16]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

fn reg_str(root: HKEY, key: &str, val: &str) -> Option<String> {
    let (k, v) = (wide(key), wide(val));
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe { RegGetValueW(root, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    let s = (rc == 0).then(|| from_wide(&buf))?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn reg_num(root: HKEY, key: &str, val: &str) -> Option<u64> {
    let (k, v) = (wide(key), wide(val));
    let mut n: u64 = 0;
    let mut size = 8u32;
    let rc = unsafe { RegGetValueW(root, k.as_ptr(), v.as_ptr(), RRF_RT_ANY, null_mut(), (&mut n as *mut u64).cast(), &mut size) };
    (rc == 0).then_some(n)
}

fn user_host() -> (String, String) {
    let mut buf = [0u16; 257];
    let mut n = buf.len() as u32;
    let user = if unsafe { GetUserNameW(buf.as_mut_ptr(), &mut n) } != 0 { from_wide(&buf) } else { env("USERNAME").unwrap_or_default() };
    let mut n = buf.len() as u32;
    let host = if unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, buf.as_mut_ptr(), &mut n) } != 0 {
        from_wide(&buf)
    } else {
        env("COMPUTERNAME").unwrap_or_default()
    };
    (user, host)
}

/// Windows build number, read once.
pub fn build() -> u64 {
    static BUILD: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| reg_str(HKEY_LOCAL_MACHINE, NT, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0))
}

fn os_and_kernel() -> (Option<String>, Option<String>) {
    let build = build();
    let os = reg_str(HKEY_LOCAL_MACHINE, NT, "ProductName").map(|mut name| {
        // The product name still says "Windows 10" on Windows 11.
        if build >= 22000 {
            name = name.replacen("Windows 10", "Windows 11", 1);
        }
        if let Some(v) = reg_str(HKEY_LOCAL_MACHINE, NT, "DisplayVersion") {
            name = format!("{name} ({v})");
        }
        format!("{name} {}", std::env::consts::ARCH)
    });
    let major = reg_num(HKEY_LOCAL_MACHINE, NT, "CurrentMajorVersionNumber").unwrap_or(10);
    let minor = reg_num(HKEY_LOCAL_MACHINE, NT, "CurrentMinorVersionNumber").unwrap_or(0);
    let ubr = reg_num(HKEY_LOCAL_MACHINE, NT, "UBR").unwrap_or(0);
    let kernel = (build > 0).then(|| format!("WIN32_NT {major}.{minor}.{build}.{ubr}"));
    (os, kernel)
}

/// The firmware's description of the machine, its board and itself.
const BIOS_KEY: &str = r"HARDWARE\DESCRIPTION\System\BIOS";

fn bios_value(name: &str) -> Option<String> {
    reg_str(HKEY_LOCAL_MACHINE, BIOS_KEY, name)
}

fn host_model() -> Option<String> {
    let product = bios_value("SystemProductName").filter(|p| !is_junk(p)).or_else(|| bios_value("BaseBoardProduct"));
    model_text(bios_value("SystemManufacturer"), product, None)
}

fn board() -> Option<String> {
    model_text(bios_value("BaseBoardManufacturer"), bios_value("BaseBoardProduct"), bios_value("BaseBoardVersion"))
}

fn bios() -> Option<String> {
    let mut kind = FIRMWARE_TYPE::default();
    let kind = match unsafe { GetFirmwareType(&mut kind) } {
        0 => None,
        _ if kind == FirmwareTypeUefi => Some("UEFI"),
        _ if kind == FirmwareTypeBios => Some("Legacy"),
        _ => None,
    };
    bios_text(bios_value("BIOSVendor"), bios_value("BIOSVersion"), bios_value("BIOSReleaseDate"), kind)
}

/// System-wide counters: commit charge and limit, page size, process count.
fn perf_info() -> Option<PERFORMANCE_INFORMATION> {
    let mut pi: PERFORMANCE_INFORMATION = unsafe { zeroed() };
    pi.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
    (unsafe { GetPerformanceInfo(&mut pi, pi.cb) } != 0).then_some(pi)
}

fn processes() -> Option<String> {
    perf_info().map(|p| p.ProcessCount).filter(|&n| n > 0).map(|n| n.to_string())
}

/// The font of the classic console window, which measures it in pixels.
pub fn console_font() -> Option<String> {
    use windows_sys::Win32::System::Console::*;
    let mut info: CONSOLE_FONT_INFOEX = unsafe { zeroed() };
    info.cbSize = size_of::<CONSOLE_FONT_INFOEX>() as u32;
    if unsafe { GetCurrentConsoleFontEx(GetStdHandle(STD_OUTPUT_HANDLE), 0, &mut info) } == 0 {
        return None;
    }
    let face = from_wide(&info.FaceName);
    (!face.is_empty()).then(|| format!("{face} ({}px)", info.dwFontSize.Y))
}

fn packages() -> Option<String> {
    let home = env("USERPROFILE").unwrap_or_default();
    let scoop = env("SCOOP").unwrap_or_else(|| format!(r"{home}\scoop"));
    let choco = env("ChocolateyInstall").unwrap_or_else(|| r"C:\ProgramData\chocolatey".into());
    package_list(&[(count_dirs(format!(r"{scoop}\apps"), "scoop"), "scoop"), (count_dirs(format!(r"{choco}\lib"), ""), "choco")])
}

/// Snapshots the process list, then walks up to find the shell and the terminal.
fn shell_terminal() -> (Option<String>, Option<String>) {
    let mut procs: HashMap<u32, (u32, String)> = HashMap::with_capacity(256);
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap != INVALID_HANDLE_VALUE {
            let mut e: PROCESSENTRY32W = zeroed();
            e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e) != 0;
            while ok {
                procs.insert(e.th32ProcessID, (e.th32ParentProcessID, from_wide(&e.szExeFile)));
                ok = Process32NextW(snap, &mut e) != 0;
            }
            CloseHandle(snap);
        }
    }
    walk_parents(|pid| procs.get(&pid).cloned())
}

fn displays() -> Vec<Line> {
    let scale = reg_num(HKEY_CURRENT_USER, r"Control Panel\Desktop\WindowMetrics", "AppliedDPI").map(|dpi| dpi * 100 / 96);
    let mut out = Vec::new();
    for i in 0..32 {
        unsafe {
            let mut dd: DISPLAY_DEVICEW = zeroed();
            dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(null(), i, &mut dd, 0) == 0 {
                break;
            }
            if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
                continue;
            }
            let mut dm: DEVMODEW = zeroed();
            dm.dmSize = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) == 0 {
                continue;
            }
            let mut v = format!("{}x{} @ {} Hz", dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency);
            if let Some(s) = scale.filter(|&s| s != 100) {
                v.push_str(&format!(" (scale {s}%)"));
            }
            if dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
                v.push_str(" [Primary]");
            }
            let mut md: DISPLAY_DEVICEW = zeroed();
            md.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            let name = if EnumDisplayDevicesW(dd.DeviceName.as_ptr(), 0, &mut md, 0) != 0 { from_wide(&md.DeviceString) } else { String::new() };
            out.push(display_line(&name, v));
        }
    }
    out
}

fn gpus() -> Vec<Line> {
    let mut found: Vec<(String, Option<u64>)> = Vec::new();
    for i in 0..16 {
        let key = format!(r"{GPU_CLASS}\{i:04}");
        let Some(name) = reg_str(HKEY_LOCAL_MACHINE, &key, "DriverDesc") else { continue };
        if name.contains("Basic Render") || found.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let mem = reg_num(HKEY_LOCAL_MACHINE, &key, "HardwareInformation.qwMemorySize")
            .or_else(|| reg_num(HKEY_LOCAL_MACHINE, &key, "HardwareInformation.MemorySize"));
        found.push((name, mem));
    }
    gpu_lines(found)
}

fn cpu() -> Option<String> {
    const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let name = reg_str(HKEY_LOCAL_MACHINE, KEY, "ProcessorNameString")?;
    let mut si: SYSTEM_INFO = unsafe { zeroed() };
    unsafe { GetSystemInfo(&mut si) };
    let mhz = reg_num(HKEY_LOCAL_MACHINE, KEY, "~MHz");
    Some(cpu_text(&name, si.dwNumberOfProcessors as usize, mhz))
}

fn font() -> Option<String> {
    let mut m: NONCLIENTMETRICSW = unsafe { zeroed() };
    m.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
    if unsafe { SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, m.cbSize, (&mut m as *mut NONCLIENTMETRICSW).cast(), 0) } == 0 {
        return None;
    }
    let f = &m.lfMessageFont;
    let face = from_wide(&f.lfFaceName);
    let pt = (f.lfHeight.unsigned_abs() as f32 * 72.0 / 96.0).round();
    let caption = from_wide(&m.lfCaptionFont.lfFaceName);
    Some(if caption.is_empty() || caption == face { format!("{face} ({pt}pt)") } else { format!("{face} ({pt}pt), {caption} [Caption]") })
}

fn theme() -> (Option<String>, Option<[u8; 3]>) {
    const P: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let mode = |v: &str| match reg_num(HKEY_CURRENT_USER, P, v) {
        Some(0) => "Dark",
        _ => "Light",
    };
    let name = reg_str(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes", "CurrentTheme")
        .and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()));
    let modes = format!("System: {}, Apps: {}", mode("SystemUsesLightTheme"), mode("AppsUseLightTheme"));
    let theme = Some(match name {
        Some(n) => format!("{n} ({modes})"),
        None => modes,
    });
    // AccentColor is stored as 0xAABBGGRR.
    let accent = reg_num(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor")
        .map(|c| [(c & 0xff) as u8, (c >> 8 & 0xff) as u8, (c >> 16 & 0xff) as u8]);
    (theme, accent)
}

fn cursor() -> String {
    let scheme = reg_str(HKEY_CURRENT_USER, r"Control Panel\Cursors", "").unwrap_or_else(|| "Windows Default".into());
    match reg_num(HKEY_CURRENT_USER, r"Control Panel\Cursors", "CursorBaseSize") {
        Some(px) => format!("{scheme} ({px}px)"),
        None => scheme,
    }
}

fn memory() -> (Option<Line>, Option<Line>) {
    let mut ms: MEMORYSTATUSEX = unsafe { zeroed() };
    ms.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut ms) } == 0 {
        return (None, None);
    }
    let used = ms.ullTotalPhys - ms.ullAvailPhys;
    let mem = Line::usage("Memory", used, ms.ullTotalPhys);
    // Page file size = commit limit beyond RAM; its use is the commit charge not held in RAM.
    let Some(pi) = perf_info() else { return (Some(mem), None) };
    let page = pi.PageSize as u64;
    let total = (pi.CommitLimit.saturating_sub(pi.PhysicalTotal)) as u64 * page;
    let swap_used = (pi.CommitTotal as u64 * page).saturating_sub(used).min(total);
    (Some(mem), (total > 0).then(|| Line::usage("Swap", swap_used, total)))
}

fn disks() -> Vec<Line> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i) as char);
        let w = wide(&root);
        if unsafe { GetDriveTypeW(w.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) } == 0 || total == 0 {
            continue;
        }
        let mut fs = [0u16; 32];
        let ok = unsafe { GetVolumeInformationW(w.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), fs.as_mut_ptr(), fs.len() as u32) };
        out.push(disk_line(&root, total - free, total, (ok != 0).then(|| from_wide(&fs)).as_deref()));
    }
    out
}

fn battery() -> Option<String> {
    let mut ps: SYSTEM_POWER_STATUS = unsafe { zeroed() };
    if unsafe { GetSystemPowerStatus(&mut ps) } == 0 || ps.BatteryFlag & 128 != 0 || ps.BatteryFlag == 255 || ps.BatteryLifePercent > 100 {
        return None;
    }
    let ac = match ps.ACLineStatus {
        1 => Some(true),
        0 => Some(false),
        _ => None,
    };
    Some(battery_text(ps.BatteryLifePercent as u32, ac, ps.BatteryFlag & 8 != 0))
}

fn locale() -> Option<String> {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| from_wide(&buf))
}

pub fn collect(want: &Want) -> (String, String, Vec<Line>, u64) {
    std::thread::scope(|s| {
        // The slow probes run on their own threads, and only for lines that
        // will be shown.
        let procs = want.any(&["Shell", "Terminal", "Terminal Font"]).then(|| s.spawn(shell_terminal));
        let screens = want.any(&["Display", "GPU", "Font"]).then(|| {
            s.spawn(|| (when(want.has("Display"), displays), when(want.has("GPU"), gpus), when(want.has("Font"), font)))
        });
        let net = want.has("Local IP").then(|| s.spawn(local_ip));
        let storage = want.any(&["Packages", "Disk"]).then(|| s.spawn(|| (when(want.has("Packages"), packages), when(want.has("Disk"), disks))));

        let (user, host) = user_host();
        let (os, kernel) = when(want.any(&["OS", "Kernel"]), os_and_kernel);
        let uptime_secs = unsafe { GetTickCount64() } / 1000;
        let (theme, accent) = when(want.any(&["Theme", "WM Theme"]), theme);
        let cpu = when(want.has("CPU"), cpu);
        let (mem, swap) = when(want.any(&["Memory", "Swap"]), memory);
        let battery = when(want.has("Battery"), battery);
        let locale = when(want.has("Locale"), locale);

        let (shell, term) = procs.and_then(|h| h.join().ok()).unwrap_or_default();
        let (displays, gpus, font) = screens.and_then(|h| h.join().ok()).unwrap_or_default();
        let ip = net.and_then(|h| h.join().ok()).flatten();
        let (packages, disks) = storage.and_then(|h| h.join().ok()).unwrap_or_default();

        let term_font = when(want.has("Terminal Font"), || term.as_deref().and_then(crate::termfont::detect));

        let mut lines = Vec::with_capacity(32);
        add(&mut lines, "OS", os);
        add(&mut lines, "Host", when(want.has("Host"), host_model));
        add(&mut lines, "Board", when(want.has("Board"), board));
        add(&mut lines, "BIOS", when(want.has("BIOS"), bios));
        add(&mut lines, "Kernel", kernel);
        lines.push(Line::uptime(uptime_secs));
        add(&mut lines, "Processes", when(want.has("Processes"), processes));
        add(&mut lines, "Packages", packages);
        add(&mut lines, "Shell", shell);
        lines.extend(displays);
        add(&mut lines, "DE", Some(if build() >= 22000 { "Fluent" } else { "Metro" }.into()));
        add(&mut lines, "WM", Some("Desktop Window Manager".into()));
        if let Some(c) = accent {
            lines.push(Line { swatch: Some(c), ..Line::new("WM Theme", format!("Accent #{:02X}{:02X}{:02X}", c[0], c[1], c[2])) });
        }
        add(&mut lines, "Theme", theme);
        add(&mut lines, "Font", font);
        add(&mut lines, "Cursor", want.has("Cursor").then(cursor));
        add(&mut lines, "Terminal", term);
        add(&mut lines, "Terminal Font", term_font);
        add(&mut lines, "CPU", cpu);
        lines.extend(gpus);
        lines.extend(mem);
        lines.extend(swap);
        lines.extend(disks);
        add(&mut lines, "Local IP", ip);
        add(&mut lines, "Battery", battery);
        add(&mut lines, "Locale", locale);
        (user, host, lines, uptime_secs)
    })
}
