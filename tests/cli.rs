use assert_cmd::prelude::*;
use assert_cmd::Command as AssertCommand;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn write_file(dir: &Path, name: &str, contents: &str) -> String {
    let path = dir.join(name);
    let mut file = fs::File::create(&path).expect("failed to create temp file");
    file.write_all(contents.as_bytes())
        .expect("failed to write temp file");
    path.to_string_lossy().into_owned()
}

#[test]
fn finds_match_in_single_file() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(dir.path(), "single.txt", "first line\nmatch here\nlast line\n");

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["match", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("match here"),
        "expected stdout to contain match, got: {}",
        stdout
    );

    Ok(())
}

#[test]
fn counts_matches_when_requested() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path =
        write_file(dir.path(), "count.txt", "match one\nskip\nmatch two\nmatch three\n");

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-c", "match", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert_eq!(stdout.trim(), "3", "expected count output, got: {}", stdout);

    Ok(())
}

#[test]
fn counts_matches_from_stdin() -> Result<(), Box<dyn std::error::Error>> {
    let binary = assert_cmd::cargo::cargo_bin!("rgrep");
    let assert = AssertCommand::new(binary)
        .args(["-c", "match"])
        .write_stdin("match one\nskip\nmatch two\n")
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert_eq!(stdout.trim(), "2", "expected count output from stdin, got: {}", stdout);

    Ok(())
}

#[test]
fn recursively_searches_directories() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let nested_dir = dir.path().join("nested");
    fs::create_dir(&nested_dir)?;

    let nested_file = nested_dir.join("found.txt");
    fs::write(&nested_file, "abc\nrecursive match line\nxyz\n")?;

    let dir_path = dir.path().to_string_lossy().to_string();
    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-r", "recursive", &dir_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    let expected_path = nested_file.display().to_string();
    assert!(
        stdout.contains(&expected_path) && stdout.contains("recursive match line"),
        "expected recursive hit to mention path {}, got: {}",
        expected_path,
        stdout
    );

    Ok(())
}

#[test]
fn matches_case_insensitive() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(dir.path(), "case.txt", "MiXeD CaSe line\n");

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-i", "mixed case", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("MiXeD CaSe line"),
        "expected case-insensitive match, got: {}",
        stdout
    );

    Ok(())
}

#[test]
fn inverse_matching_outputs_non_matches() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(dir.path(), "inverse.txt", "keep this\nfilter me\nanother keep\n");

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-v", "filter", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("keep this") && stdout.contains("another keep") && !stdout.contains("filter me"),
        "expected only non-matching lines, got: {}",
        stdout
    );

    Ok(())
}

#[test]
fn prints_context_lines() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(
        dir.path(),
        "context.txt",
        "one\ntwo\nthree\nfour\nfive\n",
    );

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-C", "1", "three", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("two") && stdout.contains("three") && stdout.contains("four"),
        "expected surrounding context, got: {}",
        stdout
    );

    Ok(())
}

#[test]
fn respects_include_and_exclude_globs() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let keep_rs = write_file(dir.path(), "keep.rs", "match here\n");
    let skip_txt = write_file(dir.path(), "skip.txt", "no hits here\n");
    let dir_path = dir.path().to_string_lossy().to_string();

    // Include only *.rs
    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-r", "--include", "*.rs", "match", &dir_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("keep.rs"),
        "expected include glob to keep .rs file, got: {}",
        stdout
    );

    // Exclude the *.rs; should find nothing and exit with status 1
    // Exclude the *.rs; should find nothing and exit with status 1
    let exclude_output = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-r", "--exclude", "*.rs", "match", &dir_path])
        .output()?;
    assert!(
        !exclude_output.status.success(),
        "expected failure exit status when matches are excluded"
    );
    let stdout_exclude = String::from_utf8(exclude_output.stdout)?;
    assert!(
        stdout_exclude.trim().is_empty(),
        "expected no output when excluded, got: {}",
        stdout_exclude
    );

    // Avoid unused variable warning
    let _ = (keep_rs, skip_txt);

    Ok(())
}

#[test]
fn quiet_mode_sets_exit_status() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(dir.path(), "quiet.txt", "match me\n");

    Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-q", "match", &file_path])
        .assert()
        .success();

    let no_match = write_file(dir.path(), "quiet2.txt", "nothing here\n");
    let output = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-q", "match", &no_match])
        .output()?;
    assert!(
        !output.status.success() && output.status.code() == Some(1),
        "expected exit code 1 when no matches, got {:?}",
        output.status.code()
    );

    Ok(())
}

#[test]
fn color_always_highlights_matches() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(dir.path(), "color.txt", "color match line\n");

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["--color=always", "match", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("\u{1b}[31m"),
        "expected ANSI color sequences in output, got: {}",
        stdout
    );

    Ok(())
}

#[test]
fn stats_prints_summary() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let file_path = write_file(dir.path(), "stats.txt", "one match line\n");

    let assert = Command::new(assert_cmd::cargo::cargo_bin!("rgrep"))
        .args(["-q", "--stats", "match", &file_path])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(
        stdout.contains("files scanned") && stdout.contains("matches"),
        "expected stats summary, got: {}",
        stdout
    );

    Ok(())
}
