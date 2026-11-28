use std::{
    fs,
    path::{Component, Path},
    process::Command,
};

use anyhow::{Context, Result, ensure};

use crate::{cli::KernelArgs, command::run};

pub fn check_patches(workspace: &Path) -> Result<()> {
    let stage = tempfile::tempdir()?;
    prepare(workspace, &stage.path().join("linux"))
}

pub fn build(workspace: &Path, args: KernelArgs) -> Result<()> {
    let workspace = workspace.canonicalize()?;
    let board = args.board.canonicalize().context("resolve board DTS")?;
    let base_config = args
        .base_config
        .canonicalize()
        .context("resolve base kernel config")?;
    ensure!(
        board.is_file() && base_config.is_file(),
        "board DTS and base config must be files"
    );

    fs::create_dir(&args.output).context("create new kernel output directory")?;
    let output = args.output.canonicalize()?;
    let source = output.join("linux");
    let build = output.join("build");
    prepare(&workspace, &source)?;
    fs::create_dir(&build)?;

    let qcom = source.join("arch/arm64/boot/dts/qcom");
    fs::copy(board, qcom.join("nobscur-tb371fc.dts"))?;
    let configs = stage_components(&workspace, &qcom.join("nobscur"))?;

    run(Command::new(source.join("scripts/kconfig/merge_config.sh"))
        .current_dir(&source)
        .args(["-m", "-O"])
        .arg(&build)
        .arg(&base_config)
        .arg(workspace.join("workspaces/kernel/tb371fc.config"))
        .args(configs))?;

    let mut make = Command::new("make");
    make.arg("-C")
        .arg(&source)
        .arg(format!("O={}", build.display()))
        .args(["ARCH=arm64", "LLVM=1", "LOCALVERSION="]);
    let mut configure = Command::new("make");
    configure.args(make.get_args()).arg("olddefconfig");
    run(&mut configure)?;
    run(make.arg(format!("-j{}", args.jobs)).args([
        "Image.gz",
        "modules",
        "qcom/nobscur-tb371fc.dtb",
    ]))?;
    println!(
        "Kernel artifacts: {}",
        build.join("arch/arm64/boot").display()
    );
    Ok(())
}

fn prepare(workspace: &Path, source: &Path) -> Result<()> {
    let kernel = workspace.canonicalize()?.join("workspaces/kernel");
    let upstream = kernel.join("mainline");
    ensure!(
        upstream.join("Makefile").is_file(),
        "initialize the kernel submodule at {}",
        upstream.display()
    );
    let revision = Command::new("git")
        .arg("-C")
        .arg(&upstream)
        .args(["rev-parse", "HEAD"])
        .output()?;
    ensure!(
        revision.status.success(),
        "resolve the kernel revision in {}",
        upstream.display()
    );
    let revision = std::str::from_utf8(&revision.stdout)?.trim();
    run(Command::new("git")
        .args(["clone", "--local", "--quiet", "--no-checkout", "--"])
        .arg(&upstream)
        .arg(source))?;
    run(Command::new("git")
        .arg("-C")
        .arg(source)
        .args(["checkout", "--quiet", "--detach", revision]))?;

    let patches = kernel.join("patches");
    let series = fs::read_to_string(patches.join("series"))?;
    for entry in series
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let relative = Path::new(entry);
        ensure!(
            relative
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
            "invalid patch path: {entry}"
        );
        run(Command::new("git")
            .arg("-C")
            .arg(source)
            .args(["apply", "--"])
            .arg(patches.join(relative)))
        .with_context(|| format!("apply {entry} to kernel {revision}"))?;
        println!("Applied {entry}");
    }
    Ok(())
}

fn stage_components(workspace: &Path, destination: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut components = fs::read_dir(workspace.join("workspaces/components"))?
        .collect::<std::io::Result<Vec<_>>>()?;
    components.sort_by_key(|entry| entry.file_name());
    let mut configs = Vec::new();
    for component in components.into_iter().filter(|entry| entry.path().is_dir()) {
        let board = component.path().join("device-specific");
        let config = board.join("kernel.config");
        if config.is_file() {
            configs.push(config);
        }
        let tree = board.join("device-tree");
        if tree.is_dir() {
            let component_destination = destination.join(component.file_name());
            fs::create_dir_all(&component_destination)?;
            for fragment in fs::read_dir(tree)? {
                let fragment = fragment?;
                if fragment
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "dtsi")
                {
                    fs::copy(
                        fragment.path(),
                        component_destination.join(fragment.file_name()),
                    )?;
                }
            }
        }
    }
    Ok(configs)
}
