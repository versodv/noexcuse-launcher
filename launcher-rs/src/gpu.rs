#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub is_rdna4: bool,
}

impl Default for GpuInfo {
    fn default() -> Self {
        Self {
            name: "Unknown GPU".to_string(),
            vendor_id: 0,
            device_id: 0,
            is_rdna4: false,
        }
    }
}

fn is_rdna4_adapter(vendor_id: u32, device_id: u32, name: &str) -> bool {
    if vendor_id == 0x1002 && (device_id & 0xFF00) == 0x7500 {
        return true; // Navi 48 / Navi 44 (RX 9000 series)
    }
    let lower = name.to_ascii_lowercase();
    lower.contains("rx 90") || lower.contains("rx 9070") || lower.contains("rx 9060")
}

#[cfg(windows)]
pub fn detect_gpu_info() -> GpuInfo {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };

    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return GpuInfo::default();
        };

        let mut best: Option<(u64, GpuInfo)> = None;
        let mut idx = 0u32;

        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let mut desc = DXGI_ADAPTER_DESC1::default();
            if adapter.GetDesc1(&mut desc).is_err() {
                continue;
            }
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let nul = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..nul])
                .trim()
                .to_string();
            if name.is_empty() || name.eq_ignore_ascii_case("Microsoft Basic Render Driver") {
                continue;
            }

            let vram = desc.DedicatedVideoMemory as u64;
            let info = GpuInfo {
                is_rdna4: is_rdna4_adapter(desc.VendorId, desc.DeviceId, &name),
                name,
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
            };

            let replace = match &best {
                None => true,
                Some((best_vram, _)) => vram > *best_vram,
            };
            if replace {
                best = Some((vram, info));
            }
        }

        best.map(|(_, info)| info).unwrap_or_default()
    }
}

#[cfg(not(windows))]
pub fn detect_gpu_info() -> GpuInfo {
    GpuInfo::default()
}
