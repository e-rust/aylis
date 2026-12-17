//! Os eventos do form dmConta: o código é seu. A IDE só acrescenta, no fim do `impl`,
//! os handlers novos (os componentes e o registro ficam em `generated/`).

#[allow(unused_imports)]
use aylis::prelude::*;

use serde_json::json;

use crate::accounts::Accounts;
use crate::generated::DmConta;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

// Os handlers têm o nome do componente (`btnSalvar_click`).
#[allow(non_snake_case)]
impl DmConta {
    /// `POST /conta/entrar`: Devolve o token de acesso
    pub fn entrar(req: crate::generated::api::conta::EntrarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let account = ctx.state::<Accounts>()?.check(&req.user, &req.password).ok_or_else(|| ApiError::new(401, "usuário ou senha incorretos"))?;
        let permissions: Vec<&str> = account.permissions.iter().map(String::as_str).collect();
        let token = ctx.issue_token(&ApiUser::new(&req.user, &permissions))?;
        Ok(ApiResponse::json(&json!({ "token": token, "permissions": permissions })))
    }

    /// `GET /conta`: De quem é o token e o que ele pode
    pub fn consultar(req: crate::generated::api::conta::ConsultarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let _ = req;
        let user = ctx.user()?;
        Ok(ApiResponse::json(&json!({ "user": user.id, "permissions": user.permissions })))
    }

    /// `PUT /conta/senha`: Troca a senha de quem chama
    pub fn trocar_senha(req: crate::generated::api::conta::TrocarSenhaRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let accounts = ctx.state::<Accounts>()?;
        let user = &ctx.user()?.id;
        accounts.check(user, &req.current).ok_or_else(|| ApiError::invalid("current", "a senha atual não confere"))?;
        accounts.set_password(user, &req.password)?;
        Ok(ApiResponse::no_content())
    }
}
