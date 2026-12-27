/// Windows WebView2 运行时版本检测。
/// 仅用于判断插件 UI 的 iframe 子资源加载能力，不阻断应用启动。
#[cfg(windows)]
pub fn check_webview2_version() -> Option<String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    use windows::core::PCWSTR;

    unsafe {
        let mut version_ptr: *mut u16 = std::ptr::null_mut();
        let hr = GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version_ptr);

        if hr.is_err() || version_ptr.is_null() {
            return None;
        }

        let version = {
            let len = (0..).take_while(|&i| *version_ptr.offset(i) != 0).count();
            let slice = std::slice::from_raw_parts(version_ptr, len);
            String::from_utf16_lossy(slice)
        };

        // 释放 COM 分配的内存
        webview2_com::CoTaskMemFree(Some(version_ptr as *const _));

        Some(version)
    }
}

#[cfg(not(windows))]
pub fn check_webview2_version() -> Option<String> {
    None // 非 Windows 平台无需检测
}

/// 比较 WebView2 版本是否 >= 阈值。
/// 版本格式如 "131.0.2903.86"，按点分段逐段比较数值。
pub fn is_version_gte(version: &str, min: &str) -> bool {
    let parse =
        |s: &str| -> Vec<u64> { s.split('.').filter_map(|p| p.parse::<u64>().ok()).collect() };
    let v = parse(version);
    let m = parse(min);
    let max_len = v.len().max(m.len());
    for i in 0..max_len {
        let vi = v.get(i).copied().unwrap_or(0);
        let mi = m.get(i).copied().unwrap_or(0);
        if vi > mi {
            return true;
        }
        if vi < mi {
            return false;
        }
    }
    true // 完全相等
}
