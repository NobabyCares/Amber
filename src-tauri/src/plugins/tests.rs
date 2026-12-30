use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::error::PluginError;
use super::manager::PluginManager;
use super::manifest::PluginManifest;
use super::types::{PluginArgs, PluginConfig};

const HELLO_WASM: &[u8] = include_bytes!("../../tests/fixtures/hello_wasm.wasm");
const ECHO_WASM: &[u8] = include_bytes!("../../tests/fixtures/echo_wasm.wasm");
const LOOP_WASM: &[u8] = include_bytes!("../../tests/fixtures/loop_wasm.wasm");
const FS_WASM: &[u8] = include_bytes!("../../tests/fixtures/fs_wasm.wasm");

fn manifest_json(kind: &str, kind_close: bool, ui: bool) -> String {
    format!(
        r#"{{
            "id": "{kind}",
            "name": "Test {kind}",
            "version": "0.1.0",
            "author": "tester",
            "description": "test plugin",
            "kind": "{kind}",
            "ui": {ui},
            "kind_close": {kind_close},
            "unknown_field": "ignored"
        }}"#
    )
}

fn write_plugin(root: &Path, kind: &str, wasm: &[u8], kind_close: bool) {
    fs::create_dir_all(root).unwrap();
    fs::write(
        root.join("manifest.json"),
        manifest_json(kind, kind_close, true),
    )
    .unwrap();
    fs::write(root.join(format!("{kind}.wasm")), wasm).unwrap();
}

fn args(kind: &str, index: Option<u32>, content: &str) -> PluginArgs {
    PluginArgs {
        index,
        kind: kind.to_string(),
        content: content.to_string(),
    }
}

fn make_zip_entries(path: &Path, entries: Vec<(String, Vec<u8>)>) -> PathBuf {
    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        zip.start_file(name, options).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap();
    path.to_path_buf()
}

fn make_plugin_zip(
    path: &Path,
    prefix: &str,
    kind: &str,
    kind_close: bool,
    wasm: &[u8],
    with_ui: bool,
) -> PathBuf {
    let mut entries = vec![
        (
            format!("{prefix}manifest.json"),
            manifest_json(kind, kind_close, with_ui).into_bytes(),
        ),
        (format!("{prefix}{kind}.wasm"), wasm.to_vec()),
        (format!("{prefix}style.css"), b".test{color:red}".to_vec()),
    ];
    if with_ui {
        entries.push((
            format!("{prefix}ui/index.html"),
            b"<!doctype html><html><body>ok</body></html>".to_vec(),
        ));
    }
    make_zip_entries(path, entries)
}

#[test]
fn manifest_parses_new_fields_and_ignores_extra_fields() {
    let manifest = PluginManifest::from_json(&manifest_json("hello_wasm", true, false)).unwrap();
    assert_eq!(manifest.id, "hello_wasm");
    assert_eq!(manifest.kind, "hello_wasm");
    assert!(manifest.kind_close);
    assert!(!manifest.ui);
    assert_eq!(manifest.author.as_deref(), Some("tester"));
}

#[test]
fn manifest_rejects_missing_required_and_invalid_kind() {
    let missing_ui = r#"{"id":"x","name":"x","version":"1","kind":"x","kind_close":true}"#;
    assert!(PluginManifest::from_json(missing_ui).is_err());

    let bad_kind = manifest_json("../escape", true, false);
    assert!(PluginManifest::from_json(&bad_kind).is_err());

    let reserved = manifest_json("CON", true, false);
    assert!(PluginManifest::from_json(&reserved).is_err());
}

#[tokio::test]
async fn dispatch_hello_wasm_returns_html_and_creates_empty_style() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("hello_wasm");
    write_plugin(&root, "hello_wasm", HELLO_WASM, true);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    let infos = manager.initial_scan().unwrap();
    assert_eq!(infos.len(), 1);
    assert!(infos[0].valid);

    let result = manager
        .dispatch(&args("hello_wasm", None, "ignored"))
        .await
        .unwrap();
    assert!(result.html.contains("welcome to wasm"));
    assert_eq!(result.css, "");
    assert!(root.join("style.css").is_file());

    // style 每次读取最新内容，不缓存
    fs::write(root.join("style.css"), ".x{color:red}").unwrap();
    let style = manager
        .get_style(&args("hello_wasm", None, ""))
        .await
        .unwrap();
    assert_eq!(style, ".x{color:red}");
}

#[tokio::test]
async fn dispatch_paired_tag_passes_content_and_supports_empty_content() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("echo_test");
    write_plugin(&root, "echo_test", ECHO_WASM, false);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    let with_content = manager
        .dispatch(&args("echo_test", None, "a < b"))
        .await
        .unwrap();
    assert_eq!(with_content.html, "<p>a < b</p>");

    let empty = manager
        .dispatch(&args("echo_test", None, ""))
        .await
        .unwrap();
    assert_eq!(empty.html, "<p></p>");
}

#[tokio::test]
async fn select_plugin_uses_smallest_valid_index_and_respects_explicit_index() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let first = plugins_dir.join("2").join("hello_wasm");
    let second = plugins_dir.join("5").join("hello_wasm");
    write_plugin(&first, "hello_wasm", HELLO_WASM, true);
    write_plugin(&second, "hello_wasm", HELLO_WASM, true);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    // 两个目录同 kind 均有效时，默认选编号最小的 2；显式编号 5 也能调用
    let default_call = manager
        .dispatch(&args("hello_wasm", None, ""))
        .await
        .unwrap();
    assert!(default_call.html.contains("welcome to wasm"));

    let explicit = manager
        .dispatch(&args("hello_wasm", Some(5), ""))
        .await
        .unwrap();
    assert!(explicit.html.contains("welcome to wasm"));

    let missing = manager
        .dispatch(&args("hello_wasm", Some(99), ""))
        .await
        .unwrap_err();
    assert!(matches!(missing, PluginError::NotFound(_)));
}

#[tokio::test]
async fn refresh_marks_signature_mismatch_as_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("hello_wasm");
    // 组件实际是 () -> string，但 manifest 声称 kind_close=false 需要 (string) -> string
    write_plugin(&root, "hello_wasm", HELLO_WASM, false);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    let scanned = manager.initial_scan().unwrap();
    assert!(scanned[0].valid, "启动扫描只读 manifest，不编译 WASM");

    let refreshed = manager.refresh().unwrap();
    assert!(!refreshed[0].valid);
    assert!(refreshed[0].error.as_deref().unwrap_or("").contains("签名"));

    // 替换为签名匹配的 WASM 后刷新可恢复
    fs::copy(
        fixtures_dir().join("echo_wasm.wasm"),
        root.join("hello_wasm.wasm"),
    )
    .unwrap();
    let refreshed = manager.refresh().unwrap();
    assert!(refreshed[0].valid);
}

#[tokio::test]
async fn refresh_marks_missing_wasm_as_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("hello_wasm");
    write_plugin(&root, "hello_wasm", HELLO_WASM, true);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();
    fs::remove_file(root.join("hello_wasm.wasm")).unwrap();

    let refreshed = manager.refresh().unwrap();
    assert!(!refreshed[0].valid);
    assert!(
        refreshed[0]
            .error
            .as_deref()
            .unwrap_or("")
            .contains("缺少 WASM")
    );
}

#[tokio::test]
async fn dispatch_times_out_on_infinite_loop() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("loop_test");
    write_plugin(&root, "loop_test", LOOP_WASM, true);

    let config = PluginConfig {
        call_timeout: Duration::from_millis(100),
        ..PluginConfig::default()
    };
    let manager = PluginManager::with_config(plugins_dir.clone(), config).unwrap();
    manager.initial_scan().unwrap();

    let err = manager
        .dispatch(&args("loop_test", None, ""))
        .await
        .unwrap_err();
    assert!(matches!(err, PluginError::Timeout(_)), "实际错误: {err}");
}

#[tokio::test]
async fn dispatch_grants_only_plugin_directory_filesystem_access() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("fs_test");
    write_plugin(&root, "fs_test", FS_WASM, true);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    let result = manager.dispatch(&args("fs_test", None, "")).await.unwrap();
    assert!(
        result.html.contains("self=true;parent=false;abs=false"),
        "沙箱结果异常: {}",
        result.html
    );
    assert_eq!(fs::read_to_string(root.join("probe.txt")).unwrap(), "ok");
    assert!(!plugins_dir.join("1").join("escape.txt").exists());
    assert!(!Path::new("/tmp/amber-plugin-escape.txt").exists());
}

#[tokio::test]
async fn import_zip_assigns_numbers_and_replaces_same_kind_preserving_number() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    // 平铺 zip 给新 kind 分配编号 1
    let hello_zip = make_plugin_zip(
        &dir.path().join("hello.zip"),
        "",
        "hello_wasm",
        true,
        HELLO_WASM,
        true,
    );
    let imported = manager.import_zip(&hello_zip).unwrap();
    assert_eq!(imported.index, 1);
    assert_eq!(imported.kind, "hello_wasm");
    assert!(imported.valid);
    let installed = plugins_dir.join("1").join("hello_wasm");
    assert!(installed.join("manifest.json").is_file());
    assert!(installed.join("hello_wasm.wasm").is_file());
    assert!(installed.join("style.css").is_file());
    assert!(installed.join("ui/index.html").is_file());

    // 套一层目录的新 kind 分配下一个编号 2
    let echo_zip = make_plugin_zip(
        &dir.path().join("echo.zip"),
        "wrapper/echo_test/",
        "echo_test",
        false,
        ECHO_WASM,
        false,
    );
    let echo = manager.import_zip(&echo_zip).unwrap();
    assert_eq!(echo.index, 2);
    assert_eq!(echo.kind, "echo_test");

    // 同 kind 再导入保留原编号 1，且旧目录内容被替换
    let hello_zip_v2 = make_plugin_zip(
        &dir.path().join("hello2.zip"),
        "pkg/",
        "hello_wasm",
        true,
        HELLO_WASM,
        true,
    );
    fs::write(installed.join("stale.txt"), "old").unwrap();
    let reimported = manager.import_zip(&hello_zip_v2).unwrap();
    assert_eq!(reimported.index, 1);
    assert!(!installed.join("stale.txt").exists());
    let infos = manager.list().unwrap();
    assert_eq!(infos.len(), 2);
    assert_eq!(infos[0].index, 1);
    assert_eq!(infos[1].index, 2);
}

#[tokio::test]
async fn imports_real_hello_wasm_zip_and_dispatches_with_ui_and_style() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    let zip_path = fixtures_dir().join("hello_wasm.zip");
    let imported = manager.import_zip(&zip_path).unwrap();
    assert_eq!(imported.index, 1);
    assert_eq!(imported.kind, "hello_wasm");
    assert!(imported.valid);

    let result = manager
        .dispatch(&args("hello_wasm", None, "ignored"))
        .await
        .unwrap();
    assert!(result.html.contains("welcome to wasm"));
    assert!(result.html.starts_with("<div"), "应只返回 HTML 片段");
    assert!(result.css.contains(".para-demo"));

    let url = manager.ui_url("hello_wasm", None).await.unwrap();
    assert!(url.ends_with("/plugins/1/hello_wasm/ui/index.html"));
    assert_eq!(
        manager
            .get_style(&args("hello_wasm", None, ""))
            .await
            .unwrap(),
        result.css
    );
}

fn assert_import_rejected(entries: Vec<(String, Vec<u8>)>, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    let zip_path = make_zip_entries(&dir.path().join("bad.zip"), entries);
    let err = manager.import_zip(&zip_path).unwrap_err();
    assert!(
        err.to_string().contains(expected),
        "错误应包含 {expected:?}，实际: {err}"
    );
    assert!(manager.list().unwrap().is_empty());
    assert!(
        !plugins_dir.join("1").exists(),
        "失败的导入不应留下编号目录"
    );
}

fn minimal_plugin_entries(kind: &str, kind_close: bool) -> Vec<(String, Vec<u8>)> {
    vec![
        (
            "manifest.json".to_string(),
            manifest_json(kind, kind_close, false).into_bytes(),
        ),
        (format!("{kind}.wasm"), HELLO_WASM.to_vec()),
    ]
}

#[test]
fn import_rejects_zip_slip_traversal() {
    let mut entries = minimal_plugin_entries("hello_wasm", true);
    entries.push(("../evil.txt".to_string(), b"bad".to_vec()));
    assert_import_rejected(entries, "路径越界");
}

#[test]
fn import_rejects_backslash_path() {
    let mut entries = minimal_plugin_entries("hello_wasm", true);
    entries.push(("dir\\evil.txt".to_string(), b"bad".to_vec()));
    assert_import_rejected(entries, "非法字符");
}

#[test]
fn import_rejects_absolute_path() {
    let mut entries = minimal_plugin_entries("hello_wasm", true);
    entries.push(("/tmp/evil.txt".to_string(), b"bad".to_vec()));
    assert_import_rejected(entries, "绝对路径");
}

#[test]
fn import_rejects_windows_reserved_name() {
    let mut entries = minimal_plugin_entries("hello_wasm", true);
    entries.push(("CON.txt".to_string(), b"bad".to_vec()));
    assert_import_rejected(entries, "保留名");
}

#[test]
fn import_rejects_missing_manifest() {
    let entries = vec![("hello_wasm.wasm".to_string(), HELLO_WASM.to_vec())];
    assert_import_rejected(entries, "缺少 manifest.json");
}

#[test]
fn import_rejects_multiple_manifests() {
    let mut entries = minimal_plugin_entries("hello_wasm", true);
    entries.push((
        "nested/manifest.json".to_string(),
        manifest_json("other", true, false).into_bytes(),
    ));
    assert_import_rejected(entries, "多个 manifest.json");
}

#[test]
fn import_rejects_symlink_entry() {
    let dir = tempfile::tempdir().unwrap();
    let zip_path = dir.path().join("symlink.zip");
    let file = fs::File::create(&zip_path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let normal = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in [
        (
            "manifest.json".to_string(),
            manifest_json("hello_wasm", true, false).into_bytes(),
        ),
        ("hello_wasm.wasm".to_string(), HELLO_WASM.to_vec()),
    ] {
        zip.start_file(name, normal).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.add_symlink("link", "/etc/passwd", normal).unwrap();
    zip.finish().unwrap();

    let plugins_dir = dir.path().join("plugins");
    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();
    let err = manager.import_zip(&zip_path).unwrap_err();
    assert!(err.to_string().contains("符号链接"), "实际错误: {err}");
}

#[test]
fn import_rejects_wrong_wasm_filename() {
    let entries = vec![
        (
            "manifest.json".to_string(),
            manifest_json("hello_wasm", true, false).into_bytes(),
        ),
        ("wrong.wasm".to_string(), HELLO_WASM.to_vec()),
    ];
    assert_import_rejected(entries, "缺少 WASM 文件 hello_wasm.wasm");
}

#[test]
fn import_rejects_wasm_signature_mismatch() {
    let entries = minimal_plugin_entries("hello_wasm", false);
    assert_import_rejected(entries, "签名");
}

#[tokio::test]
async fn backup_archives_plugins_directory_and_rejects_target_inside_it() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("hello_wasm");
    write_plugin(&root, "hello_wasm", HELLO_WASM, true);
    fs::create_dir_all(plugins_dir.join(".import-leftover")).unwrap();
    fs::write(
        plugins_dir.join(".import-leftover").join("secret.txt"),
        "skip",
    )
    .unwrap();

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    let target = dir.path().join("backup").join("plugins-backup.zip");
    let saved = manager.backup_plugins(&target).unwrap();
    assert_eq!(saved, target.to_string_lossy());

    let file = fs::File::open(&target).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().to_string())
        .collect();
    assert!(names.contains(&"plugins/1/hello_wasm/manifest.json".to_string()));
    assert!(names.contains(&"plugins/1/hello_wasm/hello_wasm.wasm".to_string()));
    assert!(
        names.iter().all(|name| !name.contains(".import-leftover")),
        "不应备份临时目录: {names:?}"
    );

    let err = manager
        .backup_plugins(&plugins_dir.join("inside.zip"))
        .unwrap_err();
    assert!(err.to_string().contains("插件目录内部"));
}

#[tokio::test]
async fn ui_url_requires_ui_flag_and_existing_entry_inside_ui_dir() {
    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("hello_wasm");
    write_plugin(&root, "hello_wasm", HELLO_WASM, true);

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();

    // ui:true 但缺少 ui/index.html 时打开 UI 报错
    let err = manager.ui_url("hello_wasm", None).await.unwrap_err();
    assert!(err.to_string().contains("缺少"), "实际错误: {err}");

    fs::create_dir_all(root.join("ui")).unwrap();
    fs::write(root.join("ui").join("index.html"), "ok").unwrap();
    let url = manager.ui_url("hello_wasm", None).await.unwrap();
    assert!(url.ends_with("/plugins/1/hello_wasm/ui/index.html"));
    assert!(url.starts_with("plugin-ui://") || url.starts_with("http://plugin-ui.localhost"));

    // ui:false 时忽略已有 ui 目录，仍返回错误
    let manifest = manifest_json("hello_wasm", true, false);
    fs::write(root.join("manifest.json"), manifest).unwrap();
    manager.refresh().unwrap();
    let err = manager.ui_url("hello_wasm", None).await.unwrap_err();
    assert!(err.to_string().contains("未启用 UI"), "实际错误: {err}");
}

#[cfg(unix)]
#[tokio::test]
async fn ui_url_rejects_ui_dir_symlink_escape() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let plugins_dir = dir.path().join("plugins");
    let root = plugins_dir.join("1").join("hello_wasm");
    write_plugin(&root, "hello_wasm", HELLO_WASM, true);

    let outside = dir.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("index.html"), "outside").unwrap();
    symlink(&outside, root.join("ui")).unwrap();

    let manager = PluginManager::new(plugins_dir.clone()).unwrap();
    manager.initial_scan().unwrap();
    let err = manager.ui_url("hello_wasm", None).await.unwrap_err();
    assert!(err.to_string().contains("越界"), "实际错误: {err}");
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}
