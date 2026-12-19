//! User-visible text in every supported language. Adding a language means
//! adding a `Lang` variant and one more `Strings` value; the compiler then
//! points at anything that is missing.

use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    ZhTw,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::ZhTw];

    /// The value stored in the settings file's `Language` key.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::ZhTw => "zh-TW",
        }
    }

    /// The language's own name, for the language picker.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::ZhTw => "繁體中文",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code.trim()))
    }

    /// Maps a Windows language id to a supported language. Traditional
    /// Chinese locales (Taiwan, Hong Kong, Macau) get zh-TW; everything else
    /// English.
    pub fn from_langid(langid: u16) -> Lang {
        match langid {
            0x0404 | 0x0C04 | 0x1404 => Lang::ZhTw,
            _ => Lang::En,
        }
    }

    pub fn system() -> Lang {
        Lang::from_langid(unsafe { GetUserDefaultUILanguage() })
    }

    /// The language to use for a `Language` setting: the one it names, or
    /// the Windows display language when it is empty or unknown.
    pub fn resolve(setting: &str) -> Lang {
        Lang::from_code(setting).unwrap_or_else(Lang::system)
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::ZhTw => &ZH_TW,
        }
    }
}

pub struct Strings {
    // Settings window
    pub window_title: &'static str,
    pub mode: &'static str,
    pub mode_simple: &'static str,
    pub mode_simple_hint: &'static str,
    pub mode_dynamic: &'static str,
    pub mode_dynamic_hint: &'static str,
    /// Windows 10's name for dynamic mode.
    pub mode_split: &'static str,
    pub mode_split_hint: &'static str,
    pub tab_appearance: &'static str,
    pub tab_behaviour: &'static str,
    pub tab_general: &'static str,
    pub segment: &'static str,
    pub show_segment: &'static str,
    pub clock_hint: &'static str,
    pub width: &'static str,
    pub taskbar: &'static str,
    pub app_list: &'static str,
    pub tray: &'static str,
    pub widgets: &'static str,
    pub clock: &'static str,
    pub guests: &'static str,
    pub guests_hint: &'static str,
    pub guests_join_tray: &'static str,
    pub guests_join_tray_hint: &'static str,
    pub guests_joined_note: &'static str,
    pub corner_radius: &'static str,
    pub margins: &'static str,
    pub top: &'static str,
    pub bottom: &'static str,
    pub left: &'static str,
    pub right: &'static str,
    pub autohide: &'static str,
    pub autohide_modes: [&'static str; 3],
    pub timing: &'static str,
    pub hover_before_showing: &'static str,
    pub wait_before_hiding: &'static str,
    pub fill_on_maximise: &'static str,
    pub fill_on_task_switch: &'static str,
    pub windows_under_taskbar: &'static str,
    pub windows_under_taskbar_hint: &'static str,
    pub segments_on_hover: &'static str,
    pub segments_on_hover_hint: &'static str,
    pub translucenttb: &'static str,
    pub run_at_startup: &'static str,
    pub language: &'static str,
    pub language_auto: &'static str,
    pub revert: &'static str,
    pub settings_file: &'static str,
    pub open_settings_file: &'static str,
    pub autosave_note: &'static str,
    pub saved: &'static str,
    pub not_saved: &'static str,
    pub load_error_title: &'static str,
    pub load_error_hint: &'static str,
    pub core_exe_missing: &'static str,
    pub startup_blocked: &'static str,
    // Tray menu
    pub tray_simple_mode: &'static str,
    pub tray_dynamic_mode: &'static str,
    pub tray_settings: &'static str,
    pub tray_reload: &'static str,
    pub tray_open_log: &'static str,
    pub tray_exit: &'static str,
    pub already_running: &'static str,
    pub cannot_read_settings: &'static str,
}

pub static EN: Strings = Strings {
    window_title: "RoundedTB settings",
    mode: "Mode",
    mode_simple: "Simple",
    mode_simple_hint: "The whole taskbar as one rounded piece",
    mode_dynamic: "Dynamic",
    mode_dynamic_hint: "Separate rounded segments",
    mode_split: "Split",
    mode_split_hint: "Unlock the taskbar, add a toolbar, drag its handle",
    tab_appearance: "Appearance",
    tab_behaviour: "Behaviour",
    tab_general: "General",
    segment: "Segment",
    show_segment: "Show this segment",
    clock_hint: "Secondary taskbars only; on the main one the clock is part of the tray",
    width: "Width",
    taskbar: "Taskbar",
    app_list: "App list",
    tray: "Tray",
    widgets: "Widgets",
    clock: "Secondary clock",
    guests: "Plug-ins",
    guests_hint: "Widgets other programs put on the taskbar, such as Argus",
    guests_join_tray: "Make them part of the tray",
    guests_join_tray_hint: "One piece with the tray: same shape, shown and hidden together",
    guests_joined_note: "Using the tray's settings",
    corner_radius: "Corner radius",
    margins: "Margins",
    top: "Top",
    bottom: "Bottom",
    left: "Left",
    right: "Right",
    autohide: "Autohide",
    autohide_modes: ["Always show", "Hide, show on hover", "Show on desktop"],
    timing: "Autohide timing",
    hover_before_showing: "Hover before showing",
    wait_before_hiding: "Wait before hiding",
    fill_on_maximise: "Full taskbar while a window is maximised",
    fill_on_task_switch: "Also while Alt+Tab / Win+Tab is open",
    windows_under_taskbar: "Maximised and snapped windows go under the taskbar",
    windows_under_taskbar_hint: "The taskbar floats over them; clicks outside its segments reach the window",
    segments_on_hover: "Show the tray and widgets only on hover",
    segments_on_hover_hint: "Dynamic mode. Win+F2 switches the tray segment on or off",
    translucenttb: "TranslucentTB integration",
    run_at_startup: "Run when I sign in",
    language: "Language",
    language_auto: "Same as Windows",
    revert: "Undo all changes",
    settings_file: "Settings file",
    open_settings_file: "Open settings file",
    autosave_note: "Changes are saved and applied as you make them.",
    saved: "Saved",
    not_saved: "Not saved",
    load_error_title: "The settings file cannot be read",
    load_error_hint: "Fix or delete the file, then open this window again. Nothing has been changed.",
    core_exe_missing: "roundedtb.exe is not next to this program",
    startup_blocked: "Windows has startup switched off for RoundedTB; turn it on in Settings > Apps > Startup",
    tray_simple_mode: "simple mode",
    tray_dynamic_mode: "dynamic mode",
    tray_settings: "Settings...",
    tray_reload: "Reload settings",
    tray_open_log: "Open log",
    tray_exit: "Exit",
    already_running: "RoundedTB is already running.\n\nExit the other one first (the C# and Rust versions share one lock so they never both shape the taskbar).",
    cannot_read_settings: "Cannot read the settings file.",
};

pub static ZH_TW: Strings = Strings {
    window_title: "RoundedTB 設定",
    mode: "模式",
    mode_simple: "簡單",
    mode_simple_hint: "整條工作列是一個圓角區塊",
    mode_dynamic: "動態",
    mode_dynamic_hint: "分成數個圓角區段",
    mode_split: "分割",
    mode_split_hint: "先解除鎖定工作列, 加一個工具列, 再拖曳把手",
    tab_appearance: "外觀",
    tab_behaviour: "行為",
    tab_general: "一般",
    segment: "區段",
    show_segment: "顯示這個區段",
    clock_hint: "只有副螢幕的工作列有; 主螢幕的時鐘屬於系統匣",
    width: "寬度",
    taskbar: "工作列",
    app_list: "應用程式",
    tray: "系統匣",
    widgets: "小工具",
    clock: "副螢幕時鐘",
    guests: "插件",
    guests_hint: "其他程式放在工作列上的小工具, 例如 Argus",
    guests_join_tray: "和系統匣算成一塊",
    guests_join_tray_hint: "和系統匣連成一塊: 形狀相同, 一起顯示和隱藏",
    guests_joined_note: "使用系統匣的設定",
    corner_radius: "圓角半徑",
    margins: "邊距",
    top: "上",
    bottom: "下",
    left: "左",
    right: "右",
    autohide: "自動隱藏",
    autohide_modes: ["一律顯示", "隱藏, 滑鼠移入時顯示", "在桌面時顯示"],
    timing: "自動隱藏時間",
    hover_before_showing: "停留多久後顯示",
    wait_before_hiding: "離開多久後隱藏",
    fill_on_maximise: "有視窗最大化時顯示完整工作列",
    fill_on_task_switch: "Alt+Tab / Win+Tab 開啟時也是",
    windows_under_taskbar: "最大化與貼齊的視窗延伸到工作列底下",
    windows_under_taskbar_hint: "工作列浮在視窗上面, 區段以外的地方點得到底下的視窗",
    segments_on_hover: "滑鼠移上去才顯示系統匣與小工具",
    segments_on_hover_hint: "動態模式. Win+F2 可開關系統匣區段",
    translucenttb: "TranslucentTB 整合",
    run_at_startup: "登入時自動執行",
    language: "語言",
    language_auto: "與 Windows 相同",
    revert: "復原所有變更",
    settings_file: "設定檔",
    open_settings_file: "開啟設定檔",
    autosave_note: "變更會立即儲存並套用.",
    saved: "已儲存",
    not_saved: "未儲存",
    load_error_title: "無法讀取設定檔",
    load_error_hint: "請修正或刪除該檔案後重新開啟此視窗. 目前沒有變更任何東西.",
    core_exe_missing: "找不到同一資料夾內的 roundedtb.exe",
    startup_blocked: "Windows 已關閉 RoundedTB 的開機啟動; 請到 設定 > 應用程式 > 啟動 開啟",
    tray_simple_mode: "簡單模式",
    tray_dynamic_mode: "動態模式",
    tray_settings: "設定...",
    tray_reload: "重新載入設定",
    tray_open_log: "開啟記錄檔",
    tray_exit: "結束",
    already_running: "RoundedTB 已在執行中.\n\n請先結束另一個 (C# 版與 Rust 版共用同一把鎖, 不會同時調整工作列).",
    cannot_read_settings: "無法讀取設定檔.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("ZH-tw "), Some(Lang::ZhTw));
        assert_eq!(Lang::from_code(""), None);
        assert_eq!(Lang::from_code("fr"), None);
    }

    #[test]
    fn traditional_chinese_windows_gets_zh_tw() {
        assert_eq!(Lang::from_langid(0x0404), Lang::ZhTw);
        assert_eq!(Lang::from_langid(0x0C04), Lang::ZhTw);
        assert_eq!(Lang::from_langid(0x0409), Lang::En);
        assert_eq!(Lang::from_langid(0x0804), Lang::En);
    }

    #[test]
    fn an_explicit_setting_wins_over_the_system_language() {
        assert_eq!(Lang::resolve("en"), Lang::En);
        assert_eq!(Lang::resolve("zh-TW"), Lang::ZhTw);
        assert_eq!(Lang::resolve("nonsense"), Lang::system());
    }

    #[test]
    fn chinese_text_uses_half_width_punctuation() {
        let s = &ZH_TW;
        let all = [
            s.window_title, s.mode_simple_hint, s.mode_dynamic_hint, s.autosave_note,
            s.load_error_hint, s.already_running, s.cannot_read_settings, s.fill_on_maximise,
            s.autohide_modes[1], s.core_exe_missing, s.clock_hint, s.startup_blocked,
            s.mode_split_hint, s.segments_on_hover, s.segments_on_hover_hint, s.guests_hint, s.guests_join_tray, s.guests_join_tray_hint, s.guests_joined_note,
            s.windows_under_taskbar, s.windows_under_taskbar_hint,
        ];
        for text in all {
            assert!(!text.contains(['，', '。', '：', '；', '（', '）', '「', '」']), "{text}");
        }
    }

    #[test]
    fn no_string_is_left_empty() {
        for lang in Lang::ALL {
            let s = lang.strings();
            for text in [s.window_title, s.mode, s.tab_appearance, s.revert, s.tray_exit, s.language_auto, s.saved] {
                assert!(!text.is_empty());
            }
            assert!(s.autohide_modes.iter().all(|m| !m.is_empty()));
        }
    }
}
