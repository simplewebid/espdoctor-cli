use crate::error::{Result, err};
struct Adapter {
    key: &'static str,
    scope: &'static str,
    tool: Option<&'static str>,
}
const ADAPTERS: &[Adapter] = &[
    Adapter {
        key: "virtual",
        scope: "Available: deterministic offline recording generator",
        tool: None,
    },
    Adapter {
        key: "sigrok",
        scope: "External USB logic analyzer: compatibility NOT TESTED; no capture backend enabled",
        tool: Some("sigrok-cli"),
    },
    Adapter {
        key: "agent",
        scope: "Existing diagnostic agent: limited GPIO snapshots, not a waveform capture adapter; connection NOT TESTED",
        tool: None,
    },
    Adapter {
        key: "companion",
        scope: "Design only; firmware NOT INSTALLED, electrical validation NOT TESTED",
        tool: None,
    },
];
pub fn status(op: &str, selected: Option<&str>) -> Result<String> {
    if !matches!(op, "doctor" | "list" | "capabilities") {
        return err("probe list|doctor|capabilities [--adapter NAME]");
    };
    let mut lines = vec![];
    for a in ADAPTERS
        .iter()
        .filter(|a| selected.is_none_or(|s| s == a.key))
    {
        let mut row = format!("{}: {}", a.key, a.scope);
        if let Some(tool) = a.tool {
            let found = std::env::var_os("PATH").is_some_and(|p| {
                std::env::split_paths(&p)
                    .filter(|d| d.is_absolute())
                    .map(|d| d.join(tool))
                    .any(|f| {
                        f.is_file() && {
                            #[cfg(unix)]
                            {
                                nix::unistd::access(&f, nix::unistd::AccessFlags::X_OK).is_ok()
                            }
                            #[cfg(windows)]
                            {
                                f.is_file()
                            }
                        }
                    })
            });
            row += if found {
                "; sigrok-cli found (not run)"
            } else {
                "; sigrok-cli NOT INSTALLED on PATH"
            }
        }
        lines.push(row);
    }
    if lines.is_empty() {
        return err("Unknown adapter");
    };
    lines.push(
        "Adapter inventory only. USB instruments were not enumerated, opened or controlled.".into(),
    );
    Ok(lines.join("\n"))
}
