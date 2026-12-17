//! Os eventos do form dmStatus: o código é seu. A IDE só acrescenta, no fim do `impl`,
//! os handlers novos (os componentes e o registro ficam em `generated/`).

#[allow(unused_imports)]
use aylis::prelude::*;

use serde_json::json;

use crate::generated::DmStatus;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

// Os handlers têm o nome do componente (`btnSalvar_click`).
#[allow(non_snake_case)]
impl DmStatus {
    /// `GET /status`: Diz se a API está no ar
    pub fn consultar(req: crate::generated::api::status::ConsultarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let _ = (req, ctx);
        Ok(ApiResponse::json(&json!({ "name": "Anexos", "version": env!("CARGO_PKG_VERSION") })))
    }
}
