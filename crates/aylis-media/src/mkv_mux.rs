//! O MKV do [`PacketWriter`](crate::PacketWriter), pela `webm-iterable`: cada quadro vai para o
//! disco com o tempo dele, num grupo (o `Cluster`) que começa em cada quadro-chave. O arquivo
//! aberto diz "tamanho desconhecido" no segmento e no grupo de agora: é o que o padrão prevê para
//! uma transmissão, e por isso o que ficou no disco abre depois de uma queda. Ao fechar, os
//! tamanhos, a duração e o índice da busca entram no lugar.

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};

use webm_iterable::matroska_spec::{Master, MatroskaSpec as M};
use webm_iterable::{WebmWriter, WriteOptions};

use crate::h26x::PacketVideoCodec;
use crate::packet_writer::{AudioSetup, Muxer, VIDEO_SCALE, VideoSetup};

fn err(e: impl std::fmt::Display) -> String {
    format!("{}: {e}", aylis_core::messages::t("gravação"))
}

/// Quanto dura no máximo um grupo, em ms (o tempo de cada quadro nele tem 16 bits).
const GROUP_MS: i64 = 5_000;

/// O lugar guardado para o `SeekHead` (diz onde está o índice da busca).
const SEEK_HEAD_ROOM: usize = 64;

struct Group {
    /// Onde ele começa no arquivo.
    offset: u64,
    time: i64,
}

pub(crate) struct MkvMux {
    out: WebmWriter<File>,
    /// O começo do conteúdo do segmento: as posições do índice contam daqui.
    segment: u64,
    /// Onde entram o `SeekHead` e a duração, ao fechar.
    seek_head: u64,
    duration: u64,
    group: Option<Group>,
    /// O índice da busca: (ms, posição do grupo).
    cues: Vec<(u64, u64)>,
    has_video: bool,
    /// O fim do último quadro, em ms.
    end: f64,
    /// Quanto dura um byte de PCM, em ms (AAC: zero, conta pelo quadro).
    pcm_byte_ms: f64,
    /// O maior bloco de PCM, em bytes.
    pcm_block: usize,
    aac_frame_ms: f64,
}

impl MkvMux {
    pub(crate) fn new(file: File) -> Self {
        Self { out: WebmWriter::new(file), segment: 0, seek_head: 0, duration: 0, group: None, cues: Vec::new(), has_video: false, end: 0.0, pcm_byte_ms: 0.0, pcm_block: 1, aac_frame_ms: 0.0 }
    }

    fn tag(&mut self, tag: M) -> Result<(), String> {
        self.out.write(&tag).map_err(err)
    }

    fn position(&mut self) -> Result<u64, String> {
        self.out.get_mut().stream_position().map_err(err)
    }

    /// Escreve por cima, em `offset`, e volta ao fim.
    fn patch(&mut self, offset: u64, bytes: &[u8]) -> Result<(), String> {
        let file = self.out.get_mut();
        file.seek(SeekFrom::Start(offset)).map_err(err)?;
        file.write_all(bytes).map_err(err)?;
        file.seek(SeekFrom::End(0)).map_err(err)?;
        Ok(())
    }

    /// Troca o "desconhecido" pelo tamanho do elemento que começa em `offset` (id de 4 bytes,
    /// tamanho de 8) e vai até o fim do arquivo.
    fn close_size(&mut self, offset: u64) -> Result<(), String> {
        let size = self.position()? - (offset + 12);
        self.patch(offset + 4, &(1u64 << 56 | size).to_be_bytes())
    }

    fn close_group(&mut self) -> Result<(), String> {
        if let Some(g) = self.group.take() {
            self.tag(M::Cluster(Master::End))?;
            self.close_size(g.offset)?;
        }
        Ok(())
    }

    fn block(&mut self, track: u8, data: &[u8], time: f64, key: bool, starts_group: bool) -> Result<(), String> {
        let ms = time.round() as i64;
        let fits = self.group.as_ref().is_some_and(|g| ms - g.time < GROUP_MS && ms - g.time > -GROUP_MS);
        if starts_group || !fits {
            self.close_group()?;
            let offset = self.position()?;
            self.out.write_advanced(&M::Cluster(Master::Start), WriteOptions::is_unknown_sized_element()).map_err(err)?;
            self.tag(M::Timestamp(ms.max(0) as u64))?;
            self.group = Some(Group { offset, time: ms.max(0) });
            // A busca só para onde a decodificação pode começar.
            if starts_group || !self.has_video {
                self.cues.push((ms.max(0) as u64, offset - self.segment));
            }
        }
        let relative = ms - self.group.as_ref().map_or(0, |g| g.time);
        let mut body = Vec::with_capacity(data.len() + 4);
        body.push(0x80 | track);
        body.extend_from_slice(&(relative as i16).to_be_bytes());
        body.push(if key { 0x80 } else { 0 });
        body.extend_from_slice(data);
        self.tag(M::SimpleBlock(body))
    }
}

/// `bytes` e, no que sobra até o lugar do `SeekHead`, um elemento vazio (`Void`).
fn padded(mut bytes: Vec<u8>) -> Vec<u8> {
    let left = SEEK_HEAD_ROOM - bytes.len();
    bytes.extend_from_slice(&[0xEC, 0x80 | (left - 2) as u8]);
    bytes.resize(SEEK_HEAD_ROOM, 0);
    bytes
}

impl Muxer for MkvMux {
    fn begin(&mut self, video: Option<VideoSetup>, audio: Option<AudioSetup>) -> Result<(), String> {
        self.has_video = video.is_some();
        self.tag(M::Ebml(Master::Full(vec![
            M::EbmlVersion(1),
            M::EbmlReadVersion(1),
            M::EbmlMaxIdLength(4),
            M::EbmlMaxSizeLength(8),
            M::DocType("matroska".into()),
            M::DocTypeVersion(4),
            M::DocTypeReadVersion(2),
        ])))?;
        self.segment = self.position()? + 12;
        self.out.write_advanced(&M::Segment(Master::Start), WriteOptions::is_unknown_sized_element()).map_err(err)?;
        // A biblioteca só escreve o começo do segmento junto do primeiro elemento dele.
        self.tag(M::Void(vec![0; SEEK_HEAD_ROOM - 2]))?;
        self.seek_head = self.position()? - SEEK_HEAD_ROOM as u64;
        // A duração (11 bytes) é o último do `Info`; até fechar, um espaço vazio.
        self.tag(M::Info(Master::Full(vec![M::TimestampScale(1_000_000), M::MuxingApp("aylis".into()), M::WritingApp("aylis".into()), M::Void(vec![0; 9])])))?;
        self.duration = self.position()? - 11;

        let mut tracks = Vec::new();
        if let Some(v) = video {
            let codec = if v.codec == PacketVideoCodec::H264 { "V_MPEG4/ISO/AVC" } else { "V_MPEGH/ISO/HEVC" };
            tracks.push(M::TrackEntry(Master::Full(vec![
                M::TrackNumber(1),
                M::TrackUID(1),
                M::TrackType(1),
                M::FlagLacing(0),
                M::Language("und".into()),
                M::CodecID(codec.into()),
                M::CodecPrivate(v.config),
                M::Video(Master::Full(vec![M::PixelWidth(u64::from(v.width)), M::PixelHeight(u64::from(v.height))])),
            ])));
        }
        if let Some(a) = audio {
            let mut entry = vec![M::TrackNumber(2), M::TrackUID(2), M::TrackType(2), M::FlagLacing(0), M::Language("und".into())];
            let mut sound = vec![M::SamplingFrequency(f64::from(a.rate)), M::Channels(u64::from(a.channels))];
            let ms = 1000.0 / f64::from(a.rate);
            match a.aac {
                Some(config) => {
                    entry.extend([M::CodecID("A_AAC".into()), M::CodecPrivate(config)]);
                    self.aac_frame_ms = ms * f64::from(crate::packet_writer::AAC_FRAME);
                }
                None => {
                    entry.push(M::CodecID("A_PCM/INT/LIT".into()));
                    sound.push(M::BitDepth(16));
                    self.pcm_byte_ms = ms / (2.0 * f64::from(a.channels));
                    self.pcm_block = (a.rate as usize / 10).max(1) * 2 * usize::from(a.channels);
                }
            }
            entry.push(M::Audio(Master::Full(sound)));
            tracks.push(M::TrackEntry(Master::Full(entry)));
        }
        self.tag(M::Tracks(Master::Full(tracks)))
    }

    fn video(&mut self, data: &[u8], time: i64, key: bool) -> Result<(), String> {
        let ms = time as f64 * 1000.0 / f64::from(VIDEO_SCALE);
        self.block(1, data, ms, key, key)?;
        self.end = self.end.max(ms);
        Ok(())
    }

    fn audio(&mut self, data: &[u8], time: f64) -> Result<(), String> {
        // O PCM em blocos de até 100 ms: os leitores esperam blocos curtos.
        let block = if self.pcm_byte_ms > 0.0 { self.pcm_block } else { data.len().max(1) };
        let mut ms = time * 1000.0;
        for part in data.chunks(block) {
            self.block(2, part, ms, true, false)?;
            ms += self.aac_frame_ms + self.pcm_byte_ms * part.len() as f64;
        }
        self.end = self.end.max(ms);
        Ok(())
    }

    fn finish(&mut self) -> Result<(), String> {
        self.close_group()?;
        let cues = self.position()? - self.segment;
        let track = if self.has_video { 1 } else { 2 };
        let points = self
            .cues
            .iter()
            .map(|&(time, at)| M::CuePoint(Master::Full(vec![M::CueTime(time), M::CueTrackPositions(Master::Full(vec![M::CueTrack(track), M::CueClusterPosition(at)]))])))
            .collect();
        self.tag(M::Cues(Master::Full(points)))?;
        self.tag(M::Segment(Master::End))?;
        self.close_size(self.segment - 12)?;
        let mut duration = vec![0x44, 0x89, 0x88];
        duration.extend_from_slice(&self.end.to_be_bytes());
        self.patch(self.duration, &duration)?;
        // O `SeekHead`, montado à mão (a biblioteca só o escreve dentro de um segmento aberto): um
        // `Seek` com o id dos `Cues` e a posição deles.
        let mut head = vec![0x11, 0x4D, 0x9B, 0x74, 0x80 | 21, 0x4D, 0xBB, 0x80 | 18, 0x53, 0xAB, 0x84, 0x1C, 0x53, 0xBB, 0x6B, 0x53, 0xAC, 0x88];
        head.extend_from_slice(&cues.to_be_bytes());
        self.patch(self.seek_head, &padded(head))
    }
}
