use thiserror::Error;

#[derive(Error, Debug)]
pub enum MonitorError {
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    
    #[cfg(target_os = "linux")]
    #[error("Udev error: {0}")]
    UdevError(String),
    
    #[cfg(target_os = "windows")]
    #[error("Windows API error: {0}")]
    WindowsError(String),
    
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, MonitorError>;