//! O FFmpeg como provedor do [`VideoPacketDecoder`](crate::VideoPacketDecoder) (a feature
//! `ffmpeg`): o `libavcodec` carregado em execução, das versões 4.4 à 8. Compilar não pede nada, e o
//! app que o leva cuida de instalar as bibliotecas (e da licença delas, LGPL ou GPL conforme a
//! compilação). Decodifica no processador: o caminho da placa muda de lugar nas estruturas a cada
//! versão, e a placa é o trabalho do decodificador do sistema.

use std::sync::Arc;

use aylis_core::{Component, EventCtx, MethodInfo, PropKind, PropValue, properties};

use crate::packet_decoder::{PacketDecoder, PacketDecoderFactory, PacketDecoderOptions, PacketDecoderRequest};

#[cfg(all(not(target_arch = "wasm32"), target_pointer_width = "64"))]
mod native;

/// No navegador não há bibliotecas, e as estruturas conhecidas são as de 64 bits.
#[cfg(any(target_arch = "wasm32", not(target_pointer_width = "64")))]
mod native {
    use super::{PacketDecoder, PacketDecoderOptions};

    pub(super) fn version(_: &str) -> Result<String, String> {
        Err(aylis_core::messages::t("o FFmpeg não está disponível nesta plataforma"))
    }

    pub(super) fn open(library_path: &str, _: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
        Err(version(library_path).unwrap_err())
    }
}

/// Abre os decodificadores do FFmpeg. `library_path`: a pasta das bibliotecas (vazio: procura).
#[derive(Clone, Debug, Default)]
pub struct FfmpegDecoderFactory {
    pub library_path: String,
}

impl FfmpegDecoderFactory {
    /// A versão do `libavcodec` e a pasta de onde ele veio.
    pub fn version(&self) -> Result<String, String> {
        native::version(&self.library_path)
    }
}

impl PacketDecoderFactory for FfmpegDecoderFactory {
    fn name(&self) -> &str {
        "FFmpeg"
    }

    fn open(&self, options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
        native::open(&self.library_path, options)
    }
}

/// O provedor FFmpeg do [`VideoPacketDecoder`](crate::VideoPacketDecoder): ligue-o no `provider`
/// dele. Não visual.
#[derive(Default)]
pub struct FfmpegPacketDecoder {
    /// A pasta das bibliotecas (`avcodec`, `avutil`). Vazio: a do `AYLIS_FFMPEG_DIR`, a do
    /// executável e as do sistema. Vale antes do primeiro uso no processo.
    pub library_path: String,
}

impl FfmpegPacketDecoder {
    fn factory(&self) -> FfmpegDecoderFactory {
        FfmpegDecoderFactory { library_path: self.library_path.clone() }
    }
}

impl Component for FfmpegPacketDecoder {
    fn class_name(&self) -> &'static str {
        "FfmpegPacketDecoder"
    }

    properties! {
        library_path: String => "Behavior"
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("version", &[], Some(PropKind::String))];
        METHODS
    }

    fn invoke(&mut self, _: &mut EventCtx<'_>, method: &str, _: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "version" => self.factory().version().map(PropValue::String),
            _ => Err(format!("FfmpegPacketDecoder não tem o método '{method}'")),
        }
    }

    fn message(&mut self, _: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if let Some(request) = message.downcast_ref::<PacketDecoderRequest>() {
            request.answer(Arc::new(self.factory()));
        }
    }
}
