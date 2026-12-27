use std::fs;
use std::path::{Path, PathBuf};

use crate::model::node::Node;

pub(crate) fn path_is_valid(paths: &[String]) -> Result<(), String> {
    for p in paths {
        let root = Path::new(p);

        if !root.exists() {
            return Err(format!("路径不存在: {}", p));
        }
        if !root.is_dir() {
            return Err(format!("不是目录: {}", p));
        }
    }
    Ok(())
}

pub(crate) fn scan_file(
    path: &str,
    file_type: &[String],
    min_size_kb: u64,
) -> Result<Vec<Node>, String> {
    let root = Path::new(path);

    if !root.exists() {
        return Err(format!("路径不存在: {}", path));
    }
    if !root.is_dir() {
        return Err(format!("不是目录: {}", path));
    }

    // 后缀归一化
    let allowed: Vec<String> = file_type
        .iter()
        .map(|s| s.trim_start_matches('.').to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    // 栈：深度优先遍历
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut nodes: Vec<Node> = Vec::new();

    while let Some(current) = stack.pop() {
        let entries = match fs::read_dir(&current) {
            Ok(e) => e,
            Err(_) => continue, // 跳过没权限的目录
        };

        for entry in entries.flatten() {
            let p = entry.path();

            if p.is_dir() {
                // 目录：入队，等后续处理
                stack.push(p);
                continue;
            }
            if !p.is_file() {
                continue;
            }
            // ✅ 只算一次
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            // 后缀筛选
            if !allowed.is_empty() && !allowed.contains(&ext) {
                continue;
            }
            // 大小筛选
            if min_size_kb > 0 {
                let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                if size <= min_size_kb * 1024 {
                    continue;
                }
            }

            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();

            let hash = String::new();

            // 保存到数据库
            nodes.push(Node::new(name, hash, p.to_string_lossy().to_string(), ext));
        }
    }

    Ok(nodes)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    // ============ 测试辅助 ============

    /// 创建临时目录（Drop 时自动删除）
    fn temp_dir() -> TempDir {
        TempDir::new().expect("创建临时目录失败")
    }

    /// 在目录下创建文件（自动建父目录）
    fn write_file(dir: &Path, rel: &str, content: &[u8]) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, content).unwrap();
    }

    // ============ path_is_valid ============

    #[test]
    fn path_is_valid_existing_dir() {
        let tmp = temp_dir();
        let paths = vec![tmp.path().to_string_lossy().to_string()];
        assert!(path_is_valid(&paths).is_ok());
    }

    #[test]
    fn path_is_valid_empty_list() {
        // 边界：空列表算通过（没有路径需要验证）
        assert!(path_is_valid(&[]).is_ok());
    }

    #[test]
    fn path_is_valid_not_exist() {
        let paths = vec!["/this/should/not/exist/xyz_12345".to_string()];
        let err = path_is_valid(&paths).unwrap_err();
        assert!(err.contains("路径不存在"));
    }

    #[test]
    fn path_is_valid_is_file() {
        let tmp = temp_dir();
        let file_path = tmp.path().join("a.txt");
        fs::write(&file_path, b"hi").unwrap();

        let paths = vec![file_path.to_string_lossy().to_string()];
        let err = path_is_valid(&paths).unwrap_err();
        assert!(err.contains("不是目录"));
    }

    #[test]
    fn path_is_valid_multiple_ok() {
        let tmp1 = temp_dir();
        let tmp2 = temp_dir();
        let paths = vec![
            tmp1.path().to_string_lossy().to_string(),
            tmp2.path().to_string_lossy().to_string(),
        ];
        assert!(path_is_valid(&paths).is_ok());
    }

    #[test]
    fn path_is_valid_one_bad() {
        let tmp = temp_dir();
        let paths = vec![
            tmp.path().to_string_lossy().to_string(),
            "/this/does/not/exist".to_string(),
        ];
        assert!(path_is_valid(&paths).is_err());
    }

    // ============ scan_file ============

    #[test]
    fn scan_file_dir_not_exist() {
        let err = scan_file("/this/does/not/exist", &[], 0).unwrap_err();
        assert!(err.contains("路径不存在"));
    }

    #[test]
    fn scan_file_path_is_file() {
        let tmp = temp_dir();
        let file = tmp.path().join("a.txt");
        fs::write(&file, b"hi").unwrap();

        let err = scan_file(file.to_str().unwrap(), &[], 0).unwrap_err();
        assert!(err.contains("不是目录"));
    }

    #[test]
    fn scan_file_empty_dir() {
        let tmp = temp_dir();
        let nodes = scan_file(tmp.path().to_str().unwrap(), &[], 0).unwrap();
        assert_eq!(nodes.len(), 0);
    }

    #[test]
    fn scan_file_filter_by_ext() {
        let tmp = temp_dir();
        write_file(tmp.path(), "a.txt", b"a");
        write_file(tmp.path(), "b.txt", b"b");
        write_file(tmp.path(), "c.md", b"c");
        write_file(tmp.path(), "d.json", b"d");

        let nodes = scan_file(tmp.path().to_str().unwrap(), &["txt".to_string()], 0).unwrap();

        // 数量：只保留 a、b
        assert_eq!(nodes.len(), 2);

        // 精确断言名字集合（顺序无关）
        let mut names: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["a", "b"]);
    }

    #[test]
    fn scan_file_empty_file_type_returns_all() {
        // 空后缀列表 = 不筛选，返回所有文件
        let tmp = temp_dir();
        write_file(tmp.path(), "a.txt", b"a");
        write_file(tmp.path(), "b.md", b"b");
        write_file(tmp.path(), "c.json", b"c");

        let nodes = scan_file(tmp.path().to_str().unwrap(), &[], 0).unwrap();
        assert_eq!(nodes.len(), 3);
    }

    #[test]
    fn scan_file_ext_case_insensitive() {
        // .TXT / .Txt / .txt 都应匹配 "txt"
        let tmp = temp_dir();
        write_file(tmp.path(), "a.TXT", b"a");
        write_file(tmp.path(), "b.Txt", b"b");
        write_file(tmp.path(), "c.txt", b"c");
        write_file(tmp.path(), "d.md", b"d");

        let nodes = scan_file(tmp.path().to_str().unwrap(), &["txt".to_string()], 0).unwrap();

        assert_eq!(nodes.len(), 3);
    }

    #[test]
    fn scan_file_ext_with_dot() {
        // 归一化：".txt" 应该和 "txt" 等价
        let tmp = temp_dir();
        write_file(tmp.path(), "a.txt", b"a");

        let nodes = scan_file(tmp.path().to_str().unwrap(), &[".txt".to_string()], 0).unwrap();

        assert_eq!(nodes.len(), 1);
    }

    #[test]
    fn scan_file_ext_empty_in_list_ignored() {
        // 列表里混入空字符串，应被过滤
        let tmp = temp_dir();
        write_file(tmp.path(), "a.txt", b"a");
        write_file(tmp.path(), "b.md", b"b");

        let nodes = scan_file(
            tmp.path().to_str().unwrap(),
            &["".to_string(), "txt".to_string()],
            0,
        )
        .unwrap();

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].file_type, "txt");
    }

    #[test]
    fn scan_file_multiple_ext() {
        let tmp = temp_dir();
        write_file(tmp.path(), "a.txt", b"a");
        write_file(tmp.path(), "b.md", b"b");
        write_file(tmp.path(), "c.json", b"c");

        let nodes = scan_file(
            tmp.path().to_str().unwrap(),
            &["txt".to_string(), "md".to_string()],
            0,
        )
        .unwrap();

        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn scan_file_size_filter() {
        // 文件大小 > 1KB 才保留
        let tmp = temp_dir();
        write_file(tmp.path(), "small.txt", b"a"); // 1 字节
        write_file(tmp.path(), "big.txt", &vec![0u8; 2048]); // 2KB

        let nodes = scan_file(
            tmp.path().to_str().unwrap(),
            &["txt".to_string()],
            1, // 1KB 阈值
        )
        .unwrap();

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].name, "big");
    }

    #[test]
    fn scan_file_size_zero_no_filter() {
        // size = 0 表示不筛选
        let tmp = temp_dir();
        write_file(tmp.path(), "tiny.txt", b"a");
        write_file(tmp.path(), "huge.txt", &vec![0u8; 4096]);

        let nodes = scan_file(tmp.path().to_str().unwrap(), &["txt".to_string()], 0).unwrap();

        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn scan_file_recursive() {
        // 子目录的文件也要扫到
        let tmp = temp_dir();
        write_file(tmp.path(), "a.txt", b"a");
        write_file(tmp.path(), "sub/b.txt", b"b");
        write_file(tmp.path(), "sub/deep/c.txt", b"c");

        let nodes = scan_file(tmp.path().to_str().unwrap(), &["txt".to_string()], 0).unwrap();

        assert_eq!(nodes.len(), 3);
    }

    #[test]
    fn scan_file_node_fields() {
        // 验证 Node 的字段被正确填充
        let tmp = temp_dir();
        write_file(tmp.path(), "hello.txt", b"x");

        let nodes = scan_file(tmp.path().to_str().unwrap(), &["txt".to_string()], 0).unwrap();

        assert_eq!(nodes.len(), 1);
        let node = &nodes[0];
        assert_eq!(node.name, "hello"); // file_stem，不含后缀
        assert_eq!(node.file_type, "txt");
        assert!(node.path.ends_with("hello.txt")); // 完整路径
        assert!(node.hash.is_empty()); // TODO: 暂时为空
    }

    #[test]
    fn scan_file_no_ext_file() {
        // 没有后缀的文件（如 README），ext 为空字符串
        let tmp = temp_dir();
        write_file(tmp.path(), "README", b"hi");

        // 筛 txt 时应该被过滤掉
        let nodes = scan_file(tmp.path().to_str().unwrap(), &["txt".to_string()], 0).unwrap();
        assert_eq!(nodes.len(), 0);

        // 不筛时应该返回
        let nodes = scan_file(tmp.path().to_str().unwrap(), &[], 0).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].file_type, "");
    }
}
