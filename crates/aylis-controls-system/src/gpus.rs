//! As placas de vídeo da máquina (o `ApplicationEvents.gpus`): o nome, o fabricante, os ids do
//! PCI e, no Linux, o driver e os nós do DRM (`/dev/dri/card0`, `/dev/dri/renderD128`). Serve
//! para o app escolher o codificador por hardware (VA-API, NVENC, QSV, AMF) ou abrir o nó certo
//! para o DMA-BUF.

use aylis_core::PropKind;

/// Uma placa de vídeo. O que o sistema não diz fica vazio (ou 0).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GpuInfo {
    /// O nome (`NVIDIA GeForce RTX 4060`); no Linux, o do driver quando o sistema não dá outro.
    pub name: String,
    /// O fabricante pelo id do PCI: `nvidia`, `amd`, `intel`, `microsoft`, `vmware`,
    /// `virtio`, `apple` ou vazio.
    pub vendor: String,
    pub vendor_id: u32,
    pub device_id: u32,
    /// O driver do kernel no Linux (`amdgpu`, `i915`, `nvidia`).
    pub driver: String,
    /// O nó do DRM no Linux (`/dev/dri/card0`).
    pub node: String,
    /// O nó de render no Linux (`/dev/dri/renderD128`): o que o VA-API e o Vulkan abrem.
    pub render_node: String,
}

/// O registro do [`GpuInfo`].
pub const GPU_INFO: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "GpuInfo",
    fields: &[
        ("name", PropKind::String),
        ("vendor", PropKind::String),
        ("vendor_id", PropKind::Int),
        ("device_id", PropKind::Int),
        ("driver", PropKind::String),
        ("node", PropKind::String),
        ("render_node", PropKind::String),
    ],
};

/// O fabricante pelo id do PCI.
pub fn vendor_name(id: u32) -> &'static str {
    match id {
        0x10de => "nvidia",
        0x1002 | 0x1022 => "amd",
        0x8086 => "intel",
        0x1414 => "microsoft",
        0x15ad => "vmware",
        0x1af4 => "virtio",
        0x106b => "apple",
        _ => "",
    }
}

/// As placas de vídeo da máquina. Vazio no celular, no navegador e no macOS (que não tem
/// placa trocável: o Metal escolhe).
pub fn gpus() -> Vec<GpuInfo> {
    imp::list()
}

/// O mesmo do [`gpus`] lendo outra árvore no lugar do `/sys/class/drm` (para os testes).
#[cfg(target_os = "linux")]
#[doc(hidden)]
pub fn gpus_in(sys: &std::path::Path, dev: &std::path::Path) -> Vec<GpuInfo> {
    imp::list_in(sys, dev)
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{GpuInfo, vendor_name};
    use std::path::Path;

    pub fn list() -> Vec<GpuInfo> {
        list_in(Path::new("/sys/class/drm"), Path::new("/dev/dri"))
    }

    /// As `cardN` de `sys` (o `/sys/class/drm`), com os nós em `dev`.
    pub(crate) fn list_in(sys: &Path, dev: &Path) -> Vec<GpuInfo> {
        let Ok(entries) = std::fs::read_dir(sys) else { return Vec::new() };
        let mut cards: Vec<(u32, String)> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                // `card0`, não `card0-HDMI-A-1` (os conectores).
                let n = name.strip_prefix("card")?.parse().ok()?;
                Some((n, name))
            })
            .collect();
        cards.sort();
        cards
            .into_iter()
            .map(|(_, card)| {
                let device = sys.join(&card).join("device");
                let hex = |file: &str| std::fs::read_to_string(device.join(file)).ok().and_then(|t| u32::from_str_radix(t.trim().trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                let (vendor_id, device_id) = (hex("vendor"), hex("device"));
                let driver = std::fs::read_link(device.join("driver")).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
                let render = std::fs::read_dir(device.join("drm")).ok().and_then(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.starts_with("renderD")));
                let vendor = vendor_name(vendor_id).to_string();
                let name = match (vendor.as_str(), driver.as_str()) {
                    ("", "") => card.clone(),
                    ("", d) => d.to_string(),
                    (v, "") => v.to_string(),
                    (v, d) => format!("{v} ({d})"),
                };
                GpuInfo {
                    name,
                    vendor,
                    vendor_id,
                    device_id,
                    driver,
                    node: dev.join(&card).to_string_lossy().into_owned(),
                    render_node: render.map(|r| dev.join(r).to_string_lossy().into_owned()).unwrap_or_default(),
                }
            })
            .collect()
    }
}

#[cfg(windows)]
mod imp {
    use super::{GpuInfo, vendor_name};
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};

    /// Os adaptadores do DXGI, sem o de software (o WARP, "Microsoft Basic Render Driver").
    pub fn list() -> Vec<GpuInfo> {
        // SAFETY: a fábrica do DXGI não pede nada antes; os adaptadores são lidos até o fim.
        let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Vec::new() };
        let mut out = Vec::new();
        for i in 0.. {
            // SAFETY: o índice vai até o primeiro erro (`DXGI_ERROR_NOT_FOUND`).
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
            // SAFETY: o adaptador acabou de vir da fábrica.
            let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            out.push(GpuInfo {
                name: String::from_utf16_lossy(&desc.Description[..end]),
                vendor: vendor_name(desc.VendorId).to_string(),
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                ..Default::default()
            });
        }
        out
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub fn list() -> Vec<super::GpuInfo> {
        Vec::new()
    }
}
