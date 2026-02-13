# Device Monitor - USB Device Detection System

## Overview
A real-time device monitoring agent built in Rust that detects and logs all USB devices connected to a Windows system using native OS-level event notifications. The system captures device connections and disconnections instantly without polling.

## What This System Does

### Core Functionality
- **Real-time USB Device Detection**: Monitors system for any USB device plug/unplug events
- **Zero Polling Architecture**: Uses Windows API event-driven notifications (WM_DEVICECHANGE messages)
- **Comprehensive Device Information Extraction**: Captures vendor ID, product ID, manufacturer name, product name, serial numbers, and device paths
- **Initial System Scan**: On startup, scans and logs all currently connected USB devices
- **Structured JSON Logging**: Outputs device data in both pretty-printed console format and compact JSON lines to file
- **Background Service Operation**: Runs continuously as a background process monitoring all device changes

### Device Data Captured
Each detected device includes:
- **Event Type**: Connected or Disconnected
- **Device Type**: USB, HID, Storage, Network, or Unknown
- **Vendor ID**: 4-character hexadecimal manufacturer identifier
- **Product ID**: 4-character hexadecimal product identifier
- **Vendor Name**: Manufacturer name from device registry
- **Product Name**: Friendly device name from device registry
- **Serial Number**: Unique device serial number extracted from instance ID
- **Device Path**: Full hardware ID path from Windows device manager
- **Timestamp**: ISO 8601 formatted UTC timestamp of event

## Architecture

### Module Structure
- **Main Module**: Initializes logging, creates device monitor, runs async event loop
- **Monitor Module**: Platform-specific device monitoring (Windows implementation included)
- **Device Module**: Data models for device information and event types
- **Logger Module**: Handles JSON serialization and file output
- **Error Module**: Custom error types with proper error propagation

### Windows Implementation Details
- **Message Window**: Creates hidden Win32 window to receive device notification messages
- **Device Notification Registration**: Registers for all device interface class notifications
- **Setup API Integration**: Uses SetupDi functions to enumerate and query device properties
- **Configuration Manager API**: Retrieves device instance IDs for serial number extraction
- **Registry Property Extraction**: Reads SPDRP_HARDWAREID, SPDRP_FRIENDLYNAME, and SPDRP_MFG properties

### Event Flow
1. Program starts and scans all currently connected USB devices
2. Each found device is logged with full details to console and file
3. Hidden message window is created and registered for device notifications
4. Windows sends WM_DEVICECHANGE messages when devices are added/removed
5. Message handler extracts device path from DEV_BROADCAST_DEVICEINTERFACE structure
6. Device details are parsed from hardware ID strings and registry properties
7. Events are sent through async channel to logging task
8. Logger writes pretty JSON to console and compact JSON to file

## Technical Implementation

### OS-Level Device Detection
- **Windows Device Notification API**: RegisterDeviceNotificationW with DEVICE_NOTIFY_ALL_INTERFACE_CLASSES flag
- **Setup Device Information Set**: SetupDiGetClassDevsW to enumerate all present device classes
- **Device Registry Properties**: SetupDiGetDeviceRegistryPropertyW for manufacturer, friendly name, hardware IDs
- **Configuration Manager**: CM_Get_Device_IDW for device instance paths containing serial numbers

### String Parsing
- **VID/PID Extraction**: Regex-style parsing of "VID_XXXX" and "PID_XXXX" patterns from device paths
- **Serial Number Extraction**: Instance ID path parsing (USB\VID_XXXX&PID_XXXX\SERIAL format)
- **Null Terminator Handling**: Proper UTF-16 to String conversion with null byte trimming
- **Multi-string Registry Values**: Splitting on null terminators to extract first string from multi-sz values

### Async Architecture
- **Tokio Runtime**: Async/await event loop for non-blocking operation
- **MPSC Channels**: Unbounded channels for device event communication between threads
- **Thread Separation**: Win32 message loop runs in dedicated thread, async logging in tokio task
- **Error Propagation**: Result types with custom error enum for proper error handling

## Output Format

### Console Output
Pretty-printed JSON with visual separators for easy reading during development and debugging

### File Output (device_events.jsonl)
JSON Lines format - one compact JSON object per line for easy parsing, streaming, and log aggregation

### Sample Device Event
```
Event: connected
Type: usb
Vendor: 0489 (Manufacturer Name)
Product: E0CD (Product Name if available)
Serial: 000000000
Path: USB\VID_0489&PID_E0CD&REV_0100
Time: 2026-02-13T09:19:08.356668600Z
```

## Security & Reliability

### Safe Coding Practices
- All Windows API calls wrapped in unsafe blocks with proper error handling
- No unwrap() calls on user-facing operations - all Results properly handled
- Null pointer checks before dereferencing raw pointers from Win32 APIs
- Buffer overflow protection with fixed-size buffers and length checks
- UTF-16 string handling with lossy conversion to prevent panics on invalid data

### Memory Safety
- Arc reference counting for shared logger across threads
- No manual memory management - Rust ownership system handles cleanup
- Proper RAII pattern for Windows handles and device information sets
- Channel-based communication eliminates data races

## Use Cases

### Security Monitoring
Track unauthorized USB device connections in corporate environments

### Compliance Auditing
Maintain logs of all device access for regulatory compliance

### IT Asset Management
Automatic inventory of USB peripherals connected to systems

### Forensics
Timeline reconstruction of device connections during incident investigation

### Development & Testing
Monitor USB device behavior during hardware/driver development

## System Requirements

### Platform
Windows (7, 8, 10, 11) - uses native Win32 APIs

### Permissions
Standard user permissions sufficient for monitoring
Administrator recommended for complete device enumeration

### Runtime
No external dependencies - compiled binary is standalone executable

## Build & Deployment

### Development Build
Standard Cargo workflow - compiles with full debug symbols

### Release Build
Optimized binary with size and performance optimizations enabled

### Service Installation
Can be wrapped as Windows service using NSSM or windows-service crate for automatic startup

### Log Rotation
External log rotation recommended for long-running deployments (device_events.jsonl grows unbounded)

## Extensibility

### Cross-Platform Support
Module structure allows Linux (udev) and macOS (IOKit) implementations to be added alongside Windows version

### Additional Device Types
Easy to extend device type detection for network adapters, printers, displays, audio devices

### Custom Alerting
MPSC channel architecture allows adding alert handlers for specific vendor IDs or device types

### Database Integration
JSON output format enables easy ingestion into Elasticsearch, Splunk, or SQL databases