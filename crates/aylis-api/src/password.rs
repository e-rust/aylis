//! As senhas e as chaves: guardar só a marca delas e conferir.

use std::num::NonZeroU32;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};

use crate::ApiError;

/// As voltas do PBKDF2-SHA256 (a recomendação da OWASP): caro para quem tenta adivinhar.
const ROUNDS: u32 = 600_000;
/// O mais que se aceita de uma marca guardada: um valor absurdo no banco prenderia uma thread.
const MOST_ROUNDS: u32 = 10_000_000;
const KIND: &str = "pbkdf2-sha256";

fn random<const N: usize>() -> Result<[u8; N], ApiError> {
    let mut bytes = [0u8; N];
    SystemRandom::new().fill(&mut bytes).map_err(|_| ApiError::internal("o sistema não deu números aleatórios"))?;
    Ok(bytes)
}

fn rounds(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap_or(NonZeroU32::MIN)
}

/// O que guardar no banco no lugar da senha: cada uma tem o seu sal, e duas iguais ficam diferentes.
/// Leva uns décimos de segundo, de propósito. Cabe num `varchar(120)`.
pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = random::<16>()?;
    let mut out = [0u8; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, rounds(ROUNDS), &salt, password.as_bytes(), &mut out);
    Ok(format!("{KIND}${ROUNDS}${}${}", STANDARD_NO_PAD.encode(salt), STANDARD_NO_PAD.encode(out)))
}

fn parts(stored: &str) -> Option<(u32, Vec<u8>, Vec<u8>)> {
    let mut p = stored.trim().split('$');
    let (kind, n, salt, hash) = (p.next()?, p.next()?.parse().ok()?, STANDARD_NO_PAD.decode(p.next()?).ok()?, STANDARD_NO_PAD.decode(p.next()?).ok()?);
    (kind == KIND && p.next().is_none() && (1..=MOST_ROUNDS).contains(&n) && !hash.is_empty()).then_some((n, salt, hash))
}

/// A senha é a guardada? Passe `None` quando o usuário não existe: a conta é feita do mesmo jeito, e
/// o tempo da resposta não conta a ninguém quais usuários existem.
pub fn verify_password(password: &str, stored: Option<&str>) -> bool {
    match stored.and_then(parts) {
        Some((n, salt, hash)) => pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, rounds(n), &salt, password.as_bytes(), &hash).is_ok(),
        None => {
            let _ = pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, rounds(ROUNDS), &[0; 16], password.as_bytes(), &[0; 32]);
            false
        }
    }
}

/// A marca foi feita com menos voltas que as de hoje: ao conferir a senha certa, guarde-a de novo.
pub fn password_is_outdated(stored: &str) -> bool {
    parts(stored).is_none_or(|(n, ..)| n < ROUNDS)
}

/// Um texto sorteado, que ninguém adivinha: uma chave de API, o código de um link para trocar a senha.
pub fn new_key() -> Result<String, ApiError> {
    Ok(URL_SAFE_NO_PAD.encode(random::<32>()?))
}

/// O que guardar no lugar de uma chave do [`new_key`], e como procurá-la no banco. Não serve para
/// senhas: é rápida, e uma senha curta seria adivinhada.
pub fn key_mark(key: &str) -> String {
    crate::limits::hex(ring::digest::digest(&ring::digest::SHA256, key.as_bytes()).as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_passes() {
        let stored = hash_password("çafé 123").unwrap();
        assert!(stored.len() <= 120, "{}", stored.len());
        assert_ne!(stored, hash_password("çafé 123").unwrap());
        assert!(verify_password("çafé 123", Some(&stored)));
        assert!(!verify_password("cafe 123", Some(&stored)));
        assert!(!verify_password("", None));
        assert!(!password_is_outdated(&stored));
        assert!(password_is_outdated(&stored.replace("600000", "1000")));
        for wrong in ["", "x", "pbkdf2-sha256$0$AA$AA", "pbkdf2-sha256$4000000000$AA$AA", "pbkdf2-sha256$10$AA$", "md5$10$AA$AA"] {
            assert!(!verify_password("", Some(wrong)), "{wrong}");
        }
    }

    #[test]
    fn a_key_is_found_by_its_mark() {
        let key = new_key().unwrap();
        assert_eq!(key.len(), 43);
        assert_ne!(key, new_key().unwrap());
        assert_eq!(key_mark(&key), key_mark(&key.clone()));
        assert_eq!(key_mark("").len(), 64);
    }
}
