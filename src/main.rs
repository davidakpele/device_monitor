mod device;
mod error;
mod logger;
mod monitor;

use error::Result;
use logger::DeviceLogger;
use monitor::DeviceMonitor;
use std::path::PathBuf;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_level(true)
        .with_max_level(tracing::Level::INFO)
        .init();
    
    let log_file = PathBuf::from("device_events.jsonl");
    let logger = Arc::new(DeviceLogger::new(log_file));
    
    let monitor = DeviceMonitor::new(logger);
    monitor.start().await?;
    
    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
    }
}