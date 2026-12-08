#![forbid(unsafe_code)]
//! SigmaOS-array — software RAID (mdadm) inventory.
//!
//! Parses /proc/mdstat, /sys/block/md*/ attributes, and
//! `mdadm --detail --scan` output; reports arrays, levels,
//! member health, resync progress, and degraded states.

/// One md array.
#[derive(Debug, Clone, PartialEq)]
pub struct MdArray {
    pub name: String,             // md0
    pub level: String,            // raid1, raid5...
    pub members: Vec<String>,     // sdX1 etc (in order)
    pub member_states: Vec<char>, // 'U' up, '_' down, etc from [UU_]
    pub resync_pct: Option<f32>,
    pub resync_direction: Option<String>, // "resync"/"recover"/"reshape"
    pub blocks: Option<u64>,
    pub bitmap: Option<String>,
}

impl MdArray {
    pub fn total(&self) -> usize {
        self.members.len()
    }
    pub fn up(&self) -> usize {
        self.member_states.iter().filter(|&&c| c == 'U').count()
    }
    pub fn degraded(&self) -> bool {
        self.up() < self.total()
    }
    pub fn active(&self) -> bool {
        self.resync_pct.is_none()
    }
}

/// Parse one mdstat block (the lines after the header).
/// Handles forms:
///   md0 : active raid1 nvme0n1p3[0] sda1[1]
///         488245248 blocks super 1.2 [2/2] [UU]
///         [====>...............]  resync = 20.0% (97648640/488252928) finish=12.3min
pub fn parse_mdstat(text: &str) -> Vec<MdArray> {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let t = line.trim_end();
        if !t.starts_with("md") {
            continue;
        }
        // "md0 : active raid1 dev[0] dev2[1]"
        let Some(colon) = t.find(':') else { continue };
        let name = t[..colon].trim().to_string();
        let rest = &t[colon + 1..];
        let toks: Vec<&str> = rest.split_whitespace().collect();
        // find "active" then level token
        let mut level = String::new();
        let mut members = Vec::new();
        let mut member_states = Vec::new();
        let mut resync_pct = None;
        let mut resync_dir = None;
        let mut blocks = None;
        let mut i = 0;
        while i < toks.len() {
            match toks[i] {
                "active" => {
                    // next token is level (raidN or linear)
                    if i + 1 < toks.len() {
                        level = toks[i + 1].to_string();
                        i += 1;
                    }
                }
                "inactive" | "broken" => {
                    level = toks[i].to_string();
                }
                tok if tok.starts_with('[')
                    && tok.ends_with(']')
                    && tok.len() >= 3
                    && tok[1..tok.len() - 1].chars().all(|c| "UU_FS".contains(c)) =>
                {
                    member_states = tok[1..tok.len() - 1].chars().collect();
                }
                tok if tok.contains('[') && tok.ends_with(']') => {
                    // member like nvme0n1p3[0] — prefix non-empty, index numeric
                    let (dev, idx) = tok.split_once('[').unwrap();
                    let idx = idx.trim_end_matches(']');
                    if !dev.is_empty() && !idx.is_empty() && idx.chars().all(|c| c.is_ascii_digit())
                    {
                        members.push(dev.to_string());
                    }
                }
                tok if tok.ends_with('%') && tok.contains('=') => {
                    // "resync" "=" "20.0%" appears as separate tokens
                }
                _ => {}
            }
            i += 1;
        }
        // continuation lines: blocks line and resync line
        while let Some(&next) = lines.peek() {
            let n = next.trim();
            if n.is_empty() {
                lines.next();
                continue;
            }
            if n.starts_with("md") {
                break;
            }
            // "488245248 blocks super 1.2 [2/2] [UU]"
            if let Some(b) = n.split_whitespace().next() {
                if b.chars().all(|c| c.is_ascii_digit()) && n.contains("blocks") {
                    blocks = b.parse().ok();
                }
            }
            if n.contains("blocks super") {
                // member states bracket at end
                if let Some(br) = n.rfind('[') {
                    let inner = &n[br + 1..n.len() - 1];
                    if !inner.is_empty()
                        && inner
                            .chars()
                            .all(|c| "UU_".contains(c) || c == 'F' || c == 'S')
                    {
                        member_states = inner.chars().collect();
                    }
                }
            }
            // resync line: "[====>....]  resync = 20.0% (...) finish=..."
            if n.contains("resync")
                || n.contains("recover")
                || n.contains("reshape")
                || n.contains("check")
            {
                resync_dir = n
                    .split_whitespace()
                    .find(|t| ["resync", "recover", "reshape", "check"].contains(t))
                    .map(str::to_string);
                // find "NN.N%"
                for tok in n.split_whitespace() {
                    if tok.ends_with('%')
                        && tok[..tok.len() - 1]
                            .chars()
                            .all(|c| c.is_ascii_digit() || c == '.')
                    {
                        resync_pct = tok[..tok.len() - 1].parse().ok();
                    }
                }
            }
            lines.next();
        }
        out.push(MdArray {
            name,
            level,
            members,
            member_states,
            resync_pct,
            resync_direction: resync_dir,
            blocks,
            bitmap: None,
        });
    }
    out
}

/// Parse `mdadm --detail --scan` lines: /dev/md0 : active raid1 ...
pub fn parse_mdadm_scan(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.contains(": active"))
        .map(str::to_string)
        .collect()
}

/// sysfs helpers.
pub fn sysfs_level(dev: &str) -> Option<String> {
    std::fs::read_to_string(format!("/sys/block/{dev}/md/level"))
        .ok()
        .map(|s| s.trim().to_string())
}
pub fn sysfs_degraded(dev: &str) -> Option<bool> {
    std::fs::read_to_string(format!("/sys/block/{dev}/md/degraded"))
        .ok()
        .map(|s| s.trim() != "0")
}
pub fn sysfs_raid_disks(dev: &str) -> Option<usize> {
    std::fs::read_to_string(format!("/sys/block/{dev}/md/raid_disks"))
        .ok()
        .map(|s| s.trim().parse().unwrap_or(0))
}

/// Findings across arrays.
pub fn findings(arrays: &[MdArray]) -> Vec<String> {
    let mut f = Vec::new();
    for a in arrays {
        if a.degraded() {
            f.push(format!(
                "{} DEGRADED: {}/{} members up ({})",
                a.name,
                a.up(),
                a.total(),
                a.level
            ));
        }
        if let Some(p) = a.resync_pct {
            f.push(format!(
                "{} {} in progress: {:.1}%",
                a.name,
                a.resync_direction.as_deref().unwrap_or("sync"),
                p
            ));
        }
        if a.members.len() < 2
            && a.level.starts_with("raid")
            && a.level != "raid0"
            && a.level != "linear"
        {
            f.push(format!(
                "{} {} has only {} member — no redundancy",
                a.name,
                a.level,
                a.members.len()
            ));
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic() {
        let t = "Personalities : [raid0] [raid1]\n\nmd0 : active raid1 nvme0n1p3[0] sda1[1]\n      488245248 blocks super 1.2 [2/2] [UU]\n      bitmap: 3/4 pages [12KB], 65536KB chunk\n\nunused devices: <none>\n";
        let v = parse_mdstat(t);
        assert_eq!(v.len(), 1);
        let a = &v[0];
        assert_eq!(a.name, "md0");
        assert_eq!(a.level, "raid1");
        assert_eq!(a.members.len(), 2);
        assert_eq!(a.member_states, vec!['U', 'U']);
        assert!(!a.degraded());
        assert_eq!(a.blocks, Some(488245248));
    }

    #[test]
    fn parse_resync() {
        let t = "md1 : active raid5 nvme0n1p4[0] sda2[1] sdb1[2]\n      976490000 blocks super 1.2 level 5, 512k chunk, algorithm 2 [3/3] [UUU]\n      [=========>...........]  resync = 40.0% (390596000/976490000) finish=10.0min\n";
        let v = parse_mdstat(t);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].resync_pct, Some(40.0));
        assert_eq!(v[0].resync_direction.as_deref(), Some("resync"));
    }

    #[test]
    fn degraded_detected() {
        let t = "md2 : active raid1 sda1[0]\n      1000 blocks [1/2] [U_]\n";
        let v = parse_mdstat(t);
        assert!(v[0].degraded());
        assert!(findings(&v).iter().any(|f| f.contains("DEGRADED")));
    }

    #[test]
    fn mdadm_scan() {
        let t = "/dev/md0 : active raid1 nvme0n1p3[0] sda1[1]\n";
        assert_eq!(parse_mdadm_scan(t).len(), 1);
    }
}
