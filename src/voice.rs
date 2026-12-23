use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    thread,
};
use windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
pub const ACTIVATE: u32 = 0x8001;
pub struct Voice {
    child: Child,
    reader: Option<thread::JoinHandle<()>>,
}
impl Voice {
    pub fn start(ui: u32) -> std::io::Result<Self> {
        let mut child = Command::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("voice.ps1"),
            ])
            .stdout(Stdio::piped())
            .stdin(Stdio::null())
            .spawn()?;
        let stream = child.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if line.trim() == "sample" {
                    unsafe {
                        PostThreadMessageW(ui, ACTIVATE, 0, 0);
                    }
                }
            }
        });
        Ok(Self {
            child,
            reader: Some(reader),
        })
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
