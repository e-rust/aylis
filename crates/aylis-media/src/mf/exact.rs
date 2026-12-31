//! O quadro da placa em BGRA por um shader do Aylis, com a cor de cada pixel (a mesma conta do
//! [`crate::yuv`]). O conversor de vídeo da placa suaviza a cor entre os pixels, e o texto fino
//! colorido de uma tela remota saía quase preto. Menor que o vídeo, cada pixel é a média da área que
//! ele cobre.

use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM, DXGI_FORMAT_R16_UNORM, DXGI_FORMAT_R16G16_UNORM};
use windows::core::s;

use super::textures::CardColor;
use super::*;

const SOURCE: &str = r#"
Texture2D<float> luma : register(t0);
Texture2D<float2> chroma : register(t1);
cbuffer Params : register(b0) {
    float2 origin; float2 visible;
    float2 ratio; float unit; float black;
    float y_scale; float c_scale; float2 pad;
    float4 weights;
};

float4 vs_main(uint id : SV_VertexID) : SV_Position {
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}

float3 color(int2 p) {
    float y = (luma.Load(int3(p, 0)) * unit - black) * y_scale;
    float2 c = (chroma.Load(int3(p / 2, 0)) * unit - 128) * c_scale;
    return saturate(float3(y + weights.x * c.y, y + weights.y * c.x + weights.z * c.y, y + weights.w * c.x) / 255);
}

float4 ps_main(float4 pos : SV_Position) : SV_Target {
    float2 from = floor(pos.xy) * ratio;
    float2 to = min(from + ratio, visible);
    int2 first = (int2)floor(from);
    int2 last = max((int2)ceil(to), first + 1);
    // Muito menor que o vídeo: até 8 amostras de cada lado.
    int2 jump = max((last - first + 7) / 8, 1);
    float3 sum = 0;
    float total = 0;
    [loop] for (int y = first.y; y < last.y; y += jump.y) {
        [loop] for (int x = first.x; x < last.x; x += jump.x) {
            float2 covered = min(to, float2(x, y) + 1) - max(from, float2(x, y));
            float w = max(covered.x * covered.y, 1e-4);
            sum += color((int2)origin + int2(x, y)) * w;
            total += w;
        }
    }
    return float4(sum / total, 1);
}
"#;

fn bytecode() -> Option<&'static (Vec<u8>, Vec<u8>)> {
    static CODE: OnceLock<Option<(Vec<u8>, Vec<u8>)>> = OnceLock::new();
    CODE.get_or_init(|| Some((crate::mf_grade::compile(SOURCE, s!("vs_main"), s!("vs_4_0"))?, crate::mf_grade::compile(SOURCE, s!("ps_main"), s!("ps_4_0"))?))).as_ref()
}

/// O `cbuffer Params`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Params {
    origin: [f32; 2],
    visible: [f32; 2],
    ratio: [f32; 2],
    /// Leva a amostra (de 0 a 1) à escala de 0 a 255.
    unit: f32,
    black: f32,
    y_scale: f32,
    c_scale: f32,
    pad: [f32; 2],
    /// O V no vermelho, o U e o V no verde, o U no azul.
    weights: [f32; 4],
}

/// A cópia do quadro que o shader lê: a textura do decodificador quase nunca aceita ser lida por ele.
struct Copy {
    texture: ID3D11Texture2D,
    planes: [Option<ID3D11ShaderResourceView>; 2],
    size: (u32, u32),
    format: DXGI_FORMAT,
}

pub(super) struct Exact {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    params: ID3D11Buffer,
    rasterizer: ID3D11RasterizerState,
    copy: Option<Copy>,
}

impl Exact {
    pub(super) fn new(device: &ID3D11Device) -> Result<Self, String> {
        let missing = || "Direct3D 11: a cor do vídeo".to_string();
        let (vs_code, ps_code) = bytecode().ok_or_else(missing)?;
        // SAFETY: chamadas COM com descrições e ponteiros de saída locais.
        unsafe {
            let (mut vs, mut ps, mut params, mut rasterizer) = (None, None, None, None);
            device.CreateVertexShader(vs_code, None, Some(&mut vs)).map_err(err)?;
            device.CreatePixelShader(ps_code, None, Some(&mut ps)).map_err(err)?;
            let buffer = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            device.CreateBuffer(&buffer, None, Some(&mut params)).map_err(err)?;
            let state = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() };
            device.CreateRasterizerState(&state, Some(&mut rasterizer)).map_err(err)?;
            Ok(Self {
                vs: vs.ok_or_else(missing)?,
                ps: ps.ok_or_else(missing)?,
                params: params.ok_or_else(missing)?,
                rasterizer: rasterizer.ok_or_else(missing)?,
                copy: None,
            })
        }
    }

    /// Prepara a cópia para os quadros de `texture`. `false`: a placa não deixa o shader ler este
    /// formato, e quem chama usa o conversor.
    pub(super) fn accepts(&mut self, device: &ID3D11Device, texture: &ID3D11Texture2D) -> bool {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: a textura está viva.
        unsafe { texture.GetDesc(&mut desc) };
        let size = (desc.Width, desc.Height);
        if self.copy.as_ref().is_some_and(|c| (c.size, c.format) == (size, desc.Format)) {
            return true;
        }
        let formats = match desc.Format {
            DXGI_FORMAT_NV12 => [DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM],
            DXGI_FORMAT_P010 => [DXGI_FORMAT_R16_UNORM, DXGI_FORMAT_R16G16_UNORM],
            _ => return false,
        };
        let copy = D3D11_TEXTURE2D_DESC { MipLevels: 1, ArraySize: 1, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0, ..desc };
        let mut made = None;
        // SAFETY: textura e vistas criadas aqui, com descrições locais.
        unsafe {
            if device.CreateTexture2D(&copy, None, Some(&mut made)).is_err() {
                return false;
            }
            let Some(texture) = made else { return false };
            let mut planes = [None, None];
            // O formato da vista escolhe o plano: o do brilho ou o da cor.
            for (plane, format) in planes.iter_mut().zip(formats) {
                let view = D3D11_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } },
                };
                if device.CreateShaderResourceView(&texture, Some(&view), Some(plane)).is_err() {
                    return false;
                }
            }
            self.copy = Some(Copy { texture, planes, size, format: desc.Format });
        }
        true
    }

    /// Escreve em `target` (de `size` pixels) a área `source` do quadro `index` de `texture`, já
    /// aceito por [`Exact::accepts`]. Com o `context` travado por quem chama.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run(&self, context: &ID3D11DeviceContext, texture: &ID3D11Texture2D, index: u32, source: RECT, color: CardColor, target: &ID3D11RenderTargetView, size: (u32, u32)) -> Result<(), String> {
        let copy = self.copy.as_ref().ok_or("sem a cópia do quadro")?;
        let visible = [(source.right - source.left) as f32, (source.bottom - source.top) as f32];
        let m = color.matrix.scales(color.full);
        let params = Params {
            origin: [source.left as f32, source.top as f32],
            visible,
            ratio: [visible[0] / size.0 as f32, visible[1] / size.1 as f32],
            // O P010 guarda os 10 bits no alto dos 16: o branco (940) é 235 * 256.
            unit: if copy.format == DXGI_FORMAT_P010 { 65_535.0 / 256.0 } else { 255.0 },
            black: m.black as f32,
            y_scale: m.y as f32,
            c_scale: m.c as f32,
            pad: [0.0; 2],
            weights: [m.rv as f32, m.gu as f32, m.gv as f32, m.bu as f32],
        };
        // SAFETY: chamadas COM no contexto imediato (travado por quem chama), com objetos vivos; o
        // que é ligado aqui é desligado no fim.
        unsafe {
            let c = context;
            c.CopySubresourceRegion(&copy.texture, 0, 0, 0, 0, texture, index, None);
            c.UpdateSubresource(&self.params, 0, None, (&params as *const Params).cast(), 0, 0);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(&self.ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            c.PSSetShaderResources(0, Some(&copy.planes));
            c.RSSetState(&self.rasterizer);
            c.OMSetBlendState(None, None, u32::MAX);
            c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: size.0 as f32, Height: size.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[None, None]));
            c.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
}
