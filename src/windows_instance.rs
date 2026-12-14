use std::{io, ptr};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject,
};

pub(crate) const LIGHTING_MUTEX: &str = r"Local\AulaHub.Lighting.v1";
pub(crate) const WINDOW_MUTEX: &str = r"Local\AulaHub.Window.v1";
pub(crate) const SHOW_EVENT: &str = r"Local\AulaHub.Show.v1";

pub(crate) struct NamedHandle(HANDLE);

impl NamedHandle {
    pub fn mutex(name: &str) -> io::Result<Option<Self>> {
        let name = wide(name);
        // The named object lives as long as the first process holds its handle.
        let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        let last_error = unsafe { GetLastError() };
        if handle.is_null() {
            return Err(io::Error::from_raw_os_error(last_error as i32));
        }
        let handle = Self(handle);
        Ok((last_error != ERROR_ALREADY_EXISTS).then_some(handle))
    }

    pub fn event(name: &str) -> io::Result<Self> {
        let name = wide(name);
        let handle = unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(handle))
    }

    pub fn raw(&self) -> HANDLE {
        self.0
    }

    pub fn signal(&self) -> io::Result<()> {
        if unsafe { SetEvent(self.0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn wait(&self, millis: u32) -> io::Result<bool> {
        match unsafe { WaitForSingleObject(self.0, millis) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for NamedHandle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
