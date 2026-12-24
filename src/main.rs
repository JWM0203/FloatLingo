#![windows_subsystem = "windows"]
mod app;
mod audio;
mod capture;
mod config;
mod desktop;
#[cfg(test)]
mod integration;
mod native;
mod ocr;
mod offline;
mod raster;
mod selection;
mod style;
mod translate;
mod tray;

use std::ptr::null;
use windows_sys::{
    w,
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::*,
    },
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wake = unsafe {
        let handle = CreateEventW(null(), 0, 0, w!("Local\\FloatLingo.Open.v1"));
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(handle);
            return Ok(());
        }
        handle as isize
    };
    native::run(wake)
}
