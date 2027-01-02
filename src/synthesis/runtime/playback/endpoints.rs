//! Keep listening even when there is no CPAL stream (including startup without a device).
use super::Command;
use std::sync::mpsc::Sender;
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio,
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        },
    },
    core::{PCWSTR, Result, implement},
};

pub(super) enum Change {
    Default(Option<String>),
    Online,
    Offline(String),
}

impl Change {
    /// Healthy default streams are normally invalidated by CPAL itself. Also
    /// cover a missed change during stream construction and unplugged jacks.
    pub fn affects_default(&self, current: Option<&str>) -> bool {
        match self {
            Self::Default(id) => current.is_none() || id.as_deref() != current,
            Self::Offline(id) => current == Some(id.as_str()),
            Self::Online => current.is_none(),
        }
    }

    pub fn disconnected(&self, selected: &str) -> bool {
        matches!(self, Self::Offline(id) if selected.parse::<cpal::DeviceId>()
            .is_ok_and(|device| device.id() == id))
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // The monitor lives and is dropped on the audio-control thread.
        unsafe { CoUninitialize() }
    }
}

pub(super) struct Monitor {
    enumerator: Audio::IMMDeviceEnumerator,
    client: Audio::IMMNotificationClient,
    _apartment: Apartment,
}

impl Monitor {
    pub fn new(tx: Sender<Command>) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let apartment = Apartment;
            let enumerator: Audio::IMMDeviceEnumerator =
                CoCreateInstance(&Audio::MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: Audio::IMMNotificationClient = Notifications(tx).into();
            enumerator.RegisterEndpointNotificationCallback(&client)?;
            Ok(Self {
                enumerator,
                client,
                _apartment: apartment,
            })
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe {
            if self
                .enumerator
                .UnregisterEndpointNotificationCallback(&self.client)
                .is_err()
            {
                // MMDevice borrows the callback without AddRef. If registration
                // survives teardown, keep its target alive for late notifications.
                std::mem::forget(self.client.clone());
            }
        }
    }
}

// MMDevice owns the ID buffer only for the duration of each callback.
// Copy the ID and queue the event. Never reopen or release a stream here.
#[implement(Audio::IMMNotificationClient)]
struct Notifications(Sender<Command>);

impl Notifications {
    fn endpoint(&self, id: &PCWSTR, active: bool) {
        let change = if active {
            Change::Online
        } else if !id.is_null()
            && let Ok(id) = unsafe { id.to_string() }
        {
            Change::Offline(id)
        } else {
            return;
        };
        let _ = self.0.send(Command::Endpoint(change));
    }
}

impl Audio::IMMNotificationClient_Impl for Notifications_Impl {
    fn OnDefaultDeviceChanged(
        &self,
        flow: Audio::EDataFlow,
        role: Audio::ERole,
        id: &PCWSTR,
    ) -> Result<()> {
        if flow == Audio::eRender && role == Audio::eConsole {
            let id = if id.is_null() {
                None
            } else {
                unsafe { id.to_string() }.ok()
            };
            let _ = self.0.send(Command::Endpoint(Change::Default(id)));
        }
        Ok(())
    }

    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: Audio::DEVICE_STATE) -> Result<()> {
        self.endpoint(id, state == Audio::DEVICE_STATE_ACTIVE);
        Ok(())
    }

    fn OnDeviceAdded(&self, id: &PCWSTR) -> Result<()> {
        self.endpoint(id, true);
        Ok(())
    }

    fn OnDeviceRemoved(&self, id: &PCWSTR) -> Result<()> {
        self.endpoint(id, false);
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
