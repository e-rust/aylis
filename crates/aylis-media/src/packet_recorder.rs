//! O componente [`PacketRecorder`]: grava em MP4 ou MKV os pacotes de vídeo e de som que o app
//! recebe, sem recodificar (veja [`PacketWriter`]).

use std::path::Path;
use std::sync::{Arc, Mutex};

use aylis_core::messages::t;
use aylis_core::{Component, ComponentId, EventCtx, MethodInfo, PropKind, PropValue, Ui, properties};

use crate::h26x::PacketVideoCodec;
use crate::packet_writer::{PacketAudioCodec, PacketAudioTrack, PacketContainer, PacketVideoTrack, PacketWriter};

/// Entrega pacotes à gravação de um [`PacketRecorder`] de qualquer thread (a da rede): o arquivo é
/// escrito na thread de quem chama. Vale para a gravação de agora e para as próximas.
#[derive(Clone, Default)]
pub struct PacketRecorderSink(Arc<Mutex<Option<PacketWriter>>>);

impl PacketRecorderSink {
    fn with<T>(&self, f: impl FnOnce(&mut Option<PacketWriter>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Como [`PacketWriter::write_video`]. Sem gravar, devolve `false`.
    pub fn write_video(&self, packet: &[u8], time: f64) -> Result<bool, String> {
        self.with(|w| w.as_mut().map_or(Ok(false), |w| w.write_video(packet, time)))
    }

    /// Como [`PacketWriter::write_audio`]. Sem gravar, devolve `false`.
    pub fn write_audio(&self, packet: &[u8], time: f64) -> Result<bool, String> {
        self.with(|w| w.as_mut().map_or(Ok(false), |w| w.write_audio(packet, time)))
    }

    pub fn is_recording(&self) -> bool {
        self.with(|w| w.is_some())
    }

    /// Quanto já foi gravado, em segundos.
    pub fn duration(&self) -> f64 {
        self.with(|w| w.as_ref().map_or(0.0, PacketWriter::duration))
    }
}

/// Grava o que já chega comprimido (uma câmera, a tela remota) num MP4 ou num MKV, sem recodificar.
/// Não visual.
///
/// `PacketRecorder::start(ui, id, caminho)` abre o arquivo, o [`PacketRecorderSink`] recebe os
/// pacotes (de qualquer thread) e `stop` fecha. A gravação começa no primeiro quadro-chave.
pub struct PacketRecorder {
    /// O arquivo: `mp4` (abre em todo lugar; a queda no meio perde a gravação) ou `mkv` (o que já
    /// foi gravado sobrevive; a feature `media-mkv`, que a IDE liga sozinha).
    pub container: PacketContainer,
    /// Grava o vídeo.
    pub record_video: bool,
    /// O formato em que o vídeo chega (`h264` ou `h265`).
    pub video_codec: PacketVideoCodec,
    /// Os parâmetros do vídeo (VPS, SPS, PPS) que chegaram à parte, em base64: Annex-B, `avcC` ou
    /// `hvcC`. Vazio: os de dentro do primeiro quadro-chave.
    pub video_parameters: String,
    /// Grava o som.
    pub record_audio: bool,
    /// O formato em que o som chega: `aac`, `pcm`, `alaw` ou `ulaw`.
    pub audio_codec: PacketAudioCodec,
    /// A taxa do som que chega, em Hz.
    pub audio_rate: u32,
    /// Os canais do som que chega.
    pub audio_channels: u32,
    /// O `AudioSpecificConfig` do AAC, em base64 (vazio: AAC-LC na taxa e nos canais acima).
    pub audio_config: String,
    sink: PacketRecorderSink,
}

impl Default for PacketRecorder {
    fn default() -> Self {
        Self {
            container: PacketContainer::Mp4,
            record_video: true,
            video_codec: PacketVideoCodec::H264,
            video_parameters: String::new(),
            record_audio: false,
            audio_codec: PacketAudioCodec::Aac,
            audio_rate: 48_000,
            audio_channels: 2,
            audio_config: String::new(),
            sink: PacketRecorderSink::default(),
        }
    }
}

/// Os bytes de um texto em base64.
pub(crate) fn bytes_of(text: &str) -> Result<Vec<u8>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    aylis_core::image::decode_base64(text).ok_or_else(|| t("os bytes não estão em base64"))
}

/// O argumento `n` de um método: os bytes em base64.
pub(crate) fn bytes_arg(args: &[PropValue], n: usize) -> Result<Vec<u8>, String> {
    bytes_of(args.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default())
}

pub(crate) fn time_arg(args: &[PropValue], n: usize) -> f64 {
    args.get(n).and_then(|v| v.to_f64().ok()).unwrap_or(0.0)
}

impl PacketRecorder {
    fn open(&self, path: &Path) -> Result<(), String> {
        let video = self.record_video.then(|| bytes_of(&self.video_parameters).map(|parameters| PacketVideoTrack { codec: self.video_codec, parameters })).transpose()?;
        let audio = self
            .record_audio
            .then(|| bytes_of(&self.audio_config).map(|config| PacketAudioTrack { codec: self.audio_codec, rate: self.audio_rate, channels: self.audio_channels.min(8) as u16, config }))
            .transpose()?;
        self.sink.with(|w| {
            if w.is_some() {
                return Err(t("já está gravando"));
            }
            *w = Some(PacketWriter::create(path, self.container, video, audio)?);
            Ok(())
        })
    }

    fn close(&self) -> Result<f64, String> {
        self.sink.with(Option::take).ok_or_else(|| t("não estava gravando"))?.finish()
    }

    /// Abre o arquivo `path` e passa a gravar o que chegar.
    pub fn start(ui: &Ui, id: ComponentId, path: &Path) -> Result<(), String> {
        ui.get::<PacketRecorder>(id).ok_or("não é um PacketRecorder")?.open(path)
    }

    /// Fecha o arquivo e devolve a duração, em segundos.
    pub fn stop(ui: &Ui, id: ComponentId) -> Result<f64, String> {
        ui.get::<PacketRecorder>(id).ok_or("não é um PacketRecorder")?.close()
    }

    /// Por onde os pacotes entram, de qualquer thread.
    pub fn sink(ui: &Ui, id: ComponentId) -> Option<PacketRecorderSink> {
        ui.get::<PacketRecorder>(id).map(|r| r.sink.clone())
    }
}

impl Drop for PacketRecorder {
    /// O componente saiu com a gravação aberta: fecha o arquivo, mesmo com um sink ainda guardado.
    fn drop(&mut self) {
        drop(self.sink.with(Option::take));
    }
}

impl Component for PacketRecorder {
    fn class_name(&self) -> &'static str {
        "PacketRecorder"
    }

    properties! {
        container: PacketContainer => "Behavior",
        record_video: bool => "Behavior",
        video_codec: PacketVideoCodec => "Behavior",
        video_parameters: String => "Behavior",
        record_audio: bool => "Behavior",
        audio_codec: PacketAudioCodec => "Behavior",
        audio_rate: u32 [min(1.0), max(384000.0)] => "Behavior",
        audio_channels: u32 [min(1.0), max(8.0)] => "Behavior",
        audio_config: String => "Behavior"
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("start", &[PropKind::String], None).params(&["path"]),
            MethodInfo::new("write_video", &[PropKind::String, PropKind::Float], Some(PropKind::Bool)).params(&["packet_base64", "time"]),
            MethodInfo::new("write_audio", &[PropKind::String, PropKind::Float], Some(PropKind::Bool)).params(&["packet_base64", "time"]),
            MethodInfo::new("stop", &[], Some(PropKind::Float)),
            MethodInfo::new("is_recording", &[], Some(PropKind::Bool)),
            MethodInfo::new("duration", &[], Some(PropKind::Float)),
        ];
        METHODS
    }

    /// Pelo nome: os pacotes em base64 (o código usa o [`PacketRecorderSink`]).
    fn invoke(&mut self, _: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "start" => self.open(Path::new(args.first().and_then(|v| v.to_str().ok()).unwrap_or_default())).map(|()| PropValue::Null),
            "write_video" => self.sink.write_video(&bytes_arg(args, 0)?, time_arg(args, 1)).map(PropValue::Bool),
            "write_audio" => self.sink.write_audio(&bytes_arg(args, 0)?, time_arg(args, 1)).map(PropValue::Bool),
            "stop" => self.close().map(PropValue::Float),
            "is_recording" => Ok(PropValue::Bool(self.sink.is_recording())),
            "duration" => Ok(PropValue::Float(self.sink.duration())),
            _ => Err(format!("PacketRecorder não tem o método '{method}'")),
        }
    }
}
