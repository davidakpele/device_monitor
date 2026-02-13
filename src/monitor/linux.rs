#[cfg(target_os = "linux")]
use crate::device::{DeviceEvent, DeviceInfo, DeviceType};
use crate::error::{MonitorError, Result};
use crate::logger::DeviceLogger;
use std::sync::Arc;
use tokio::task;
use tracing::{info, error, debug};

pub struct LinuxMonitor {
    logger: Arc<DeviceLogger>,
}

impl LinuxMonitor {
    pub fn new(logger: Arc<DeviceLogger>) -> Self {
        Self { logger }
    }
    
    pub async fn start(&self) -> Result<()> {
        info!("Starting Linux udev monitor");
        
        let logger = Arc::clone(&self.logger);
        
        task::spawn_blocking(move || {
            Self::run_udev_monitor(logger)
        })
        .await
        .map_err(|e| MonitorError::InitializationError(e.to_string()))?
    }
    
    fn run_udev_monitor(logger: Arc<DeviceLogger>) -> Result<()> {
        let mut socket = udev::MonitorBuilder::new()
            .map_err(|e| MonitorError::UdevError(e.to_string()))?
            .match_subsystem("usb")
            .map_err(|e| MonitorError::UdevError(e.to_string()))?
            .match_subsystem("block")
            .map_err(|e| MonitorError::UdevError(e.to_string()))?
            .match_subsystem("input")
            .map_err(|e| MonitorError::UdevError(e.to_string()))?
            .listen()
            .map_err(|e| MonitorError::UdevError(e.to_string()))?;
        
        info!("Udev monitor socket created, listening for events");
        
        loop {
            match socket.iter().next() {
                Some(event) => {
                    debug!("Received udev event: {:?}", event.action());
                    
                    if let Some(device_info) = Self::parse_udev_event(&event) {
                        if let Err(e) = logger.log_device(&device_info) {
                            error!("Failed to log device: {}", e);
                        }
                    }
                }
                None => {
                    error!("Failed to receive udev event");
                }
            }
        }
    }
    
    fn parse_udev_event(event: &udev::Event) -> Option<DeviceInfo> {
        let device_event = match event.action() {
            udev::EventType::Add => DeviceEvent::Connected,
            udev::EventType::Remove => DeviceEvent::Disconnected,
            _ => return None,
        };
        
        let device = event.device();
        
        let subsystem = device.subsystem().and_then(|s| s.to_str());
        let device_type = match subsystem {
            Some("usb") => DeviceType::Usb,
            Some("block") => DeviceType::Storage,
            Some("input") => DeviceType::Hid,
            Some("net") => DeviceType::Network,
            _ => DeviceType::Unknown,
        };
        
        let mut info = DeviceInfo::new(device_event, device_type);
        
        info.vendor_id = device.property_value("ID_VENDOR_ID")
            .and_then(|v| v.to_str())
            .map(String::from);
            
        info.product_id = device.property_value("ID_MODEL_ID")
            .and_then(|v| v.to_str())
            .map(String::from);
            
        info.vendor_name = device.property_value("ID_VENDOR")
            .and_then(|v| v.to_str())
            .map(String::from);
            
        info.product_name = device.property_value("ID_MODEL")
            .and_then(|v| v.to_str())
            .map(String::from);
            
        info.serial_number = device.property_value("ID_SERIAL_SHORT")
            .and_then(|v| v.to_str())
            .map(String::from);
            
        info.device_path = device.devnode()
            .and_then(|p| p.to_str())
            .map(String::from);
        
        Some(info)
    }
}