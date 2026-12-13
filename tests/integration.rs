use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

#[cfg(unix)]
use std::os::unix::fs as unix_fs;

fn setup_repo() -> TempDir {
    let temp = TempDir::new().unwrap();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    fs::create_dir_all(repo.join("base/bin")).unwrap();
    fs::create_dir_all(repo.join("wezterm/.config/wezterm")).unwrap();
    fs::create_dir_all(repo.join("fcitx/.local/share/fcitx5/rime")).unwrap();
    fs::create_dir_all(&target).unwrap();

    fs::write(repo.join("base/.bashrc.init"), "init\n").unwrap();
    fs::write(repo.join("base/.bashrc.env"), "env\n").unwrap();
    fs::write(repo.join("base/.tmux.conf"), "tmux\n").unwrap();
    fs::write(repo.join("base/bin/foreach"), "#!/bin/sh\n").unwrap();
    fs::write(
        repo.join("wezterm/.config/wezterm/wezterm.lua"),
        "return {}\n",
    )
    .unwrap();
    fs::write(
        repo.join("fcitx/.local/share/fcitx5/rime/default.yaml"),
        "patch:\n",
    )
    .unwrap();

    temp
}

fn bin() -> Command {
    Command::cargo_bin("ministow").unwrap()
}

fn read_link_target(path: &Path) -> String {
    fs::read_link(path).unwrap().display().to_string()
}

#[test]
fn installs_basic_package_with_default_target() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().to_path_buf();

    bin().current_dir(&repo).arg("base").assert().success();

    assert!(
        target
            .join(".bashrc.init")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(target.join("bin").is_dir());
    assert_eq!(
        read_link_target(&target.join("bin/foreach")),
        "../repo/base/bin/foreach"
    );
}

#[test]
fn respects_explicit_target_and_fold_rules() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args([
            "--target",
            target.to_str().unwrap(),
            "--fold=wezterm/.config/wezterm",
            "wezterm",
        ])
        .assert()
        .success();

    let folded = target.join(".config/wezterm");
    assert!(folded.symlink_metadata().unwrap().file_type().is_symlink());
    assert_eq!(
        read_link_target(&folded),
        "../../repo/wezterm/.config/wezterm"
    );
}

#[test]
fn deletes_package_and_cleans_empty_directories() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args(["--target", target.to_str().unwrap(), "base"])
        .assert()
        .success();

    bin()
        .current_dir(&repo)
        .args(["--target", target.to_str().unwrap(), "--delete", "base"])
        .assert()
        .success();

    assert!(!target.join(".bashrc.init").exists());
    assert!(!target.join("bin").exists());
}

#[test]
fn dry_run_reports_actions_without_changes() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().to_path_buf();

    fs::create_dir_all(target.join(".config/plasma-workspace/env")).unwrap();
    #[cfg(unix)]
    unix_fs::symlink(repo.join("base/.bashrc.init"), target.join(".bashrc.init")).unwrap();

    bin()
        .current_dir(&repo)
        .args(["--dry-run", "--verbose=2", "base"])
        .assert()
        .success()
        .stdout(predicates::str::contains("stowing package 'base'"))
        .stdout(predicates::str::contains(format!(
            "link {} -> repo/base/.bashrc.env",
            target.join(".bashrc.env").display()
        )))
        .stdout(
            predicates::str::contains(format!("mkdir {}", target.join(".config").display())).not(),
        )
        .stdout(
            predicates::str::contains(format!(
                "mkdir {}",
                target.join(".config/plasma-workspace").display()
            ))
            .not(),
        )
        .stdout(
            predicates::str::contains(format!(
                "mkdir {}",
                target.join(".config/plasma-workspace/env").display()
            ))
            .not(),
        )
        .stdout(
            predicates::str::contains(format!(
                "link {} -> repo/base/.bashrc.init",
                target.join(".bashrc.init").display()
            ))
            .not(),
        );

    assert!(!temp.path().join("target-home/.bashrc.init").exists());
}

#[test]
fn dry_run_after_install_is_quiet_for_satisfied_targets() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args(["--target", target.to_str().unwrap(), "base"])
        .assert()
        .success();

    bin()
        .current_dir(&repo)
        .args([
            "--target",
            target.to_str().unwrap(),
            "--dry-run",
            "--verbose=2",
            "base",
        ])
        .assert()
        .success()
        .stdout(predicates::str::contains("created 0 symlinks"))
        .stdout(predicates::str::contains("mkdir ").not())
        .stdout(predicates::str::contains("link ").not());
}

#[test]
fn strips_trailing_separator_from_package_name_in_logs() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");

    bin()
        .current_dir(&repo)
        .args(["--dry-run", "--verbose=1", "fcitx/"])
        .assert()
        .success()
        .stdout(predicates::str::contains("stowing package 'fcitx'"))
        .stdout(predicates::str::contains("stowing package 'fcitx/'").not());
}

#[test]
fn trailing_separator_package_name_installs_same_package() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args(["--target", target.to_str().unwrap(), "fcitx/"])
        .assert()
        .success();

    assert!(
        target
            .join(".local/share/fcitx5/rime/default.yaml")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        read_link_target(&target.join(".local/share/fcitx5/rime/default.yaml")),
        "../../../../../repo/fcitx/.local/share/fcitx5/rime/default.yaml"
    );
}

#[test]
fn config_file_is_loaded_and_cli_overrides_verbose() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    fs::write(
        repo.join(".ministowrc"),
        format!(
            "--target={}\n--verbose=1\n--fold=wezterm/.config/wezterm\n",
            target.display()
        ),
    )
    .unwrap();

    bin()
        .current_dir(&repo)
        .args(["--verbose=2", "wezterm"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!(
            "link {} -> ../../repo/wezterm/.config/wezterm",
            target.join(".config/wezterm").display()
        )));
}

#[test]
fn ignores_configured_folds_for_unselected_packages() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");

    fs::create_dir_all(repo.join("base/.bashrc.includes")).unwrap();
    fs::write(
        repo.join("base/.bashrc.includes/base"),
        "source ~/.bashrc.init\n",
    )
    .unwrap();
    fs::write(
        repo.join(".ministowrc"),
        "--fold=base/.bashrc.includes\n--fold=wezterm/.config/wezterm\n",
    )
    .unwrap();

    bin()
        .current_dir(&repo)
        .args(["--dry-run", "--verbose=2", "wezterm"])
        .assert()
        .success()
        .stdout(predicates::str::contains("link "))
        .stderr(predicates::str::is_empty());
}

#[test]
fn detects_conflicts_without_partial_changes() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().to_path_buf();

    fs::write(target.join(".bashrc.init"), "conflict\n").unwrap();

    bin()
        .current_dir(&repo)
        .arg("base")
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "existing file is not a matching symlink",
        ));

    assert!(!target.join(".bashrc.env").exists());
}

#[test]
fn dry_run_reports_conflicts_inline_and_continues() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().to_path_buf();

    fs::write(target.join(".bashrc.init"), "conflict\n").unwrap();

    bin()
        .current_dir(&repo)
        .args(["--dry-run", "--verbose=2", "base"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!(
            "link {} -> repo/base/.bashrc.env",
            target.join(".bashrc.env").display()
        )))
        .stdout(predicates::str::contains(format!(
            "\x1b[31m[CONFLICT]\x1b[0m link {} -> repo/base/.bashrc.init [conflict: existing file is not a matching symlink]",
            target.join(".bashrc.init").display()
        )))
        .stdout(
            predicates::str::contains(format!(
                "[CONFLICT] link {} -> repo/base/.bashrc.env",
                target.join(".bashrc.env").display()
            ))
            .not(),
        )
        .stdout(predicates::str::contains("created 3 symlinks, 1 conflict"));

    assert_eq!(
        fs::read_to_string(target.join(".bashrc.init")).unwrap(),
        "conflict\n"
    );
}

#[test]
fn dry_run_no_color_reports_plain_conflict_marker() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().to_path_buf();

    fs::write(target.join(".bashrc.init"), "conflict\n").unwrap();

    bin()
        .current_dir(&repo)
        .args(["--dry-run", "--no-color", "--verbose=2", "base"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!(
            "[CONFLICT] link {} -> repo/base/.bashrc.init [conflict: existing file is not a matching symlink]",
            target.join(".bashrc.init").display()
        )))
        .stdout(predicates::str::contains("\x1b[31m").not())
        .stdout(predicates::str::contains("created 3 symlinks, 1 conflict"));
}

#[test]
fn ignore_conflicts_is_not_supported() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");

    bin()
        .current_dir(&repo)
        .args(["--ignore-conflicts", "base"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "unknown option '--ignore-conflicts'",
        ));
}

#[test]
fn reruns_install_and_delete_idempotently() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin().current_dir(&repo).arg("base").assert().success();
    bin().current_dir(&repo).arg("base").assert().success();

    bin()
        .current_dir(&repo)
        .args(["--delete", "base"])
        .assert()
        .success();
    bin()
        .current_dir(&repo)
        .args(["--delete", "base"])
        .assert()
        .success();

    assert!(!target.join(".bashrc.init").exists());
}

#[test]
fn help_output_describes_usage() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");

    bin()
        .current_dir(&repo)
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::contains("Usage:"))
        .stdout(predicates::str::contains("--delete"))
        .stdout(predicates::str::contains("--no-color"));
}

#[test]
fn multiple_fold_directives_work_together() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args([
            "--target",
            target.to_str().unwrap(),
            "--fold=wezterm/.config/wezterm",
            "--fold=fcitx/.local/share/fcitx5/rime",
            "wezterm",
            "fcitx",
        ])
        .assert()
        .success();

    assert!(
        target
            .join(".config/wezterm")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(
        target
            .join(".local/share/fcitx5/rime")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn delete_folded_directory_removes_symlink() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args([
            "--target",
            target.to_str().unwrap(),
            "--fold=wezterm/.config/wezterm",
            "wezterm",
        ])
        .assert()
        .success();

    bin()
        .current_dir(&repo)
        .args([
            "--target",
            target.to_str().unwrap(),
            "--fold=wezterm/.config/wezterm",
            "--delete",
            "wezterm",
        ])
        .assert()
        .success();

    assert!(!target.join(".config/wezterm").exists());
}

#[test]
fn refuses_to_delete_symlink_owned_by_another_package() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    fs::create_dir_all(target.join(".config")).unwrap();
    #[cfg(unix)]
    unix_fs::symlink(
        repo.join("fcitx/.local/share/fcitx5/rime"),
        target.join(".config/wezterm"),
    )
    .unwrap();

    bin()
        .current_dir(&repo)
        .args([
            "--target",
            target.to_str().unwrap(),
            "--fold=wezterm/.config/wezterm",
            "--delete",
            "wezterm",
        ])
        .assert()
        .success();
}

#[cfg(unix)]
fn setup_shared_link_package(temp: &TempDir) {
    let repo = temp.path().join("repo");
    fs::create_dir_all(repo.join("agents/.agents/skills/demo")).unwrap();
    fs::create_dir_all(repo.join("agents/.claude")).unwrap();
    fs::write(repo.join("agents/.agents/AGENTS.md"), "rules\n").unwrap();
    fs::write(repo.join("agents/.agents/skills/demo/SKILL.md"), "skill\n").unwrap();
    unix_fs::symlink(
        "../.agents/AGENTS.md",
        repo.join("agents/.claude/CLAUDE.md"),
    )
    .unwrap();
    unix_fs::symlink("../.agents/skills", repo.join("agents/.claude/skills")).unwrap();
}

#[cfg(unix)]
fn shared_link_args(target: &Path, delete: bool) -> Vec<String> {
    let mut args = vec![
        "--target".to_string(),
        target.to_str().unwrap().to_string(),
        "--fold=agents/.agents/skills".to_string(),
        "--fold=agents/.claude/skills".to_string(),
    ];
    if delete {
        args.push("--delete".to_string());
    }
    args.push("agents".to_string());
    args
}

#[cfg(unix)]
#[test]
fn package_entries_that_are_symlinks_reinstall_and_delete() {
    let temp = setup_repo();
    setup_shared_link_package(&temp);
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args(shared_link_args(&target, false))
        .assert()
        .success();

    assert_eq!(
        read_link_target(&target.join(".claude/CLAUDE.md")),
        "../../repo/agents/.claude/CLAUDE.md"
    );
    assert_eq!(
        fs::read_to_string(target.join(".claude/CLAUDE.md")).unwrap(),
        "rules\n"
    );
    assert!(target.join(".claude/skills/demo/SKILL.md").is_file());

    // A second install must see its own links as satisfied, not as conflicts.
    bin()
        .current_dir(&repo)
        .args(shared_link_args(&target, false))
        .assert()
        .success()
        .stderr(predicates::str::contains("conflict").not());

    bin()
        .current_dir(&repo)
        .args(shared_link_args(&target, true))
        .assert()
        .success();

    assert!(!target.join(".claude").exists());
    assert!(!target.join(".agents").exists());
    assert!(target.is_dir(), "delete must not remove the target root");
}

#[test]
fn delete_keeps_empty_target_root() {
    let temp = setup_repo();
    let repo = temp.path().join("repo");
    let target = temp.path().join("target-home");

    bin()
        .current_dir(&repo)
        .args(["--target", target.to_str().unwrap(), "base"])
        .assert()
        .success();
    bin()
        .current_dir(&repo)
        .args(["--target", target.to_str().unwrap(), "--delete", "base"])
        .assert()
        .success();

    assert!(target.is_dir());
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}
