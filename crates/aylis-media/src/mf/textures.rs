//! Os quadros decodificados na placa que não vão para um canvas dela, e os que outro decodificador (o
//! FFmpeg) fez nela: o mesmo dispositivo e a mesma textura do decodificador do sistema.

use std::ffi::c_void;

use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;

use super::*;
use crate::packet_decoder::PacketDecoderTarget;
use crate::yuv::{Matrix, Plane, Yuv};

/// A cor de um quadro, como o vídeo diz.
#[derive(Clone, Copy)]
pub(crate) struct CardColor {
    pub matrix: Matrix,
    pub full: bool,
    pub hdr: Option<crate::HdrTransfer>,
}

/// O quadro da placa em pixels: volta como o decodificador o fez, e a cor sai pela mesma conta do
/// processador. O conversor de vídeo dela suaviza a cor entre os pixels, e a do texto fino colorido saía
/// quase preta (medido com o de uma tela remota, 30/12).
#[derive(Default)]
pub(crate) struct Readback {
    staging: Option<(ID3D11Texture2D, (u32, u32), DXGI_FORMAT)>,
    pool: aylis_core::PixelPool,
}

impl Readback {
    pub(super) fn frame(&mut self, gpu: &VideoGpu, texture: &ID3D11Texture2D, index: u32, source: RECT, color: CardColor, time: f64) -> Result<Frame, String> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: a textura está viva.
        unsafe { texture.GetDesc(&mut desc) };
        let deep = match desc.Format {
            DXGI_FORMAT_NV12 => false,
            DXGI_FORMAT_P010 => true,
            other => return Err(aylis_core::messages::tf("o formato de quadro {0} não é suportado", &[&other.0])),
        };
        let coded = (desc.Width, desc.Height);
        if self.staging.as_ref().is_none_or(|s| (s.1, s.2) != (coded, desc.Format)) {
            let copy = D3D11_TEXTURE2D_DESC { MipLevels: 1, ArraySize: 1, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..desc };
            let mut made = None;
            // SAFETY: textura de cópia criada aqui, no mesmo dispositivo.
            unsafe { gpu.device.CreateTexture2D(&copy, None, Some(&mut made)) }.map_err(err)?;
            self.staging = Some((made.ok_or("Direct3D 11: textura")?, coded, desc.Format));
        }
        let Some((staging, ..)) = &self.staging else { unreachable!("criada acima") };
        let (width, height) = ((source.right - source.left) as usize, (source.bottom - source.top) as usize);
        let mut out = self.pool.take(width * height * 4);
        // SAFETY: cópias do mesmo formato e tamanho; o mapa vale até o `Unmap`, com `RowPitch` bytes
        // por linha, as linhas do brilho e, depois, metade delas com a cor.
        let done = unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            {
                let _lock = gpu.lock.lock().map_err(|e| e.to_string())?;
                gpu.context.CopySubresourceRegion(staging, 0, 0, 0, 0, texture, index, None);
                gpu.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(err)?;
            }
            let stride = mapped.RowPitch as usize;
            let rows = coded.1 as usize;
            let data = std::slice::from_raw_parts(mapped.pData as *const u8, stride * (rows + rows / 2));
            let bytes = if deep { 2 } else { 1 };
            let (left, top) = (source.left as usize, source.top as usize);
            let at = stride * rows + top / 2 * stride + left / 2 * 2 * bytes;
            let plane = |from: usize| Plane { data: data.get(from..).unwrap_or_default(), stride };
            let done = Yuv {
                width,
                height,
                y: plane(top * stride + left * bytes),
                u: plane(at),
                v: plane(at + bytes),
                step: 2,
                shift: (1, 1),
                wide: deep.then_some(8),
                matrix: color.matrix,
                full: color.full,
            }
            .to_bgra(&mut out);
            gpu.context.Unmap(staging, 0);
            done
        };
        done.ok_or("a cópia do quadro da placa falhou")?;
        if let Some(h) = color.hdr {
            crate::hdr_to_sdr(&mut out, h, false);
        }
        Ok(Frame::bgra_in(width as u32, height as u32, out, time, &self.pool))
    }
}

/// O canvas que compõe texturas desta placa recebe a textura; os outros, os pixels.
pub(super) fn wants_texture(target: &PacketDecoderTarget, gpu: &VideoGpu) -> bool {
    matches!(target.gpu, Some(GpuDevice::Direct3D11 { adapter_luid }) if adapter_luid == gpu.luid)
}

/// Um quadro decodificado na placa.
pub(crate) struct CardPicture {
    /// O `ID3D11Texture2D` e a posição nele. A referência é de quem decodificou.
    pub texture: *mut c_void,
    pub index: u32,
    pub size: (u32, u32),
    pub color: CardColor,
    pub time: f64,
}

pub(crate) struct CardFrames {
    gpu: Arc<VideoGpu>,
    path: TexturePath,
    readback: Readback,
    pub target: PacketDecoderTarget,
}

/// Se a placa converte vídeo (o dispositivo por software do Windows, não).
pub(super) fn converts(gpu: &Arc<VideoGpu>) -> bool {
    TexturePath::new(gpu.clone()).is_some()
}

impl CardFrames {
    /// `None` sem uma placa que decodifique e converta.
    pub(crate) fn new() -> Option<Self> {
        let gpu = VideoGpu::get(None)?;
        let path = TexturePath::new(gpu.clone())?;
        Some(Self { gpu, path, readback: Readback::default(), target: PacketDecoderTarget::default() })
    }

    /// O `ID3D11Device`, com uma referência a mais, que quem recebe solta.
    pub(crate) fn device(&self) -> *mut c_void {
        self.gpu.device.clone().into_raw()
    }

    pub(crate) fn frame(&mut self, p: &CardPicture) -> Result<Frame, String> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: o ponteiro é a textura do quadro, viva até o decodificador pedir o próximo; a
        // referência emprestada não é solta aqui.
        let texture = unsafe {
            let texture = ID3D11Texture2D::from_raw_borrowed(&p.texture).ok_or("o quadro não está na placa de vídeo")?;
            texture.GetDesc(&mut desc);
            texture
        };
        let coded = (desc.Width, desc.Height);
        let source = RECT { left: 0, top: 0, right: p.size.0.min(coded.0) as i32, bottom: p.size.1.min(coded.1) as i32 };
        if !wants_texture(&self.target, &self.gpu) {
            return self.readback.frame(&self.gpu, texture, p.index, source, p.color, p.time);
        }
        let size = scaled(p.size, self.target.size);
        // O HDR fica com o conversor, que mapeia os tons.
        if p.color.hdr.is_none()
            && let Some(frame) = self.path.convert_exact(texture, p.index, source, size, p.color, p.time)?
        {
            return Ok(frame);
        }
        let matrix = if p.color.matrix == Matrix::Bt601 { MFVideoTransferMatrix_BT601 } else { MFVideoTransferMatrix_BT709 }.0 as u32;
        let range = p.color.full.then_some(MFNominalRange_0_255.0 as u32);
        let transfer = match p.color.hdr {
            None => Transfer::None,
            Some(crate::HdrTransfer::Pq) => Transfer::Pq,
            Some(crate::HdrTransfer::Hlg) => Transfer::Hlg,
        };
        let key = (coded, source, size, color_bits(Some(matrix), range, p.size.1), transfer, false);
        self.path.convert_texture(texture, p.index, key, 30.0, p.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cor de cada pixel volta da placa igual à do processador, também na segunda posição da
    /// textura e fora do canto (o conversor da placa a misturaria com a dos vizinhos).
    #[test]
    fn the_color_comes_back_exact() {
        let Some((gpu, mut path)) = VideoGpu::get(None).and_then(|g| Some((g.clone(), TexturePath::new(g)?))) else {
            eprintln!("[aylis-skip] sem placa que converta vídeo: teste pulado");
            return;
        };
        let (w, h) = (64usize, 48usize);
        for (format, deep) in [(DXGI_FORMAT_NV12, false), (DXGI_FORMAT_P010, true)] {
            let bytes = if deep { 2 } else { 1 };
            let data: Vec<u8> = (0..w * bytes * h * 3 / 2).map(|i| if deep && i % 2 == 0 { 0 } else { (i * 37 + i / 64 * 11) as u8 }).collect();
            let stride = w * bytes;
            let init = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr().cast(), SysMemPitch: stride as u32, SysMemSlicePitch: 0 };
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w as u32,
                Height: h as u32,
                MipLevels: 1,
                ArraySize: 2,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut texture = None;
            // SAFETY: os dados iniciais das duas posições têm o tamanho que a textura pede.
            unsafe { gpu.device.CreateTexture2D(&desc, Some([init, init].as_ptr()), Some(&mut texture)) }.unwrap();
            let source = RECT { left: 2, top: 4, right: 62, bottom: 44 };
            let color = CardColor { matrix: Matrix::Bt709, full: false, hdr: None };
            let texture = texture.unwrap();
            let pixels_of = |frame: &Frame| {
                let image = frame.to_image().unwrap();
                let aylis_core::ImageSource::Bgra { pixels, .. } = image.source() else { panic!("sem pixels") };
                pixels.to_vec()
            };
            let pixels = pixels_of(&Readback::default().frame(&gpu, &texture, 1, source, color, 1.0).unwrap());
            let plane = |from: usize| Plane { data: &data[from..], stride };
            let chroma = stride * (h + 2) + 2 * bytes;
            let mut expected = vec![0; 60 * 40 * 4];
            Yuv { width: 60, height: 40, y: plane(4 * stride + 2 * bytes), u: plane(chroma), v: plane(chroma + bytes), step: 2, shift: (1, 1), wide: deep.then_some(8), matrix: Matrix::Bt709, full: false }.to_bgra(&mut expected).unwrap();
            assert!(pixels[..] == expected[..], "{format:?}");
            // A textura entregue ao canvas: a mesma cor, a menos do arredondamento.
            let near = |a: &[u8], b: &[u8], by: u8| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= by);
            let whole = path.convert_exact(&texture, 1, source, (60, 40), color, 1.0).unwrap().expect("a placa lê o formato");
            assert!(near(&pixels_of(&whole), &expected, 1), "{format:?}");
            // Na metade, cada pixel é a média de quatro.
            let half = path.convert_exact(&texture, 1, source, (30, 20), color, 1.0).unwrap().unwrap();
            let mean: Vec<u8> = (0..30 * 20 * 4)
                .map(|i| {
                    let (x, y, c) = (i / 4 % 30 * 2, i / 120 * 2, i % 4);
                    let at = |x: usize, y: usize| u32::from(expected[(y * 60 + x) * 4 + c]);
                    ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1) + 2) / 4) as u8
                })
                .collect();
            assert!(near(&pixels_of(&half), &mean, 1), "{format:?} na metade");
        }
    }
}
