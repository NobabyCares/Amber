/// 插件 kind 与编号目录名的纯校验函数，供 manifest 校验、UI 协议和导入流程共用。
///
/// 约束：
/// - kind 同时作为目录名与 `<kind>.wasm` 文件名，只允许 ASCII 字母/数字/`_`/`-`；
/// - 拒绝空串、超长、Windows 保留设备名（大小写不敏感）；
/// - 编号目录只接受十进制正整数且不允许前导零（`1` 合法，`01` 非法）。
const MAX_KIND_LEN: usize = 64;

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub(crate) fn is_valid_kind(kind: &str) -> bool {
    if kind.is_empty() || kind.len() > MAX_KIND_LEN {
        return false;
    }
    let bytes_ok = kind
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !bytes_ok {
        return false;
    }
    !is_windows_reserved_name(kind)
}

pub(crate) fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    WINDOWS_RESERVED_NAMES
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(stem))
}

/// 解析插件编号目录名；只接受规范十进制正整数（无 `+`、无前导零、非 0）。
pub(crate) fn parse_plugin_number(dir_name: &str) -> Option<u32> {
    if dir_name.is_empty() || !dir_name.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if dir_name.len() > 1 && dir_name.starts_with('0') {
        return None;
    }
    let number: u32 = dir_name.parse().ok()?;
    (number > 0).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_accepts_safe_ascii_names() {
        assert!(is_valid_kind("hello_wasm"));
        assert!(is_valid_kind("pdf-reader2"));
        assert!(is_valid_kind("A_B-09"));
    }

    #[test]
    fn kind_rejects_unsafe_or_reserved_names() {
        for bad in [
            "",
            "..",
            "a/b",
            "a\\b",
            "中文",
            "has space",
            "CON",
            "con.txt",
            "nul",
            "COM1",
            "lpt9.log",
        ] {
            assert!(!is_valid_kind(bad), "应拒绝 kind: {bad:?}");
        }
    }

    #[test]
    fn plugin_number_requires_canonical_positive_integer() {
        assert_eq!(parse_plugin_number("1"), Some(1));
        assert_eq!(parse_plugin_number("42"), Some(42));
        for bad in ["0", "01", "-1", "+1", "1.0", "", "abc", " 1"] {
            assert_eq!(parse_plugin_number(bad), None, "应拒绝编号目录: {bad:?}");
        }
    }
}
