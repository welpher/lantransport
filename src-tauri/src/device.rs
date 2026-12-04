//! The computer name a share page falls back to when no title is set.

use std::sync::OnceLock;

/// The OS's user-facing computer name, cached for the life of the process.
pub fn name() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| clean(raw().as_deref().unwrap_or_default()))
}

#[cfg(target_os = "macos")]
fn raw() -> Option<String> {
    let output = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()?;
    if output.status.success() {
        return Some(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    hostname()
}

#[cfg(target_os = "windows")]
fn raw() -> Option<String> {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(hostname)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn raw() -> Option<String> {
    hostname()
}

fn hostname() -> Option<String> {
    let output = std::process::Command::new("hostname").output().ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        None
    }
}

/// Trim the newline, drop an mDNS suffix, and keep the name title-sized.
/// `LanTransport` is the last resort so the page always has a subject.
pub fn clean(raw: &str) -> String {
    let mut name = raw.trim().trim_end_matches('.');
    if let Some(suffix) = name.get(name.len().saturating_sub(6)..)
        && suffix.eq_ignore_ascii_case(".local")
    {
        name = name[..name.len() - 6].trim_end_matches('.');
    }
    let name: String = name.trim().chars().take(40).collect();
    if name.is_empty() {
        "LanTransport".into()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn cleans_computer_names() {
        assert_eq!(clean("  MacBook Pro\n"), "MacBook Pro");
        assert_eq!(clean("zhangs-mac.local"), "zhangs-mac");
        assert_eq!(clean("box.local."), "box");
        assert_eq!(clean("   "), "LanTransport");
        assert_eq!(clean(&"x".repeat(60)).chars().count(), 40);
    }
}
