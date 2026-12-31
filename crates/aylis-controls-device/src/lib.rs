//! # aylis-controls-device
//!
//! Os componentes do aparelho: sensores, bateria, rede, permissões, biometria, armazenamento local ([`LocalStorage`]), [`AppLink`], [`UrlScheme`],
//! [`Nfc`], [`Bluetooth`], [`PushNotifications`], [`SystemBars`], [`SystemCall`], [`KeyboardCapture`], [`InputSimulator`] e [`VirtualFiles`]. Os apps usam pelo `aylis-controls`, que
//! registra as classes.

mod actions;
mod bluetooth;
mod device;
mod input_simulator;
mod keyboard_capture;
mod local_storage;
mod nfc;
mod picture_in_picture;
mod push;
mod records;
mod sensors;
mod system_bars;
mod system_call;
mod url_scheme;
mod virtual_files;

pub use actions::{
    NOTIFICATION_BUTTON, NOTIFICATION_MESSAGE, NOTIFICATION_REPLY, NotificationButton, NotificationMessage, NotificationReply, NotifyAction, PushTrigger, Ringtone, WakeAppAction,
};
pub use picture_in_picture::PictureInPicture;
pub use bluetooth::{
    BLUETOOTH_DEVICE, BLUETOOTH_VALUE, Bluetooth, BluetoothDevice, BluetoothDeviceList, BluetoothValue, GATT_CHARACTERISTIC, GattCharacteristic, GattCharacteristicList, PAIRED_DEVICE,
    PairedDevice, parse_hex,
};
pub use device::{
    AppLink, Biometrics, PERMISSION_ANSWER, PERMISSION_REASON, PERMISSION_RESULT, PermissionAnswer, PermissionReason, PermissionResult, Permissions, SHARED_CONTENT, SharedContent,
};
pub use input_simulator::InputSimulator;
pub use keyboard_capture::KeyboardCapture;
pub use local_storage::LocalStorage;
pub use nfc::{NFC_RECORD, Nfc, NfcRecord, NfcRecordList};
pub use aylis_core::platform::json_field;
pub use push::PushNotifications;
pub use system_bars::SystemBars;
pub use system_call::{SYSTEM_CALL_AUDIO, SYSTEM_CALL_DTMF, SYSTEM_CALL_END, SYSTEM_CALL_HOLD, SystemCall, SystemCallAudio, SystemCallDtmf, SystemCallEnd, SystemCallHold};
pub use url_scheme::{SchemeRegister, UrlScheme};
pub use virtual_files::{VIRTUAL_FILE_ITEM, VirtualFileItem, VirtualFiles};
pub use sensors::{CALL_RECORD, CallRecord, BackgroundService, Battery, Compass, GAMEPAD_DEVICE, Gamepad, GamepadDevice, LightSensor, Location, LockScreen, MotionSensor, Network, Phone, ProximitySensor, Screen, ServiceTypes, Vibration};
