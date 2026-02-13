use crate::device::DeviceInfo;
use crate::error::Result;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

pub struct DeviceLogger {
    log_file: PathBuf,
}

impl DeviceLogger {
    pub fn new(log_file: PathBuf) -> Self {
        Self { log_file }
    }
    
    pub fn log_device(&self, device: &DeviceInfo) -> Result<()> {
        let json = serde_json::to_string_pretty(device)?;
        
        println!("\n{}", "=".repeat(80));
        println!("{}", json);
        println!("{}", "=".repeat(80));
        
        let compact = serde_json::to_string(device)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_file)?;
            
        writeln!(file, "{}", compact)?;
        Ok(())
    }
}