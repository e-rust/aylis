//! Os ícones de pacote como constantes, para o app escrever sem texto e o compilador recusar o
//! nome que não existe:
//!
//! ```
//! use aylis_icons::{material, material_rounded, IconRef};
//! assert_eq!(material::ADD.as_str(), "material:add");
//! assert_eq!(material_rounded::PLAY_ARROW, "material-rounded:play_arrow");
//! assert_eq!(IconRef::image("assets/images/logo.png").as_str(), "assets/images/logo.png");
//! ```
//!
//! O nome da constante: o do ícone em maiúsculas, com `-` virando `_` e um `_` na frente
//! quando começa com número (`pause-fill` → `PAUSE_FILL`, `10k` → `_10K`). Citar a constante
//! no código (`material::ADD`) conta como uso: o app leva o ícone (o gerador e o `build.rs`
//! procuram as duas formas, o texto `"material:add"` e a constante).
//!
//! O app usa os nomes atuais do Material Symbols, sem apelidos: o nome antigo do Material
//! Icons (`expand_more`) não tem constante, e [`renamed`] diz o atual (só para sugerir).

use std::borrow::Cow;
use std::fmt;

/// O valor de uma propriedade de ícone (`icon`, `left_icon`...): um ícone de pacote
/// (`material:add`), um ícone do Aylis ou do app pelo nome, ou o caminho de uma imagem do
/// projeto. No fio e no form é o texto de sempre ([`as_str`](Self::as_str)).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IconRef(Cow<'static, str>);

impl IconRef {
    /// Sem ícone.
    pub const NONE: IconRef = IconRef(Cow::Borrowed(""));

    /// O ícone pelo texto que a propriedade aceita (`"material:add"`), sem copiar.
    pub const fn named(text: &'static str) -> Self {
        IconRef(Cow::Borrowed(text))
    }

    /// Um ícone de pacote montado em execução: `IconRef::pack("material", "add")`. O app só
    /// leva o que o projeto cita; um nome montado assim vai na lista `icons` do `.aylisproj`.
    pub fn pack(pack: &str, name: &str) -> Self {
        IconRef(Cow::Owned(format!("{pack}:{name}")))
    }

    /// Uma imagem do projeto pelo caminho (`assets/images/logo.png`).
    pub fn image(path: impl Into<String>) -> Self {
        IconRef(Cow::Owned(path.into()))
    }

    /// O texto que a propriedade guarda.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// O texto, sem copiar quando já é dono.
    pub fn into_string(self) -> String {
        self.0.into_owned()
    }

    /// Sem ícone (o texto vazio).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// O pacote e o nome de um ícone de pacote (`("material", "add")`); `None` para uma imagem
    /// ou um nome sem pacote.
    pub fn pack_name(&self) -> Option<(&str, &str)> {
        let (pack, name) = self.0.split_once(':')?;
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        (plain(pack) && plain(name)).then_some((pack, name))
    }
}

impl fmt::Display for IconRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for IconRef {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<&str> for IconRef {
    fn from(text: &str) -> Self {
        IconRef(Cow::Owned(text.to_string()))
    }
}

impl From<&String> for IconRef {
    fn from(text: &String) -> Self {
        IconRef(Cow::Owned(text.clone()))
    }
}

impl From<String> for IconRef {
    fn from(text: String) -> Self {
        IconRef(Cow::Owned(text))
    }
}

impl From<&IconRef> for IconRef {
    fn from(icon: &IconRef) -> Self {
        icon.clone()
    }
}

impl From<IconRef> for String {
    fn from(icon: IconRef) -> Self {
        icon.into_string()
    }
}

impl PartialEq<str> for IconRef {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for IconRef {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for IconRef {
    fn eq(&self, other: &String) -> bool {
        self.0 == other.as_str()
    }
}

impl PartialEq<PackIcon> for IconRef {
    fn eq(&self, other: &PackIcon) -> bool {
        self.0 == other.0
    }
}

impl From<PackIcon> for IconRef {
    fn from(icon: PackIcon) -> Self {
        IconRef(Cow::Borrowed(icon.0))
    }
}

/// Um ícone de pacote conhecido na compilação: o tipo das constantes (`material::ADD`). Vira
/// [`IconRef`] onde a propriedade pede (`set_icon(ui, material::ADD)`). Um tipo à parte, só
/// com o texto, porque as ~29 mil constantes do tipo do `IconRef` (com o `Cow`) levavam o dobro
/// para compilar (medicoes/icones_tipados.json).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackIcon(&'static str);

impl PackIcon {
    /// O texto que a propriedade guarda (`"material:add"`).
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// O pacote (`material`).
    pub fn pack(self) -> &'static str {
        self.0.split_once(':').map_or("", |(p, _)| p)
    }

    /// O nome no pacote (`add`).
    pub fn name(self) -> &'static str {
        self.0.split_once(':').map_or(self.0, |(_, n)| n)
    }
}

impl fmt::Display for PackIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl AsRef<str> for PackIcon {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl From<PackIcon> for String {
    fn from(icon: PackIcon) -> Self {
        icon.0.to_string()
    }
}

impl PartialEq<str> for PackIcon {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for PackIcon {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<IconRef> for PackIcon {
    fn eq(&self, other: &IconRef) -> bool {
        self.0 == other.as_str()
    }
}

include!(concat!(env!("OUT_DIR"), "/packs.rs"));

/// A tabela dos nomes antigos do Material Icons (e dos apelidos do Material Symbols) que os
/// pacotes `material*` não têm: o antigo e o atual (vazio: sem equivalente).
const RENAMED: &str = include_str!("../material-renamed.tsv");

/// Os pacotes em que vale a tabela [`renamed`] (os três têm os mesmos nomes).
const MATERIAL_PACKS: [&str; 3] = ["material", "material-rounded", "material-sharp"];

/// O nome antigo de um ícone dos pacotes `material*` e o atual: `material:expand_more` →
/// `Some(Some("material:keyboard_arrow_down"))`; `Some(None)`: um nome antigo sem equivalente;
/// `None`: não é um nome antigo conhecido. Só para sugerir (o check do projeto, a IDE, o aviso
/// em execução): o app usa o nome atual.
pub fn renamed(icon: &str) -> Option<Option<String>> {
    let (pack, name) = icon.split_once(':')?;
    if !MATERIAL_PACKS.contains(&pack) {
        return None;
    }
    RENAMED.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).find(|(old, _)| *old == name).map(|(_, new)| {
        let new = new.trim();
        (!new.is_empty()).then(|| format!("{pack}:{new}"))
    })
}

/// A tabela inteira do [`renamed`]: o nome antigo e o atual (vazio: sem equivalente), sem o
/// pacote (vale para os três `material*`). Para a busca de ícones da IDE achar pelo nome antigo.
pub fn renamed_names() -> impl Iterator<Item = (&'static str, &'static str)> {
    RENAMED.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(old, new)| (old, new.trim()))
}

/// O nome da constante de um ícone: `play_arrow` → `PLAY_ARROW`, `pause-fill` → `PAUSE_FILL`,
/// `10k` → `_10K` (a regra do `build.rs`).
pub fn constant_name(name: &str) -> String {
    let upper: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    if upper.starts_with(|c: char| c.is_ascii_digit()) { format!("_{upper}") } else { upper }
}

/// O nome do módulo de um pacote: `material-rounded` → `material_rounded`.
pub fn module_name(pack: &str) -> String {
    pack.replace('-', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_are_the_pack_texts() {
        assert_eq!(material::ADD, "material:add");
        assert_eq!(material_rounded::PLAY_ARROW, "material-rounded:play_arrow");
        assert_eq!(fluent::PAUSE_FILL, "fluent:pause-fill");
        assert_eq!(material::_10K.as_str(), "material:10k");
        assert_eq!((material::KEYBOARD_ARROW_DOWN.pack(), material::KEYBOARD_ARROW_DOWN.name()), ("material", "keyboard_arrow_down"));
        assert_eq!(IconRef::from(material::KEYBOARD_ARROW_DOWN).pack_name(), Some(("material", "keyboard_arrow_down")));
        assert_eq!(IconRef::pack("material", "add"), material::ADD);
        assert_eq!(IconRef::image("assets/images/a.png").pack_name(), None);
    }

    #[test]
    fn the_old_names_suggest_the_current_ones() {
        assert_eq!(renamed("material:expand_more"), Some(Some("material:keyboard_arrow_down".into())));
        assert_eq!(renamed("material-rounded:panorama_fish_eye"), Some(Some("material-rounded:circle".into())));
        assert_eq!(renamed("material:access_alarm"), Some(Some("material:alarm".into())));
        assert_eq!(renamed("material:add"), None);
        assert_eq!(renamed("fluent:expand_more"), None);
    }

    /// Os nomes de `names/` são os dos pacotes de `resources/icons` (no repositório; no pacote
    /// do crates.io a pasta não existe e o teste não confere nada). Um pacote refeito pelo
    /// `aylis-tool resources` regrava os dois.
    #[test]
    fn names_match_the_packs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let packs = root.join("../../resources/icons");
        if !packs.is_dir() {
            return;
        }
        for pack in ["material", "material-rounded", "material-sharp", "fluent"] {
            let full = std::fs::read_to_string(packs.join(format!("{pack}.txt"))).unwrap();
            let expected: Vec<&str> = full.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(n, _)| n).collect();
            let names = std::fs::read_to_string(root.join("names").join(format!("{pack}.txt"))).unwrap();
            let got: Vec<&str> = names.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
            assert_eq!(got, expected, "names/{pack}.txt difere de resources/icons/{pack}.txt: rode `aylis-tool resources`");
        }
    }

    /// Toda sugestão da tabela existe no pacote (não há sugestão inventada).
    #[test]
    fn every_suggestion_exists() {
        let names = include_str!("../names/material.txt");
        for (old, new) in RENAMED.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')) {
            assert!(!names.lines().any(|n| n == old), "{old} existe no pacote: não é nome antigo");
            if !new.is_empty() {
                assert!(names.lines().any(|n| n == new), "{old} → {new}: o {new} não existe");
            }
        }
    }
}
