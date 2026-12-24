//! O cadastro de uma tabela (o `ApiTable`): as rotas que saem dele e a conferência. Sem o servidor, como
//! o [`model`](crate::model): a IDE, o gerador e a documentação usam o mesmo.

use std::sync::Arc;

use aylis_core::prop::{PropKind, PropType};
use aylis_core::{Error, PropValue};
use serde_json::Value;

use crate::model::{ApiAccess, ApiCompressionChoice, ApiInherit, ApiMethod, ApiParam, ApiReply, Problem, Route, is_identifier, join_path, path_params};

/// O que se pode fazer com uma tabela pela API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ApiTableActions(u8);

impl ApiTableActions {
    pub const NONE: Self = Self(0);
    pub const READ: Self = Self(1);
    pub const INSERT: Self = Self(1 << 1);
    pub const UPDATE: Self = Self(1 << 2);
    pub const DELETE: Self = Self(1 << 3);
    pub const ALL: Self = Self(15);

    /// Na ordem dos bits.
    pub const NAMES: [&'static str; 4] = ["read", "insert", "update", "delete"];

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Grava alguma coisa.
    pub const fn writes(self) -> bool {
        self.0 & !Self::READ.0 != 0
    }

    pub fn names(self) -> Vec<String> {
        Self::NAMES.iter().enumerate().filter(|(i, _)| self.0 & (1 << i) != 0).map(|(_, n)| n.to_string()).collect()
    }

    pub fn from_names<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Option<Self> {
        names.into_iter().try_fold(Self::NONE, |all, n| Some(Self(all.0 | 1 << Self::NAMES.iter().position(|o| o.eq_ignore_ascii_case(n.as_ref().trim()))?)))
    }

    /// Os nomes separados por vírgula ou ponto e vírgula.
    pub fn parse(text: &str) -> Option<Self> {
        Self::from_names(text.split([',', ';']).filter(|p| !p.trim().is_empty()))
    }
}

impl Default for ApiTableActions {
    fn default() -> Self {
        Self::ALL
    }
}

impl std::ops::BitOr for ApiTableActions {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        self.union(other)
    }
}

impl From<ApiTableActions> for PropValue {
    fn from(v: ApiTableActions) -> Self {
        PropValue::Set(v.names())
    }
}

impl PropType for ApiTableActions {
    const KIND: PropKind = PropKind::Set(&ApiTableActions::NAMES);
    fn to_value(&self) -> PropValue {
        (*self).into()
    }
    fn from_value(value: PropValue) -> aylis_core::Result<Self> {
        let parsed = match &value {
            PropValue::Null => Some(Self::NONE),
            PropValue::Set(names) => Self::from_names(names),
            PropValue::String(s) | PropValue::Enum(s) => Self::parse(s),
            _ => return Err(Error::TypeMismatch { property: String::new(), expected: "set", got: value.kind_name() }),
        };
        parsed.ok_or_else(|| Error::InvalidValue { property: String::new(), message: format!("ações inválidas; use: {}", Self::NAMES.join(", ")) })
    }
}

/// O que uma rota de uma tabela faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableJob {
    List,
    Get,
    /// Os itens de um detalhe (a posição em [`Table::details`]) de um registro.
    Details(usize),
    /// Grava o delta do `ClientDataSet`.
    Apply,
}

/// A parte de uma rota que sai de um [`Table`], no lugar do handler.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRoute {
    pub table: Arc<Table>,
    pub job: TableJob,
}

/// Uma tabela como está no componente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// O nome do componente.
    pub name: String,
    /// A tabela (ou a view) no banco, com o esquema se preciso.
    pub table: String,
    /// O caminho dentro do módulo; vazio: o do módulo (num detalhe, o nome da tabela).
    pub path: String,
    /// O nome do `ClientDataSet` no delta, num detalhe; vazio: o da tabela ou do componente.
    pub data_set: String,
    pub key_fields: String,
    /// As colunas que saem, separadas por `;`; `*`: todas.
    pub fields: String,
    pub read_only_fields: String,
    pub filter_fields: String,
    pub order_by: String,
    /// `empresa_id=@user.empresa`: só os registros de quem chama.
    pub scope: String,
    /// Num detalhe, `pedido_id=id`: a coluna dele e a do mestre.
    pub master_fields: String,
    pub actions: ApiTableActions,
    pub page_size: u32,
    pub access: ApiAccess,
    pub permission: String,
    pub write_permission: String,
    /// A função do fonte que confere ou completa cada registro antes de gravar.
    pub handler: String,
    pub compression: ApiCompressionChoice,
    pub compress_responses: ApiInherit,
    pub enabled: bool,
    pub details: Vec<Table>,
}

pub const DEFAULT_PAGE: u32 = 100;

/// Os parâmetros da lista que não são filtros.
const LIST_PARAMS: [&str; 3] = ["limit", "offset", "sort"];

pub(crate) fn items(text: &str) -> Vec<&str> {
    text.split(';').map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// Os pares `coluna=valor` de uma lista.
pub(crate) fn pairs<'a>(property: &str, text: &'a str) -> Result<Vec<(&'a str, &'a str)>, String> {
    items(text)
        .into_iter()
        .map(|p| p.split_once('=').map(|(a, b)| (a.trim(), b.trim())).filter(|(a, b)| is_identifier(a) && !b.is_empty()).ok_or_else(|| format!("{property}: '{p}' não é um par como coluna=valor")))
        .collect()
}

impl Table {
    pub fn keys(&self) -> Vec<&str> {
        items(&self.key_fields)
    }

    /// O nome da tabela, sem o esquema.
    pub fn short_name(&self) -> &str {
        let last = self.table.trim().rsplit('.').next().unwrap_or_default();
        if last.is_empty() { &self.name } else { last }
    }

    /// Os registros deste `ClientDataSet`, no delta, são desta tabela.
    #[cfg_attr(not(all(feature = "server", not(target_arch = "wasm32"))), allow(dead_code))]
    pub(crate) fn is_for(&self, data_set: &str) -> bool {
        let same = |name: &str| !name.is_empty() && name.eq_ignore_ascii_case(data_set);
        same(self.data_set.trim()) || self.data_set.trim().is_empty() && (same(self.short_name()) || same(&self.name))
    }

    /// As rotas da tabela, como se fossem cadastradas uma a uma.
    pub fn routes(self: &Arc<Self>) -> Vec<Route> {
        let name = self.short_name().to_lowercase();
        let key_path = self.keys().iter().map(|k| format!("/{{{k}}}")).collect::<String>();
        let route = |job, verb: &str, summary: String| Route {
            name: self.name.clone(),
            path: self.path.clone(),
            access: self.access,
            permission: self.permission.clone(),
            handler: format!("{verb}_{name}"),
            summary,
            compression: self.compression,
            compress_responses: self.compress_responses,
            enabled: self.enabled,
            table: Some(TableRoute { table: self.clone(), job }),
            ..Default::default()
        };
        let param = |name: &str, place: &str, kind: &str, about: &str| ApiParam { name: name.into(), place: place.into(), kind: kind.into(), description: about.into(), ..Default::default() };
        let rows = || vec![ApiReply { status: 200, description: "Os registros; has_more diz se há mais depois destes".into(), example: r#"{"rows": [{}], "has_more": false}"#.into() }];
        let page = |table: &Table| {
            let size = if table.page_size == 0 { DEFAULT_PAGE } else { table.page_size };
            let mut out = vec![
                ApiParam { default: size.to_string(), min: "1".into(), max: size.to_string(), ..param("limit", "query", "integer", "Quantos registros, no máximo") },
                ApiParam { default: "0".into(), min: "0".into(), ..param("offset", "query", "integer", "Quantos registros pular (os já carregados)") },
                param("sort", "query", "text", "A ordem: os campos separados por ;, com desc ao lado dos decrescentes (nome;total desc)"),
            ];
            out.extend(items(&table.filter_fields).into_iter().map(|f| param(f, "query", "text", "Só os registros com este valor; com %, os parecidos (Ana%)")));
            out
        };
        let mut out = Vec::new();
        // Sem nenhuma ação, a lista fica para o problema do cadastro ter onde aparecer.
        if self.actions.contains(ApiTableActions::READ) || !self.actions.writes() {
            out.push(Route { params: page(self), replies: rows(), ..route(TableJob::List, "listar", format!("Os registros de {name}, por partes")) });
            out.push(Route {
                path: join_path(&[&self.path, &key_path]),
                replies: vec![ApiReply { status: 200, description: "O registro".into(), example: "{}".into() }, ApiReply { status: 404, ..Default::default() }],
                ..route(TableJob::Get, "obter", format!("Um registro de {name}"))
            });
            for (i, d) in self.details.iter().enumerate().filter(|(_, d)| d.enabled && d.actions.contains(ApiTableActions::READ)) {
                let detail = d.short_name().to_lowercase();
                let path = if d.path.trim().is_empty() { &detail } else { &d.path };
                out.push(Route {
                    path: join_path(&[&self.path, &key_path, path]),
                    params: page(d),
                    replies: rows(),
                    handler: format!("listar_{detail}_de_{name}"),
                    ..route(TableJob::Details(i), "", format!("Os registros de {detail} de um de {name}"))
                });
            }
        }
        if self.actions.writes() || self.details.iter().any(|d| d.enabled && d.actions.writes()) {
            let permission = [self.permission.trim(), self.write_permission.trim()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(";");
            out.push(Route {
                method: ApiMethod::Post,
                path: join_path(&[&self.path, "changes"]),
                permission,
                params: vec![
                    param("data_set", "body", "text", "O nome do dataset principal"),
                    ApiParam { required: true, ..param("changes", "body", "list", "As alterações: ref, op (insert, update ou delete), key, old e new") },
                ],
                description: "Grava tudo ou nada, na ordem em que veio: é o delta do apply_updates do ClientDataSet, com os detalhes. Na resposta, cada ref gravado vem com os valores que o banco definiu (a chave); se um falha, só ele volta, com o erro, e nada é gravado.".into(),
                replies: vec![ApiReply { status: 200, description: "O resultado de cada alteração".into(), example: r#"{"results": [{"ref": 1, "values": {"id": 1043}}, {"ref": 2, "error": "..."}]}"#.into() }],
                ..route(TableJob::Apply, "gravar", format!("Grava as alterações de {name}"))
            });
        }
        for r in &mut out {
            r.methods = r.method.into();
        }
        out
    }

    /// O que está errado no cadastro dela e nos detalhes.
    pub(crate) fn problems(&self, form: &str) -> Vec<Problem> {
        let mut out = Vec::new();
        self.add_problems(form, None, &mut out);
        out
    }

    fn add_problems(&self, form: &str, master: Option<&Table>, out: &mut Vec<Problem>) {
        let mut problem = |message: String| out.push(Problem { form: form.to_string(), component: self.name.clone(), message, pending: false });
        let parts: Vec<&str> = self.table.trim().split('.').collect();
        if self.table.trim().is_empty() {
            problem("diga no table a tabela do banco".into());
        } else if parts.len() > 3 || !parts.iter().all(|p| is_identifier(p)) {
            problem(format!("table inválido: '{}' (o nome da tabela, com o esquema se preciso)", self.table));
        }
        if self.keys().is_empty() {
            problem("diga no key_fields a chave da tabela".into());
        }
        if items(&self.fields).is_empty() {
            problem("diga no fields as colunas que a API entrega, ou * para todas".into());
        }
        if self.actions == ApiTableActions::NONE {
            problem("escolha no actions o que se pode fazer com a tabela".into());
        }
        let fields = if self.fields.trim() == "*" { Vec::new() } else { items(&self.fields) };
        let order = items(&self.order_by).into_iter().map(|f| sort_item(f).map_or(f, |(name, _)| name)).collect();
        for (property, list) in [("key_fields", self.keys()), ("fields", fields), ("read_only_fields", items(&self.read_only_fields)), ("filter_fields", items(&self.filter_fields)), ("order_by", order)] {
            if let Some(bad) = list.iter().find(|f| !is_identifier(f)) {
                problem(format!("{property}: '{bad}' não é um nome de coluna"));
            }
        }
        if let Some(taken) = items(&self.filter_fields).into_iter().find(|f| LIST_PARAMS.contains(f)) {
            problem(format!("filter_fields: '{taken}' já é um parâmetro da lista"));
        }
        match pairs("scope", &self.scope) {
            Err(e) => problem(e),
            Ok(list) => {
                if let Some((column, value)) = list.iter().find(|(_, v)| !(*v == "@user" || v.strip_prefix("@user.").is_some_and(|c| !c.is_empty()))) {
                    problem(format!("scope: '{column}={value}' (o valor é @user ou um dado de quem chama, como @user.empresa)"));
                }
                if !list.is_empty() && master.unwrap_or(self).access == ApiAccess::Public {
                    problem("scope: numa tabela pública não há usuário".into());
                }
            }
        }
        if !self.handler.trim().is_empty() && !is_identifier(self.handler.trim()) {
            problem(format!("nome de handler inválido: '{}'", self.handler));
        }
        match (master, pairs("master_fields", &self.master_fields)) {
            (_, Err(e)) => problem(e),
            (Some(_), Ok(list)) if list.is_empty() => problem("diga no master_fields a ligação com o mestre (pedido_id=id)".into()),
            (Some(m), Ok(list)) => {
                if let Some(key) = m.keys().iter().find(|k| !list.iter().any(|(_, to)| k.eq_ignore_ascii_case(to))) {
                    problem(format!("master_fields: falta a chave '{key}' do mestre"));
                }
                if let Some((_, to)) = list.iter().find(|(_, to)| !m.keys().iter().any(|k| k.eq_ignore_ascii_case(to))) {
                    problem(format!("master_fields: '{to}' não está na chave do mestre ({})", m.key_fields));
                }
                if !self.details.is_empty() {
                    problem("um detalhe não tem outros detalhes: ponha-os noutra ApiTable".into());
                }
                if let Err(e) = path_params(&self.path) {
                    problem(e);
                }
            }
            (None, Ok(_)) => {}
        }
        self.details.iter().filter(|d| d.enabled).for_each(|d| d.add_problems(form, Some(self), out));
    }

    /// As funções do fonte que ela e os detalhes chamam: (componente, função).
    pub fn handlers(&self) -> Vec<(String, String)> {
        std::iter::once(self).chain(&self.details).map(|t| (t.name.clone(), t.handler.trim().to_string())).filter(|(_, h)| is_identifier(h)).collect()
    }
}

/// Um campo da ordem e se é decrescente (`total desc`).
pub(crate) fn sort_item(text: &str) -> Option<(&str, bool)> {
    let mut words = text.split_whitespace();
    let name = words.next()?;
    let descending = match words.next().map(str::to_lowercase).as_deref() {
        None | Some("asc") => false,
        Some("desc") => true,
        _ => return None,
    };
    words.next().is_none().then_some((name, descending))
}

/// As tabelas de um módulo, uma vez cada (cada uma tem várias rotas).
pub fn tables_of(routes: &[Route]) -> Vec<&Arc<Table>> {
    let mut out: Vec<&Arc<Table>> = Vec::new();
    for t in routes.iter().filter_map(|r| Some(&r.table.as_ref()?.table)) {
        if !out.iter().any(|o| Arc::ptr_eq(o, t)) {
            out.push(t);
        }
    }
    out
}

/// Uma tabela gravada, com os detalhes.
pub(crate) fn table_in(node: &Value) -> Table {
    use crate::model::{children, choice, number, text};
    Table {
        name: text(node, "name"),
        table: text(node, "table"),
        path: text(node, "path"),
        data_set: text(node, "data_set"),
        key_fields: if node["key_fields"].is_null() { "id".into() } else { text(node, "key_fields") },
        fields: text(node, "fields"),
        read_only_fields: text(node, "read_only_fields"),
        filter_fields: text(node, "filter_fields"),
        order_by: text(node, "order_by"),
        scope: text(node, "scope"),
        master_fields: text(node, "master_fields"),
        actions: if node["actions"].is_null() { ApiTableActions::ALL } else { ApiTableActions::parse(&text(node, "actions")).unwrap_or(ApiTableActions::NONE) },
        page_size: if node["page_size"].is_null() { DEFAULT_PAGE } else { number(node, "page_size") },
        access: choice(node, "access"),
        permission: text(node, "permission"),
        write_permission: text(node, "write_permission"),
        handler: text(node, "handler"),
        compression: choice(node, "compression"),
        compress_responses: choice(node, "compress_responses"),
        enabled: node["enabled"].as_bool().unwrap_or(true),
        details: children(node).filter(|c| c["class"] == "ApiTable").map(table_in).collect(),
    }
}
