//! A captura da tela no ritmo de quem pede, sem componente nem `Ui`: para o serviço que transmite a
//! tela e o acesso remoto. O sistema diz o que mudou em cada quadro e manda o cursor à parte.
//!
//! | Sistema | Como |
//! |---|---|
//! | Windows | o DXGI Desktop Duplication, por monitor: a imagem fica numa textura da placa ([`DirectCapture::texture`]) e só vem para a memória se o app pedir ([`DirectCapture::pixels`]) |
//! | Linux | um nó do PipeWire (o do portal ou o do compositor), com o cursor e as áreas alteradas que ele manda |
//! | outros | não: o erro diz |
//!
//! No Windows, a captura vale para a área de trabalho da thread que a abre. Na troca para a tela de
//! bloqueio ou do UAC, e na mudança de resolução, o [`acquire`](DirectCapture::acquire) devolve
//! [`DirectCaptureError::AccessLost`]: ligue a thread à área de trabalho nova e abra de novo.
//!
//! Para gravar ou mostrar num app comum, use o [`ScreenCapture`](crate::ScreenCapture), que
//! pergunta ao usuário o que mostrar.

use std::sync::Arc;
use std::time::Duration;

use crate::{CapturedCursor, ChangedRegion};

#[cfg(windows)]
#[path = "direct_capture_windows.rs"]
mod system;

#[cfg(target_os = "linux")]
#[path = "direct_capture_linux.rs"]
mod system;

/// Um monitor ligado, na ordem que a captura usa.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureOutput {
    /// O número para o [`DirectSource::Monitor`].
    pub index: u32,
    /// O nome no sistema (`\\.\DISPLAY1`).
    pub name: String,
    /// O lugar na área de trabalho, em pixels.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    /// Os graus em que o monitor está girado: a imagem capturada vem sem o giro.
    pub rotation: u32,
    /// A placa de vídeo a que ele está ligado.
    pub adapter: String,
    /// Não há placa: o próprio Windows desenha, no processador.
    pub software: bool,
}

/// O que capturar.
#[derive(Debug)]
pub enum DirectSource {
    /// Um monitor, pelo número ([`capture_outputs`]). No Windows.
    Monitor(u32),
    /// Um nó do PipeWire. `remote`: a conexão que o portal deu, ou `None` para a padrão. No Linux.
    #[cfg(target_os = "linux")]
    PipeWireNode { node: u32, remote: Option<std::os::fd::OwnedFd> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirectCaptureError {
    /// A captura acabou porque a tela mudou (a área de trabalho, a resolução, o compositor): abra de
    /// novo.
    AccessLost,
    Failed(String),
}

impl std::fmt::Display for DirectCaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AccessLost => f.write_str(&aylis_core::messages::t("A tela capturada mudou: abra a captura de novo.")),
            Self::Failed(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for DirectCaptureError {}

impl From<String> for DirectCaptureError {
    fn from(e: String) -> Self {
        Self::Failed(e)
    }
}

/// Um pedaço da tela que só mudou de lugar (a janela arrastada, a rolagem).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovedRegion {
    /// De onde veio.
    pub from_x: u32,
    pub from_y: u32,
    /// Onde está agora.
    pub to: ChangedRegion,
}

/// A novidade de um [`DirectCapture::acquire`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DirectFrame {
    /// A imagem mudou. Sem isso, só o cursor.
    pub image: bool,
    /// O que mudou na imagem, com o destino do que só mudou de lugar. `None`: tudo, ou o sistema não
    /// disse.
    pub changed: Option<Vec<ChangedRegion>>,
    /// O que só mudou de lugar (no Windows).
    pub moved: Vec<MovedRegion>,
    /// O cursor, quando ele andou ou mudou de imagem.
    pub cursor: Option<CapturedCursor>,
    /// O instante, no relógio do [`monotonic_ns`](crate::monotonic_ns).
    pub time_ns: u64,
}

/// Os monitores ligados (no Windows; no Linux, quem escolhe é o portal ou o compositor).
pub fn capture_outputs() -> Result<Vec<CaptureOutput>, String> {
    #[cfg(windows)]
    return system::outputs();
    #[cfg(not(windows))]
    Err(aylis_core::messages::t("A captura da tela não existe neste sistema."))
}

/// Uma captura aberta. Soltar fecha.
pub struct DirectCapture {
    #[cfg(any(windows, target_os = "linux"))]
    inner: system::Capture,
}

impl DirectCapture {
    pub fn open(source: DirectSource) -> Result<Self, DirectCaptureError> {
        #[cfg(any(windows, target_os = "linux"))]
        return system::Capture::open(source).map(|inner| Self { inner });
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = source;
            Err(aylis_core::messages::t("A captura da tela não existe neste sistema.").into())
        }
    }

    /// O tamanho da imagem, em pixels.
    pub fn size(&self) -> (u32, u32) {
        #[cfg(any(windows, target_os = "linux"))]
        return self.inner.size();
        #[cfg(not(any(windows, target_os = "linux")))]
        (0, 0)
    }

    /// Espera até `wait` por uma novidade. `None`: nada mudou. A primeira traz a imagem inteira.
    pub fn acquire(&mut self, wait: Duration) -> Result<Option<DirectFrame>, DirectCaptureError> {
        #[cfg(any(windows, target_os = "linux"))]
        return self.inner.acquire(wait);
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = wait;
            Err(DirectCaptureError::AccessLost)
        }
    }

    /// A imagem de agora na memória: BGRA, `width * 4` bytes por linha (o quarto byte não vale). Traz
    /// da placa só o que mudou desde a última vez.
    pub fn pixels(&mut self) -> Result<&[u8], DirectCaptureError> {
        #[cfg(any(windows, target_os = "linux"))]
        return self.inner.pixels();
        #[cfg(not(any(windows, target_os = "linux")))]
        Err(DirectCaptureError::AccessLost)
    }

    /// A textura da placa com a imagem de agora: um `ID3D11Texture2D` BGRA, do aparelho
    /// [`device`](Self::device), que a captura reaproveita (o próximo `acquire` escreve nela). Vale
    /// enquanto a captura viver; para guardar, some uma referência (o `from_raw_borrowed` do crate
    /// `windows` e um `clone`).
    #[cfg(windows)]
    pub fn texture(&self) -> *mut std::ffi::c_void {
        self.inner.texture()
    }

    /// O `ID3D11Device` da captura, criado na placa do monitor e protegido para várias threads: use-o
    /// para comprimir a textura sem copiar.
    #[cfg(windows)]
    pub fn device(&self) -> *mut std::ffi::c_void {
        self.inner.device()
    }
}

/// O cursor que a captura vai montando: a imagem vale até vir outra.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
#[derive(Default)]
struct CursorState(CapturedCursor);

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
impl CursorState {
    fn set_image(&mut self, width: u32, height: u32, hot: (u32, u32), rgba: Vec<u8>) {
        let c = &mut self.0;
        (c.width, c.height, c.hot_x, c.hot_y) = (width, height, hot.0, hot.1);
        c.image = Arc::new(rgba);
        c.serial += 1;
    }
}

/// Copia as regiões de `src` para `dst` (4 bytes por pixel). `swap`: troca o vermelho com o azul.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn copy_regions(src: &[u8], src_stride: usize, dst: &mut [u8], dst_stride: usize, regions: &[ChangedRegion], swap: bool) {
    for r in regions {
        let (x0, x1) = (r.x as usize * 4, (r.x + r.width) as usize * 4);
        for y in r.y as usize..(r.y + r.height) as usize {
            let (Some(s), Some(d)) = (src.get(y * src_stride + x0..y * src_stride + x1), dst.get_mut(y * dst_stride + x0..y * dst_stride + x1)) else { break };
            d.copy_from_slice(s);
            if swap {
                d.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            }
        }
    }
}

/// Um retângulo do sistema (que pode sair da tela) dentro da imagem. `None`: vazio.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn clipped(left: i64, top: i64, right: i64, bottom: i64, (width, height): (u32, u32)) -> Option<ChangedRegion> {
    let (x0, x1) = (left.clamp(0, width.into()) as u32, right.clamp(0, width.into()) as u32);
    let (y0, y1) = (top.clamp(0, height.into()) as u32, bottom.clamp(0, height.into()) as u32);
    (x1 > x0 && y1 > y0).then(|| ChangedRegion { x: x0, y: y0, width: x1 - x0, height: y1 - y0 })
}

/// O que ainda falta copiar: `None` é tudo.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn join(before: Option<Vec<ChangedRegion>>, now: Option<&[ChangedRegion]>) -> Option<Vec<ChangedRegion>> {
    let mut all = before?;
    all.extend_from_slice(now?);
    // Muitos pedaços juntados saem mais caros que a imagem inteira.
    (all.len() <= 256).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_region_is_copied() {
        let src: Vec<u8> = (0..24).collect();
        let mut dst = vec![0; 16];
        copy_regions(&src, 12, &mut dst, 8, &[ChangedRegion { x: 1, y: 1, width: 1, height: 1 }], true);
        assert_eq!(dst, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 18, 17, 16, 19]);
        // Fora da imagem: para, sem erro.
        copy_regions(&src, 12, &mut dst, 8, &[ChangedRegion { x: 0, y: 1, width: 2, height: 9 }], false);
    }

    #[test]
    fn regions_stay_inside_the_image() {
        assert_eq!(clipped(-5, 10, 15, 14, (100, 12)), Some(ChangedRegion { x: 0, y: 10, width: 15, height: 2 }));
        assert_eq!(clipped(200, 0, 300, 10, (100, 12)), None);
        let r = ChangedRegion { x: 0, y: 0, width: 1, height: 1 };
        assert_eq!(join(Some(vec![r]), Some(&[r])), Some(vec![r, r]));
        assert_eq!((join(None, Some(&[r])), join(Some(vec![r]), None)), (None, None));
    }
}
