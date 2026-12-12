//! Reads the app list's position out of the Windows 11 taskbar's XAML tree
//! with UI Automation (port of `Types.AppListXaml`). The legacy
//! `MSTaskSwWClass` window still exists on Windows 11 but its rect does not
//! follow the icons that are really drawn.

use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Children,
};

use crate::geometry::Rect;
use crate::win;

/// Children of `TaskbarFrame` that are not part of the centred group of
/// icons. Start and Search are deliberately not listed: they belong to it.
const NOT_APP_LIST: &[&str] = &[
    "CortanaMicButton",
    "TaskViewButton",
    "ShowDesktopButton",
    "WidgetsButton",
    "WidgetsIcon",
    "WidgetsButtonMini",
    "CopilotIcon",
    "CopilotButton",
    "ChatButton",
    "NotifyIconViewer",
    "SystemTrayIcon",
    "NotifyItemIcon",
    "ClockButton",
    "MeetNowButton",
    "NotificationCenterButton",
    "ControlCenterButton",
    "TrayButton",
    "SystemTrayFrame",
];

/// True when a `TaskbarFrame` child should be left out of the app list bounds.
/// Newer builds (26220+) host the tray inside `TaskbarFrame` too, as
/// `SystemTray.*` classes.
pub fn is_excluded(automation_id: &str, class_name: &str) -> bool {
    NOT_APP_LIST.contains(&automation_id) || class_name.starts_with("SystemTray.")
}

pub struct AppListXaml {
    uia: IUIAutomation,
    frame: Option<IUIAutomationElement>,
    taskbar: isize,
}

impl AppListXaml {
    /// Needs COM initialised on the calling thread. None when UI Automation
    /// itself is unavailable.
    pub fn new(taskbar: isize) -> Option<Self> {
        let uia: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()? };
        let frame = find_frame(&uia, taskbar);
        Some(Self { uia, frame, taskbar })
    }

    /// Looks the `TaskbarFrame` element up again. Done about once a second:
    /// a virtual desktop switch rebuilds the XAML children without changing
    /// any window handle, and a cached element can keep answering with the
    /// previous desktop's icons.
    pub fn reload(&mut self) {
        self.frame = find_frame(&self.uia, self.taskbar);
    }

    /// Bounds of the app icons in screen coordinates. Takes about 10 ms: the
    /// taskbar walks its XAML tree to answer. (Asking for the properties in
    /// the same call with a cache request was measured and is no faster.)
    pub fn rect(&self) -> Option<Rect> {
        let frame = self.frame.as_ref()?;
        if !win::is_window(self.taskbar) {
            return None;
        }
        unsafe {
            let children = frame.FindAll(TreeScope_Children, &self.uia.CreateTrueCondition().ok()?).ok()?;
            let mut bounds = Bounds::default();
            for i in 0..children.Length().ok()? {
                let child = children.GetElement(i).ok()?;
                let id = child.CurrentAutomationId().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default();
                let class = child.CurrentClassName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default();
                if is_excluded(&id, &class) {
                    continue;
                }
                let r = child.CurrentBoundingRectangle().ok()?;
                bounds.add(Rect::new(r.left, r.top, r.right, r.bottom));
            }
            bounds.finish()
        }
    }
}

/// Left, top and bottom come from the leftmost child, right from the
/// rightmost, as in the C# version.
#[derive(Default)]
struct Bounds {
    leftmost: Option<Rect>,
    right: Option<i32>,
}

impl Bounds {
    fn add(&mut self, r: Rect) {
        if self.leftmost.is_none_or(|l| r.left < l.left) {
            self.leftmost = Some(r);
        }
        if self.right.is_none_or(|right| right < r.right) {
            self.right = Some(r.right);
        }
    }

    fn finish(self) -> Option<Rect> {
        let l = self.leftmost?;
        Some(Rect::new(l.left, l.top, self.right?, l.bottom))
    }
}

fn find_frame(uia: &IUIAutomation, taskbar: isize) -> Option<IUIAutomationElement> {
    let bridge = win::find_child(taskbar, 0, "Windows.UI.Composition.DesktopWindowContentBridge");
    if bridge == 0 {
        return None;
    }
    let input_site = win::find_child(bridge, 0, "Windows.UI.Input.InputSite.WindowClass");
    if input_site == 0 {
        return None;
    }
    unsafe {
        let root = uia.ElementFromHandle(win::hwnd(input_site)).ok()?;
        let children = root.FindAll(TreeScope_Children, &uia.CreateTrueCondition().ok()?).ok()?;
        for i in 0..children.Length().ok()? {
            let child = children.GetElement(i).ok()?;
            if child.CurrentAutomationId().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default() == "TaskbarFrame" {
                return Some(child);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{is_excluded, Bounds};
    use crate::geometry::Rect;

    #[test]
    fn start_search_and_app_icons_count_towards_the_app_list() {
        assert!(!is_excluded("StartButton", "ToggleButton"));
        assert!(!is_excluded("SearchButton", "ToggleButton"));
        assert!(!is_excluded("Appid: Microsoft.WindowsTerminal", "Taskbar.TaskListButtonAutomationPeer"));
        assert!(!is_excluded("", ""));
    }

    #[test]
    fn widgets_tray_and_clock_do_not() {
        assert!(is_excluded("WidgetsButton", "ToggleButton"));
        assert!(is_excluded("NotifyItemIcon", "SystemTray.NotifyIconView"));
        assert!(is_excluded("", "SystemTray.OmniButton"));
        assert!(is_excluded("ShowDesktopButton", ""));
    }

    #[test]
    fn bounds_span_from_the_leftmost_to_the_rightmost_child() {
        let mut b = Bounds::default();
        b.add(Rect::new(2400, 1396, 2444, 1436));
        b.add(Rect::new(2281, 1392, 2325, 1440));
        b.add(Rect::new(2796, 1394, 2840, 1438));
        assert_eq!(b.finish(), Some(Rect::new(2281, 1392, 2840, 1440)));
        assert_eq!(Bounds::default().finish(), None);
    }
}
