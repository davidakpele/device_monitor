#[cfg(target_os = "windows")]
use crate::device::{DeviceEvent, DeviceInfo, DeviceType};
use crate::error::{MonitorError, Result};
use crate::logger::DeviceLogger;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::info;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use widestring::U16CString;

const WM_DEVICECHANGE: u32 = 0x0219;
const DBT_DEVICEARRIVAL: usize = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;
const DBT_DEVTYP_DEVICEINTERFACE: u32 = 0x00000005;

pub struct WindowsMonitor {
    logger: Arc<DeviceLogger>,
}

impl WindowsMonitor {
    pub fn new(logger: Arc<DeviceLogger>) -> Self {
        Self { logger }
    }
    
    pub async fn start(&self) -> Result<()> {
        info!("Starting Windows device monitor");
        
        Self::scan_existing_devices(&self.logger)?;
        
        let logger = Arc::clone(&self.logger);
        let (tx, mut rx) = mpsc::unbounded_channel::<DeviceInfo>();
        
        std::thread::spawn(move || {
            if let Err(e) = Self::create_message_window(tx) {
                tracing::error!("Failed to create message window: {}", e);
            }
        });
        
        tokio::spawn(async move {
            while let Some(device_info) = rx.recv().await {
                if let Err(e) = logger.log_device(&device_info) {
                    tracing::error!("Failed to log device: {}", e);
                }
            }
        });
        
        Ok(())
    }
    
    fn scan_existing_devices(logger: &DeviceLogger) -> Result<()> {
        info!("Scanning existing devices");
        
        unsafe {
            let dev_info = SetupDiGetClassDevsW(
                None,
                PCWSTR::null(),
                HWND::default(),
                DIGCF_PRESENT | DIGCF_ALLCLASSES,
            ).map_err(|e| MonitorError::WindowsError(e.to_string()))?;
            
            let mut dev_info_data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            
            let mut index = 0;
            while SetupDiEnumDeviceInfo(dev_info, index, &mut dev_info_data).is_ok() {
                if let Some(info) = Self::get_device_details(dev_info, &dev_info_data) {
                    let _ = logger.log_device(&info);
                }
                index += 1;
            }
            
            let _ = SetupDiDestroyDeviceInfoList(dev_info);
        }
        
        Ok(())
    }
    
    fn get_device_details(dev_info: HDEVINFO, dev_info_data: &SP_DEVINFO_DATA) -> Option<DeviceInfo> {
        unsafe {
            let mut hw_id_buf = [0u16; 512];
            let hw_id_bytes = std::slice::from_raw_parts_mut(
                hw_id_buf.as_mut_ptr() as *mut u8,
                hw_id_buf.len() * 2
            );
            
            let mut required_size = 0u32;
            
            if SetupDiGetDeviceRegistryPropertyW(
                dev_info,
                dev_info_data,
                SPDRP_HARDWAREID,
                None,
                Some(hw_id_bytes),
                Some(&mut required_size),
            ).is_err() {
                return None;
            }
            
            let hw_id = String::from_utf16_lossy(&hw_id_buf)
                .split('\0')
                .next()
                .unwrap_or("")
                .to_string();
            
            if hw_id.is_empty() || !hw_id.to_uppercase().contains("USB") {
                return None;
            }
            
            let mut info = DeviceInfo::new(DeviceEvent::Connected, DeviceType::Usb);
            info.device_path = Some(hw_id.clone());
            
            Self::extract_vid_pid(&hw_id, &mut info);
            
            // Get device instance ID for serial number
            let mut instance_buf = [0u16; 512];
            let result = CM_Get_Device_IDW(
                dev_info_data.DevInst,
                &mut instance_buf,
                0,
            );
            if result.0 == 0 {
                let instance_id = String::from_utf16_lossy(&instance_buf)
                    .split('\0')
                    .next()
                    .unwrap_or("")
                    .to_string();
                
                Self::extract_serial_from_instance(&instance_id, &mut info);
            }
            
            let mut name_buf = [0u16; 256];
            let name_bytes = std::slice::from_raw_parts_mut(
                name_buf.as_mut_ptr() as *mut u8,
                name_buf.len() * 2
            );
            
            if SetupDiGetDeviceRegistryPropertyW(
                dev_info,
                dev_info_data,
                SPDRP_FRIENDLYNAME,
                None,
                Some(name_bytes),
                None,
            ).is_ok() {
                let name = String::from_utf16_lossy(&name_buf)
                    .split('\0')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !name.is_empty() {
                    info.product_name = Some(name);
                }
            }
            
            let mut mfg_buf = [0u16; 256];
            let mfg_bytes = std::slice::from_raw_parts_mut(
                mfg_buf.as_mut_ptr() as *mut u8,
                mfg_buf.len() * 2
            );
            
            if SetupDiGetDeviceRegistryPropertyW(
                dev_info,
                dev_info_data,
                SPDRP_MFG,
                None,
                Some(mfg_bytes),
                None,
            ).is_ok() {
                let mfg = String::from_utf16_lossy(&mfg_buf)
                    .split('\0')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !mfg.is_empty() {
                    info.vendor_name = Some(mfg);
                }
            }
            
            Some(info)
        }
    }

    fn extract_serial_from_instance(instance_id: &str, info: &mut DeviceInfo) {
        // Instance ID format: USB\VID_XXXX&PID_XXXX\SERIAL
        let parts: Vec<&str> = instance_id.split('\\').collect();
        if parts.len() >= 3 {
            let serial = parts[2];
            if !serial.is_empty() && serial.len() > 3 {
                info.serial_number = Some(serial.to_string());
            }
        }
    }

    fn create_message_window(tx: mpsc::UnboundedSender<DeviceInfo>) -> Result<()> {
        unsafe {
            let class_name = U16CString::from_str("DeviceMonitorClass")
                .map_err(|e| MonitorError::WindowsError(e.to_string()))?;
            
            let h_instance = GetModuleHandleW(None)
                .map_err(|e| MonitorError::WindowsError(e.to_string()))?;
            
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: WNDCLASS_STYLES(0),
                lpfnWndProc: Some(Self::window_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: HINSTANCE(h_instance.0),
                hIcon: HICON::default(),
                hCursor: HCURSOR::default(),
                hbrBackground: HBRUSH::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                hIconSm: HICON::default(),
            };
            
            if RegisterClassExW(&wc) == 0 {
                return Err(MonitorError::WindowsError("RegisterClassExW failed".to_string()));
            }
            
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_name.as_ptr()),
                w!("DeviceMonitor"),
                WINDOW_STYLE(0),
                0, 0, 0, 0,
                HWND::default(),
                HMENU::default(),
                HINSTANCE(h_instance.0),
                Some(&tx as *const _ as *const _),
            )
            .map_err(|e| MonitorError::WindowsError(e.to_string()))?;
            
            info!("Message window created: {:?}", hwnd);
            
            let mut filter = DEV_BROADCAST_DEVICEINTERFACE_W {
                dbcc_size: std::mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
                dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE,
                dbcc_reserved: 0,
                dbcc_classguid: GUID::zeroed(),
                dbcc_name: [0; 1],
            };
            
            let _hdevnotify = RegisterDeviceNotificationW(
                HANDLE(hwnd.0),
                &mut filter as *mut _ as *mut _,
                DEVICE_NOTIFY_WINDOW_HANDLE | DEVICE_NOTIFY_ALL_INTERFACE_CLASSES,
            );
            
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        
        Ok(())
    }
    
    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_CREATE => {
                unsafe {
                    let create_struct = lparam.0 as *const CREATESTRUCTW;
                    if !create_struct.is_null() {
                        let tx_ptr = (*create_struct).lpCreateParams;
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, tx_ptr as isize);
                    }
                }
                LRESULT(0)
            }
            WM_DEVICECHANGE => {
                if wparam.0 == DBT_DEVICEARRIVAL || wparam.0 == DBT_DEVICEREMOVECOMPLETE {
                    unsafe {
                        let user_data = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
                        if user_data != 0 {
                            let tx = &*(user_data as *const mpsc::UnboundedSender<DeviceInfo>);
                            if let Some(device_info) = Self::parse_device_event(wparam.0, lparam) {
                                let _ = tx.send(device_info);
                            }
                        }
                    }
                }
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }
    
    fn parse_device_event(event_type: usize, lparam: LPARAM) -> Option<DeviceInfo> {
        unsafe {
            let device_event = match event_type {
                DBT_DEVICEARRIVAL => DeviceEvent::Connected,
                DBT_DEVICEREMOVECOMPLETE => DeviceEvent::Disconnected,
                _ => return None,
            };
            
            let mut info = DeviceInfo::new(device_event, DeviceType::Unknown);
            
            let broadcast_hdr = lparam.0 as *const DEV_BROADCAST_HDR;
            if broadcast_hdr.is_null() {
                return Some(info);
            }
            
            if (*broadcast_hdr).dbch_devicetype.0 == DBT_DEVTYP_DEVICEINTERFACE {
                let dev_interface = lparam.0 as *const DEV_BROADCAST_DEVICEINTERFACE_W;
                
                let name_ptr = (*dev_interface).dbcc_name.as_ptr();
                let name_len = (0..256).take_while(|&i| *name_ptr.offset(i) != 0).count();
                
                if name_len > 0 {
                    let name_slice = std::slice::from_raw_parts(name_ptr, name_len);
                    if let Ok(name) = String::from_utf16(name_slice) {
                        info.device_path = Some(name.clone());
                        
                        if name.to_uppercase().contains("USB") {
                            info.device_type = DeviceType::Usb;
                        } else if name.to_uppercase().contains("HID") {
                            info.device_type = DeviceType::Hid;
                        } else if name.to_uppercase().contains("STORAGE") || name.to_uppercase().contains("DISK") {
                            info.device_type = DeviceType::Storage;
                        }
                        
                        Self::extract_vid_pid(&name, &mut info);
                        Self::extract_serial(&name, &mut info);
                    }
                }
            }
            
            Some(info)
        }
    }
    
    fn extract_vid_pid(device_path: &str, info: &mut DeviceInfo) {
        let path_upper = device_path.to_uppercase();
        
        if let Some(vid_start) = path_upper.find("VID_") {
            if let Some(vid_str) = path_upper.get(vid_start + 4..vid_start + 8) {
                info.vendor_id = Some(vid_str.to_string());
            }
        }
        
        if let Some(pid_start) = path_upper.find("PID_") {
            if let Some(pid_str) = path_upper.get(pid_start + 4..pid_start + 8) {
                info.product_id = Some(pid_str.to_string());
            }
        }
    }
    
    fn extract_serial(device_path: &str, info: &mut DeviceInfo) {
        let parts: Vec<&str> = device_path.split('\\').collect();
        
        if parts.len() >= 2 {
            let device_part = parts[1];
            let segments: Vec<&str> = device_part.split('&').collect();
            
            for segment in segments {
                if !segment.starts_with("VID_") 
                    && !segment.starts_with("PID_") 
                    && !segment.starts_with("REV_")
                    && !segment.starts_with("MI_")
                    && segment.len() > 5 {
                    info.serial_number = Some(segment.to_string());
                    return;
                }
            }
        }
    }
}