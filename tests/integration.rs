use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

fn sumpig() -> Command {
    Command::cargo_bin("sumpig").unwrap()
}

/// Create a small test tree inside a "tree" subdirectory:
/// tree/
///   file_a.txt (content: "aaa")
///   dir1/
///     file_b.txt (content: "bbb")
///   dir2/
///     file_c.txt (content: "ccc")
///
/// Returns the path to the "tree" subdirectory.
/// Output files should go in the parent TempDir to avoid polluting the scanned tree.
fn create_test_tree(dir: &TempDir) -> std::path::PathBuf {
    let tree = dir.path().join("tree");
    fs::create_dir(&tree).unwrap();
    fs::write(tree.join("file_a.txt"), "aaa").unwrap();
    fs::create_dir(tree.join("dir1")).unwrap();
    fs::write(tree.join("dir1/file_b.txt"), "bbb").unwrap();
    fs::create_dir(tree.join("dir2")).unwrap();
    fs::write(tree.join("dir2/file_c.txt"), "ccc").unwrap();
    tree
}

/// Extract non-date header lines and all data lines from manifest content.
/// Filters out the "# date:" line for determinism comparison.
fn content_lines(manifest: &str) -> Vec<&str> {
    manifest
        .lines()
        .filter(|line| !line.starts_with("# date:"))
        .collect()
}

/// Extract the root hash from the "# root:" header line.
fn extract_root_hash(manifest: &str) -> &str {
    manifest
        .lines()
        .find(|line| line.starts_with("# root:"))
        .and_then(|line| line.strip_prefix("# root: "))
        .expect("manifest should have root hash")
}

#[test]
fn fingerprint_produces_valid_manifest() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("manifest.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&output_file).unwrap();
    assert!(manifest.starts_with("# sumpig fingerprint\n"));
    assert!(manifest.contains("# version: 2\n"));
    assert!(manifest.contains("# host: "));
    assert!(manifest.contains("# depth: 10\n"));
    assert!(manifest.contains("# total_files: 3\n"));
    assert!(manifest.contains("# total_bytes: 9\n"));
}

#[test]
fn fingerprint_has_correct_entries() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("manifest.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&output_file).unwrap();

    // Should have entries for root, dir1, dir2, and the 3 files.
    assert!(manifest.contains("\t./\n"));
    assert!(manifest.contains("\t./dir1/\n"));
    assert!(manifest.contains("\t./dir2/\n"));
    assert!(manifest.contains("\t./file_a.txt\n"));
    assert!(manifest.contains("\t./dir1/file_b.txt\n"));
    assert!(manifest.contains("\t./dir2/file_c.txt\n"));
}

#[test]
fn fingerprint_deterministic() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let out1 = dir.path().join("run1.txt");
    let out2 = dir.path().join("run2.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out1.to_string_lossy(),
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out2.to_string_lossy(),
        ])
        .assert()
        .success();

    let m1 = fs::read_to_string(&out1).unwrap();
    let m2 = fs::read_to_string(&out2).unwrap();

    // Content lines (excluding date) should be identical.
    assert_eq!(content_lines(&m1), content_lines(&m2));
}

#[test]
fn modify_file_changes_root_hash() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let out1 = dir.path().join("before.txt");
    let out2 = dir.path().join("after.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out1.to_string_lossy(),
        ])
        .assert()
        .success();

    // Modify one file.
    fs::write(tree.join("file_a.txt"), "modified").unwrap();

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out2.to_string_lossy(),
        ])
        .assert()
        .success();

    let m1 = fs::read_to_string(&out1).unwrap();
    let m2 = fs::read_to_string(&out2).unwrap();

    assert_ne!(extract_root_hash(&m1), extract_root_hash(&m2));
}

#[test]
fn depth_one_fewer_entries_same_root() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let out_deep = dir.path().join("deep.txt");
    let out_shallow = dir.path().join("shallow.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out_deep.to_string_lossy(),
            "--depth",
            "6",
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out_shallow.to_string_lossy(),
            "--depth",
            "1",
        ])
        .assert()
        .success();

    let m_deep = fs::read_to_string(&out_deep).unwrap();
    let m_shallow = fs::read_to_string(&out_shallow).unwrap();

    // Same root hash.
    assert_eq!(extract_root_hash(&m_deep), extract_root_hash(&m_shallow));

    // Shallow has fewer data lines.
    let data_lines = |m: &str| {
        m.lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .count()
    };
    assert!(data_lines(&m_shallow) < data_lines(&m_deep));
}

#[test]
fn output_flag_writes_to_specified_path() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let custom_output = dir.path().join("custom/output/manifest.txt");
    fs::create_dir_all(custom_output.parent().unwrap()).unwrap();

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &custom_output.to_string_lossy(),
        ])
        .assert()
        .success();

    assert!(custom_output.exists());
}

#[test]
fn default_output_goes_to_sync_fingerprints() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args(["fingerprint", &tree.to_string_lossy()])
        .assert()
        .success();

    let sync_dir = tree.join(".sumpig-fingerprints");
    assert!(sync_dir.exists());
    assert!(sync_dir.is_dir());

    // Should contain exactly one file named <hostname>.txt.
    let files: Vec<_> = fs::read_dir(&sync_dir).unwrap().collect();
    assert_eq!(files.len(), 1);
    let filename = files[0].as_ref().unwrap().file_name();
    assert!(filename.to_string_lossy().ends_with(".txt"));
}

#[test]
fn ignore_none_includes_node_modules() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    fs::create_dir(tree.join("node_modules")).unwrap();
    fs::write(tree.join("node_modules/pkg.json"), "{}").unwrap();

    let out_skip = dir.path().join("with_skip.txt");
    let out_noskip = dir.path().join("ignore_none.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out_skip.to_string_lossy(),
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out_noskip.to_string_lossy(),
            "--ignore",
            "none",
        ])
        .assert()
        .success();

    let m_skip = fs::read_to_string(&out_skip).unwrap();
    let m_noskip = fs::read_to_string(&out_noskip).unwrap();

    assert!(!m_skip.contains("node_modules"));
    assert!(m_noskip.contains("node_modules"));
}

#[test]
fn jobs_one_same_output_as_default() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let out_default = dir.path().join("default.txt");
    let out_single = dir.path().join("single.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out_default.to_string_lossy(),
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out_single.to_string_lossy(),
            "--jobs",
            "1",
        ])
        .assert()
        .success();

    let m1 = fs::read_to_string(&out_default).unwrap();
    let m2 = fs::read_to_string(&out_single).unwrap();

    assert_eq!(content_lines(&m1), content_lines(&m2));
}

#[test]
fn summary_goes_to_stderr() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("manifest.txt");

    let assert = sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
        ])
        .assert()
        .success();

    // Stderr should contain the summary.
    assert
        .stderr(predicate::str::contains("files"))
        .stderr(predicate::str::contains("root:"));
}

#[test]
fn nonexistent_path_exits_with_error() {
    sumpig()
        .args(["fingerprint", "/nonexistent/path/that/does/not/exist"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("error"));
}

#[test]
fn fingerprint_empty_directory_fails_without_manifest() {
    let dir = TempDir::new().unwrap();
    let tree = dir.path().join("empty_tree");
    fs::create_dir(&tree).unwrap();

    sumpig()
        .args(["fingerprint", &tree.to_string_lossy()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("nothing to hash"));

    assert!(!tree.join(".sumpig-fingerprints").exists());
}

#[test]
fn fingerprint_fails_when_everything_is_ignored() {
    let dir = TempDir::new().unwrap();
    let tree = dir.path().join("tree");
    fs::create_dir_all(tree.join("node_modules")).unwrap();
    fs::write(tree.join("node_modules/pkg.json"), "{}").unwrap();
    let output_file = dir.path().join("manifest.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("nothing to hash"));

    assert!(!output_file.exists());
}

#[test]
fn quiet_flag_suppresses_summary() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("manifest.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success()
        .stderr(predicate::str::is_empty());

    // Manifest should still be written correctly.
    let manifest = fs::read_to_string(&output_file).unwrap();
    assert!(manifest.starts_with("# sumpig fingerprint\n"));
    assert!(manifest.contains("# total_files: 3\n"));
}

// --- Compare integration tests ---

/// Helper: fingerprint a tree and return the manifest path.
fn fingerprint_to(tree: &std::path::Path, output: &std::path::Path) {
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();
}

#[test]
fn compare_identical_manifests() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let manifest = dir.path().join("manifest.txt");
    fingerprint_to(&tree, &manifest);

    let copy = dir.path().join("copy.txt");
    fs::copy(&manifest, &copy).unwrap();

    sumpig()
        .args([
            "compare",
            &manifest.to_string_lossy(),
            &copy.to_string_lossy(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("identical"));
}

#[test]
fn compare_modified_file_reports_diff() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");
    fingerprint_to(&tree, &before);

    fs::write(tree.join("file_a.txt"), "modified content").unwrap();

    let after = dir.path().join("after.txt");
    fingerprint_to(&tree, &after);

    sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .assert()
        .failure()
        .stdout(predicate::str::contains("!\t./file_a.txt"));
}

#[test]
fn compare_added_file_reports_only_in_second() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");
    fingerprint_to(&tree, &before);

    fs::write(tree.join("new_file.txt"), "new").unwrap();

    let after = dir.path().join("after.txt");
    fingerprint_to(&tree, &after);

    sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .assert()
        .failure()
        .stdout(predicate::str::contains(">\t./new_file.txt"));
}

#[test]
fn compare_deleted_file_reports_only_in_first() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");
    fingerprint_to(&tree, &before);

    fs::remove_file(tree.join("file_a.txt")).unwrap();

    let after = dir.path().join("after.txt");
    fingerprint_to(&tree, &after);

    sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .assert()
        .failure()
        .stdout(predicate::str::contains("<\t./file_a.txt"));
}

#[test]
fn compare_manifest_against_itself() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let manifest = dir.path().join("manifest.txt");
    fingerprint_to(&tree, &manifest);

    sumpig()
        .args([
            "compare",
            &manifest.to_string_lossy(),
            &manifest.to_string_lossy(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("identical"));
}

#[test]
fn compare_nonexistent_file_exits_2() {
    sumpig()
        .args(["compare", "/nonexistent/a.txt", "/nonexistent/b.txt"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("error"));
}

#[test]
fn compare_depth_mismatch_same_root() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let shallow = dir.path().join("shallow.txt");
    let deep = dir.path().join("deep.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &shallow.to_string_lossy(),
            "--depth",
            "1",
            "--quiet",
        ])
        .assert()
        .success();

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &deep.to_string_lossy(),
            "--depth",
            "6",
            "--quiet",
        ])
        .assert()
        .success();

    // Root hashes match, so comparing the shared entries (root + depth-1 entries) should pass.
    // The depth-6 manifest has extra entries, but they should show as "only in second".
    // However, the root dir hash matches, so Merkle skip covers everything.
    sumpig()
        .args([
            "compare",
            &shallow.to_string_lossy(),
            &deep.to_string_lossy(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("identical"));
}

// --- Compare format integration tests ---

#[test]
fn compare_compact_stdout_only_has_prefixed_lines() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");
    fingerprint_to(&tree, &before);

    fs::write(tree.join("file_a.txt"), "modified content").unwrap();
    fs::write(tree.join("new_file.txt"), "new").unwrap();

    let after = dir.path().join("after.txt");
    fingerprint_to(&tree, &after);

    let output = sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    // Every non-empty line on stdout should start with !, <, or >.
    for line in stdout.lines() {
        assert!(
            line.starts_with("!\t") || line.starts_with("<\t") || line.starts_with(">\t"),
            "unexpected stdout line: {line}"
        );
    }
    assert!(stdout.contains("!\t./file_a.txt\n"));
    assert!(stdout.contains(">\t./new_file.txt\n"));

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("Summary:"));
}

#[test]
fn compare_shows_depth_boundary_dirs() {
    // Create a tree with files deeper than depth 2.
    let dir = TempDir::new().unwrap();
    let tree = dir.path().join("tree");
    fs::create_dir(&tree).unwrap();
    fs::create_dir_all(tree.join("a/b/c")).unwrap();
    fs::write(tree.join("a/b/c/deep.txt"), "original").unwrap();
    fs::write(tree.join("a/shallow.txt"), "stays same").unwrap();

    let before = dir.path().join("before.txt");
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &before.to_string_lossy(),
            "--depth",
            "2",
            "--quiet",
        ])
        .assert()
        .success();

    // Modify the deep file (depth 3, beyond manifest depth 2).
    fs::write(tree.join("a/b/c/deep.txt"), "modified").unwrap();

    let after = dir.path().join("after.txt");
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &after.to_string_lossy(),
            "--depth",
            "2",
            "--quiet",
        ])
        .assert()
        .success();

    let output = sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    // The depth-2 directory ./a/b/ should appear (it's at the boundary).
    assert!(
        stdout.contains("!\t./a/b/\n"),
        "depth-boundary dir should appear on stdout, got: {stdout}"
    );
    // Ancestor directories should NOT appear.
    assert!(
        !stdout.contains("!\t./\n"),
        "root dir should not appear on stdout"
    );
    assert!(
        !stdout.contains("!\t./a/\n"),
        "intermediate dir should not appear on stdout"
    );
}

#[test]
fn compare_ancestor_dirs_hidden() {
    // Shallow change at depth 1 -- ancestor dirs (root) should not appear.
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");
    fingerprint_to(&tree, &before);

    fs::write(tree.join("file_a.txt"), "modified content").unwrap();

    let after = dir.path().join("after.txt");
    fingerprint_to(&tree, &after);

    let output = sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    // Root dir should NOT appear -- it's an ancestor, not at boundary.
    assert!(
        !stdout.contains("./\n"),
        "root dir should not appear in default output"
    );
    // The changed file should appear.
    assert!(stdout.contains("!\t./file_a.txt\n"));
}

#[test]
fn compare_summary_on_stderr_not_stdout() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");
    fingerprint_to(&tree, &before);

    fs::write(tree.join("file_a.txt"), "modified content").unwrap();

    let after = dir.path().join("after.txt");
    fingerprint_to(&tree, &after);

    let output = sumpig()
        .args([
            "compare",
            &before.to_string_lossy(),
            &after.to_string_lossy(),
        ])
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();

    assert!(
        !stdout.contains("Summary"),
        "Summary should not be on stdout"
    );
    assert!(stderr.contains("Summary:"), "Summary should be on stderr");
}

// --- Mode integration tests ---

#[test]
fn default_mode_is_content() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("manifest.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&output_file).unwrap();
    assert!(manifest.contains("# mode: content\n"));
    assert!(manifest.contains("# version: 2\n"));
    assert!(manifest.contains("# total_files: 3\n"));
}

#[test]
fn default_mode_deterministic() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let out1 = dir.path().join("run1.txt");
    let out2 = dir.path().join("run2.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out1.to_string_lossy(),
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &out2.to_string_lossy(),
        ])
        .assert()
        .success();

    let m1 = fs::read_to_string(&out1).unwrap();
    let m2 = fs::read_to_string(&out2).unwrap();
    assert_eq!(content_lines(&m1), content_lines(&m2));
}

#[test]
fn default_mode_detects_file_modification() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let before = dir.path().join("before.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &before.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    // Modify a file (changes both size and mtime).
    fs::write(tree.join("file_a.txt"), "modified content that is longer").unwrap();

    let after = dir.path().join("after.txt");
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &after.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    let m1 = fs::read_to_string(&before).unwrap();
    let m2 = fs::read_to_string(&after).unwrap();
    assert_ne!(extract_root_hash(&m1), extract_root_hash(&m2));
}

#[test]
fn metadata_flag_produces_fast_mode() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("fast.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
            "--metadata",
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&output_file).unwrap();
    assert!(manifest.contains("# mode: fast\n"));
}

#[test]
fn metadata_short_flag() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output_file = dir.path().join("fast.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &output_file.to_string_lossy(),
            "-M",
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&output_file).unwrap();
    assert!(manifest.contains("# mode: fast\n"));
}

#[test]
fn default_and_metadata_produce_different_hashes() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let fast_out = dir.path().join("fast.txt");
    let content_out = dir.path().join("content.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &fast_out.to_string_lossy(),
            "--metadata",
            "--quiet",
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &content_out.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    let fast_manifest = fs::read_to_string(&fast_out).unwrap();
    let content_manifest = fs::read_to_string(&content_out).unwrap();

    assert!(fast_manifest.contains("# mode: fast\n"));
    assert!(content_manifest.contains("# mode: content\n"));
    assert_ne!(
        extract_root_hash(&fast_manifest),
        extract_root_hash(&content_manifest)
    );
}

#[test]
fn compare_mode_mismatch_warns() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let fast_out = dir.path().join("fast.txt");
    let content_out = dir.path().join("content.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &fast_out.to_string_lossy(),
            "--metadata",
            "--quiet",
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &content_out.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    sumpig()
        .args([
            "compare",
            &fast_out.to_string_lossy(),
            &content_out.to_string_lossy(),
        ])
        .assert()
        .stderr(predicate::str::contains("mode mismatch"));
}

// --- Tag integration tests ---

#[test]
fn tag_with_no_value_produces_timestamped_file() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args(["fingerprint", &tree.to_string_lossy(), "--tag"])
        .assert()
        .success();

    let sync_dir = tree.join(".sumpig-fingerprints");
    let files: Vec<_> = fs::read_dir(&sync_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(files.len(), 1);

    // Filename should contain a timestamp pattern like "2026-03-29T".
    let filename = files[0].file_name();
    let name = filename.to_string_lossy();
    assert!(
        name.contains("T") && name.contains("-") && name.ends_with("Z.txt"),
        "expected timestamped filename, got: {name}"
    );
}

#[test]
fn tag_with_custom_name() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--tag",
            "before-upgrade",
        ])
        .assert()
        .success();

    let sync_dir = tree.join(".sumpig-fingerprints");
    let files: Vec<_> = fs::read_dir(&sync_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(files.len(), 1);

    let filename = files[0].file_name();
    let name = filename.to_string_lossy();
    assert!(
        name.ends_with("-before-upgrade.txt"),
        "expected custom tag in filename, got: {name}"
    );
}

// --- Match-settings integration tests ---

#[test]
fn match_settings_applies_depth_and_mode() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");
    let matched = dir.path().join("matched.txt");

    // Create a reference manifest with depth 3 and content mode (now the default).
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &reference.to_string_lossy(),
            "--depth",
            "3",
            "--quiet",
        ])
        .assert()
        .success();

    // Fingerprint again using --match-settings.
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &matched.to_string_lossy(),
            "--match-settings",
            &reference.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&matched).unwrap();
    assert!(manifest.contains("# depth: 3\n"));
    assert!(manifest.contains("# mode: content\n"));
}

#[test]
fn match_settings_fast_mode() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");
    let matched = dir.path().join("matched.txt");

    // Create a reference manifest in fast mode (requires --metadata flag).
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &reference.to_string_lossy(),
            "--metadata",
            "--quiet",
        ])
        .assert()
        .success();

    // Match it.
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &matched.to_string_lossy(),
            "--match-settings",
            &reference.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&matched).unwrap();
    assert!(manifest.contains("# mode: fast\n"));
    assert!(manifest.contains("# depth: 10\n"));
}

#[test]
fn match_settings_conflict_with_depth() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &reference.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--match-settings",
            &reference.to_string_lossy(),
            "--depth",
            "3",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn match_settings_conflict_with_metadata() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &reference.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--match-settings",
            &reference.to_string_lossy(),
            "-M",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn match_settings_nonexistent_file() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--match-settings",
            "/nonexistent/manifest.txt",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--match-settings"));
}

#[test]
fn match_settings_short_flag() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");
    let matched = dir.path().join("matched.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &reference.to_string_lossy(),
            "--depth",
            "2",
            "--quiet",
        ])
        .assert()
        .success();

    // Use -m short flag.
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "-o",
            &matched.to_string_lossy(),
            "-m",
            &reference.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    let manifest = fs::read_to_string(&matched).unwrap();
    assert!(manifest.contains("# depth: 2\n"));
}

#[test]
fn match_settings_prints_compare_suggestion() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");
    let matched = dir.path().join("matched.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &reference.to_string_lossy(),
            "--quiet",
        ])
        .assert()
        .success();

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &matched.to_string_lossy(),
            "--match-settings",
            &reference.to_string_lossy(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("To compare: sumpig compare"));
}

// --- Single-path compare tests ---

#[test]
fn compare_single_dir_with_two_fingerprints() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    // Create first fingerprint with a tag.
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--tag",
            "before",
            "--quiet",
        ])
        .assert()
        .success();

    // Modify a file.
    fs::write(tree.join("file_a.txt"), "modified content").unwrap();

    // Create second fingerprint with a different tag.
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--tag",
            "after",
            "--quiet",
        ])
        .assert()
        .success();

    // Compare using just the directory path.
    sumpig()
        .args(["compare", &tree.to_string_lossy()])
        .assert()
        .failure()
        .stdout(predicate::str::contains("!\t./file_a.txt"));
}

#[test]
fn compare_single_dir_identical() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--tag",
            "run1",
            "--quiet",
        ])
        .assert()
        .success();
    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--tag",
            "run2",
            "--quiet",
        ])
        .assert()
        .success();

    sumpig()
        .args(["compare", &tree.to_string_lossy()])
        .assert()
        .success()
        .stderr(predicate::str::contains("identical"));
}

#[test]
fn compare_single_dir_no_fingerprints_dir() {
    let dir = TempDir::new().unwrap();
    let tree = dir.path().join("empty_tree");
    fs::create_dir(&tree).unwrap();

    sumpig()
        .args(["compare", &tree.to_string_lossy()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(".sumpig-fingerprints"));
}

#[test]
fn compare_single_dir_one_file() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    // Default fingerprint creates exactly 1 file.
    sumpig()
        .args(["fingerprint", &tree.to_string_lossy(), "--quiet"])
        .assert()
        .success();

    sumpig()
        .args(["compare", &tree.to_string_lossy()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("expected exactly 2 files"));
}
#[test]
fn compare_single_dir_three_files() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    for tag in ["a", "b", "c"] {
        sumpig()
            .args([
                "fingerprint",
                &tree.to_string_lossy(),
                "--tag",
                tag,
                "--quiet",
            ])
            .assert()
            .success();
    }

    sumpig()
        .args(["compare", &tree.to_string_lossy()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("expected exactly 2 files"));
}

#[test]
fn hydrate_flag_accepted_and_produces_content_hashes() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let output = dir.path().join("manifest.txt");

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--hydrate",
            "--output",
            &output.to_string_lossy(),
        ])
        .assert()
        .success();

    let contents = fs::read_to_string(&output).unwrap();
    // All files should be blake3 (no dataless entries in a temp dir).
    assert!(!contents.contains("dataless:"));
    assert!(contents.contains("blake3:"));
}

// --- Ignore settings integration tests ---

/// Fingerprint with extra arguments and return the manifest text.
fn fingerprint_with(tree: &std::path::Path, output: &std::path::Path, extra: &[&str]) -> String {
    sumpig()
        .arg("fingerprint")
        .arg(tree)
        .arg("--output")
        .arg(output)
        .arg("--quiet")
        .args(extra)
        .assert()
        .success();
    fs::read_to_string(output).unwrap()
}

/// Remove the "# ignore:" line, as in manifests that do not record ignore settings.
fn remove_ignore_line(manifest: &std::path::Path) {
    let text = fs::read_to_string(manifest).unwrap();
    assert!(text.contains("# ignore: "));
    let kept: String = text
        .lines()
        .filter(|l| !l.starts_with("# ignore: "))
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(manifest, kept).unwrap();
}

#[test]
fn ignore_settings_recorded_in_header() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let out = dir.path().join("m.txt");

    assert!(fingerprint_with(&tree, &out, &[]).contains("# ignore: default\n"));
    assert!(fingerprint_with(&tree, &out, &["--ignore", "none"]).contains("# ignore: none\n"));
}

#[test]
fn no_ignore_flag_is_removed() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args(["fingerprint", &tree.to_string_lossy(), "--no-ignore"])
        .assert()
        .code(2);
}

#[test]
fn ignore_rejects_none_with_other_values() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--ignore",
            "none,default",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be combined"));
}

#[test]
#[cfg(target_os = "macos")]
fn ignore_unsynced_replaces_default_list() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    fs::create_dir(tree.join("node_modules")).unwrap();
    fs::write(tree.join("node_modules/pkg.json"), "{}").unwrap();
    fs::write(tree.join(".DS_Store"), "finder").unwrap();
    let out = dir.path().join("m.txt");

    let unsynced = fingerprint_with(&tree, &out, &["--ignore", "unsynced"]);
    assert!(unsynced.contains("# ignore: unsynced\n"));
    assert!(unsynced.contains("# sync_exclusions: 0\n"));
    assert!(unsynced.contains("node_modules/pkg.json"));
    assert!(!unsynced.contains(".DS_Store"));

    let both = fingerprint_with(&tree, &out, &["--ignore", "unsynced,default"]);
    assert!(both.contains("# ignore: default,unsynced\n"));
    assert!(!both.contains("node_modules"));
}

#[test]
#[cfg(not(target_os = "macos"))]
fn ignore_unsynced_requires_macos() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--ignore",
            "unsynced",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("only supported on macOS"));
}

#[test]
fn match_settings_applies_ignore_settings() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    fs::create_dir(tree.join("node_modules")).unwrap();
    fs::write(tree.join("node_modules/pkg.json"), "{}").unwrap();
    let reference = dir.path().join("reference.txt");
    let matched = dir.path().join("matched.txt");

    fingerprint_with(&tree, &reference, &["--ignore", "none"]);
    let manifest = fingerprint_with(&tree, &matched, &["-m", &reference.to_string_lossy()]);

    assert!(manifest.contains("# ignore: none\n"));
    assert!(manifest.contains("node_modules/pkg.json"));
}

#[test]
fn match_settings_rejects_ignore_when_recorded() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");
    fingerprint_with(&tree, &reference, &[]);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "-m",
            &reference.to_string_lossy(),
            "--ignore",
            "none",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn match_settings_uses_ignore_option_when_not_recorded() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let reference = dir.path().join("reference.txt");
    let matched = dir.path().join("matched.txt");
    fingerprint_with(&tree, &reference, &[]);
    remove_ignore_line(&reference);

    sumpig()
        .args([
            "fingerprint",
            &tree.to_string_lossy(),
            "--output",
            &matched.to_string_lossy(),
            "-m",
            &reference.to_string_lossy(),
            "--ignore",
            "none",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "does not record ignore settings, using none",
        ));
    let manifest = fs::read_to_string(&matched).unwrap();
    assert!(manifest.contains("# ignore: none\n"));
}

#[test]
fn compare_ignore_mismatch_warns() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fingerprint_with(&tree, &a, &[]);
    fingerprint_with(&tree, &b, &["--ignore", "none"]);

    sumpig()
        .arg("compare")
        .args([&a, &b])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "ignore settings mismatch (default vs none)",
        ));
}

#[test]
fn compare_unrecorded_ignore_settings_warns() {
    let dir = TempDir::new().unwrap();
    let tree = create_test_tree(&dir);
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fingerprint_with(&tree, &a, &[]);
    fingerprint_with(&tree, &b, &[]);

    sumpig()
        .arg("compare")
        .args([&a, &b])
        .assert()
        .success()
        .stderr(predicate::str::contains("ignore settings").not());

    remove_ignore_line(&b);
    sumpig()
        .arg("compare")
        .args([&a, &b])
        .assert()
        .success()
        .stderr(predicate::str::contains("b.txt: ignore settings unknown"));
}

// --- Compare --exclude integration tests ---

/// Fingerprint two copies of the test tree, where only the second has an archives/photos
/// directory and both have archives/books. Returns the two manifest paths.
fn manifests_with_missing_photos(
    dir: &TempDir,
    depth: &str,
) -> (std::path::PathBuf, std::path::PathBuf) {
    let tree = create_test_tree(dir);
    fs::create_dir_all(tree.join("archives/books")).unwrap();
    fs::write(tree.join("archives/books/b.txt"), "book").unwrap();
    let first = dir.path().join("first.txt");
    let second = dir.path().join("second.txt");
    fingerprint_with(&tree, &first, &["--depth", depth]);
    fs::create_dir_all(tree.join("archives/photos")).unwrap();
    fs::write(tree.join("archives/photos/p.jpg"), "photo").unwrap();
    fingerprint_with(&tree, &second, &["--depth", depth]);
    (first, second)
}

#[test]
fn compare_exclude_makes_remaining_trees_identical() {
    let dir = TempDir::new().unwrap();
    let (first, second) = manifests_with_missing_photos(&dir, "10");

    sumpig()
        .arg("compare")
        .args([&first, &second])
        .assert()
        .code(1);
    sumpig()
        .args(["compare", "--exclude", "archives/photos"])
        .args([&first, &second])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "./archives/photos (0 entries in first, 2 in second)",
        ))
        .stderr(predicate::str::contains(
            "Trees are identical outside the excluded paths.",
        ));
}

#[test]
fn compare_exclude_still_reports_other_differences() {
    let dir = TempDir::new().unwrap();
    let (first, second) = manifests_with_missing_photos(&dir, "10");
    let changed = fs::read_to_string(&second).unwrap();
    let line = changed
        .lines()
        .find(|l| l.ends_with("books/b.txt"))
        .unwrap();
    let altered = format!("blake3:{}\t./archives/books/b.txt", "0".repeat(32));
    fs::write(
        &second,
        changed
            .replace(line, &altered)
            .lines()
            .map(|l| match l.ends_with("\t./archives/books/") {
                true => format!("dir:{}\t./archives/books/\n", "0".repeat(32)),
                false => format!("{l}\n"),
            })
            .collect::<String>(),
    )
    .unwrap();

    sumpig()
        .args(["compare", "--exclude", "archives/photos"])
        .args([&first, &second])
        .assert()
        .code(1)
        .stdout("!\t./archives/books/b.txt\n")
        .stderr(predicate::str::contains("Excluded"));
}

#[test]
fn compare_exclude_warns_when_nothing_matches() {
    let dir = TempDir::new().unwrap();
    let (first, second) = manifests_with_missing_photos(&dir, "10");

    sumpig()
        .args(["compare", "--exclude", "archives/fotos"])
        .args([&first, &second])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "--exclude ./archives/fotos matched nothing",
        ));
}

#[test]
fn compare_exclude_deeper_than_manifest_is_an_error() {
    let dir = TempDir::new().unwrap();
    let (first, second) = manifests_with_missing_photos(&dir, "1");

    sumpig()
        .args(["compare", "--exclude", "archives/photos"])
        .args([&first, &second])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("deeper than the manifest depth"));
}
