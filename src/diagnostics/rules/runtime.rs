use crate::diagnostics::models::{Finding, State};
pub fn match_line(s: &str) -> Option<Finding> {
    let patterns: &[(&[&str], _, _, _, _)] = &[
        (
            &["brownout detector was triggered"],
            "runtime.brownout",
            "Brownout reported",
            "Supply dip or detector event; voltage not measured.",
            "Review power connections; verify voltage with a suitable instrument if needed.",
        ),
        (
            &[
                "task watchdog got triggered",
                "interrupt wdt timeout",
                "watchdog timeout",
                "watchdog triggered",
            ],
            "runtime.watchdog",
            "Watchdog timeout reported",
            "Firmware may not have serviced the watchdog in time.",
            "Inspect preceding task and timing logs.",
        ),
        (
            &[
                "guru meditation error",
                "panic'ed",
                "kernel panic",
                "panic:",
            ],
            "runtime.panic",
            "Firmware panic reported",
            "Runtime exception or explicit panic.",
            "Review the panic reason and backtrace with the matching firmware build.",
        ),
        (
            &[
                "heap allocation failed",
                "malloc failed",
                "failed to allocate memory",
            ],
            "runtime.heap",
            "Memory allocation failed",
            "Requested allocation could not be fulfilled.",
            "Check allocation size and available heap in firmware diagnostics.",
        ),
        (
            &[
                "flash initialization failed",
                "flash init failed",
                "invalid header:",
            ],
            "boot.flash",
            "Flash startup or header error reported",
            "Firmware reports a startup or image-read error.",
            "Check boot mode and expected image configuration; do not erase the board.",
        ),
    ];
    for (keys, id, title, cause, action) in patterns {
        if keys.iter().any(|k| s.contains(k)) {
            return Some(Finding::log(
                id,
                "Runtime",
                State::Warning,
                title,
                cause,
                action,
            ));
        }
    }
    None
}
