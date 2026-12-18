//! Small helpers that must behave exactly like their Python counterparts in `bin/gsp`.
use indexmap::IndexMap;
use std::path::{Component, Path, PathBuf};

/// `${VAR}` from `env` (missing = empty), then `~` -> home, like `expand()` in bin/gsp.
pub fn expand(s: &str, env: &IndexMap<String, String>) -> String {
    let re = regex::Regex::new(r"\$\{(\w+)\}").unwrap();
    let s = re.replace_all(s, |c: &regex::Captures| env.get(&c[1]).cloned().unwrap_or_default());
    expand_user(&s)
}

pub fn expand_user(s: &str) -> String {
    if s == "~" || s.starts_with("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return format!("{}{}", h.to_string_lossy(), &s[1..]);
        }
    }
    s.to_string()
}

/// Python `shlex.quote`.
pub fn shlex_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".into();
    }
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c)) {
        return s.into();
    }
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// Python `repr(float)`, so float params reach entries exactly as with bin/gsp.
pub fn py_float(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // shortest round-trip digits, then Python's choice between fixed and exponent notation
    let e = format!("{:e}", x); // e.g. "1.5e-5", "3e4"
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    if (-4..16).contains(&exp) {
        let s = format!("{}", x);
        if s.contains('.') {
            s
        } else {
            format!("{s}.0")
        }
    } else {
        format!("{mant}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// Python `Path(p).resolve()` (non-strict): absolute, symlinks of the existing part followed,
/// `.`/`..` normalised, a missing tail kept as is.
pub fn resolve(p: impl AsRef<Path>) -> PathBuf {
    let p = p.as_ref();
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
    let mut out = PathBuf::new();
    let mut existing = true;
    for c in abs.components() {
        match c {
            Component::RootDir | Component::Prefix(_) => out.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(n) => {
                out.push(n);
                if existing {
                    match std::fs::canonicalize(&out) {
                        Ok(c) => out = c,
                        Err(_) => existing = false,
                    }
                }
            }
        }
    }
    out
}

pub fn now_iso() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// JSON with 1-space indent (as `json.dumps(indent=1)`), written atomically (temp + rename).
pub fn write_json(path: &Path, v: &serde_json::Value) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    serde::Serialize::serialize(v, &mut ser).map_err(std::io::Error::other)?;
    buf.push(b'\n');
    let tmp = path.with_file_name(format!("{}.tmp", path.file_name().unwrap().to_string_lossy()));
    std::fs::write(&tmp, buf)?;
    std::fs::rename(&tmp, path)
}

pub fn hostname() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: buf is valid for its length; gethostname NUL-terminates on success.
    let r = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    if r != 0 {
        return String::new();
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

/// First GPU name from nvidia-smi ("" if none).
pub fn gpu_name() -> String {
    GpuInfo::parse(&gpu_query()).name
}

/// `<name>, <memory MiB>, <compute cap>` of the first GPU (`GSP_GPU` overrides), "" if none.
/// Queried once per process.
pub fn gpu_query() -> String {
    if let Ok(g) = std::env::var("GSP_GPU") {
        return g;
    }
    static Q: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    Q.get_or_init(|| {
        std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=name,memory.total,compute_cap", "--format=csv,noheader,nounits"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().to_string()))
            .unwrap_or_default()
    })
    .clone()
}

/// A `gpu_query()` line taken apart; a bare GPU name is fine too (no memory, no arch).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpuInfo {
    pub name: String,
    pub vram_mib: Option<u64>,
    /// compute capability, e.g. "8.9" (= TORCH_CUDA_ARCH_LIST)
    pub arch: Option<String>,
}

impl GpuInfo {
    pub fn parse(line: &str) -> GpuInfo {
        let parts: Vec<&str> = line.split(", ").collect();
        if parts.len() >= 3 {
            let (v, a) = (parts[parts.len() - 2].trim(), parts[parts.len() - 1].trim());
            let arch_ok = a
                .split_once('.')
                .is_some_and(|(x, y)| !x.is_empty() && !y.is_empty() && x.chars().all(|c| c.is_ascii_digit()) && y.chars().all(|c| c.is_ascii_digit()));
            if let (Ok(v), true) = (v.parse::<u64>(), arch_ok) {
                return GpuInfo { name: parts[..parts.len() - 2].join(", "), vram_mib: Some(v), arch: Some(a.to_string()) };
            }
        }
        GpuInfo { name: line.to_string(), vram_mib: None, arch: None }
    }
}

/// Is `pid` a live process on this machine?
pub fn pid_alive(pid: i64) -> bool {
    if pid <= 0 {
        return false;
    }
    // SAFETY: signal 0 only checks existence/permission.
    let r = unsafe { libc::kill(pid as libc::pid_t, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Strip ANSI escape sequences (colours, cursor moves) as the runner does before matching.
pub fn strip_ansi(s: &str) -> String {
    let re = regex::Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap();
    re.replace_all(s, "").into_owned()
}

/// Find the repo root: `GSP_ROOT`, else the first ancestor of `start` with `modules/` and `pipelines/`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    if let Some(r) = std::env::var_os("GSP_ROOT") {
        return Some(PathBuf::from(r));
    }
    start.ancestors().find(|d| d.join("modules").is_dir() && d.join("pipelines").is_dir()).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_like_python() {
        for (x, s) in [
            (30000.0, "30000.0"),
            (0.0001, "0.0001"),
            (1e-5, "1e-05"),
            (0.5, "0.5"),
            (1e16, "1e+16"),
            (123456.789, "123456.789"),
            (-2.5, "-2.5"),
            (0.00015, "0.00015"),
        ] {
            assert_eq!(py_float(x), s, "{x}");
        }
    }

    #[test]
    fn quote_like_shlex() {
        assert_eq!(shlex_quote("/a/b.py"), "/a/b.py");
        assert_eq!(shlex_quote("a b"), "'a b'");
        assert_eq!(shlex_quote("it's"), "'it'\"'\"'s'");
    }
}
