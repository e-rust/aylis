//! A captura direta no Windows: o DXGI Desktop Duplication.

use super::*;
use std::ffi::c_void;
use windows::Win32::Foundation::{E_ACCESSDENIED, HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_ROTATE90, DXGI_MODE_ROTATION_ROTATE180, DXGI_MODE_ROTATION_ROTATE270, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::core::Interface;

fn err(e: windows::core::Error) -> DirectCaptureError {
    match e.code() {
        // A sessão desconectada, a troca de área de trabalho e a de resolução.
        DXGI_ERROR_ACCESS_LOST | DXGI_ERROR_INVALID_CALL | DXGI_ERROR_SESSION_DISCONNECTED | DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET | E_ACCESSDENIED => DirectCaptureError::AccessLost,
        _ => DirectCaptureError::Failed(e.message()),
    }
}

fn text(utf16: &[u16]) -> String {
    String::from_utf16_lossy(&utf16[..utf16.iter().position(|&c| c == 0).unwrap_or(utf16.len())])
}

struct Output {
    adapter: IDXGIAdapter1,
    output: IDXGIOutput1,
    info: CaptureOutput,
}

fn list() -> windows::core::Result<Vec<Output>> {
    let mut out: Vec<Output> = Vec::new();
    // SAFETY: chamadas COM com objetos vivos, que devolvem as descrições por valor.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for adapter in (0..).map_while(|i| factory.EnumAdapters1(i).ok()) {
            let card = adapter.GetDesc1()?;
            for output in (0..).map_while(|i| adapter.EnumOutputs(i).ok()) {
                let d = output.GetDesc()?;
                if !d.AttachedToDesktop.as_bool() {
                    continue;
                }
                let r = d.DesktopCoordinates;
                let info = CaptureOutput {
                    index: out.len() as u32,
                    name: text(&d.DeviceName),
                    x: r.left,
                    y: r.top,
                    width: (r.right - r.left).max(0) as u32,
                    height: (r.bottom - r.top).max(0) as u32,
                    primary: r.left == 0 && r.top == 0,
                    rotation: match d.Rotation {
                        DXGI_MODE_ROTATION_ROTATE90 => 90,
                        DXGI_MODE_ROTATION_ROTATE180 => 180,
                        DXGI_MODE_ROTATION_ROTATE270 => 270,
                        _ => 0,
                    },
                    adapter: text(&card.Description),
                    // O "Microsoft Basic Render Driver" e o vídeo do Hyper-V.
                    software: card.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || card.VendorId == 0x1414,
                };
                out.push(Output { adapter: adapter.clone(), output: output.cast()?, info });
            }
        }
    }
    Ok(out)
}

pub(super) fn outputs() -> Result<Vec<CaptureOutput>, String> {
    Ok(list().map_err(|e| e.message())?.into_iter().map(|o| o.info).collect())
}

pub(super) struct Capture {
    /// `None`: perdida. Sai na hora: a velha, ao ser solta depois, derrubaria a que o app já reabriu.
    duplication: Option<IDXGIOutputDuplication>,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    image: ID3D11Texture2D,
    staging: Option<ID3D11Texture2D>,
    size: (u32, u32),
    /// O quadro do sistema ainda está conosco.
    holding: bool,
    /// Já veio uma imagem.
    started: bool,
    cursor: CursorState,
    cpu: Vec<u8>,
    /// O que mudou e ainda não veio para a memória (`None`: tudo).
    stale: Option<Vec<ChangedRegion>>,
    frequency: i64,
}

// SAFETY: o aparelho está protegido para várias threads, e a captura é usada por uma de cada vez
// (`&mut`).
unsafe impl Send for Capture {}

impl Capture {
    pub fn open(source: DirectSource) -> Result<Self, DirectCaptureError> {
        let DirectSource::Monitor(index) = source;
        let found = list().map_err(err)?.into_iter().nth(index as usize);
        let Some(Output { adapter, output, .. }) = found else {
            return Err(aylis_core::messages::tf("O monitor {0} não existe.", &[&index]).into());
        };
        // SAFETY: chamadas COM com objetos vivos, criados aqui; as saídas são locais.
        unsafe {
            let (mut device, mut context) = (None, None);
            // Sem o vídeo, numa placa de software.
            let mut created = Ok(());
            for flags in [D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_CREATE_DEVICE_BGRA_SUPPORT] {
                created = D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context));
                if created.is_ok() {
                    break;
                }
            }
            created.map_err(err)?;
            let (Some(device), Some(context)) = (device, context) else { return Err(DirectCaptureError::Failed("D3D11".into())) };
            let threads: ID3D11Multithread = context.cast().map_err(err)?;
            let _ = threads.SetMultithreadProtected(true);
            let duplication = output.DuplicateOutput(&device).map_err(err)?;
            let mode = duplication.GetDesc().ModeDesc;
            let mut frequency = 0;
            QueryPerformanceFrequency(&mut frequency).map_err(err)?;
            let me = Self {
                duplication: Some(duplication),
                image: texture(&device, (mode.Width, mode.Height), false)?,
                device,
                context,
                staging: None,
                size: (mode.Width, mode.Height),
                holding: false,
                started: false,
                cursor: CursorState::default(),
                cpu: Vec::new(),
                stale: None,
                frequency: frequency.max(1),
            };
            Ok(me)
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn texture(&self) -> *mut c_void {
        self.image.as_raw()
    }

    pub fn device(&self) -> *mut c_void {
        self.device.as_raw()
    }

    fn release(&mut self) {
        if std::mem::take(&mut self.holding) {
            // SAFETY: o quadro foi tomado no último `acquire`.
            let _ = self.duplication.as_ref().map(|d| unsafe { d.ReleaseFrame() });
        }
    }

    pub fn acquire(&mut self, wait: Duration) -> Result<Option<DirectFrame>, DirectCaptureError> {
        self.release();
        let Some(duplication) = &self.duplication else { return Err(DirectCaptureError::AccessLost) };
        let (mut info, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        // SAFETY: as saídas são locais.
        match unsafe { duplication.AcquireNextFrame(wait.as_millis().min(60_000) as u32, &mut info, &mut resource) } {
            Ok(()) => self.holding = true,
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
            Err(e) => {
                self.duplication = None;
                return Err(err(e));
            }
        }
        let mut frame = DirectFrame::default();
        // Sem o instante, é só o cursor (ou a imagem preta de antes da primeira).
        if let Some(resource) = resource.filter(|_| info.LastPresentTime != 0) {
            let source: ID3D11Texture2D = resource.cast().map_err(err)?;
            let changes = if self.started { self.changes(&info) } else { None };
            self.copy(&source, changes.as_ref().map(|c| &c.0[..]));
            self.stale = join(self.stale.take(), changes.as_ref().map(|c| &c.0[..]));
            self.started = true;
            frame.image = true;
            if let Some((changed, moved)) = changes {
                frame.changed = Some(changed);
                frame.moved = moved;
            }
        }
        if self.read_cursor(&info) {
            frame.cursor = Some(self.cursor.0.clone());
        }
        if !frame.image && frame.cursor.is_none() {
            return Ok(None);
        }
        let mut ticks = info.LastPresentTime.max(info.LastMouseUpdateTime);
        if ticks == 0 {
            // SAFETY: escreve no número local.
            let _ = unsafe { QueryPerformanceCounter(&mut ticks) };
        }
        frame.time_ns = (ticks as u128 * 1_000_000_000 / self.frequency as u128) as u64;
        Ok(Some(frame))
    }

    fn copy(&self, source: &ID3D11Texture2D, regions: Option<&[ChangedRegion]>) {
        // SAFETY: as duas texturas têm o tamanho e o formato do modo do monitor, e as regiões estão
        // dentro dele.
        unsafe {
            match regions {
                None => self.context.CopyResource(&self.image, source),
                Some(list) => {
                    for r in list {
                        self.context.CopySubresourceRegion(&self.image, 0, r.x, r.y, 0, source, 0, Some(&area(r)));
                    }
                }
            }
        }
    }

    /// O que mudou e o que só mudou de lugar. `None`: o sistema não disse.
    fn changes(&self, info: &DXGI_OUTDUPL_FRAME_INFO) -> Option<(Vec<ChangedRegion>, Vec<MovedRegion>)> {
        let duplication = self.duplication.as_ref()?;
        const MOVE: usize = std::mem::size_of::<DXGI_OUTDUPL_MOVE_RECT>();
        const DIRTY: usize = std::mem::size_of::<RECT>();
        let size = info.TotalMetadataBufferSize as usize;
        if size == 0 {
            return None;
        }
        let mut moves = vec![DXGI_OUTDUPL_MOVE_RECT::default(); size / MOVE + 1];
        let mut dirty = vec![RECT::default(); size / DIRTY + 1];
        let (mut move_bytes, mut dirty_bytes) = (0, 0);
        // SAFETY: os tamanhos dados são os dos vetores, em bytes.
        unsafe {
            duplication.GetFrameMoveRects((moves.len() * MOVE) as u32, moves.as_mut_ptr(), &mut move_bytes).ok()?;
            duplication.GetFrameDirtyRects((dirty.len() * DIRTY) as u32, dirty.as_mut_ptr(), &mut dirty_bytes).ok()?;
        }
        let region = |r: &RECT| clipped(r.left.into(), r.top.into(), r.right.into(), r.bottom.into(), self.size);
        let moved: Vec<_> = moves
            .iter()
            .take(move_bytes as usize / MOVE)
            .filter_map(|m| Some(MovedRegion { from_x: m.SourcePoint.x.max(0) as u32, from_y: m.SourcePoint.y.max(0) as u32, to: region(&m.DestinationRect)? }))
            .collect();
        let changed = moved.iter().map(|m| m.to).chain(dirty.iter().take(dirty_bytes as usize / DIRTY).filter_map(region)).collect();
        Some((changed, moved))
    }

    /// Lê o cursor, se ele andou ou mudou.
    fn read_cursor(&mut self, info: &DXGI_OUTDUPL_FRAME_INFO) -> bool {
        let mut news = false;
        let Some(duplication) = &self.duplication else { return false };
        if info.PointerShapeBufferSize > 0 {
            let mut data = vec![0u8; info.PointerShapeBufferSize as usize];
            let (mut used, mut shape) = (0, DXGI_OUTDUPL_POINTER_SHAPE_INFO::default());
            // SAFETY: o vetor tem o tamanho informado.
            let read = unsafe { duplication.GetFramePointerShape(data.len() as u32, data.as_mut_ptr().cast(), &mut used, &mut shape) };
            if let Some((height, rgba)) = read.ok().and_then(|()| shape_rgba(shape.Type, shape.Width, shape.Height, shape.Pitch, &data)) {
                self.cursor.set_image(shape.Width, height, (shape.HotSpot.x.max(0) as u32, shape.HotSpot.y.max(0) as u32), rgba);
                news = true;
            }
        }
        if info.LastMouseUpdateTime != 0 {
            let (p, c) = (info.PointerPosition, &mut self.cursor.0);
            c.visible = p.Visible.as_bool();
            // Escondido, o sistema não diz a posição.
            if c.visible {
                (c.x, c.y) = (p.Position.x + c.hot_x as i32, p.Position.y + c.hot_y as i32);
            }
            news = true;
        }
        news
    }

    pub fn pixels(&mut self) -> Result<&[u8], DirectCaptureError> {
        let (width, height) = self.size;
        let whole = [ChangedRegion { x: 0, y: 0, width, height }];
        let regions = self.stale.replace(Vec::new());
        let regions = regions.as_deref().unwrap_or(&whole);
        if regions.is_empty() {
            return Ok(&self.cpu);
        }
        let stride = width as usize * 4;
        self.cpu.resize(stride * height as usize, 0);
        let staging = match &self.staging {
            Some(s) => s,
            None => self.staging.insert(texture(&self.device, self.size, true)?),
        };
        // SAFETY: a cópia tem o tamanho da imagem; o mapa vale por `height` linhas de `RowPitch` e é
        // desfeito em seguida.
        unsafe {
            for r in regions {
                self.context.CopySubresourceRegion(staging, 0, r.x, r.y, 0, &self.image, 0, Some(&area(r)));
            }
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            if let Err(e) = self.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut map)) {
                self.stale = None;
                return Err(err(e));
            }
            let pitch = map.RowPitch as usize;
            let source = std::slice::from_raw_parts(map.pData.cast::<u8>(), pitch * (height as usize - 1) + stride);
            copy_regions(source, pitch, &mut self.cpu, stride, regions, false);
            self.context.Unmap(staging, 0);
        }
        Ok(&self.cpu)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.release();
    }
}

fn area(r: &ChangedRegion) -> D3D11_BOX {
    D3D11_BOX { left: r.x, top: r.y, front: 0, right: r.x + r.width, bottom: r.y + r.height, back: 1 }
}

fn texture(device: &ID3D11Device, (width, height): (u32, u32), read: bool) -> Result<ID3D11Texture2D, DirectCaptureError> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: if read { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT },
        BindFlags: if read { 0 } else { (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32 },
        CPUAccessFlags: if read { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
        MiscFlags: 0,
    };
    let mut out = None;
    // SAFETY: a descrição é local e a saída também.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut out)) }.map_err(err)?;
    out.ok_or_else(|| DirectCaptureError::Failed("D3D11".into()))
}

/// A imagem do cursor em RGBA e a altura dela: a de duas cores (as máscaras uma em cima da outra), a
/// colorida e a colorida com máscara. O que inverte a tela vira preto.
fn shape_rgba(kind: u32, width: u32, height: u32, pitch: u32, data: &[u8]) -> Option<(u32, Vec<u8>)> {
    let (w, h, pitch) = (width as usize, height as usize, pitch as usize);
    if kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0 as u32 {
        let half = h / 2;
        let bit = |x: usize, y: usize| data.get(y * pitch + x / 8).map(|b| b >> (7 - x % 8) & 1);
        let mut out = Vec::with_capacity(w * half * 4);
        for y in 0..half {
            for x in 0..w {
                out.extend_from_slice(&match (bit(x, y)?, bit(x, y + half)?) {
                    (0, 1) => [255; 4],
                    (1, 0) => [0; 4],
                    _ => [0, 0, 0, 255],
                });
            }
        }
        return Some((half as u32, out));
    }
    let masked = kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 as u32;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for p in data.get(y * pitch..y * pitch + w * 4)?.chunks_exact(4) {
            out.extend_from_slice(&match (masked, p[3]) {
                (true, 0) => [p[2], p[1], p[0], 255],
                // O OU-exclusivo com a tela: zero não muda nada.
                (true, _) if p[..3] == [0; 3] => [0; 4],
                (true, _) => [0, 0, 0, 255],
                (false, a) => [p[2], p[1], p[0], a],
            });
        }
    }
    Some((height, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_cursor_becomes_rgba() {
        // 4 x 1: o E em cima, o OU-exclusivo embaixo.
        let (h, px) = shape_rgba(1, 4, 2, 4, &[0b0101_0000, 0, 0, 0, 0b0011_0000, 0, 0, 0]).unwrap();
        assert_eq!((h, px), (1, vec![0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 255]));
        assert_eq!(shape_rgba(2, 1, 1, 4, &[1, 2, 3, 4]).unwrap(), (1, vec![3, 2, 1, 4]));
        assert_eq!(shape_rgba(4, 2, 1, 8, &[1, 2, 3, 0, 0, 0, 0, 255]).unwrap(), (1, vec![3, 2, 1, 255, 0, 0, 0, 0]));
        assert_eq!(shape_rgba(2, 9, 9, 36, &[0; 8]), None);
    }
}
