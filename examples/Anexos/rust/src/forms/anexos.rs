//! Os eventos do form dmAnexos: o código é seu. A IDE só acrescenta, no fim do `impl`,
//! os handlers novos (os componentes e o registro ficam em `generated/`).

#[allow(unused_imports)]
use aylis::prelude::*;

use serde_json::json;

use crate::generated::DmAnexos;
use crate::storage::{Attachment, Storage};

fn find(id: &str, ctx: &ApiContext) -> Result<Attachment, ApiError> {
    ctx.state::<Storage>()?.get(id).ok_or_else(|| ApiError::not_found("anexo"))
}

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

// Os handlers têm o nome do componente (`btnSalvar_click`).
#[allow(non_snake_case)]
impl DmAnexos {
    /// `POST /anexos`: Guarda um arquivo (o corpo do pedido)
    pub fn enviar(req: crate::generated::api::anexos::EnviarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let item = ctx.state::<Storage>()?.add(&req.name, &ctx.user()?.id, ctx.reader()?)?;
        // Antes do aviso: quem o recebe pede a lista de novo.
        ctx.clear_cache("anexos");
        ctx.sockets("anexos").send(ApiMessage::json(&item).with_event("enviado"));
        Ok(ApiResponse::created(&item))
    }

    /// `GET /anexos`: Os anexos, do mais novo ao mais antigo
    pub fn listar(req: crate::generated::api::anexos::ListarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let limit = req.limit as usize;
        let mut items = ctx.state::<Storage>()?.list(&req.search.unwrap_or_default(), req.before.as_deref(), limit + 1);
        // Um a mais do que a página: diz se há outra, sem contar tudo.
        let more = items.len() > limit;
        items.truncate(limit);
        let next = if more { items.last().map(|a| a.id.clone()) } else { None };
        Ok(ApiResponse::json(&json!({ "items": items, "next": next })))
    }

    /// `GET /anexos/{id}`: Os dados de um anexo
    pub fn consultar(req: crate::generated::api::anexos::ConsultarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        Ok(ApiResponse::json(&find(&req.id, ctx)?))
    }

    /// `GET /anexos/{id}/conteudo`: O arquivo; continua um download interrompido
    pub fn baixar(req: crate::generated::api::anexos::BaixarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let item = find(&req.id, ctx)?;
        let file = ctx.state::<Storage>()?.open_file(&item)?;
        // Sempre como binário e para baixar: um HTML enviado por alguém não abre como página.
        Ok(ApiResponse::seekable("application/octet-stream", file)?.with_header("etag", format!("\"{}\"", item.sha256)).with_download(&item.name))
    }

    /// `DELETE /anexos/{id}`: Apaga um anexo seu (ou qualquer um, com anexos.administrar)
    pub fn excluir(req: crate::generated::api::anexos::ExcluirRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let item = find(&req.id, ctx)?;
        let user = ctx.user()?;
        // A permissão da rota diz o que a pessoa pode; de quem é o anexo, só o código sabe.
        if item.owner != user.id && !user.can("anexos.administrar") {
            return Err(ApiError::forbidden());
        }
        if !ctx.state::<Storage>()?.remove(&item.id)? {
            return Err(ApiError::not_found("anexo"));
        }
        ctx.clear_cache("anexos");
        ctx.sockets("anexos").send(ApiMessage::json(&json!({ "id": item.id })).with_event("apagado"));
        Ok(ApiResponse::no_content())
    }

    /// `SSE /anexos/avisos`: Avisa, na hora, os anexos enviados e apagados.
    pub fn acompanhar(_req: crate::generated::api::anexos::AcompanharRequest, socket: &ApiSocket, _ctx: &ApiContext) -> Result<(), ApiError> {
        // O `enviar` e o `excluir` mandam a este grupo.
        socket.join("anexos");
        Ok(())
    }

    /// `WS /anexos/{id}/conversa`: A conversa sobre um anexo, ao vivo. Um erro aqui recusa a conexão.
    pub fn conversar(req: crate::generated::api::anexos::ConversarRequest, socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError> {
        let item = find(&req.id, ctx)?;
        let group = format!("conversa {}", item.id);
        ctx.sockets(&group).send(ApiMessage::json(&json!({ "user": ctx.user()?.id })).with_event("entrou"));
        socket.join(&group);
        Ok(())
    }

    /// `WS /anexos/{id}/conversa`: chegou uma mensagem. Um erro volta como mensagem, e a conexão continua.
    pub fn conversar_message(req: crate::generated::api::anexos::ConversarRequest, message: ApiMessage, _socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError> {
        let text = message.as_text()?.trim();
        if text.is_empty() || text.chars().count() > 2000 {
            return Err(ApiError::bad_request("Escreva de 1 a 2.000 letras"));
        }
        ctx.sockets(&format!("conversa {}", req.id)).send(ApiMessage::json(&json!({ "user": ctx.user()?.id, "text": text })).with_event("mensagem"));
        Ok(())
    }

    /// `WS /anexos/{id}/conversa`: a conexão acabou.
    pub fn conversar_close(req: crate::generated::api::anexos::ConversarRequest, _socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError> {
        ctx.sockets(&format!("conversa {}", req.id)).send(ApiMessage::json(&json!({ "user": ctx.user()?.id })).with_event("saiu"));
        Ok(())
    }
}
