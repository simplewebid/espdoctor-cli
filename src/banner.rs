use std::{
    env,
    io::{self, IsTerminal},
};
pub fn paint(s: &str, color: &str, tty: bool) -> String {
    if tty
        && COLOR.load(std::sync::atomic::Ordering::Relaxed)
        && env::var_os("NO_COLOR").is_none()
        && env::var("TERM").as_deref() != Ok("dumb")
    {
        format!("\x1b[{color}m{s}\x1b[0m")
    } else {
        s.into()
    }
}
pub fn label(s: &str, color: &str) -> String {
    paint(s, color, io::stdout().is_terminal())
}
pub fn warn(s: &str) {
    eprintln!("{}", paint(s, "33", io::stderr().is_terminal()));
}
pub static COLOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
#[cfg(unix)]
fn wide() -> bool {
    if !io::stdout().is_terminal() {
        return false;
    }
    let mut size = nix::libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    unsafe { nix::libc::ioctl(1, nix::libc::TIOCGWINSZ, &mut size) == 0 && fits(size.ws_col) }
}
#[cfg(windows)]
fn wide() -> bool {
    io::stdout().is_terminal()
}
const ART: &str = "███████╗███████╗██████╗ ██████╗  ██████╗  ██████╗████████╗ ██████╗ ██████╗
██╔════╝██╔════╝██╔══██╗██╔══██╗██╔═══██╗██╔════╝╚══██╔══╝██╔═══██╗██╔══██╗
█████╗  ███████╗██████╔╝██║  ██║██║   ██║██║        ██║   ██║   ██║██████╔╝
██╔══╝  ╚════██║██╔═══╝ ██║  ██║██║   ██║██║        ██║   ██║   ██║██╔══██╗
███████╗███████║██║     ██████╔╝╚██████╔╝╚██████╗   ██║   ╚██████╔╝██║  ██║
╚══════╝╚══════╝╚═╝     ╚═════╝  ╚═════╝  ╚═════╝   ╚═╝    ╚═════╝ ╚═╝  ╚═╝";
#[cfg(any(unix, test))]
fn fits(cols: u16) -> bool {
    ART.lines().all(|l| l.chars().count() <= usize::from(cols))
}
pub fn show() {
    if wide() {
        println!("{}", label(ART, "38;5;42"));
    }
    println!(
        "{}\n{}\n\nDeveloper : Afriansyah\nGitHub    : github.com/simplewebid\nWebsite   : afriansyah.me\nEngine    : Native Rust / Offline",
        label(concat!("ESPDOCTOR v", env!("CARGO_PKG_VERSION")), "38;5;42"),
        label("Embedded Systems Diagnostic Toolkit", "36")
    );
}
pub fn safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c == ' ' || c.is_ascii_graphic() {
                c
            } else {
                '�'
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn narrow_banner() {
        assert!(!fits(40));
        assert!(fits(80));
        assert_eq!(ART.lines().count(), 6)
    }
}
