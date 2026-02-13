#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::LinuxMonitor as PlatformMonitor;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::WindowsMonitor as PlatformMonitor;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::MacOSMonitor as PlatformMonitor;

use crate::error::Result;
use crate::logger::DeviceLogger;
use std::sync::Arc;

pub struct DeviceMonitor {
    platform: PlatformMonitor,
}

impl DeviceMonitor {
    pub fn new(logger: Arc<DeviceLogger>) -> Self {
        Self {
            platform: PlatformMonitor::new(logger),
        }
    }
    
    pub async fn start(self) -> Result<()> {
        self.platform.start().await
    }
}