use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default)]
pub struct CommandResult {
    pub exit_code: Option<i32>,
    pub output: String,
    pub timed_out: bool,
}

#[derive(Debug, Default, Clone)]
pub struct AnalyzerOutput {
    pub error_lines: Vec<String>,
    pub port: Option<u16>,
}

pub struct OutputAnalyzer {
    buf: String,
    error_re: Regex,
    port_re: Regex,
    listening_re: Regex,
}

impl Default for OutputAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputAnalyzer {
    pub fn new() -> Self {
        // NOTE: single compiled regex set; called once per process.
        static ERR: OnceLock<Regex> = OnceLock::new();
        static PORT: OnceLock<Regex> = OnceLock::new();
        static LISTEN: OnceLock<Regex> = OnceLock::new();
        let error_re = ERR
            .get_or_init(|| {
                Regex::new(r"(?i)(error TS\d+|error\[E\d+\]|Error:|FAILED|panicked at)").unwrap()
            })
            .clone();
        let port_re = PORT
            .get_or_init(|| Regex::new(r"(?:localhost|127\.0\.0\.1):(\d{2,5})").unwrap())
            .clone();
        let listening_re = LISTEN
            .get_or_init(|| Regex::new(r"(?i)(?:listening|Local:).*:(\d{2,5})").unwrap())
            .clone();
        Self {
            buf: String::new(),
            error_re,
            port_re,
            listening_re,
        }
    }

    pub fn feed(&mut self, chunk: &str) -> AnalyzerOutput {
        self.buf.push_str(chunk);
        let mut out = AnalyzerOutput::default();
        // Process complete lines.
        while let Some(idx) = self.buf.find('\n') {
            let line = self.buf[..idx].to_string();
            self.buf.drain(..=idx);
            if self.error_re.is_match(&line) {
                out.error_lines.push(line.clone());
            }
            if let Some(cap) = self.port_re.captures(&line) {
                if let Some(m) = cap.get(1) {
                    if let Ok(p) = m.as_str().parse::<u16>() {
                        out.port = Some(p);
                    }
                }
            }
            if let Some(cap) = self.listening_re.captures(&line) {
                if let Some(m) = cap.get(1) {
                    if let Ok(p) = m.as_str().parse::<u16>() {
                        out.port = Some(p);
                    }
                }
            }
        }
        out
    }
}
