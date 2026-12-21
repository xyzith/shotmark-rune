use std::path::Path;

const SCREENSHOT_OWNER: &str = "SnippingTool";

pub fn is_screenshot_owner(exe_path: &str) -> bool {
    let file_name = exe_path.rsplit(['\\', '/']).next().unwrap_or("");
    Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| stem.eq_ignore_ascii_case(SCREENSHOT_OWNER))
}

#[cfg(windows)]
pub fn clipboard_owner_exe() -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::DataExchange::GetClipboardOwner;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    use windows::core::PWSTR;

    // SAFETY: plain Win32 queries on handles we own and close; buffers outlive the calls.
    unsafe {
        let owner = GetClipboardOwner().ok().filter(|h| !h.is_invalid())?;
        let mut pid = 0u32;
        GetWindowThreadProcessId(owner, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

#[cfg(not(windows))]
pub fn clipboard_owner_exe() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::is_screenshot_owner;

    #[test]
    fn snipping_tool_full_path_is_screenshot() {
        assert!(is_screenshot_owner(
            r"C:\Program Files\WindowsApps\Microsoft.ScreenSketch_11.2610.23.0_x64__8wekyb3d8bbwe\SnippingTool\SnippingTool.exe"
        ));
    }

    #[test]
    fn match_ignores_case() {
        assert!(is_screenshot_owner(r"C:\x\snippingtool.EXE"));
    }

    #[test]
    fn other_programs_are_not_screenshots() {
        assert!(!is_screenshot_owner(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"));
        assert!(!is_screenshot_owner(""));
        assert!(!is_screenshot_owner(r"C:\x\NotSnippingTool.exe"));
    }
}
