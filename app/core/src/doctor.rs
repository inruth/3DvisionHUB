//! `doctor`: what every module declares in `[check]` (tools on PATH, Python imports per runtime),
//! checked on this machine. Same checks, result and text as `bin/gsp doctor`
//! (docs/MODULES.md, "Checking a machine").
use crate::context::Context;
use crate::manifest::Modules;
use crate::util::{gpu_name, shlex_quote};
use crate::Result;
use indexmap::IndexMap;
use std::path::Path;
use std::process::{Command, Stdio};
use toml::Value;

/// Run inside each runtime: try every import, print one marked JSON line (ROS setup may print too).
pub const PROBE: &str = "import importlib, json, sys
r = {}
for n in sys.argv[1:]:
    try:
        m = importlib.import_module(n)
        r[n] = None if n != 'torch' or m.cuda.is_available() else 'installed, but sees no CUDA GPU'
    except BaseException as e:
        r[n] = (type(e).__name__ + ': ' + str(e))[:200]
print('@@gsp-doctor ' + json.dumps(r))
";
const MARK: &str = "@@gsp-doctor ";

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct RuntimeCheck {
    pub python: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct ModuleCheck {
    pub ok: bool,
    pub missing: Vec<String>,
    pub hint: String,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Report {
    pub gpu: Option<String>,
    pub profile: Option<String>,
    pub profile_error: Option<String>,
    pub runtimes: IndexMap<String, RuntimeCheck>,
    pub modules: IndexMap<String, ModuleCheck>,
}

impl Report {
    pub fn ready(&self) -> usize {
        self.modules.values().filter(|m| m.ok).count()
    }
    pub fn all_ok(&self) -> bool {
        self.profile_error.is_none() && self.modules.values().all(|m| m.ok)
    }

    /// The text `bin/gsp doctor` prints.
    pub fn text(&self) -> String {
        let mut o = format!(
            "GPU      {}  ->  {}\n",
            self.gpu.as_deref().unwrap_or("none"),
            self.profile.clone().unwrap_or_else(|| format!("NOT OK: {}", self.profile_error.as_deref().unwrap_or("")))
        );
        for (rt, i) in &self.runtimes {
            o += &format!("runtime  {rt:<6} {}", i.python.as_deref().unwrap_or("-"));
            if let Some(e) = &i.error {
                o += &format!("  NOT OK: {e}");
            }
            o += "\n";
        }
        for (id, m) in &self.modules {
            o += &format!("{}  {id}", if m.ok { "ok     " } else { "MISSING" });
            if !m.ok {
                o += &format!("  {}", m.missing.join("; "));
            }
            o += "\n";
            if !m.ok && !m.hint.is_empty() {
                o += &format!("         fix: {}\n", m.hint);
            }
        }
        o += &format!("{} of {} modules ready.\n", self.ready(), self.modules.len());
        o
    }
}

/// `shutil.which(cmd, path=path)`: a name is searched on `path`, a path must be an executable file.
pub fn which(cmd: &str, path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let exe = |p: &Path| p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    if cmd.contains('/') {
        return exe(Path::new(cmd));
    }
    path.split(':').filter(|d| !d.is_empty()).any(|d| exe(&Path::new(d).join(cmd)))
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Check this machine. `profile` is a profile name or `auto`; without a matching GPU the first
/// profile is used for the environment and `profile_error` says why.
pub fn check(mods: &Modules, platform: &str, profile: &str) -> Result<Report> {
    check_with_gpu(mods, platform, profile, &gpu_name)
}

pub fn check_with_gpu(mods: &Modules, platform: &str, profile: &str, gpu: &dyn Fn() -> String) -> Result<Report> {
    let name = gpu();
    let mut res = Report { gpu: Some(name.clone()).filter(|g| !g.is_empty()), ..Default::default() };
    let profiles: Vec<&String> = mods.map.keys().filter(|k| k.starts_with("profiles.")).collect();
    if profile == "auto" {
        let hit = mods.map.iter().find(|(id, m)| {
            id.starts_with("profiles.") && m.gpu_match.as_deref().is_some_and(|mt| !mt.is_empty() && name.contains(mt))
        });
        match hit {
            Some((id, _)) => res.profile = Some(id.clone()),
            None if name.is_empty() => res.profile_error = Some("no NVIDIA GPU found (nvidia-smi)".into()),
            None => res.profile_error = Some(format!("no GPU profile matches \"{name}\"")),
        }
    } else {
        res.profile = Some(mods.get(profile, Some("profiles"))?.id.clone());
    }
    let use_profile = res.profile.clone().or_else(|| profiles.first().map(|s| s.to_string())).unwrap_or_default();
    let ctx = Context::with_gpu(mods, platform, &use_profile, &|| name.clone())?;
    let path = ctx.env.get("PATH").cloned().unwrap_or_default();

    let checks: Vec<(&String, Option<&toml::Table>)> =
        mods.map.iter().map(|(id, m)| (id, m.raw.get("check").and_then(Value::as_table))).collect();
    let mut want: IndexMap<String, Vec<String>> = IndexMap::new();
    for (_, c) in &checks {
        if let Some(imp) = c.and_then(|c| c.get("imports")).and_then(Value::as_table) {
            for (rt, names) in imp {
                let w = want.entry(rt.clone()).or_default();
                for n in strs(Some(names)) {
                    if !w.contains(&n) {
                        w.push(n);
                    }
                }
            }
        }
    }

    let mut found: IndexMap<String, IndexMap<String, Option<String>>> = IndexMap::new();
    for (rt, names) in &want {
        let r = ctx.runtimes.get(rt);
        let mut info = RuntimeCheck { python: r.map(|r| r.python.clone()), error: None };
        match r {
            None => info.error = Some(format!("runtime '{rt}' is not defined (config/runtimes.toml, platform module, config/local.toml)")),
            Some(r) if !which(&r.python, &path) => info.error = Some(format!("{} not found", r.python)),
            Some(r) => {
                let mut pre: String = r.source.iter().map(|x| format!("source {}; ", shlex_quote(x))).collect();
                if let Some(a) = &r.activate {
                    pre += &format!("source {}; ", shlex_quote(a));
                }
                let mut env = ctx.env.clone();
                let lib = mods.root.join("lib").to_string_lossy().into_owned();
                let pp = match env.get("PYTHONPATH") {
                    Some(p) if !p.is_empty() => format!("{lib}:{p}"),
                    _ => lib,
                };
                env.insert("PYTHONPATH".into(), pp);
                let cmd = format!(
                    "{pre}exec {} -c {} {}",
                    shlex_quote(&r.python),
                    shlex_quote(PROBE),
                    names.iter().map(|n| shlex_quote(n)).collect::<Vec<_>>().join(" ")
                );
                let out = Command::new("bash").arg("-c").arg(cmd).env_clear().envs(&env).stdin(Stdio::null()).stderr(Stdio::null()).output();
                let stdout = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                match stdout.lines().find_map(|l| l.strip_prefix(MARK)) {
                    Some(j) => {
                        let v: serde_json::Value = serde_json::from_str(j).unwrap_or_default();
                        let m = names.iter().map(|n| (n.clone(), v.get(n).and_then(|x| x.as_str()).map(String::from))).collect();
                        found.insert(rt.clone(), m);
                    }
                    None => {
                        let last = stdout.trim().lines().last().unwrap_or("no output");
                        info.error = Some(format!("python did not start (see: {})", last.chars().take(160).collect::<String>()));
                    }
                }
            }
        }
        res.runtimes.insert(rt.clone(), info);
    }

    for (id, c) in checks {
        let mut missing: Vec<String> = strs(c.and_then(|c| c.get("tools"))).into_iter().filter(|t| !which(t, &path)).map(|t| format!("tool {t}")).collect();
        if let Some(imp) = c.and_then(|c| c.get("imports")).and_then(Value::as_table) {
            for (rt, names) in imp {
                if let Some(e) = &res.runtimes[rt].error {
                    missing.push(format!("{rt} runtime: {e}"));
                    continue;
                }
                for n in strs(Some(names)) {
                    if let Some(Some(err)) = found[rt].get(&n) {
                        missing.push(format!("{rt}: {n} ({err})"));
                    }
                }
            }
        }
        let hint = c.and_then(|c| c.get("hint")).and_then(Value::as_str).unwrap_or_default().to_string();
        res.modules.insert(id.clone(), ModuleCheck { ok: missing.is_empty(), missing, hint });
    }
    Ok(res)
}
