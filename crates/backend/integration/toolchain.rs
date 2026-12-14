//! External tools used to prepare a Cerune function before measurement.
use std::{ffi::OsStr, process::Command};

pub(crate) fn command(program: impl AsRef<OsStr>) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(program)
}

#[cfg(all(test, windows))]
#[test]
fn child_has_no_visible_console_and_keeps_output_pipes() {
    const PROBE: &str = "WHITEBASE_TOOLCHAIN_TEST_CHILD";
    if std::env::var_os(PROBE).is_some() {
        // The child can still have a console device. Query only its own window.
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> *mut c_void;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn IsWindowVisible(window: *mut c_void) -> i32;
        }
        // SAFETY: the OS supplies the handle. Neither query dereferences it
        // here, changes the window, or transfers ownership to the test.
        let visible = unsafe {
            let window = GetConsoleWindow();
            !window.is_null() && IsWindowVisible(window) != 0
        };
        assert!(!visible, "tool process has a visible console");
        println!("stdout-probe");
        eprintln!("stderr-probe");
        return;
    }
    let result = command(std::env::current_exe().unwrap())
        .env(PROBE, "1")
        .args([
            "--exact",
            "toolchain::child_has_no_visible_console_and_keeps_output_pipes",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("stdout-probe"));
    assert!(String::from_utf8_lossy(&result.stderr).contains("stderr-probe"));
}
