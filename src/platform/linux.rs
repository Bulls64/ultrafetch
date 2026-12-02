//! Linux and Android: reads /proc, /sys and a few config files. Android
//! describes itself in system properties instead of os-release and DMI.

use super::unix;
use super::*;
use std::fs;

fn read(path: &str) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let s = s.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!s.is_empty()).then(|| s.to_string())
}

/// A system property, Android's store of facts about the device
/// ("ro.build.version.release" → "14").
#[cfg(target_os = "android")]
fn prop(name: &str) -> Option<String> {
    const PROP_VALUE_MAX: usize = 92;
    let key = std::ffi::CString::new(name).ok()?;
    let mut buf = [0u8; PROP_VALUE_MAX];
    let n = unsafe { libc::__system_property_get(key.as_ptr(), buf.as_mut_ptr().cast()) };
    let value = String::from_utf8_lossy(buf.get(..usize::try_from(n).ok()?)?).trim().to_string();
    (!value.is_empty()).then_some(value)
}

#[cfg(not(target_os = "android"))]
fn os() -> Option<String> {
    Some(format!("{} {}", os_release("PRETTY_NAME")?, std::env::consts::ARCH))
}
#[cfg(target_os = "android")]
fn os() -> Option<String> {
    Some(format!("Android {} {}", prop("ro.build.version.release")?, std::env::consts::ARCH))
}

#[cfg(not(target_os = "android"))]
fn host_model() -> Option<String> {
    model_text(dmi("sys_vendor"), dmi("product_name"), dmi("product_version"))
        // Single-board computers describe themselves in the device tree.
        .or_else(|| read("/sys/firmware/devicetree/base/model"))
}
#[cfg(target_os = "android")]
fn host_model() -> Option<String> {
    model_text(prop("ro.product.manufacturer"), prop("ro.product.model"), None)
}

fn dmi(field: &str) -> Option<String> {
    read(&format!("/sys/devices/virtual/dmi/id/{field}"))
}

fn board() -> Option<String> {
    model_text(dmi("board_vendor"), dmi("board_name"), dmi("board_version"))
}

fn bios() -> Option<String> {
    let kind = if std::path::Path::new("/sys/firmware/efi").exists() { "UEFI" } else { "Legacy" };
    bios_text(dmi("bios_vendor"), dmi("bios_version"), dmi("bios_date"), Some(kind))
}

#[cfg(not(target_os = "android"))]
fn locale() -> Option<String> {
    unix::locale()
}
/// Termux sets LANG; a shell started otherwise falls back on the device's.
#[cfg(target_os = "android")]
fn locale() -> Option<String> {
    unix::locale().or_else(|| prop("persist.sys.locale"))
}

/// The running processes' ids: every numbered folder in /proc.
fn pids() -> impl Iterator<Item = String> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

fn processes() -> Option<String> {
    Some(pids().count()).filter(|&n| n > 0).map(|n| n.to_string())
}

fn packages() -> Option<String> {
    // Termux keeps its dpkg database under its own prefix.
    let dpkg_status = if cfg!(target_os = "android") {
        format!("{}/var/lib/dpkg/status", env("PREFIX").unwrap_or_else(|| "/data/data/com.termux/files/usr".into()))
    } else {
        "/var/lib/dpkg/status".into()
    };
    let dpkg = fs::read_to_string(dpkg_status).map(|s| s.matches("Status: install ok installed").count()).unwrap_or(0);
    let apk = fs::read_to_string("/lib/apk/db/installed").map(|s| s.lines().filter(|l| l.starts_with("P:")).count()).unwrap_or(0);
    let home = unix::home();
    let flatpak = count_dirs("/var/lib/flatpak/app", "") + count_dirs(format!("{home}/.local/share/flatpak/app"), "");
    package_list(&[
        (dpkg, "dpkg"),
        (count_dirs("/var/lib/pacman/local", ""), "pacman"),
        (apk, "apk"),
        (count_dirs("/var/db/xbps", ""), "xbps"),
        (flatpak, "flatpak"),
        (count_dirs("/snap", "bin"), "snap"),
    ])
}

/// Parent id and program name of a process, from /proc.
fn proc_parent(pid: u32) -> Option<(u32, String)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // "pid (comm) state ppid ...": the name may contain spaces, so split after the last ')'.
    let (head, rest) = stat.rsplit_once(')')?;
    let ppid = rest.split_whitespace().nth(1)?.parse().ok()?;
    // The full program path beats "comm", which is cut at 15 characters.
    let name = fs::read(format!("/proc/{pid}/cmdline"))
        .ok()
        .and_then(|c| c.split(|&b| b == 0).next().map(|a| String::from_utf8_lossy(a).rsplit('/').next().unwrap_or("").to_string()))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| head.split_once('(').map(|(_, c)| c.to_string()).unwrap_or_default());
    Some((ppid, name))
}

/// Window manager / compositor, found among the running programs.
fn window_manager() -> Option<String> {
    const KNOWN: &[(&str, &str)] = &[
        ("kwin_wayland", "KWin"),
        ("kwin_x11", "KWin"),
        ("gnome-shell", "Mutter"),
        ("mutter", "Mutter"),
        ("muffin", "Muffin"),
        ("cinnamon", "Muffin"),
        ("marco", "Marco"),
        ("xfwm4", "Xfwm4"),
        ("openbox", "Openbox"),
        ("sway", "Sway"),
        ("hyprland", "Hyprland"),
        ("niri", "niri"),
        ("river", "river"),
        ("wayfire", "Wayfire"),
        ("labwc", "labwc"),
        ("weston", "Weston"),
        ("i3", "i3"),
        ("bspwm", "bspwm"),
        ("awesome", "awesome"),
        ("dwm", "dwm"),
        ("herbstluftwm", "herbstluftwm"),
        ("fluxbox", "Fluxbox"),
        ("icewm", "IceWM"),
        ("enlightenment", "Enlightenment"),
        ("cosmic-comp", "cosmic-comp"),
    ];
    let found = pids().find_map(|pid| {
        let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim().to_ascii_lowercase();
        KNOWN.iter().find(|(exe, _)| *exe == comm).map(|(_, wm)| *wm)
    })?;
    Some(match env("XDG_SESSION_TYPE") {
        Some(session) => format!("{found} ({})", if session == "wayland" { "Wayland" } else { "X11" }),
        None => found.to_string(),
    })
}

fn cpu() -> Option<String> {
    let info = fs::read_to_string("/proc/cpuinfo").ok()?;
    let field = |k: &str| {
        info.lines().find_map(|l| {
            let (key, v) = l.split_once(':')?;
            (key.trim() == k).then(|| v.trim().to_string())
        })
    };
    // ARM64 kernels give no "model name", only the core's maker and part number.
    // "Model" is not tried: on a Raspberry Pi it names the board, not the processor.
    let name = field("model name").or_else(|| arm_cpu_name(&info)).or_else(|| field("Hardware"))?;
    let threads = info.lines().filter(|l| l.starts_with("processor")).count().max(1);
    let khz: Option<u64> = read("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq").and_then(|f| f.parse().ok());
    Some(cpu_text(&name, threads, khz.map(|k| k / 1000)))
}

/// Looks a PCI device up in the system's pci.ids list.
fn pci_name(vendor: &str, device: &str) -> Option<String> {
    let db = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids", "/usr/share/pci.ids"].iter().find_map(|p| fs::read_to_string(p).ok())?;
    let start = db.find(&format!("\n{vendor}  "))? + 1;
    let mut lines = db[start..].lines();
    let vendor_name = lines.next()?[6..].trim().to_string();
    let model = lines.take_while(|l| l.starts_with('\t') || l.starts_with('#')).find_map(|l| {
        let l = l.strip_prefix('\t')?;
        (!l.starts_with('\t') && l.starts_with(device)).then(|| l[4..].trim().to_string())
    })?;
    // "GA104 [GeForce RTX 3070]" reads better as the part in brackets.
    let model = match (model.find('['), model.rfind(']')) {
        (Some(a), Some(b)) if a < b => model[a + 1..b].to_string(),
        _ => model,
    };
    let short = match vendor {
        "10de" => "NVIDIA",
        "1002" => "AMD",
        "8086" => "Intel",
        _ => vendor_name.split_whitespace().next().unwrap_or(""),
    };
    Some(if model.starts_with(short) { model } else { format!("{short} {model}") })
}

fn gpus() -> Vec<Line> {
    let mut cards: Vec<String> = fs::read_dir("/sys/class/drm")
        .map(|it| it.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.starts_with("card") && !n.contains('-')).collect())
        .unwrap_or_default();
    cards.sort();
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for card in cards {
        let dev = format!("/sys/class/drm/{card}/device");
        let (Some(vendor), Some(device)) = (read(&format!("{dev}/vendor")), read(&format!("{dev}/device"))) else { continue };
        let (vendor, device) = (vendor.trim_start_matches("0x").to_ascii_lowercase(), device.trim_start_matches("0x").to_ascii_lowercase());
        let slot = fs::canonicalize(&dev).ok();
        if seen.contains(&slot) {
            continue;
        }
        seen.push(slot);
        let name = pci_name(&vendor, &device).unwrap_or_else(|| {
            let driver = fs::read_link(format!("{dev}/driver")).ok().and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()));
            format!("GPU {vendor}:{device}{}", driver.map(|d| format!(" [{d}]")).unwrap_or_default())
        });
        let vram = read(&format!("{dev}/mem_info_vram_total")).and_then(|v| v.parse().ok());
        found.push((name, vram));
    }
    gpu_lines(found)
}

fn displays() -> Vec<Line> {
    let mut connectors: Vec<String> = fs::read_dir("/sys/class/drm")
        .map(|it| it.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.starts_with("card") && n.contains('-')).collect())
        .unwrap_or_default();
    connectors.sort();
    connectors
        .into_iter()
        .filter_map(|c| {
            let base = format!("/sys/class/drm/{c}");
            if read(&format!("{base}/status"))? != "connected" {
                return None;
            }
            let mode = read(&format!("{base}/modes"))?.lines().next()?.to_string();
            let port = c.split_once('-').map(|(_, p)| p.to_string()).unwrap_or(c);
            Some(display_line(&port, mode))
        })
        .collect()
}

/// Total, available and swap figures from /proc/meminfo, in bytes.
fn memory() -> (Option<Line>, Option<Line>) {
    let Ok(info) = fs::read_to_string("/proc/meminfo") else { return (None, None) };
    let kb = |k: &str| -> Option<u64> {
        info.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok()).map(|v| v * 1024)
    };
    let mem = kb("MemTotal").map(|total| {
        let avail = kb("MemAvailable").or_else(|| kb("MemFree")).unwrap_or(0);
        Line::usage("Memory", total.saturating_sub(avail), total)
    });
    let swap = kb("SwapTotal").filter(|&t| t > 0).map(|total| Line::usage("Swap", total.saturating_sub(kb("SwapFree").unwrap_or(0)), total));
    (mem, swap)
}

fn disks() -> Vec<Line> {
    const REAL: &[&str] = &["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "zfs", "bcachefs", "jfs", "reiserfs", "ntfs", "ntfs3", "exfat", "fuseblk"];
    let Ok(mounts) = fs::read_to_string("/proc/mounts") else { return Vec::new() };
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for l in mounts.lines() {
        let mut f = l.split_whitespace();
        let (Some(dev), Some(path), Some(fs_type)) = (f.next(), f.next(), f.next()) else { continue };
        let path = path.replace("\\040", " ");
        let wanted = path == "/" || ["/home", "/mnt/", "/media/", "/run/media/", "/data"].iter().any(|p| path.starts_with(p));
        if !REAL.contains(&fs_type) || !wanted || seen.contains(&dev) {
            continue;
        }
        seen.push(dev);
        if let Some((used, total)) = unix::disk(&path) {
            out.push(disk_line(&path, used, total, Some(fs_type)));
        }
    }
    out
}

fn battery() -> Option<String> {
    fs::read_dir("/sys/class/power_supply").ok()?.flatten().find_map(|e| {
        let base = e.path();
        let get = |f: &str| read(base.join(f).to_str()?);
        if get("type")? != "Battery" || get("scope").as_deref() == Some("Device") {
            return None;
        }
        let pct: u32 = get("capacity")?.parse().ok()?;
        let status = get("status").unwrap_or_default();
        let ac = match status.as_str() {
            "Charging" | "Full" | "Not charging" => Some(true),
            "Discharging" => Some(false),
            _ => None,
        };
        Some(battery_text(pct, ac, status == "Charging"))
    })
}

pub fn collect(want: &Want) -> (String, String, Vec<Line>, u64) {
    std::thread::scope(|s| {
        // The slow probes run on their own threads, and only for lines that
        // will be shown.
        let procs = want.any(&["Shell", "Terminal", "Terminal Font"]).then(|| s.spawn(|| walk_parents(proc_parent)));
        let wm = want.has("WM").then(|| s.spawn(window_manager));
        let hardware = want.any(&["GPU", "Display", "CPU"]).then(|| {
            s.spawn(|| (when(want.has("GPU"), gpus), when(want.has("Display"), displays), when(want.has("CPU"), cpu)))
        });
        let net = want.has("Local IP").then(|| s.spawn(local_ip));
        let storage = want.any(&["Packages", "Disk"]).then(|| s.spawn(|| (when(want.has("Packages"), packages), when(want.has("Disk"), disks))));

        let user = unix::user();
        let host = read("/proc/sys/kernel/hostname").unwrap_or_else(unix::hostname);
        // Android may forbid the file to apps; uname() tells the same.
        let kernel = read("/proc/sys/kernel/osrelease").or_else(unix::kernel_release).map(|r| format!("Linux {r}"));
        let uptime_secs = read("/proc/uptime").and_then(|s| s.split('.').next()?.parse().ok()).unwrap_or(0);
        let [theme, icons, font, cursor] = when(want.any(&["Theme", "Icons", "Font", "Cursor"]), unix::appearance);
        let (mem, swap) = when(want.any(&["Memory", "Swap"]), memory);

        let (shell, term) = procs.and_then(|h| h.join().ok()).unwrap_or_default();
        let wm = wm.and_then(|h| h.join().ok()).flatten();
        let (gpus, displays, cpu) = hardware.and_then(|h| h.join().ok()).unwrap_or_default();
        let ip = net.and_then(|h| h.join().ok()).flatten();
        let (packages, disks) = storage.and_then(|h| h.join().ok()).unwrap_or_default();

        let term_font = when(want.has("Terminal Font"), || term.as_deref().and_then(crate::termfont::detect));

        let mut lines = Vec::with_capacity(32);
        add(&mut lines, "OS", when(want.has("OS"), os));
        add(&mut lines, "Host", when(want.has("Host"), host_model));
        add(&mut lines, "Board", when(want.has("Board"), board));
        add(&mut lines, "BIOS", when(want.has("BIOS"), bios));
        add(&mut lines, "Kernel", kernel);
        lines.push(Line::uptime(uptime_secs));
        add(&mut lines, "Processes", when(want.has("Processes"), processes));
        add(&mut lines, "Packages", packages);
        add(&mut lines, "Shell", shell);
        lines.extend(displays);
        add(&mut lines, "DE", when(want.has("DE"), unix::desktop));
        add(&mut lines, "WM", wm);
        add(&mut lines, "Theme", theme);
        add(&mut lines, "Icons", icons);
        add(&mut lines, "Font", font);
        add(&mut lines, "Cursor", cursor);
        add(&mut lines, "Terminal", term);
        add(&mut lines, "Terminal Font", term_font);
        add(&mut lines, "CPU", cpu);
        lines.extend(gpus);
        lines.extend(mem);
        lines.extend(swap);
        lines.extend(disks);
        add(&mut lines, "Local IP", ip);
        add(&mut lines, "Battery", when(want.has("Battery"), battery));
        add(&mut lines, "Locale", locale());
        (user, host, lines, uptime_secs)
    })
}

// ---- ARM processors ----

/// Names the cores listed in an ARM `/proc/cpuinfo` from their "CPU implementer"
/// and "CPU part" fields. Chips that mix core types (big.LITTLE) list each one:
/// "ARM Cortex-A76 + Cortex-A55".
fn arm_cpu_name(info: &str) -> Option<String> {
    let hex = |v: &str| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok();
    let mut cores: Vec<(u32, u32)> = Vec::new();
    let mut maker = None;
    for line in info.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        match key.trim() {
            "CPU implementer" => maker = hex(value),
            "CPU part" => {
                if let (Some(m), Some(part)) = (maker, hex(value)) {
                    if !cores.contains(&(m, part)) {
                        cores.push((m, part));
                    }
                }
            }
            _ => {}
        }
    }
    let first = *cores.first()?;
    let maker_name = |m: u32| ARM_MAKERS.iter().find(|(id, _)| *id == m).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("0x{m:02x}"));
    let core_name = |(m, part): (u32, u32)| match ARM_CORES.iter().find(|(id, _)| m == 0x41 && *id == part) {
        Some((_, n)) => n.to_string(),
        None => format!("part 0x{part:03x}"),
    };
    // The maker is written once when every core comes from the same one.
    let same_maker = cores.iter().all(|&(m, _)| m == first.0);
    let names: Vec<String> = cores
        .iter()
        .enumerate()
        .map(|(n, &c)| if n == 0 || !same_maker { format!("{} {}", maker_name(c.0), core_name(c)) } else { core_name(c) })
        .collect();
    Some(names.join(" + "))
}

/// "CPU implementer" codes. Facts from ARM's documentation, as listed by the
/// Linux kernel (arch/arm64/include/asm/cputype.h) and util-linux (lscpu-arm.c).
const ARM_MAKERS: &[(u32, &str)] = &[
    (0x41, "ARM"),
    (0x42, "Broadcom"),
    (0x43, "Cavium"),
    (0x44, "DEC"),
    (0x46, "FUJITSU"),
    (0x48, "HiSilicon"),
    (0x49, "Infineon"),
    (0x4d, "Motorola/Freescale"),
    (0x4e, "NVIDIA"),
    (0x50, "APM"),
    (0x51, "Qualcomm"),
    (0x53, "Samsung"),
    (0x56, "Marvell"),
    (0x61, "Apple"),
    (0x66, "Faraday"),
    (0x69, "Intel"),
    (0x6d, "Microsoft"),
    (0x70, "Phytium"),
    (0xc0, "Ampere"),
];

/// "CPU part" codes of the 64-bit application cores ARM designs itself (maker 0x41).
/// Same sources as above; other makers' own designs are shown by part number.
const ARM_CORES: &[(u32, &str)] = &[
    (0xd01, "Cortex-A32"),
    (0xd02, "Cortex-A34"),
    (0xd03, "Cortex-A53"),
    (0xd04, "Cortex-A35"),
    (0xd05, "Cortex-A55"),
    (0xd06, "Cortex-A65"),
    (0xd07, "Cortex-A57"),
    (0xd08, "Cortex-A72"),
    (0xd09, "Cortex-A73"),
    (0xd0a, "Cortex-A75"),
    (0xd0b, "Cortex-A76"),
    (0xd0c, "Neoverse-N1"),
    (0xd0d, "Cortex-A77"),
    (0xd0e, "Cortex-A76AE"),
    (0xd40, "Neoverse-V1"),
    (0xd41, "Cortex-A78"),
    (0xd42, "Cortex-A78AE"),
    (0xd43, "Cortex-A65AE"),
    (0xd44, "Cortex-X1"),
    (0xd46, "Cortex-A510"),
    (0xd47, "Cortex-A710"),
    (0xd48, "Cortex-X2"),
    (0xd49, "Neoverse-N2"),
    (0xd4a, "Neoverse-E1"),
    (0xd4b, "Cortex-A78C"),
    (0xd4c, "Cortex-X1C"),
    (0xd4d, "Cortex-A715"),
    (0xd4e, "Cortex-X3"),
    (0xd4f, "Neoverse-V2"),
    (0xd80, "Cortex-A520"),
    (0xd81, "Cortex-A720"),
    (0xd82, "Cortex-X4"),
    (0xd83, "Neoverse-V3AE"),
    (0xd84, "Neoverse-V3"),
    (0xd85, "Cortex-X925"),
    (0xd87, "Cortex-A725"),
    (0xd88, "Cortex-A520AE"),
    (0xd89, "Cortex-A720AE"),
    (0xd8a, "C1-Nano"),
    (0xd8b, "C1-Pro"),
    (0xd8c, "C1-Ultra"),
    (0xd8e, "Neoverse-N3"),
    (0xd8f, "Cortex-A320"),
    (0xd90, "C1-Premium"),
];

#[cfg(test)]
mod tests {
    use super::arm_cpu_name;

    /// Raspberry Pi 5: four identical cores, and a "Model" line naming the board.
    const PI5: &str = "processor\t: 0\nBogoMIPS\t: 108.00\nFeatures\t: fp asimd evtstrm aes pmull sha1 sha2 crc32 atomics\nCPU implementer\t: 0x41\nCPU architecture: 8\nCPU variant\t: 0x4\nCPU part\t: 0xd0b\nCPU revision\t: 1\n\nprocessor\t: 1\nCPU implementer\t: 0x41\nCPU part\t: 0xd0b\n\nprocessor\t: 2\nCPU implementer\t: 0x41\nCPU part\t: 0xd0b\n\nprocessor\t: 3\nCPU implementer\t: 0x41\nCPU part\t: 0xd0b\n\nRevision\t: d04170\nModel\t\t: Raspberry Pi 5 Model B Rev 1.0\n";

    #[test]
    fn raspberry_pi_5_names_the_cores_not_the_board() {
        assert_eq!(arm_cpu_name(PI5).as_deref(), Some("ARM Cortex-A76"));
    }

    #[test]
    fn big_little_lists_each_core_type_once() {
        let rk3588 = "processor : 0\nCPU implementer : 0x41\nCPU part : 0xd05\nprocessor : 1\nCPU implementer : 0x41\nCPU part : 0xd05\nprocessor : 4\nCPU implementer : 0x41\nCPU part : 0xd0b\n";
        assert_eq!(arm_cpu_name(rk3588).as_deref(), Some("ARM Cortex-A55 + Cortex-A76"));
    }

    #[test]
    fn other_makers_show_their_part_number() {
        let ampere = "processor : 0\nCPU implementer : 0xc0\nCPU part : 0xac3\n";
        assert_eq!(arm_cpu_name(ampere).as_deref(), Some("Ampere part 0xac3"));
    }

    #[test]
    fn mixed_makers_name_each_one() {
        let mixed = "CPU implementer : 0x41\nCPU part : 0xd0b\nCPU implementer : 0x51\nCPU part : 0x001\n";
        assert_eq!(arm_cpu_name(mixed).as_deref(), Some("ARM Cortex-A76 + Qualcomm part 0x001"));
    }

    #[test]
    fn x86_cpuinfo_is_not_mistaken_for_arm() {
        let x86 = "processor\t: 0\nvendor_id\t: GenuineIntel\nmodel name\t: Intel(R) Xeon(R) Processor\n";
        assert_eq!(arm_cpu_name(x86), None);
    }
}
