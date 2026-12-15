//! The selected platform + profile: merged environment and Python runtimes.
use crate::manifest::{load_toml, value_str, Module, Modules};
use crate::util::{expand, gpu_query, GpuInfo};
use crate::{bail_cfg, Result};
use indexmap::IndexMap;
use std::path::Path;
use toml::{Table, Value};

#[derive(Debug, Clone, Default)]
pub struct Runtime {
    pub python: String,
    pub activate: Option<String>,
    pub source: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Context {
    pub platform: Module,
    pub profile: Module,
    /// process env + [env] of platform, profile, config/local.toml (each value expanded in turn)
    pub env: IndexMap<String, String>,
    pub runtimes: IndexMap<String, Runtime>,
    pub preset: Option<Table>,
    /// set when the profile was picked by `auto`: `GPU "<name>" (<MiB>) -> <profile> (<how>)`
    pub auto_note: Option<String>,
}

/// Pick the profile: by name, or `auto` = a profile whose `[gpu].match` is in the GPU name (and
/// whose `vram_mib` is within 15 % of the GPU's); else the largest `[gpu].vram_mib` that fits the
/// GPU (2 % slack); a GPU smaller than every profile gets the smallest one (fit scripts then lower
/// settings to its memory). Returns how it was chosen ("chosen", "by name", "by VRAM",
/// "smallest profile"). `gpu` (a `util::gpu_query` line) is only called for `auto`.
pub fn pick_profile<'a>(mods: &'a Modules, want: &str, gpu: &dyn Fn() -> String) -> Result<(&'a Module, &'static str)> {
    if want != "auto" {
        return Ok((mods.get(want, Some("profiles"))?, "chosen"));
    }
    let g = GpuInfo::parse(&gpu());
    let profs: Vec<(&String, &Module)> = mods.map.iter().filter(|(id, _)| id.starts_with("profiles.")).collect();
    for (_, m) in &profs {
        if let Some(mt) = m.gpu_match.as_deref().filter(|mt| !mt.is_empty()) {
            let size_ok = match (g.vram_mib, m.gpu_vram) {
                (Some(v), Some(pv)) => (v as f64 - pv as f64).abs() <= 0.15 * pv as f64,
                _ => true,
            };
            if g.name.contains(mt) && size_ok {
                return Ok((m, "by name"));
            }
        }
    }
    let mut sized: Vec<(u64, &Module)> = profs.iter().filter_map(|(_, m)| m.gpu_vram.map(|v| (v, *m))).collect();
    sized.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    if g.name.is_empty() {
        bail_cfg!("no NVIDIA GPU found (nvidia-smi); pass --profile")
    }
    let (Some(v), false) = (g.vram_mib, sized.is_empty()) else {
        bail_cfg!("no GPU profile matches \"{}\"; pass --profile", g.name)
    };
    match sized.iter().rev().find(|(pv, _)| *pv as f64 <= v as f64 * 1.02) {
        Some((_, m)) => Ok((m, "by VRAM")),
        None => Ok((sized[0].1, "smallest profile")),
    }
}

impl Context {
    pub fn new(mods: &Modules, platform: &str, profile: &str) -> Result<Context> {
        Self::with_gpu(mods, platform, profile, &gpu_query)
    }

    pub fn with_gpu(mods: &Modules, platform: &str, profile: &str, gpu: &dyn Fn() -> String) -> Result<Context> {
        let root = &mods.root;
        let platform = mods.get(platform, Some("platform"))?.clone();
        // the GPU is asked once, and only if needed: for `auto`, or for TORCH_CUDA_ARCH_LIST below
        let cache: std::cell::OnceCell<String> = std::cell::OnceCell::new();
        let line = || cache.get_or_init(gpu).clone();
        let auto = profile == "auto";
        let (profile, how) = pick_profile(mods, profile, &line)?;
        let profile = profile.clone();
        let auto_note = auto.then(|| {
            let g = GpuInfo::parse(&line());
            let mib = g.vram_mib.map(|v| format!(" ({v} MiB)")).unwrap_or_default();
            format!("GPU \"{}\"{mib} -> {} ({how})", g.name, profile.id)
        });
        let local_path = root.join("config/local.toml");
        let local = if local_path.exists() { load_toml(&local_path)? } else { Table::new() };
        let mut env: IndexMap<String, String> = std::env::vars().collect();
        let local_env: IndexMap<String, String> = local
            .get("env")
            .and_then(Value::as_table)
            .map(|t| t.iter().map(|(k, v)| (k.clone(), value_str(v))).collect())
            .unwrap_or_default();
        for table in [&platform.env, &profile.env, &local_env] {
            for (k, v) in table {
                let x = expand(v, &env);
                env.insert(k.clone(), x);
            }
        }
        if !env.contains_key("TORCH_CUDA_ARCH_LIST") {
            // CUDA extensions are built for the GPU in this machine
            if let Some(arch) = GpuInfo::parse(&line()).arch {
                env.insert("TORCH_CUDA_ARCH_LIST".into(), arch);
            }
        }
        let mut merged: IndexMap<String, Table> = IndexMap::new();
        let base = load_runtimes_file(root)?;
        let local_rt = local.get("runtimes").and_then(Value::as_table).cloned().unwrap_or_default();
        for src in [&base, &platform.runtimes, &local_rt] {
            for (k, v) in src {
                let e = merged.entry(k.clone()).or_default();
                for (kk, vv) in v.as_table().cloned().unwrap_or_default() {
                    e.insert(kk, vv);
                }
            }
        }
        let mut runtimes = IndexMap::new();
        for (k, t) in merged {
            let get = |key: &str| t.get(key).and_then(Value::as_str).map(|s| expand(s, &env));
            let Some(python) = get("python") else { bail_cfg!("runtime {k:?} has no python") };
            let source = t
                .get("source")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| expand(&value_str(v), &env)).collect())
                .unwrap_or_default();
            runtimes.insert(k, Runtime { python, activate: get("activate"), source });
        }
        Ok(Context { platform, profile, env, runtimes, preset: None, auto_note })
    }

    pub fn set_preset(&mut self, root: &Path, name: Option<&str>) -> Result<()> {
        self.preset = match name {
            Some(n) if !n.is_empty() => Some(crate::manifest::load_preset(root, n)?),
            _ => None,
        };
        Ok(())
    }
}

fn load_runtimes_file(root: &Path) -> Result<Table> {
    let p = root.join("config/runtimes.toml");
    Ok(load_toml(&p)?.get("runtimes").and_then(Value::as_table).cloned().unwrap_or_default())
}
