//! A foto da tela no Wayland pelo portal Screenshot (`org.freedesktop.portal.Screenshot`):
//! o app não lê a tela do compositor, e o portal grava um PNG da tela inteira. Da primeira vez,
//! o sistema pergunta se o app pode (o GNOME guarda a resposta).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";

/// A área `area` (x, y, largura, altura, em pixels da área de trabalho; largura 0: a tela
/// inteira) reduzida até `max_width`, pelo ponto mais perto.
pub(crate) fn capture(area: (i32, i32, u32, u32), max_width: u32) -> Result<aylis_core::Image, String> {
    let path = shoot()?;
    let read = read_png(&path);
    // O PNG é do pedido (o portal grava um por foto, na pasta das imagens no GNOME): lido, sai.
    let _ = std::fs::remove_file(&path);
    let (w, h, rgba) = read?;
    Ok(crop_scaled(&rgba, w, h, area, max_width))
}

/// Pede a foto e devolve o arquivo gravado.
fn shoot() -> Result<std::path::PathBuf, String> {
    let unavailable = || aylis_core::messages::t("A captura da tela não existe neste sistema.");
    let conn = Connection::session().map_err(|_| unavailable())?;
    let portal = Proxy::new(&conn, DESTINATION, PATH, "org.freedesktop.portal.Screenshot").map_err(|_| unavailable())?;
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let token = format!("aylis_shot{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let sender = conn.unique_name().ok_or_else(unavailable)?.to_string();
    let predicted = format!("{PATH}/request/{}/{token}", sender.trim_start_matches(':').replace('.', "_"));
    let request = Proxy::new(&conn, DESTINATION, predicted.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
    let mut signals = request.receive_signal("Response").map_err(|e| e.to_string())?;
    let options: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(token.as_str())), ("interactive", Value::from(false))]);
    let returned: OwnedObjectPath = portal.call("Screenshot", &("", options)).map_err(|_| unavailable())?;
    if returned.as_str() != predicted {
        let request = Proxy::new(&conn, DESTINATION, returned.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
        signals = request.receive_signal("Response").map_err(|e| e.to_string())?;
    }
    let message = wait(signals).ok_or_else(|| aylis_core::messages::t("o portal não respondeu"))?;
    let (code, results): (u32, HashMap<String, OwnedValue>) = message.body().deserialize().map_err(|e| e.to_string())?;
    if code != 0 {
        return Err(aylis_core::messages::t("o sistema recusou a captura da tela"));
    }
    let uri = match results.get("uri").map(|v| &**v) {
        Some(Value::Str(s)) => s.to_string(),
        _ => return Err(unavailable()),
    };
    file_of(&uri).ok_or_else(unavailable)
}

/// O caminho de um `file://` (com os `%XX` decodificados).
fn file_of(uri: &str) -> Option<std::path::PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    use std::os::unix::ffi::OsStringExt;
    Some(std::path::PathBuf::from(std::ffi::OsString::from_vec(out)))
}

/// O PNG em RGBA de 8 bits.
fn read_png(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("PNG grande demais")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..w as usize * h as usize * 4].to_vec(),
        png::ColorType::GrayscaleAlpha => buf[..w as usize * h as usize * 2].chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return Err("PNG num formato inesperado".into()),
    };
    Ok((w, h, rgba))
}

/// A área `area` de uma imagem RGBA `w` x `h`, reduzida até `max_width` pelo ponto mais perto.
fn crop_scaled(rgba: &[u8], w: u32, h: u32, area: (i32, i32, u32, u32), max_width: u32) -> aylis_core::Image {
    let (ax, ay, aw, ah) = area;
    let (x, y) = (ax.clamp(0, w as i32) as u32, ay.clamp(0, h as i32) as u32);
    let (cw, ch) = if aw == 0 || ah == 0 { (w - x, h - y) } else { (aw.min(w - x), ah.min(h - y)) };
    let (tw, th) = crate::desktop::scaled(cw.max(1), ch.max(1), max_width);
    let mut out = vec![0u8; tw as usize * th as usize * 4];
    if cw > 0 && ch > 0 {
        for ty in 0..th {
            let sy = y + (u64::from(ty) * u64::from(ch) / u64::from(th)) as u32;
            for tx in 0..tw {
                let sx = x + (u64::from(tx) * u64::from(cw) / u64::from(tw)) as u32;
                let s = (sy as usize * w as usize + sx as usize) * 4;
                let o = (ty as usize * tw as usize + tx as usize) * 4;
                out[o..o + 4].copy_from_slice(&rgba[s..s + 4]);
            }
        }
    }
    aylis_core::Image::rgba(tw, th, out)
}


/// A resposta do portal, esperada até 120 s (a pergunta da permissão fica com o usuário; um portal que caiu
/// não responde nunca). Passado o prazo, a espera fica numa thread até a conexão fechar.
fn wait(mut signals: zbus::blocking::proxy::SignalIterator<'static>) -> Option<zbus::message::Message> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("aylis-portal".into()).spawn(move || {
        let _ = tx.send(signals.next());
    }).ok()?;
    rx.recv_timeout(std::time::Duration::from_secs(120)).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A foto de verdade numa sessão Wayland com o portal (a VM Ubuntu): da primeira vez, alguém
    /// permite na tela. A imagem vem reduzida e não é preta, e o PNG do portal some.
    #[test]
    #[ignore = "precisa do portal e de alguém para permitir (a VM Ubuntu)"]
    fn the_portal_screenshot_reads_the_screen() {
        let (w, h, px) = pixels(&capture((0, 0, 0, 0), 640).unwrap());
        assert_eq!(w, 640);
        assert!(h > 0);
        assert!(px.chunks_exact(4).any(|p| p[0] > 16 || p[1] > 16 || p[2] > 16), "a foto saiu preta");
    }

    #[test]
    fn the_portal_uri_becomes_the_file() {
        assert_eq!(file_of("file:///home/a/Imagens/Captura%20de%20tela.png").unwrap(), std::path::PathBuf::from("/home/a/Imagens/Captura de tela.png"));
        assert_eq!(file_of("file:///tmp/x%C3%A9.png").unwrap(), std::path::PathBuf::from("/tmp/xé.png"));
        assert!(file_of("https://x/y.png").is_none());
    }

    fn pixels(img: &aylis_core::Image) -> (u32, u32, Vec<u8>) {
        match img.source() {
            aylis_core::ImageSource::Rgba { width, height, pixels } => (*width, *height, pixels.clone()),
            _ => panic!("esperava RGBA"),
        }
    }

    #[test]
    fn the_area_is_cut_and_reduced() {
        // 4 x 2: cada pixel com o número dele no vermelho.
        let rgba: Vec<u8> = (0..8u8).flat_map(|i| [i, 0, 0, 255]).collect();
        let (w, h, px) = pixels(&crop_scaled(&rgba, 4, 2, (1, 0, 2, 2), 0));
        assert_eq!((w, h), (2, 2));
        let reds: Vec<u8> = px.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(reds, [1, 2, 5, 6]);
        // Largura 0: a tela inteira, reduzida pela metade.
        let (w, h, _) = pixels(&crop_scaled(&rgba, 4, 2, (0, 0, 0, 0), 2));
        assert_eq!((w, h), (2, 1));
        // A área fora da imagem fica dentro dela.
        let (w, h, _) = pixels(&crop_scaled(&rgba, 4, 2, (3, 1, 10, 10), 0));
        assert_eq!((w, h), (1, 1));
    }
}
