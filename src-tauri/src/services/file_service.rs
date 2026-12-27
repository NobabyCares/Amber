use log::info;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

use crate::init::note;

use super::service_error::ServiceError;

// 1. 领域模型 / 返回数据结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteData {
    pub id: i64,
    pub name: String,
    pub content: String,
}

/// 文件查询
#[derive(Debug, Deserialize, Clone)]
pub struct FileQuery {
    pub id: i64,
    pub name: String,
}

pub struct FileService;

/// [修-安全4] 把用户可控的"文件名"收敛成纯文件名，杜绝路径穿越。
/// - Path::file_name() 取最后一段，自动剥离所有目录成分：
///   "../etc/passwd" -> "passwd"，"/etc/passwd" -> "passwd"，"a/b/../c" -> "c"
///   （注意：note_dir.join 传入绝对路径会直接丢弃 note_dir，这是 join 的坑，
///    所以绝不能把原始 name 直接 join，必须先过这个函数）
/// - 再拒绝空名 / 含 NUL 的名字
fn safe_file_name(raw: &str) -> Result<String, ServiceError> {
    Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains('\0'))
        .map(|s| s.to_string())
        .ok_or_else(|| ServiceError::Validation(format!("非法文件名: {raw}")))
}

impl FileService {
    // --- 保存笔记 ---
    pub async fn save_note(app: AppHandle, note: NoteData) -> Result<(), ServiceError> {
        // app 层只负责从 Tauri 解析出笔记根目录，其余逻辑交给可测的 save_note_at
        let root: PathBuf = note::get_note_root(&app).map_err(ServiceError::External)?;
        Self::save_note_at(&root, note).await
    }

    // --- 读取笔记 ---
    pub async fn load_note(app: AppHandle, q: &FileQuery) -> Result<NoteData, ServiceError> {
        let root: PathBuf = note::get_note_root(&app).map_err(ServiceError::External)?;
        Self::load_note_at(&root, q).await
    }

    // === 可测核心（把 IO 逻辑与 AppHandle 解耦：签名等价，只是 root 由参数注入，便于单测） ===

    /// 真正的保存逻辑：清洗文件名 -> 拼 `<root>/<id>/<name>` -> 建目录 -> 写内容
    pub(crate) async fn save_note_at(root: &Path, note: NoteData) -> Result<(), ServiceError> {
        // 1 先清洗文件名（安全4）
        let name = safe_file_name(&note.name)?;

        // 2 全部改用 tokio::fs，避免在 async fn 里跑同步阻塞 IO（健壮性5）
        let note_dir: PathBuf = root.join(note.id.to_string());

        if !tokio::fs::try_exists(&note_dir).await? {
            tokio::fs::create_dir_all(&note_dir).await?;
        }
        let file_path = note_dir.join(&name);

        tokio::fs::write(&file_path, &note.content).await?;

        info!("笔记已保存: {:?}", file_path);
        Ok(())
    }

    /// 真正的读取逻辑：文件不存在则自动建空文件并返回空内容
    pub(crate) async fn load_note_at(root: &Path, q: &FileQuery) -> Result<NoteData, ServiceError> {
        let name = safe_file_name(&q.name)?; // 安全4

        let note_dir = root.join(q.id.to_string());
        let file_path = note_dir.join(&name);

        // tokio::fs::try_exists 返回 Result<bool>，用它替换同步的 !path.exists()
        if !tokio::fs::try_exists(&file_path).await? {
            if !tokio::fs::try_exists(&note_dir).await? {
                tokio::fs::create_dir_all(&note_dir).await?;
                info!("自动创建笔记目录: {:?}", note_dir);
            }
            tokio::fs::write(&file_path, "").await?;
            info!("自动初始化空笔记文件: {:?}", file_path);

            return Ok(NoteData {
                id: q.id,
                name: q.name.clone(),
                content: String::new(),
            });
        }

        let content = tokio::fs::read_to_string(&file_path).await?;
        info!("成功读取笔记: {:?}", file_path);

        Ok(NoteData {
            id: q.id,
            name: q.name.clone(),
            content,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每个用例一个独立临时目录，避免并行互相污染；返回路径已预先创建为空目录。
    fn temp_root(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("file_svc_test_{}_{}", std::process::id(), tag));
        // 清掉上一次可能残留的，保证从空目录开始
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(root: &Path) {
        let _ = std::fs::remove_dir_all(root);
    }

    // ============ safe_file_name：纯函数，路径穿越防护（本轮核心，零依赖可直接跑） ============

    #[test]
    fn safe_name_keeps_plain_file() {
        assert_eq!(safe_file_name("readme.md").unwrap(), "readme.md");
    }

    #[test]
    fn safe_name_strips_absolute_path() {
        // 绝对路径只保留最后一段，绝不会带着 "/" 去 join（那会丢弃 note_dir）
        assert_eq!(safe_file_name("/etc/passwd").unwrap(), "passwd");
    }

    #[test]
    fn safe_name_strips_leading_traversal() {
        // "../../etc/shadow" -> "shadow"，目录成分被剥离，逃不出 note_dir
        assert_eq!(safe_file_name("../../etc/shadow").unwrap(), "shadow");
    }

    #[test]
    fn safe_name_strips_middle_traversal() {
        // 注释里点名的用例：a/b/../c -> c
        assert_eq!(safe_file_name("a/b/../c").unwrap(), "c");
    }

    #[test]
    fn safe_name_strips_trailing_slash() {
        // 结尾斜杠被忽略，得到最后一段目录名
        assert_eq!(safe_file_name("foo/bar/").unwrap(), "bar");
    }

    #[test]
    fn safe_name_strips_trailing_dot() {
        assert_eq!(safe_file_name("foo/bar/.").unwrap(), "bar");
    }

    #[test]
    fn safe_name_rejects_bare_double_dot() {
        // ".." 终止于上级目录，file_name() 返回 None -> 必须报错，否则 join 会穿越
        assert!(matches!(
            safe_file_name(".."),
            Err(ServiceError::Validation(_))
        ));
    }

    #[test]
    fn safe_name_rejects_multi_double_dot() {
        // "../.." 同样返回 None（不是 ".."），关键防线
        assert!(matches!(
            safe_file_name("../.."),
            Err(ServiceError::Validation(_))
        ));
    }

    #[test]
    fn safe_name_rejects_component_then_double_dot() {
        // "foo/.." 末尾是 ".." -> None -> Err，不会被误当成 "foo"
        assert!(matches!(
            safe_file_name("foo/.."),
            Err(ServiceError::Validation(_))
        ));
    }

    #[test]
    fn safe_name_rejects_single_dot() {
        assert!(matches!(
            safe_file_name("."),
            Err(ServiceError::Validation(_))
        ));
    }

    #[test]
    fn safe_name_rejects_root() {
        assert!(matches!(
            safe_file_name("/"),
            Err(ServiceError::Validation(_))
        ));
    }

    #[test]
    fn safe_name_rejects_empty() {
        assert!(matches!(
            safe_file_name(""),
            Err(ServiceError::Validation(_))
        ));
    }

    #[test]
    fn safe_name_rejects_nul() {
        // 含内嵌 NUL 的名字在多数文件系统上无法落盘，必须拒绝
        assert!(matches!(
            safe_file_name("a\0b"),
            Err(ServiceError::Validation(_))
        ));
    }

    // ============ save_note_at / load_note_at：真实文件系统往返（不需要 AppHandle） ============

    #[tokio::test]
    async fn save_then_load_roundtrip() {
        let root = temp_root("roundtrip");
        let note = NoteData {
            id: 1,
            name: "a.md".into(),
            content: "hello 世界".into(),
        };
        FileService::save_note_at(&root, note).await.unwrap();

        let q = FileQuery {
            id: 1,
            name: "a.md".into(),
        };
        let got = FileService::load_note_at(&root, &q).await.unwrap();

        assert_eq!(got.content, "hello 世界");
        // 注意：返回的 name 是传入的原始名（非清洗后），与生产语义一致
        assert_eq!(got.name, "a.md");
        cleanup(&root);
    }

    #[tokio::test]
    async fn save_overwrites_existing() {
        let root = temp_root("overwrite");
        FileService::save_note_at(
            &root,
            NoteData {
                id: 7,
                name: "x.txt".into(),
                content: "v1".into(),
            },
        )
        .await
        .unwrap();
        FileService::save_note_at(
            &root,
            NoteData {
                id: 7,
                name: "x.txt".into(),
                content: "v2-longer".into(),
            },
        )
        .await
        .unwrap();

        let got = FileService::load_note_at(
            &root,
            &FileQuery {
                id: 7,
                name: "x.txt".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(got.content, "v2-longer"); // 覆盖而非追加
        cleanup(&root);
    }

    #[tokio::test]
    async fn traversal_name_lands_inside_note_dir() {
        // 恶意名 "../../evil.md" 应被收敛成 "evil.md"，写入 <root>/<id>/ 下，不逃逸
        let root = temp_root("traversal");
        FileService::save_note_at(
            &root,
            NoteData {
                id: 42,
                name: "../../evil.md".into(),
                content: "leak?".into(),
            },
        )
        .await
        .unwrap();

        // 实际落盘文件：root/42/evil.md
        assert!(root.join("42").join("evil.md").exists());
        // 没有任何文件写到 note_dir 之外
        assert!(!root.join("evil.md").exists());

        // 用同样的恶意名也能读回（load 同样过 safe_file_name，落到同一路径）
        let got = FileService::load_note_at(
            &root,
            &FileQuery {
                id: 42,
                name: "../../evil.md".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(got.content, "leak?");
        cleanup(&root);
    }

    #[tokio::test]
    async fn load_creates_empty_file_when_missing() {
        // 文件不存在：应自动建目录 + 建空文件，返回空 content
        let root = temp_root("autocreate");
        let q = FileQuery {
            id: 100,
            name: "new.md".into(),
        };

        let got = FileService::load_note_at(&root, &q).await.unwrap();
        assert_eq!(got.content, "");
        assert_eq!(got.id, 100);
        // 目录与文件确实被创建
        assert!(root.join("100").join("new.md").exists());
        cleanup(&root);
    }

    #[tokio::test]
    async fn save_rejects_bad_name_without_touching_fs() {
        // 非法名应在碰文件系统之前就返回 Validation 错误
        let root = temp_root("badsave");
        let res = FileService::save_note_at(
            &root,
            NoteData {
                id: 1,
                name: "..".into(),
                content: "x".into(),
            },
        )
        .await;
        assert!(matches!(res, Err(ServiceError::Validation(_))));
        // id 目录不应被创建
        assert!(!root.join("1").exists());
        cleanup(&root);
    }

    #[tokio::test]
    async fn load_rejects_bad_name() {
        let root = temp_root("badload");
        let res = FileService::load_note_at(
            &root,
            &FileQuery {
                id: 1,
                name: "".into(),
            },
        )
        .await;
        assert!(matches!(res, Err(ServiceError::Validation(_))));
        cleanup(&root);
    }

    #[tokio::test]
    async fn save_creates_nested_id_dir() {
        // id 目录不存在时自动 create_dir_all
        let root = temp_root("nested");
        assert!(!root.join("9").exists());
        FileService::save_note_at(
            &root,
            NoteData {
                id: 9,
                name: "n.txt".into(),
                content: "c".into(),
            },
        )
        .await
        .unwrap();
        assert!(root.join("9").is_dir());
        assert!(root.join("9").join("n.txt").exists());
        cleanup(&root);
    }
}
