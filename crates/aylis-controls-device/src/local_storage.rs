//! [`LocalStorage`]: guardar textos pequenos de uma execução do app para a outra (o idioma
//! escolhido, o último filtro, a aba aberta), sem banco e sem arquivo do app. Quem guarda é a
//! plataforma (`Services::storage`, [`aylis_core::storage`]):
//!
//! | Plataforma | Onde |
//! |---|---|
//! | Navegador | o `localStorage` da página (por endereço do site) |
//! | Windows, Linux, macOS | `storage.json` na pasta de dados do app (a mesma do `remember_placement`) |
//! | Android, iOS | `storage.json` na pasta interna do app |
//!
//! Para os arquivos do próprio app, `data_dir()` e `cache_dir()` dizem a pasta de cada um;
//! `state_dir()` (logs, histórico, buffers) e `content_dir()` (os arquivos grandes: modelos,
//! bibliotecas baixadas) são outras no Linux (`~/.local/state` e `~/.local/share`, pois a de
//! dados é o `~/.config`) e a de dados nas outras plataformas. `known_folder("videos")` diz onde
//! o usuário tem as pastas conhecidas (Vídeos, Imagens, Downloads...), na língua dele.
//!
//! Não é lugar de senha nem de token: nada é cifrado.

use aylis_core::prop::PropKind;
use aylis_core::{Component, EventCtx, MethodInfo, PropValue, Ui, properties, storage};

/// Pares de chave e texto que ficam de uma execução para a outra. Com `prefix`, as chaves
/// deste componente ficam separadas das de outro (`prefs` e `cache`, por exemplo): `read`,
/// `write`, `keys` e `clear` só veem as dele. O prefixo que termina em letra ou número ganha um
/// `.` (`app` grava `app.x`), para `app` não ver as chaves de `app2`.
///
/// `data_dir()` é a pasta dos arquivos do app (a interna, no celular) e `cache_dir()`, a do que
/// ele pode refazer, que o sistema apaga quando falta espaço. As duas voltam já criadas, e vazias
/// (o texto) no navegador, que não tem disco.
///
/// A chave não pode ser vazia nem ter `;` (o separador da lista do `keys`).
#[derive(Default)]
pub struct LocalStorage {
    /// Vai na frente de toda chave deste componente.
    pub prefix: String,
}

impl LocalStorage {
    fn full(&self, key: &str) -> Result<String, String> {
        if key.is_empty() {
            return Err(aylis_core::messages::t("A chave não pode ser vazia."));
        }
        if key.contains(';') {
            return Err(aylis_core::messages::t("A chave não pode ter ';'."));
        }
        Ok(format!("{}{key}", self.scope()))
    }

    /// O que vai na frente das chaves: o `prefix`, com um `.` quando ele termina em letra ou
    /// número (o `app` não pega as chaves do `app2`).
    fn scope(&self) -> String {
        match self.prefix.chars().last() {
            Some(c) if c.is_alphanumeric() => format!("{}.", self.prefix),
            _ => self.prefix.clone(),
        }
    }

    /// O valor de `key`, ou `default` se não houver.
    pub fn read(&self, ui: &Ui, key: &str, default: &str) -> String {
        self.full(key).ok().and_then(|k| storage::get(ui, &k)).unwrap_or_else(|| default.to_string())
    }

    pub fn write(&self, ui: &mut Ui, key: &str, value: &str) -> Result<(), String> {
        storage::set(ui, &self.full(key)?, value)
    }

    pub fn remove(&self, ui: &mut Ui, key: &str) -> Result<(), String> {
        storage::remove(ui, &self.full(key)?)
    }

    pub fn contains(&self, ui: &Ui, key: &str) -> bool {
        self.full(key).ok().is_some_and(|k| storage::get(ui, &k).is_some())
    }

    /// As chaves deste componente (sem o `prefix`), em ordem alfabética.
    pub fn keys(&self, ui: &Ui) -> Vec<String> {
        let scope = self.scope();
        storage::keys(ui, &scope).into_iter().map(|k| k[scope.len()..].to_string()).collect()
    }

    /// Apaga as chaves deste componente (todas as do app, com o `prefix` vazio).
    pub fn clear(&self, ui: &mut Ui) -> Result<(), String> {
        storage::clear(ui, &self.scope())
    }
}

impl Component for LocalStorage {
    fn class_name(&self) -> &'static str {
        "LocalStorage"
    }

    properties! {
        prefix: String => "Behavior"
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("read", &[PropKind::String, PropKind::String], Some(PropKind::String)).params(&["key", "default"]),
            MethodInfo::new("write", &[PropKind::String, PropKind::String], None).params(&["key", "value"]),
            MethodInfo::new("remove", &[PropKind::String], None).params(&["key"]),
            MethodInfo::new("contains", &[PropKind::String], Some(PropKind::Bool)).params(&["key"]),
            MethodInfo::new("keys", &[], Some(PropKind::List)),
            MethodInfo::new("clear", &[], None),
            MethodInfo::new("data_dir", &[], Some(PropKind::String)),
            MethodInfo::new("cache_dir", &[], Some(PropKind::String)),
            MethodInfo::new("state_dir", &[], Some(PropKind::String)),
            MethodInfo::new("content_dir", &[], Some(PropKind::String)),
            MethodInfo::new("known_folder", &[PropKind::Enum(<aylis_core::KnownFolder as aylis_core::PropEnum>::NAMES)], Some(PropKind::String)).params(&["folder"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "read" => Ok(PropValue::String(self.read(ctx.ui, &text(0), &text(1)))),
            "write" => self.write(ctx.ui, &text(0), &text(1)).map(|_| PropValue::Null),
            "remove" => self.remove(ctx.ui, &text(0)).map(|_| PropValue::Null),
            "contains" => Ok(PropValue::Bool(self.contains(ctx.ui, &text(0)))),
            "keys" => Ok(PropValue::String(self.keys(ctx.ui).join(";"))),
            "clear" => self.clear(ctx.ui).map(|_| PropValue::Null),
            "data_dir" => Ok(PropValue::String(storage::data_dir(ctx.ui).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())),
            "cache_dir" => Ok(PropValue::String(storage::cache_dir(ctx.ui).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())),
            "state_dir" => Ok(PropValue::String(storage::state_dir(ctx.ui).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())),
            "content_dir" => Ok(PropValue::String(storage::content_dir(ctx.ui).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())),
            "known_folder" => {
                let name = text(0);
                let folder = <aylis_core::KnownFolder as aylis_core::PropEnum>::from_name(name.trim()).ok_or_else(|| format!("pasta conhecida desconhecida: '{name}'"))?;
                Ok(PropValue::String(storage::known_folder(ctx.ui, folder).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()))
            }
            _ => Err(format!("LocalStorage não tem o método '{method}'")),
        }
    }
}
