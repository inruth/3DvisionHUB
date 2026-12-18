//! Reading runs back from disk: `data/out/*/run.json` + each node's status file.
use crate::util::{hostname, pid_alive};
use serde_json::Value as J;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct RunSummary {
    pub dir: PathBuf,
    pub name: String,
    /// run.json state, or "interrupted" if it says running but the runner is gone
    pub state: String,
    pub started: String,
    pub pipeline: String,
    pub mtime: SystemTime,
}

#[derive(Debug, Clone)]
pub struct RunDetail {
    pub dir: PathBuf,
    pub record: J,
    pub state: String,
    /// per node: (record entry, status.json if present)
    pub nodes: Vec<(J, Option<J>)>,
}

fn read_json(p: &Path) -> Option<J> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

/// `running` in the file but the runner process is gone (on this host) -> `interrupted`.
pub fn effective_state(record: &J) -> String {
    let state = record.get("state").and_then(J::as_str).unwrap_or("?").to_string();
    if state == "running" && record.get("host").and_then(J::as_str) == Some(hostname().as_str()) {
        if let Some(pid) = record.get("pid").and_then(J::as_i64) {
            if !pid_alive(pid) {
                return "interrupted".into();
            }
        }
    }
    state
}

/// All runs with a run.json, newest first.
pub fn list(root: &Path) -> Vec<RunSummary> {
    let mut v = Vec::new();
    let Ok(d) = std::fs::read_dir(root.join("data/out")) else { return v };
    for e in d.flatten() {
        let rj = e.path().join("run.json");
        let Ok(meta) = std::fs::metadata(&rj) else { continue };
        let Some(rec) = read_json(&rj) else { continue };
        v.push(RunSummary {
            dir: e.path(),
            name: rec.get("name").and_then(J::as_str).unwrap_or_default().to_string(),
            state: effective_state(&rec),
            started: rec.get("started").and_then(J::as_str).unwrap_or_default().to_string(),
            pipeline: rec.pointer("/pipeline/path").and_then(J::as_str).unwrap_or_default().to_string(),
            mtime: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        });
    }
    v.sort_by(|a, b| b.started.cmp(&a.started).then(b.mtime.cmp(&a.mtime)));
    v
}

pub fn detail(dir: &Path) -> Option<RunDetail> {
    let record = read_json(&dir.join("run.json"))?;
    let nodes = record
        .get("nodes")
        .and_then(J::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|n| {
            let st = n.get("status").and_then(J::as_str).and_then(|s| read_json(&dir.join(s)));
            (n, st)
        })
        .collect();
    Some(RunDetail { dir: dir.to_path_buf(), state: effective_state(&record), record, nodes })
}

/// Last `max_bytes` of a text file, starting at a line boundary.
pub fn tail(path: &Path, max_bytes: u64) -> String {
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(max_bytes);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let s = String::from_utf8_lossy(&buf).into_owned();
    if start > 0 {
        s.split_once('\n').map(|(_, r)| r.to_string()).unwrap_or(s)
    } else {
        s
    }
}

/// Stop a run: SIGTERM to its runner (which stops the entry group cleanly). If the runner is
/// gone but an entry still runs, SIGTERM that entry's process group directly.
pub fn stop(detail: &RunDetail) -> Result<String, String> {
    let pid = detail.record.get("pid").and_then(J::as_i64).unwrap_or(0);
    if detail.state == "running" && pid_alive(pid) {
        // SAFETY: plain syscall.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
        return Ok(format!("sent SIGTERM to runner {pid}"));
    }
    for (_, st) in &detail.nodes {
        if let Some(st) = st {
            if st.get("state").and_then(J::as_str) == Some("running") {
                if let Some(epid) = st.get("pid").and_then(J::as_i64) {
                    if pid_alive(epid) {
                        unsafe { libc::killpg(epid as libc::pid_t, libc::SIGTERM) };
                        return Ok(format!("runner gone; sent SIGTERM to entry group {epid}"));
                    }
                }
            }
        }
    }
    Err("nothing running".into())
}

/// Every numeric metric of a run, keyed `node.metric`, in node order (from the nodes' status files).
pub fn metrics(d: &RunDetail) -> indexmap::IndexMap<String, f64> {
    let mut m = indexmap::IndexMap::new();
    for (n, st) in &d.nodes {
        let id = n.get("id").and_then(J::as_str).unwrap_or("?");
        if let Some(o) = st.as_ref().and_then(|s| s.get("metrics")).and_then(J::as_object) {
            for (k, v) in o {
                if let Some(x) = v.as_f64() {
                    m.insert(format!("{id}.{k}"), x);
                }
            }
        }
    }
    m
}

/// Which way a metric is better, for highlighting the best run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Better {
    Higher,
    Lower,
    /// informational (counts, fractions to read, not to rank)
    Neither,
}

/// Rows of the run comparison: (group, label, `node.metric`, better). Rows no compared run has
/// are hidden, so this fits every pipeline that names its nodes eval / train / ...
pub const HEADLINE: &[(&str, &str, &str, Better)] = &[
    ("Held-out views", "PSNR", "eval.psnr", Better::Higher),
    ("Held-out views", "PSNR colour-corrected", "eval.psnr_cc", Better::Higher),
    ("Held-out views", "PSNR worst 5 %", "eval.psnr_p5", Better::Higher),
    ("Held-out views", "SSIM", "eval.ssim", Better::Higher),
    ("Held-out views", "LPIPS", "eval.lpips", Better::Lower),
    ("Training views (Diagnostics)", "PSNR", "fiteval.psnr", Better::Higher),
    ("Training views (Diagnostics)", "PSNR colour-corrected", "fiteval.psnr_cc", Better::Higher),
    ("Beside the path (Diagnostics)", "PSNR colour-corrected", "offpath.off_psnr_cc", Better::Higher),
    ("Beside the path (Diagnostics)", "ghost share", "offpath.off_ghost", Better::Lower),
    ("Beside the path (Diagnostics)", "sharpness vs photo", "offpath.off_sharp", Better::Higher),
    ("Beside the path (Diagnostics)", "after cleanup: PSNR cc", "offpath.clean_off_psnr_cc", Better::Higher),
    ("Beside the path (Diagnostics)", "after cleanup: ghost share", "offpath.clean_off_ghost", Better::Lower),
    ("Beside the path (Diagnostics)", "on path, after cleanup: PSNR cc", "offpath.clean_on_psnr_cc", Better::Higher),
    ("Model", "Gaussians", "train.gaussians", Better::Neither),
    ("Model", "cleanup removed", "cleanup.removed_frac", Better::Neither),
    ("Data", "SfM images registered", "rigsfm.registered_frac", Better::Higher),
    ("Data", "map: moving voxels removed", "map.moving_frac", Better::Neither),
    ("Data", "views: moving-object mask", "export.moving_mask_frac", Better::Neither),
    ("Data", "panorama: rig mask", "rigmask.masked_frac", Better::Neither),
];

/// Plain-language reading of a run's diagnostics; empty without them.
/// - training-view PSNR vs held-out PSNR: a small gap with a low training score means the photos /
///   poses cap quality (data-limited); a large gap means too few viewpoints (coverage-limited).
/// - off-path score before / after cleanup: what the cleanup bought and cost.
pub fn diagnosis(m: &indexmap::IndexMap<String, f64>) -> Vec<String> {
    let mut out = vec![];
    if let (Some(fit), Some(held)) = (m.get("fiteval.psnr"), m.get("eval.psnr")) {
        let gap = fit - held;
        out.push(if gap >= 3.0 {
            format!("coverage-limited: training views {fit:.1} dB vs held-out {held:.1} dB (gap {gap:.1}); more viewpoints along and beside the path would help")
        } else if *fit < 30.0 {
            format!("data-limited: even its own training views only reach {fit:.1} dB (held-out {held:.1}, gap {gap:.1}); the photos or poses cap quality (blur, glare, things that move, rig parts in view)")
        } else {
            format!("fits its training views ({fit:.1} dB) and generalises (held-out {held:.1}, gap {gap:.1})")
        });
    }
    if let (Some(g0), Some(g1), Some(p0), Some(p1)) =
        (m.get("offpath.off_ghost"), m.get("offpath.clean_off_ghost"), m.get("offpath.off_psnr_cc"), m.get("offpath.clean_off_psnr_cc"))
    {
        let on = match (m.get("offpath.on_psnr_cc"), m.get("offpath.clean_on_psnr_cc")) {
            (Some(a), Some(b)) => format!(", on-path {:+.2} dB", b - a),
            _ => String::new(),
        };
        out.push(format!("cleanup: ghosts {:+.0} %, beside-path PSNR cc {:+.2} dB{on}", if *g0 > 0.0 { (g1 / g0 - 1.0) * 100.0 } else { 0.0 }, p1 - p0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(kv: &[(&str, f64)]) -> indexmap::IndexMap<String, f64> {
        kv.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn diagnosis_reads_the_gap() {
        assert!(diagnosis(&m(&[("fiteval.psnr", 28.4), ("eval.psnr", 27.0)]))[0].starts_with("data-limited"));
        assert!(diagnosis(&m(&[("fiteval.psnr", 33.0), ("eval.psnr", 27.0)]))[0].starts_with("coverage-limited"));
        assert!(diagnosis(&m(&[("fiteval.psnr", 31.0), ("eval.psnr", 30.0)]))[0].starts_with("fits"));
        assert!(diagnosis(&m(&[("eval.psnr", 27.0)])).is_empty());
        let c =
            diagnosis(&m(&[("offpath.off_ghost", 0.5), ("offpath.clean_off_ghost", 0.35), ("offpath.off_psnr_cc", 20.6), ("offpath.clean_off_psnr_cc", 20.4)]));
        assert_eq!(c, vec!["cleanup: ghosts -30 %, beside-path PSNR cc -0.20 dB".to_string()]);
    }
}
