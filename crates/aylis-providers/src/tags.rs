//! O `LoftyTagsProvider`: as tags de mídia pelo lofty, que lê mais formatos de tag que o
//! Symphonia (ID3v1 e v2, APE, Vorbis, MP4, RIFF INFO) e as capas de todos. Para o
//! `MediaInfo` (o leitor padrão, sem provedor, é o Symphonia do `aylis-media`). Atrás da
//! feature `tags`: só o app que liga este provedor leva o lofty.

use aylis_core::providers::{MediaInput, MediaTags, MediaTagsProvider, Provided, TagReader};
use aylis_core::Component;
use lofty::prelude::*;

/// O provedor de tags pelo lofty. Não visual, sem propriedades: ligue no `provider` do
/// `MediaInfo`.
#[derive(Default)]
pub struct LoftyTagsProvider;

/// O motivo em texto para pessoas: o lofty responde "failed to parse file" para tudo.
fn reason(error: &(dyn std::error::Error + 'static), unknown_format: bool) -> String {
    use aylis_core::messages::t;
    use std::io::ErrorKind;
    // O erro do sistema, quando há, está no fundo da corrente.
    let (mut current, mut last) = (Some(error), error);
    while let Some(e) = current {
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            match io.kind() {
                ErrorKind::NotFound => return t("o arquivo não existe"),
                ErrorKind::PermissionDenied => return t("sem permissão para ler o arquivo"),
                ErrorKind::UnexpectedEof => return t("o arquivo está incompleto"),
                _ => {}
            }
        }
        last = e;
        current = e.source();
    }
    if unknown_format {
        return t("o formato do arquivo não é de áudio nem de vídeo conhecido");
    }
    t("o arquivo está danificado ({error})").replace("{error}", &last.to_string())
}

/// Lê as tags pelo lofty (o arquivo do disco ou os bytes do projeto).
pub fn read_tags(input: &MediaInput) -> Result<MediaTags, String> {
    let tagged = match input {
        MediaInput::Path(path) => {
            let named = |why: String| format!("{path}: {why}");
            let file = std::fs::File::open(path).map_err(|e| named(reason(&e, false)))?;
            // Pelo conteúdo, com a extensão de reserva (um MP3 sem cabeçalho no começo).
            let by_extension = lofty::file::FileType::from_path(path);
            let mut probe = lofty::probe::Probe::new(std::io::BufReader::new(file)).guess_file_type().map_err(|e| named(reason(&e, false)))?;
            if probe.file_type().is_none()
                && let Some(ty) = by_extension
            {
                probe = probe.set_file_type(ty);
            }
            probe.read().map_err(|e| named(reason(&e, e.is_unknown_format())))?
        }
        MediaInput::Bytes(bytes, _) => lofty::probe::Probe::new(std::io::Cursor::new(bytes.as_slice()))
            .guess_file_type()
            .map_err(|e| reason(&e, false))?
            .read()
            .map_err(|e| reason(&e, e.is_unknown_format()))?,
    };
    let mut tags = MediaTags { duration: tagged.properties().duration().as_secs_f64(), ..Default::default() };
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        tags.title = tag.title().map(|s| s.to_string()).unwrap_or_default();
        tags.artist = tag.artist().map(|s| s.to_string()).unwrap_or_default();
        tags.album = tag.album().map(|s| s.to_string()).unwrap_or_default();
        tags.track = tag.track().unwrap_or(0);
        tags.year = tag.date().map_or(0, |d| u32::from(d.year));
        tags.cover = tag.pictures().first().map(|p| p.data().to_vec());
    }
    Ok(tags)
}

impl Component for LoftyTagsProvider {
    fn class_name(&self) -> &'static str {
        "LoftyTagsProvider"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::MediaTags(self))
    }
}

impl MediaTagsProvider for LoftyTagsProvider {
    fn tag_reader(&self) -> TagReader {
        std::sync::Arc::new(read_tags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada falha diz o que houve, e não o "failed to parse file" do lofty.
    #[test]
    fn each_failure_says_why() {
        let missing = std::env::temp_dir().join(format!("aylis-sem-tags-{}.mp3", std::process::id()));
        let error = read_tags(&MediaInput::Path(missing.to_string_lossy().into_owned())).unwrap_err();
        assert!(error.contains("o arquivo não existe"), "{error}");
        let bytes = |b: &[u8]| read_tags(&MediaInput::Bytes(b.to_vec(), String::new())).unwrap_err();
        assert!(bytes(b"isto e um texto comum, sem audio nenhum").contains("não é de áudio nem de vídeo conhecido"));
        let cut = bytes(b"fLaC\x00\x00\x00\x22cortado");
        assert!(cut.contains("incompleto") || cut.contains("danificado"), "{cut}");
    }
}
