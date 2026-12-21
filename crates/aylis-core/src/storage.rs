//! O armazenamento local do app: pares de chave e texto que ficam de uma execução para a
//! outra, pelo [`StorageService`] da plataforma (o `localStorage` no navegador, um arquivo na
//! pasta de dados do app no desktop e no celular). Sem o serviço (os testes, o app sem
//! janela), guarda na memória: funciona igual, só não sobrevive ao fechar.
//!
//! Não é lugar de senha nem de token: o arquivo e o `localStorage` não são cifrados.

use std::collections::BTreeMap;

use crate::platform::StorageService;
use crate::ui::Ui;

/// O armazenamento na memória, quando a plataforma não tem um.
#[derive(Default)]
pub struct MemoryStorage(BTreeMap<String, String>);

impl StorageService for MemoryStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.0.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn remove(&mut self, key: &str) -> Result<(), String> {
        self.0.remove(key);
        Ok(())
    }

    fn keys(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}

fn service(ui: &Ui) -> &dyn StorageService {
    let services = ui.services();
    match &services.storage {
        Some(s) => s.as_ref(),
        None => &services.storage_memory,
    }
}

fn service_mut(ui: &mut Ui) -> &mut dyn StorageService {
    let services = ui.services_mut();
    match &mut services.storage {
        Some(s) => s.as_mut(),
        None => &mut services.storage_memory,
    }
}

/// A pasta dos arquivos do app ([`StorageService::data_dir`]).
pub fn data_dir(ui: &Ui) -> Option<std::path::PathBuf> {
    service(ui).data_dir()
}

/// A pasta do que o app pode refazer ([`StorageService::cache_dir`]).
pub fn cache_dir(ui: &Ui) -> Option<std::path::PathBuf> {
    service(ui).cache_dir()
}

/// A pasta do estado do app ([`StorageService::state_dir`]).
pub fn state_dir(ui: &Ui) -> Option<std::path::PathBuf> {
    service(ui).state_dir()
}

/// A pasta dos arquivos grandes do app ([`StorageService::content_dir`]).
pub fn content_dir(ui: &Ui) -> Option<std::path::PathBuf> {
    service(ui).content_dir()
}

/// Uma pasta conhecida do usuário ([`StorageService::known_folder`]).
pub fn known_folder(ui: &Ui, folder: crate::platform::KnownFolder) -> Option<std::path::PathBuf> {
    service(ui).known_folder(folder)
}

/// O valor guardado em `key`, ou `None`.
pub fn get(ui: &Ui, key: &str) -> Option<String> {
    service(ui).get(key)
}

/// Guarda `value` em `key` (grava já).
pub fn set(ui: &mut Ui, key: &str, value: &str) -> Result<(), String> {
    service_mut(ui).set(key, value)
}

pub fn remove(ui: &mut Ui, key: &str) -> Result<(), String> {
    service_mut(ui).remove(key)
}

/// As chaves que começam com `prefix` (todas, com o prefixo vazio), em ordem alfabética.
pub fn keys(ui: &Ui, prefix: &str) -> Vec<String> {
    service(ui).keys().into_iter().filter(|k| k.starts_with(prefix)).collect()
}

/// Apaga as chaves que começam com `prefix` (todas, com o prefixo vazio).
pub fn clear(ui: &mut Ui, prefix: &str) -> Result<(), String> {
    for key in keys(ui, prefix) {
        remove(ui, &key)?;
    }
    Ok(())
}
