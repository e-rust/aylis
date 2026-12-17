//! Os eventos do form dmUsuarios: o código é seu. A IDE só acrescenta, no fim do `impl`,
//! os handlers novos (os componentes e o registro ficam em `generated/`).

#[allow(unused_imports)]
use aylis::prelude::*;

use serde_json::json;

use crate::accounts::{Accounts, PERMISSIONS};
use crate::generated::DmUsuarios;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

// Os handlers têm o nome do componente (`btnSalvar_click`).
#[allow(non_snake_case)]
impl DmUsuarios {
    /// `GET /usuarios`: Os usuários e as permissões deles
    pub fn listar(req: crate::generated::api::usuarios::ListarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let _ = req;
        let users: Vec<_> = ctx.state::<Accounts>()?.list().into_iter().map(|(user, permissions)| json!({ "user": user, "permissions": permissions })).collect();
        Ok(ApiResponse::json(&users))
    }

    /// `POST /usuarios`: Cria um usuário
    pub fn criar(req: crate::generated::api::usuarios::CriarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let mut permissions = Vec::new();
        for p in req.permissions.unwrap_or_default() {
            let Some(known) = PERMISSIONS.iter().find(|k| p == **k) else {
                return Err(ApiError::invalid("permissions", format!("{p} não existe; use {}", PERMISSIONS.join(", "))));
            };
            permissions.push(known.to_string());
        }
        if !ctx.state::<Accounts>()?.add(&req.user, &req.password, permissions.clone())? {
            return Err(ApiError::conflict(format!("já existe o usuário {}", req.user)));
        }
        Ok(ApiResponse::created(&json!({ "user": req.user, "permissions": permissions })))
    }
}
