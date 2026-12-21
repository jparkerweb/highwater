//! Which graphics chip draws the window.
//!
//! Laptops often have two chips, with monitors plugged into either. Drawing on one and showing on
//! the other sends every frame across, and some drivers flash blocks of old picture on the way.
//! So on Windows the app draws on the chip that drives the main monitor, through Direct3D 12.

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};
use eframe::wgpu;
use std::sync::Arc;

pub fn choose(options: &mut WgpuConfiguration) {
    let WgpuSetup::CreateNew(c) = &mut options.wgpu_setup else { return };
    let usual = c.device_descriptor.clone();
    c.device_descriptor = Arc::new(move |adapter| {
        let mut d = usual(adapter);
        d.memory_hints = wgpu::MemoryHints::MemoryUsage;
        d
    });
    if cfg!(windows) {
        let screen = main_screen_chip();
        c.native_adapter_selector = Some(Arc::new(move |all, surface| {
            all.iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .max_by_key(|a| score(&a.get_info(), screen.as_deref()))
                .cloned()
                .ok_or_else(|| "No graphics chip can draw this window.".to_owned())
        }));
    } else {
        c.power_preference = wgpu::PowerPreference::LowPower;
    }
}

/// Higher is better: Direct3D first, a real chip before a pretend one, then the monitor's own.
fn score(a: &wgpu::AdapterInfo, screen: Option<&str>) -> (bool, bool, bool, bool) {
    (
        a.device_type != wgpu::DeviceType::Cpu,
        a.backend == wgpu::Backend::Dx12,
        screen.is_some_and(|s| same_chip(s, &a.name)),
        a.device_type == wgpu::DeviceType::IntegratedGpu,
    )
}

fn same_chip(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

#[cfg(windows)]
fn main_screen_chip() -> Option<String> {
    use windows_sys::Win32::Graphics::Gdi::{DISPLAY_DEVICE_PRIMARY_DEVICE, DISPLAY_DEVICEW, EnumDisplayDevicesW};
    for i in 0..64 {
        // SAFETY: the structure is plain data, and its size is set as the call asks.
        let mut d: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        d.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        // SAFETY: a null name lists the adapters, and `d` outlives the call.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut d, 0) } == 0 {
            return None;
        }
        if d.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
            let n = d.DeviceString.iter().position(|c| *c == 0).unwrap_or(d.DeviceString.len());
            return Some(String::from_utf16_lossy(&d.DeviceString[..n]));
        }
    }
    None
}

#[cfg(not(windows))]
fn main_screen_chip() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::{AdapterInfo, Backend, DeviceType};

    #[test]
    fn the_chip_behind_the_main_monitor_wins() {
        let chip = |name: &str, kind, backend| AdapterInfo { name: name.into(), ..AdapterInfo::new(kind, backend) };
        let all = [
            chip("Intel(R) Graphics", DeviceType::IntegratedGpu, Backend::Vulkan),
            chip("NVIDIA GeForce RTX", DeviceType::DiscreteGpu, Backend::Vulkan),
            chip("Intel(R) Graphics", DeviceType::IntegratedGpu, Backend::Dx12),
            chip("NVIDIA GeForce RTX", DeviceType::DiscreteGpu, Backend::Dx12),
            chip("Microsoft Basic Render Driver", DeviceType::Cpu, Backend::Dx12),
        ];
        let best = |screen| (0..all.len()).max_by_key(|i| score(&all[*i], screen)).unwrap();
        assert_eq!(best(Some("NVIDIA GeForce RTX")), 3);
        assert_eq!(best(Some("Intel(R) Graphics")), 2);
        // Nothing known about the monitor: the frugal chip.
        assert_eq!(best(None), 2);
    }
}
