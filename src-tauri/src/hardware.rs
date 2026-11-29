//! Hardware detection, used to pick a performance tier and a recommended model.

use crate::settings::Tier;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Hardware {
    pub ram_gb: f64,
    pub cpu_threads: usize,
    pub gpus: Vec<Gpu>,
    /// True when this build of Spenmanship can use the GPU.
    pub gpu_build: bool,
    pub tier: Tier,
    pub recommended_model: String,
    /// AI tidy-up model suggested for this PC.
    pub recommended_llm: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gpu {
    pub name: String,
    pub vram_gb: f64,
}

pub fn detect() -> Hardware {
    let ram_gb = total_ram_gb();
    let cpu_threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let gpus = gpus();
    let gpu_build = cfg!(feature = "gpu");
    let good_gpu = gpus.iter().any(|g| g.vram_gb >= 4.0);

    let tier = if ram_gb < 12.0 {
        Tier::Lite
    } else if good_gpu && ram_gb >= 15.0 {
        Tier::Max
    } else {
        Tier::Balanced
    };

    // The large model is only quick enough with a graphics card (5+ s per dictation on a 6-core desktop CPU).
    let recommended_model = if gpu_build && good_gpu {
        "whisper-large-v3-turbo-q5_0"
    } else {
        "whisper-small.en-q5_1"
    }
    .to_string();

    // The 1.5B model needs ~1.5 GB of memory; on small machines use the 0.5B one.
    let recommended_llm =
        if ram_gb < 12.0 { "qwen2.5-0.5b-instruct-q4_k_m" } else { "qwen2.5-1.5b-instruct-q4_k_m" }.to_string();

    Hardware { ram_gb, cpu_threads, gpus, gpu_build, tier, recommended_model, recommended_llm }
}

#[cfg(windows)]
fn total_ram_gb() -> f64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut s = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        if GlobalMemoryStatusEx(&mut s).is_ok() {
            return s.ullTotalPhys as f64 / 1024f64.powi(3);
        }
    }
    8.0
}

#[cfg(windows)]
fn gpus() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            out.push(Gpu {
                name: String::from_utf16_lossy(&desc.Description[..end]),
                vram_gb: desc.DedicatedVideoMemory as f64 / 1024f64.powi(3),
            });
        }
    }
    out
}

#[cfg(not(windows))]
fn total_ram_gb() -> f64 {
    8.0
}

#[cfg(not(windows))]
fn gpus() -> Vec<Gpu> {
    Vec::new()
}
