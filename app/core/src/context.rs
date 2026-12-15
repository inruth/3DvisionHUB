//! The selected platform + profile: merged environment and Python runtimes.
use crate::manifest::{load_toml, value_str, Module, Modules};
use crate::util::{expand, gpu_name};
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
    /// set when the profile was picked by `auto`: the GPU name it matched
    pub auto_gpu: Option<String>,
}

/// Pick the profile: by name, or `auto` = the profile whose `[gpu].match` is in the GPU name.
/// `gpu` is queried lazily (nvidia-smi) only for `auto`.
pub fn pick_profile<'a>(mods: &'a Modules, want: &str, gpu: &dyn Fn() -> String) -> Result<(&'a Module, Option<String>)> {
    if want != "auto" {
        return Ok((mods.get(want, Some("profiles"))?, None));
    }
    let name = gpu();
    for (id, m) in &mods.map {
        if let Some(mt) = &m.gpu_match {
            if id.starts_with("profiles.") && !mt.is_empty() && name.contains(mt.as_str()) {
                return Ok((m, Some(name)));
            }
        }
    }
    bail_cfg!("no profile matches GPU \"{name}\"; pass --profile")
}

impl Context {
    pub fn new(mods: &Modules, platform: &str, profile: &str) -> Result<Context> {
        Self::with_gpu(mods, platform, profile, &gpu_name)
    }

    pub fn with_gpu(mods: &Modules, platform: &str, profile: &str, gpu: &dyn Fn() -> String) -> Result<Context> {
        let root = &mods.root;
        let platform = mods.get(platform, Some("platform"))?.clone();
        let (profile, auto_gpu) = pick_profile(mods, profile, gpu)?;
        let profile = profile.clone();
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
        Ok(Context { platform, profile, env, runtimes, preset: None, auto_gpu })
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
