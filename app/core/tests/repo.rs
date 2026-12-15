//! Checks against the real module tree of this repo (app/ lives inside it).
use gsp_core::plan::{plan_with_gpu, Request};
use gsp_core::Modules;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// A placeholder video file (input kinds are checked at plan time).
fn video() -> String {
    let p = std::env::temp_dir().join("gsp_core_test_x.mp4");
    std::fs::write(&p, b"").unwrap();
    p.to_string_lossy().into_owned()
}

fn req(pipeline: &str, sel: &[(&str, &str)], sets: &[&str], enable: &[&str]) -> Request {
    Request {
        pipeline: root().join("pipelines").join(pipeline),
        inputs: [("video".to_string(), video())].into_iter().collect(),
        select: sel.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        sets: sets.iter().map(|s| s.to_string()).collect(),
        enable: enable.iter().map(|s| s.to_string()).collect(),
        name: Some("test".into()),
        ..Default::default()
    }
}

#[test]
fn all_manifests_load() {
    let m = Modules::load(&root()).unwrap();
    assert!(m.map.contains_key("trainers.inria3dgs") && m.map.contains_key("profiles.rtx4090"));
    assert_eq!(m.categories().first().map(String::as_str), Some("platform"));
}

#[test]
fn auto_profile_and_precedence() {
    let mods = Modules::load(&root()).unwrap();
    let p = plan_with_gpu(&mods, &req("video_to_splat.toml", &[("trainers", "inria3dgs")], &["train.iterations=7000"], &[]),
                          &|| "NVIDIA GeForce RTX 4060 Laptop GPU".into()).unwrap();
    assert_eq!(p.ctx.profile.id, "profiles.rtx4060");
    let train = p.nodes.iter().find(|n| n.id == "train").unwrap().job.as_ref().unwrap();
    assert_eq!(train.env["GSP_P_ITERATIONS"], "7000"); // --set
    assert_eq!(train.env["GSP_P_DATA_DEVICE"], "cpu"); // rtx4060 override
    assert_eq!(train.env["GSP_P_MAX_WIDTH"], "960");
    assert!(train.env["PYTHONPATH"].ends_with("lib") || train.env["PYTHONPATH"].contains("/lib:"));
}

#[test]
fn optional_nodes_rewire_inputs() {
    let mods = Modules::load(&root()).unwrap();
    let gpu = || "RTX 4090".to_string();
    let off = plan_with_gpu(&mods, &req("video_to_splat.toml", &[("trainers", "3dgut")], &[], &[]), &gpu).unwrap();
    let on = plan_with_gpu(&mods, &req("video_to_splat.toml", &[("trainers", "3dgut")], &[], &["split"]), &gpu).unwrap();
    let ds = |p: &gsp_core::plan::Plan| p.nodes.iter().find(|n| n.id == "train").unwrap().job.as_ref().unwrap().inputs["dataset"].clone();
    assert!(ds(&off).ends_with("sfm/dataset"));
    assert!(ds(&on).ends_with("split/train"));
}

#[test]
fn config_errors() {
    let mods = Modules::load(&root()).unwrap();
    let gpu = || "RTX 4060".to_string();
    let e = plan_with_gpu(&mods, &req("video_to_splat.toml", &[("trainers", "inria3dgs")], &["train.nope=1"], &[]), &gpu).unwrap_err();
    assert!(e.0.contains("unknown param 'nope'"), "{}", e.0);
    let e = plan_with_gpu(&mods, &req("video_to_splat.toml", &[("trainers", "inria3dgs")], &["sfm.matcher=bogus"], &[]), &gpu).unwrap_err();
    assert!(e.0.contains("not in"), "{}", e.0);
}

#[test]
fn input_kinds() {
    use gsp_core::kinds::check;
    let r = root();
    let mp4 = video();
    assert!(check("video", &mp4).is_none());
    assert!(check("ros2bag", &mp4).unwrap().starts_with("not a ros2bag"));
    assert!(check("point_cloud", &mp4).unwrap().contains(".ply"));
    assert!(check("tum_trajectory", &mp4).is_some());
    assert!(check("video", r.to_str().unwrap()).is_some());
    assert_eq!(check("video", "/nonexistent/x.mp4").as_deref(), Some("not found"));
    assert!(check("json", r.join("pipelines").to_str().unwrap()).is_some());
    let d = std::env::temp_dir().join("gsp_core_test_tum.txt");
    std::fs::write(&d, "# t x y z qx qy qz qw\n0.0 1 2 3 0 0 0 1\n").unwrap();
    assert!(check("tum_trajectory", d.to_str().unwrap()).is_none());
    let e = plan_with_gpu(&Modules::load(&r).unwrap(),
                          &Request { inputs: [("bag".to_string(), mp4)].into_iter().collect(),
                                     ..req("ros2bag_to_splat.toml", &[], &[], &[]) },
                          &|| "RTX 4060".into()).unwrap_err();
    assert!(e.0.starts_with("input bag: ") && e.0.contains("not a ros2bag"), "{}", e.0);
}

#[test]
fn local_overlay() {
    // local/modules and local/pipelines are read after the repo's; a module id defined twice is an error
    let t = std::env::temp_dir().join(format!("gsp_core_test_overlay_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&t);
    let src = root().join("modules/eval/masked_metrics/module.toml");
    let put = |dir: &str, id: &str| {
        let d = t.join(dir);
        std::fs::create_dir_all(&d).unwrap();
        let m = std::fs::read_to_string(&src).unwrap().replace("\"eval.masked_metrics\"", &format!("\"{id}\""));
        std::fs::write(d.join("module.toml"), m).unwrap();
    };
    put("modules/eval/masked_metrics", "eval.masked_metrics");
    put("local/modules/eval/mine", "eval.mine");
    std::fs::create_dir_all(t.join("pipelines")).unwrap();
    std::fs::create_dir_all(t.join("local/pipelines/presets")).unwrap();
    std::fs::write(t.join("local/pipelines/rig.toml"), "").unwrap();
    std::fs::write(t.join("local/pipelines/presets/cam.toml"), "x = 1\n").unwrap();
    let m = Modules::load(&t).unwrap();
    assert_eq!(m.map.keys().map(String::as_str).collect::<Vec<_>>(), ["eval.masked_metrics", "eval.mine"]);
    assert_eq!(m.map["eval.mine"].dir, t.join("local/modules/eval/mine"));
    assert_eq!(gsp_core::manifest::Pipeline::list(&t), [t.join("local/pipelines/rig.toml")]);
    assert_eq!(gsp_core::manifest::list_presets(&t), ["cam"]);
    assert!(gsp_core::manifest::load_preset(&t, "cam").is_ok());
    put("local/modules/eval/masked_metrics", "eval.masked_metrics");
    assert!(Modules::load(&t).unwrap_err().0.contains("already defined"));
    std::fs::remove_dir_all(&t).unwrap();
}

#[test]
fn doctor_reports_missing_pieces() {
    let t = std::env::temp_dir().join(format!("gsp_core_test_doctor_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&t);
    let r = root();
    for m in ["platform/cuda13", "profiles/rtx4060"] {
        let d = t.join("modules").join(m);
        std::fs::create_dir_all(&d).unwrap();
        let mut s = std::fs::read_to_string(r.join("modules").join(m).join("module.toml")).unwrap();
        if let Some(i) = s.find("[check]") {
            let j = s[i..].find("\n\n").map(|j| i + j + 2).unwrap();
            s.replace_range(i..j, "");
        }
        std::fs::write(d.join("module.toml"), s).unwrap();
    }
    let d = t.join("modules/eval/probe");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("module.toml"), r#"[module]
id = "eval.probe"
name = "probe"
category = "eval"
select = "many"

[check]
tools   = ["sh", "gsp-no-such-tool"]
imports = { system = ["json", "gsp_no_such_module"], gs = ["json"] }
hint    = "install it"

[entries.main]
run = "x.sh"
runtime = "system"
"#).unwrap();
    std::fs::create_dir_all(t.join("pipelines")).unwrap();
    std::fs::create_dir_all(t.join("config")).unwrap();
    std::fs::write(t.join("config/runtimes.toml"), "[runtimes.system]\npython = \"python3\"\n").unwrap();
    std::fs::write(t.join("config/local.toml"), "[runtimes.gs]\npython = \"/nonexistent/python\"\n").unwrap();
    let mods = Modules::load(&t).unwrap();

    let rep = gsp_core::doctor::check_with_gpu(&mods, "cuda13", "auto", &|| "NVIDIA GeForce RTX 3060".into()).unwrap();
    assert_eq!(rep.profile, None);
    assert!(rep.profile_error.as_deref().unwrap().contains("RTX 3060"));
    assert!(rep.modules["platform.cuda13"].ok && rep.modules["profiles.rtx4060"].ok);
    let p = &rep.modules["eval.probe"];
    assert!(!p.ok && p.hint == "install it");
    assert_eq!(p.missing[0], "tool gsp-no-such-tool");
    assert!(p.missing.iter().any(|m| m.starts_with("system: gsp_no_such_module (ModuleNotFoundError")), "{:?}", p.missing);
    assert!(p.missing.iter().any(|m| m == "gs runtime: /nonexistent/python not found"), "{:?}", p.missing);
    assert_eq!(p.missing.len(), 3, "{:?}", p.missing);
    assert!(!rep.all_ok() && rep.text().contains("2 of 3 modules ready."));

    let rep = gsp_core::doctor::check_with_gpu(&mods, "cuda13", "auto", &|| "NVIDIA GeForce RTX 4060 Laptop GPU".into()).unwrap();
    assert_eq!(rep.profile.as_deref(), Some("profiles.rtx4060"));
    std::fs::remove_dir_all(&t).unwrap();
}

#[test]
fn profile_by_name_then_vram() {
    use gsp_core::context::pick_profile;
    let mods = Modules::load(&root()).unwrap();
    let pick = |line: &str| pick_profile(&mods, "auto", &|| line.to_string()).map(|(m, how)| (m.id.clone(), how)).map_err(|e| e.0);
    let ok = |line: &str, id: &str, how: &str| assert_eq!(pick(line), Ok((format!("profiles.{id}"), how)), "{line}");
    ok("NVIDIA GeForce RTX 4060 Laptop GPU, 8188, 8.9", "rtx4060", "by name");
    ok("NVIDIA GeForce RTX 4060 Laptop GPU", "rtx4060", "by name");        // no memory known: name alone
    ok("NVIDIA GeForce RTX 4060 Ti, 16380, 8.9", "vram16", "by VRAM");     // same name, twice the memory
    ok("NVIDIA GeForce RTX 3060, 12288, 8.6", "vram12", "by VRAM");
    ok("NVIDIA GeForce RTX 4070, 12282, 8.9", "vram12", "by VRAM");
    ok("NVIDIA GeForce RTX 5080, 16303, 12.0", "vram16", "by VRAM");
    ok("NVIDIA GeForce RTX 3090, 24576, 8.6", "rtx4090", "by VRAM");
    ok("NVIDIA RTX A6000, 49140, 8.6", "rtx4090", "by VRAM");
    ok("NVIDIA GeForce GTX 1660 Ti, 6144, 7.5", "rtx4060", "smallest profile");
    assert!(pick("Some GPU").unwrap_err().contains("no GPU profile matches \"Some GPU\""));
    assert!(pick("").unwrap_err().contains("no NVIDIA GPU found"));
    assert_eq!(pick_profile(&mods, "vram12", &|| unreachable!()).unwrap().1, "chosen");

    // TORCH_CUDA_ARCH_LIST comes from the GPU unless the environment already sets it
    let ctx = gsp_core::Context::with_gpu(&mods, "cuda13", "auto", &|| "NVIDIA GeForce RTX 3060, 12288, 8.6".into()).unwrap();
    assert_eq!(ctx.auto_note.as_deref(), Some("GPU \"NVIDIA GeForce RTX 3060\" (12288 MiB) -> profiles.vram12 (by VRAM)"));
    if std::env::var_os("TORCH_CUDA_ARCH_LIST").is_none() {
        assert_eq!(ctx.env.get("TORCH_CUDA_ARCH_LIST").map(String::as_str), Some("8.6"));
    }
    assert_eq!(gsp_core::util::GpuInfo::parse("A, B GPU, 8188, 8.9").name, "A, B GPU");
}
