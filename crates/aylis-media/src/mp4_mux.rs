//! O MP4 do [`PacketWriter`](crate::PacketWriter): os dados vão direto para o disco e o índice (o
//! `moov`) no fim, quando o tamanho de tudo já se sabe.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};

use crate::h26x::PacketVideoCodec;
use crate::packet_writer::{AAC_FRAME, AudioSetup, Muxer, VIDEO_SCALE, VideoSetup};

fn err(e: std::io::Error) -> String {
    format!("{}: {e}", aylis_core::messages::t("gravação"))
}

/// Um quadro do vídeo no índice.
struct Picture {
    offset: u64,
    size: u32,
    time: i64,
    key: bool,
}

/// Um pedaço contínuo de som no arquivo.
struct Chunk {
    offset: u64,
    /// As amostras (PCM) ou os quadros (AAC).
    count: u32,
}

/// Quanto o tempo do som pode diferir do que já foi gravado sem corrigir (a rede entrega com
/// folga; o relógio de verdade é o das amostras).
const TOLERANCE: f64 = 0.1;

pub(crate) struct Mp4Mux {
    out: BufWriter<File>,
    /// Onde a próxima escrita cai.
    at: u64,
    /// Onde começa a caixa dos dados.
    data_box: u64,
    video: Option<VideoSetup>,
    audio: Option<AudioSetup>,
    pictures: Vec<Picture>,
    chunks: Vec<Chunk>,
    /// Onde acaba o último pedaço de som (o próximo, colado nele, o aumenta).
    chunk_end: u64,
    /// AAC: o tamanho de cada quadro, e as amostras que ele dura (mais que 1024 antes de um buraco).
    aac_sizes: Vec<u32>,
    aac_durations: Vec<(u32, u32)>,
    /// As amostras de som já gravadas, com as do silêncio.
    audio_at: u64,
    /// O som em AAC começa depois do vídeo: quantas amostras.
    audio_start: u64,
}

impl Mp4Mux {
    pub(crate) fn new(file: File) -> Self {
        Self {
            out: BufWriter::with_capacity(256 * 1024, file),
            at: 0,
            data_box: 0,
            video: None,
            audio: None,
            pictures: Vec::new(),
            chunks: Vec::new(),
            chunk_end: 0,
            aac_sizes: Vec::new(),
            aac_durations: Vec::new(),
            audio_at: 0,
            audio_start: 0,
        }
    }

    fn write(&mut self, data: &[u8]) -> Result<u64, String> {
        self.out.write_all(data).map_err(err)?;
        let offset = self.at;
        self.at += data.len() as u64;
        Ok(offset)
    }

    fn write_sound(&mut self, data: &[u8], count: u32) -> Result<(), String> {
        let offset = self.write(data)?;
        match self.chunks.last_mut().filter(|c| self.chunk_end == offset && c.count < 1 << 20) {
            Some(c) => c.count += count,
            None => self.chunks.push(Chunk { offset, count }),
        }
        self.chunk_end = self.at;
        Ok(())
    }

    /// Mais `samples` no quadro anterior do AAC (o buraco no som).
    fn stretch_last(&mut self, samples: u32) {
        let Some((count, duration)) = self.aac_durations.last().copied() else { return };
        self.aac_durations.pop();
        if count > 1 {
            self.aac_durations.push((count - 1, duration));
        }
        self.aac_durations.push((1, duration.saturating_add(samples)));
    }

    /// As trilhas prontas para o `moov`, com a duração de cada uma em ms.
    fn tracks(&self) -> Vec<(Vec<u8>, u64)> {
        let mut out = Vec::new();
        if let Some(v) = self.video.as_ref().filter(|_| !self.pictures.is_empty()) {
            out.push(self.video_track(v, 1));
        }
        if let Some(a) = self.audio.as_ref().filter(|_| !self.chunks.is_empty()) {
            out.push(self.audio_track(a, out.len() as u32 + 1));
        }
        out
    }

    fn video_track(&self, v: &VideoSetup, id: u32) -> (Vec<u8>, u64) {
        // Os quadros estão na ordem de decodificar, com o tempo de mostrar. O de decodificar são os
        // mesmos tempos em ordem, e a diferença pode ser negativa (o `ctts` da versão 1). O outro
        // jeito, adiantar tudo e compensar na `elst`, atrasa a imagem no Media Foundation, que
        // ignora a `elst` do vídeo.
        let mut decode: Vec<i64> = self.pictures.iter().map(|p| p.time).collect();
        decode.sort_unstable();
        let reordered = decode.iter().zip(&self.pictures).any(|(d, p)| *d != p.time);
        let mut steps: Vec<u32> = decode.windows(2).map(|w| u32::try_from(w[1] - w[0]).unwrap_or(u32::MAX)).collect();
        // O último dura o de costume (o anterior a ele pode ser um buraco).
        let mut sorted = steps.clone();
        sorted.sort_unstable();
        steps.push(sorted.get(sorted.len() / 2).copied().unwrap_or(VIDEO_SCALE / 25).clamp(1, VIDEO_SCALE));
        let total: u64 = steps.iter().map(|&s| u64::from(s)).sum();
        let mut tables = pairs(b"stts", 0, &runs(steps.into_iter()));
        if reordered {
            let offsets = decode.iter().zip(&self.pictures).map(|(d, p)| (p.time - d) as i32 as u32);
            tables.extend(pairs(b"ctts", 1, &runs(offsets)));
        }
        let keys: Vec<u32> = self.pictures.iter().zip(1..).filter(|(p, _)| p.key).map(|(_, i)| i).collect();
        tables.extend(list(b"stss", &keys));
        tables.extend(sizes(&self.pictures.iter().map(|p| p.size).collect::<Vec<_>>()));
        tables.extend(chunk_tables(&self.pictures.iter().map(|p| (p.offset, 1)).collect::<Vec<_>>()));
        let entry = video_entry(v);
        track(id, Some((v.width, v.height)), VIDEO_SCALE, total, &entry, tables, Vec::new())
    }

    fn audio_track(&self, a: &AudioSetup, id: u32) -> (Vec<u8>, u64) {
        let frame = 2 * u32::from(a.channels);
        let (mut tables, total, entry) = match &a.aac {
            Some(config) => {
                let total = self.aac_durations.iter().map(|&(n, d)| u64::from(n) * u64::from(d)).sum();
                let mut tables = pairs(b"stts", 0, &self.aac_durations);
                tables.extend(sizes(&self.aac_sizes));
                (tables, total, sound_entry(b"mp4a", a, &aac_descriptor(config)))
            }
            None => {
                let mut tables = pairs(b"stts", 0, &[(self.audio_at.min(u64::from(u32::MAX)) as u32, 1)]);
                let count = self.audio_at.min(u64::from(u32::MAX)) as u32;
                tables.extend(full(b"stsz", 0, 0, &[frame.to_be_bytes(), count.to_be_bytes()].concat()));
                (tables, self.audio_at, sound_entry(b"sowt", a, &[]))
            }
        };
        tables.extend(chunk_tables(&self.chunks.iter().map(|c| (c.offset, c.count)).collect::<Vec<_>>()));
        let edits = if self.audio_start > 0 { vec![(self.audio_start, -1), (total, 0)] } else { Vec::new() };
        track(id, None, a.rate, total, &entry, tables, edits)
    }
}

impl Muxer for Mp4Mux {
    fn begin(&mut self, video: Option<VideoSetup>, audio: Option<AudioSetup>) -> Result<(), String> {
        (self.video, self.audio) = (video, audio);
        self.write(&boxed(b"ftyp", b"isom\0\0\x02\0isomiso2mp41"))?;
        // A caixa dos dados com o tamanho em 64 bits, escrito no fim.
        self.data_box = self.write(&[0, 0, 0, 1])?;
        self.write(b"mdat\0\0\0\0\0\0\0\x10")?;
        Ok(())
    }

    fn video(&mut self, data: &[u8], time: i64, key: bool) -> Result<(), String> {
        let size = u32::try_from(data.len()).map_err(|e| e.to_string())?;
        let offset = self.write(data)?;
        self.pictures.push(Picture { offset, size, time, key });
        Ok(())
    }

    fn audio(&mut self, data: &[u8], time: f64) -> Result<(), String> {
        let Some((aac, rate, channels)) = self.audio.as_ref().map(|a| (a.aac.is_some(), f64::from(a.rate), usize::from(a.channels))) else { return Ok(()) };
        let wanted = (time * rate).round() as u64;
        let written = self.audio_start + self.audio_at;
        let slack = (TOLERANCE * rate) as u64;
        if aac {
            if self.aac_sizes.is_empty() {
                self.audio_start = wanted;
            } else if wanted > written + slack {
                let gap = (wanted - written) as u32;
                self.stretch_last(gap);
                self.audio_at += u64::from(gap);
            } else if wanted + slack < written {
                return Ok(()); // repete o que já foi
            }
            self.write_sound(data, 1)?;
            self.aac_sizes.push(data.len() as u32);
            match self.aac_durations.last_mut().filter(|d| d.1 == AAC_FRAME) {
                Some(d) => d.0 += 1,
                None => self.aac_durations.push((1, AAC_FRAME)),
            }
            self.audio_at += u64::from(AAC_FRAME);
            return Ok(());
        }
        let frame = 2 * channels;
        let mut data = data;
        if wanted > written + slack || (written == 0 && wanted > 0) {
            // O buraco (e o começo depois do vídeo) vira silêncio.
            let silence = vec![0u8; 16 * 1024 / frame * frame];
            let mut left = (wanted - written) as usize * frame;
            self.audio_at = wanted;
            while left > 0 {
                let n = left.min(silence.len());
                self.write_sound(&silence[..n], (n / frame) as u32)?;
                left -= n;
            }
        } else if wanted + slack < written {
            // O pedaço que repete sai, senão o som atrasa a cada emenda.
            data = &data[((written - wanted) as usize * frame).min(data.len())..];
        }
        if !data.is_empty() {
            let count = (data.len() / frame) as u32;
            self.write_sound(data, count)?;
            self.audio_at += u64::from(count);
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), String> {
        let end = self.at;
        let tracks = self.tracks();
        let longest = tracks.iter().map(|t| t.1).max().unwrap_or(0);
        let mut moov = movie_header(longest, tracks.len() as u32 + 1);
        for (track, _) in tracks {
            moov.extend(track);
        }
        self.write(&boxed(b"moov", &moov))?;
        self.out.seek(SeekFrom::Start(self.data_box + 8)).map_err(err)?;
        self.out.write_all(&(end - self.data_box).to_be_bytes()).map_err(err)?;
        self.out.flush().map_err(err)
    }
}

// ---------------------------------------------------------------------------
// As caixas

fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

/// Uma caixa com a versão e as marcas.
fn full(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
    let head = (u32::from(version) << 24 | flags).to_be_bytes();
    boxed(kind, &[&head[..], body].concat())
}

/// Uma tabela com a quantidade na frente.
fn list(kind: &[u8; 4], items: &[u32]) -> Vec<u8> {
    let mut body = (items.len() as u32).to_be_bytes().to_vec();
    body.extend(items.iter().flat_map(|v| v.to_be_bytes()));
    full(kind, 0, 0, &body)
}

/// Uma tabela de (quantidade, valor).
fn pairs(kind: &[u8; 4], version: u8, items: &[(u32, u32)]) -> Vec<u8> {
    let mut body = (items.len() as u32).to_be_bytes().to_vec();
    body.extend(items.iter().flat_map(|(n, v)| [n.to_be_bytes(), v.to_be_bytes()].concat()));
    full(kind, version, 0, &body)
}

/// Os valores iguais seguidos, juntos: (quantidade, valor).
fn runs(values: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for v in values {
        match out.last_mut().filter(|r| r.1 == v) {
            Some(r) => r.0 += 1,
            None => out.push((1, v)),
        }
    }
    out
}

fn sizes(items: &[u32]) -> Vec<u8> {
    let mut body = [0u32, items.len() as u32].map(u32::to_be_bytes).concat();
    body.extend(items.iter().flat_map(|v| v.to_be_bytes()));
    full(b"stsz", 0, 0, &body)
}

/// Onde fica cada pedaço e quantas amostras ele tem.
fn chunk_tables(chunks: &[(u64, u32)]) -> Vec<u8> {
    let mut groups: Vec<[u32; 3]> = Vec::new();
    for (&(_, count), i) in chunks.iter().zip(1..) {
        if groups.last().is_none_or(|g| g[1] != count) {
            groups.push([i, count, 1]);
        }
    }
    let mut body = (groups.len() as u32).to_be_bytes().to_vec();
    body.extend(groups.iter().flatten().flat_map(|v| v.to_be_bytes()));
    let mut out = full(b"stsc", 0, 0, &body);
    if chunks.last().is_some_and(|c| c.0 > u64::from(u32::MAX)) {
        let mut body = (chunks.len() as u32).to_be_bytes().to_vec();
        body.extend(chunks.iter().flat_map(|c| c.0.to_be_bytes()));
        out.extend(full(b"co64", 0, 0, &body));
    } else {
        out.extend(list(b"stco", &chunks.iter().map(|c| c.0 as u32).collect::<Vec<_>>()));
    }
    out
}

const MATRIX: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];

fn matrix() -> Vec<u8> {
    MATRIX.map(u32::to_be_bytes).concat()
}

/// As datas (zero), `middle` e a duração, com 32 bits ou, quando não cabe, com 64: (versão, corpo).
fn timed(middle: &[u8], duration: u64) -> (u8, Vec<u8>) {
    match u32::try_from(duration) {
        Ok(d) => (0, [&[0; 8][..], middle, &d.to_be_bytes()].concat()),
        Err(_) => (1, [&[0; 16][..], middle, &duration.to_be_bytes()].concat()),
    }
}

/// O cabeçalho do filme; os tempos dele são em ms.
fn movie_header(duration: u64, next_track: u32) -> Vec<u8> {
    let (version, mut body) = timed(&1000u32.to_be_bytes(), duration);
    body.extend_from_slice(&[0, 1, 0, 0, 1, 0]);
    body.extend_from_slice(&[0; 10]);
    body.extend(matrix());
    body.extend_from_slice(&[0; 24]);
    body.extend_from_slice(&next_track.to_be_bytes());
    full(b"mvhd", version, 0, &body)
}

/// A trilha e a duração dela em ms. `edits`: (duração na escala da trilha, começo ou −1 para o
/// tempo vazio).
fn track(id: u32, size: Option<(u32, u32)>, scale: u32, duration: u64, entry: &[u8], tables: Vec<u8>, edits: Vec<(u64, i64)>) -> (Vec<u8>, u64) {
    let ms = |v: u64| v * 1000 / u64::from(scale);
    let shown = if edits.is_empty() { ms(duration) } else { edits.iter().map(|e| ms(e.0)).sum() };

    let (version, mut head) = timed(&[&id.to_be_bytes()[..], &[0; 4]].concat(), shown);
    head.extend_from_slice(&[0; 12]);
    head.extend_from_slice(if size.is_some() { &[0; 4] } else { &[1, 0, 0, 0] }); // o volume
    head.extend(matrix());
    let (width, height) = size.unwrap_or((0, 0));
    head.extend_from_slice(&(width << 16).to_be_bytes());
    head.extend_from_slice(&(height << 16).to_be_bytes());
    let mut body = full(b"tkhd", version, 3, &head);

    if !edits.is_empty() {
        let mut list = (edits.len() as u32).to_be_bytes().to_vec();
        for (d, start) in edits {
            list.extend_from_slice(&ms(d).to_be_bytes());
            list.extend_from_slice(&start.to_be_bytes());
            list.extend_from_slice(&[0, 1, 0, 0]);
        }
        body.extend(boxed(b"edts", &full(b"elst", 1, 0, &list)));
    }

    let (version, mut media) = timed(&scale.to_be_bytes(), duration);
    media.extend_from_slice(&[0x55, 0xC4, 0, 0]); // sem idioma
    let mut mdia = full(b"mdhd", version, 0, &media);
    let (handler, name, header) = match size {
        Some(_) => (b"vide", &b"Video\0"[..], full(b"vmhd", 0, 1, &[0; 8])),
        None => (b"soun", &b"Sound\0"[..], full(b"smhd", 0, 0, &[0; 4])),
    };
    mdia.extend(full(b"hdlr", 0, 0, &[&[0; 4][..], handler, &[0; 12], name].concat()));
    let data = boxed(b"dinf", &full(b"dref", 0, 0, &[&1u32.to_be_bytes()[..], &full(b"url ", 0, 1, &[])].concat()));
    let description = full(b"stsd", 0, 0, &[&1u32.to_be_bytes()[..], entry].concat());
    let table = boxed(b"stbl", &[description, tables].concat());
    mdia.extend(boxed(b"minf", &[header, data, table].concat()));
    body.extend(boxed(b"mdia", &mdia));
    (boxed(b"trak", &body), shown)
}

fn video_entry(v: &VideoSetup) -> Vec<u8> {
    let (kind, config) = match v.codec {
        PacketVideoCodec::H264 => (b"avc1", b"avcC"),
        // O `av1` e o `other` são recusados ao abrir a gravação.
        _ => (b"hvc1", b"hvcC"),
    };
    let mut body = vec![0, 0, 0, 0, 0, 0, 0, 1];
    body.extend_from_slice(&[0; 16]);
    body.extend_from_slice(&(v.width as u16).to_be_bytes());
    body.extend_from_slice(&(v.height as u16).to_be_bytes());
    body.extend_from_slice(&[0, 0x48, 0, 0, 0, 0x48, 0, 0, 0, 0, 0, 0, 0, 1]);
    body.extend_from_slice(&[0; 32]);
    body.extend_from_slice(&[0, 0x18, 0xFF, 0xFF]);
    body.extend(boxed(config, &v.config));
    boxed(kind, &body)
}

fn sound_entry(kind: &[u8; 4], a: &AudioSetup, extra: &[u8]) -> Vec<u8> {
    let mut body = vec![0, 0, 0, 0, 0, 0, 0, 1];
    body.extend_from_slice(&[0; 8]);
    body.extend_from_slice(&a.channels.to_be_bytes());
    body.extend_from_slice(&[0, 16, 0, 0, 0, 0]);
    // A taxa tem 16 bits aqui; a de verdade é a da escala da trilha.
    body.extend_from_slice(&(if a.rate > 0xFFFF { 0 } else { a.rate << 16 }).to_be_bytes());
    body.extend_from_slice(extra);
    boxed(kind, &body)
}

/// A caixa `esds`, com o config do AAC.
fn aac_descriptor(config: &[u8]) -> Vec<u8> {
    let part = |tag: u8, body: &[u8]| {
        let n = body.len();
        [&[tag, 0x80, 0x80, 0x80 | (n >> 7) as u8 & 0x7F, n as u8 & 0x7F], body].concat()
    };
    let decoder = [&[0x40, 0x15][..], &[0; 11], &part(5, config)].concat();
    let stream = [&[0, 1, 0][..], &part(4, &decoder), &part(6, &[2])].concat();
    full(b"esds", 0, 0, &part(3, &stream))
}
