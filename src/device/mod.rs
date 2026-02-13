use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceEvent {
    Connected,
    Disconnected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceType {
    Usb,
    Storage,
    Hid,
    Network,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub event: DeviceEvent,
    pub device_type: DeviceType,
    pub vendor_id: Option<String>,
    pub product_id: Option<String>,
    pub vendor_name: Option<String>,
    pub product_name: Option<String>,
    pub serial_number: Option<String>,
    pub device_path: Option<String>,
    pub timestamp: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_info: Option<serde_json::Value>,
}

impl DeviceInfo {
    pub fn new(event: DeviceEvent, device_type: DeviceType) -> Self {
        Self {
            event,
            device_type,
            vendor_id: None,
            product_id: None,
            vendor_name: None,
            product_name: None,
            serial_number: None,
            device_path: None,
            timestamp: Utc::now(),
            additional_info: None,
        }
    }
}