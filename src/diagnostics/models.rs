use std::time::{SystemTime, UNIX_EPOCH};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Pass,
    Fail,
    Warning,
    Unknown,
    NotTested,
}
impl State {
    pub fn style(self) -> (&'static str, &'static str) {
        match self {
            Self::Pass => ("PASS", "38;5;42"),
            Self::Fail => ("FAIL", "31"),
            Self::Warning => ("WARNING", "33"),
            Self::Unknown => ("UNKNOWN", "90"),
            Self::NotTested => ("NOT TESTED", "90"),
        }
    }
    pub fn severity(self) -> &'static str {
        match self {
            Self::Fail => "error",
            Self::Warning => "warning",
            _ => "info",
        }
    }
}
#[derive(Debug)]
pub struct Finding {
    pub id: &'static str,
    pub category: &'static str,
    pub status: State,
    pub title: &'static str,
    pub evidence: String,
    pub causes: &'static str,
    pub actions: &'static str,
    pub strength: &'static str,
    pub source: &'static str,
    pub count: u64,
}
impl Finding {
    pub fn log(
        id: &'static str,
        category: &'static str,
        status: State,
        title: &'static str,
        causes: &'static str,
        actions: &'static str,
    ) -> Self {
        Self {
            id,
            category,
            status,
            title,
            evidence: String::new(),
            causes,
            actions,
            strength: "Direct message; physical cause not confirmed",
            source: "Firmware log",
            count: 1,
        }
    }
}
#[derive(Default, Debug, PartialEq)]
pub struct Quality {
    pub pre_bytes: u64,
    pub valid: u64,
    pub invalid: u64,
    pub partial: u64,
    pub controls: u64,
    pub recognized: u64,
    pub unclassified: u64,
    pub preview: Vec<u8>,
}
#[derive(Debug)]
pub struct Report {
    pub scenario: Option<String>,
    pub profile: Option<String>,
    pub active_version: Option<String>,
    pub sections: Vec<(&'static str, String)>,
    pub quality: Option<Quality>,
    pub boot_info: Vec<(String, u64)>,
    pub notes: Vec<String>,
    pub verbose: bool,
    pub created_ms: u128,
    pub source: &'static str,
    pub port: Option<String>,
    pub usb: Option<String>,
    pub chip: Option<String>,
    pub families: Vec<&'static str>,
    pub bytes: u64,
    pub elapsed_ms: Option<u128>,
    pub baud: Option<u32>,
    pub findings: Vec<Finding>,
    pub unknown: Vec<(String, u64)>,
    pub omitted: u64,
    pub omitted_findings: u64,
}
impl Report {
    pub fn new(source: &'static str) -> Self {
        Self {
            scenario: None,
            profile: None,
            active_version: None,
            sections: vec![],
            quality: None,
            boot_info: vec![],
            notes: vec![],
            verbose: false,
            created_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            source,
            port: None,
            usb: None,
            chip: None,
            families: vec![],
            bytes: 0,
            elapsed_ms: None,
            baud: None,
            findings: vec![],
            unknown: vec![],
            omitted: 0,
            omitted_findings: 0,
        }
    }
    pub fn add(&mut self, f: Finding) {
        if let Some(old) = self
            .findings
            .iter_mut()
            .find(|o| o.id == f.id && o.evidence == f.evidence)
        {
            old.count += 1
        } else if self.findings.len() < 128 || f.category == "Host" {
            self.findings.push(f)
        } else {
            self.omitted_findings += 1
        }
    }
    pub fn unclassified(&mut self, s: &str) {
        if let Some((_, n)) = self.unknown.iter_mut().find(|(v, _)| v == s) {
            *n += 1
        } else if self.unknown.len() < 64 {
            self.unknown.push((s.into(), 1))
        } else {
            self.omitted += 1
        }
    }
    pub fn main_issue(&self) -> Option<&Finding> {
        [State::Fail, State::Warning]
            .into_iter()
            .find_map(|s| self.findings.iter().find(|f| f.status == s))
    }
    pub fn count(&self, s: State) -> usize {
        self.findings.iter().filter(|f| f.status == s).count()
    }
}
