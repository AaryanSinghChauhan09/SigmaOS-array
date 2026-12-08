#![forbid(unsafe_code)]
use array::*;
use std::path::Path;

fn main() {
    let mdstat = std::fs::read_to_string("/proc/mdstat").unwrap_or_default();
    let arrays = parse_mdstat(&mdstat);
    println!("md arrays: {}", arrays.len());
    if let Ok(scan) = std::process::Command::new("mdadm")
        .args(["--detail", "--scan"])
        .output()
    {
        if scan.status.success() {
            let s = parse_mdadm_scan(&String::from_utf8_lossy(&scan.stdout));
            println!("mdadm scan entries: {}", s.len());
        }
    }
    for a in &arrays {
        println!(
            "  {} {} members={:?} states={:?} blocks={:?} resync={:?}",
            a.name, a.level, a.members, a.member_states, a.blocks, a.resync_pct
        );
    }
    for f in findings(&arrays) {
        println!("finding: {f}");
    }
    // sysfs cross-check
    for a in &arrays {
        if Path::new(&format!("/sys/block/{}/md", a.name)).exists() {
            println!(
                "  sysfs {} level={:?} degraded={:?} raid_disks={:?}",
                a.name,
                sysfs_level(&a.name),
                sysfs_degraded(&a.name),
                sysfs_raid_disks(&a.name)
            );
        }
    }
}
