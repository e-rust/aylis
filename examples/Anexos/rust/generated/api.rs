//! As rotas da API: o pedido tipado de cada handler e o registro deles. Gerado pela IDE do
//! Aylis a cada "Gerar código": não edite.

/// Os pedidos das rotas do dmStatus.
pub mod status {

    /// O pedido de `GET /status`.
    #[derive(Clone, Debug)]
    pub struct ConsultarRequest {
    }

    impl ConsultarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            let _ = request;
            Ok(Self {
            })
        }
    }
}

/// Os pedidos das rotas do dmConta.
pub mod conta {

    /// O pedido de `POST /conta/entrar`.
    #[derive(Clone, Debug)]
    pub struct EntrarRequest {
        pub user: String,
        pub password: String,
    }

    impl EntrarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                user: request.required("user")?,
                password: request.required("password")?,
            })
        }
    }

    /// O pedido de `GET /conta`.
    #[derive(Clone, Debug)]
    pub struct ConsultarRequest {
    }

    impl ConsultarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            let _ = request;
            Ok(Self {
            })
        }
    }

    /// O pedido de `PUT /conta/senha`.
    #[derive(Clone, Debug)]
    pub struct TrocarSenhaRequest {
        /// A senha de agora
        pub current: String,
        /// A senha nova
        pub password: String,
    }

    impl TrocarSenhaRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                current: request.required("current")?,
                password: request.required("password")?,
            })
        }
    }
}

/// Os pedidos das rotas do dmUsuarios.
pub mod usuarios {

    /// O pedido de `GET /usuarios`.
    #[derive(Clone, Debug)]
    pub struct ListarRequest {
    }

    impl ListarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            let _ = request;
            Ok(Self {
            })
        }
    }

    /// O pedido de `POST /usuarios`.
    #[derive(Clone, Debug)]
    pub struct CriarRequest {
        pub user: String,
        pub password: String,
        /// De anexos.ler, anexos.enviar, anexos.administrar, usuarios.gravar
        pub permissions: Option<Vec<aylis::json::serde_json::Value>>,
    }

    impl CriarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                user: request.required("user")?,
                password: request.required("password")?,
                permissions: request.optional("permissions")?,
            })
        }
    }
}

/// Os pedidos das rotas do dmAnexos.
pub mod anexos {

    /// O pedido de `POST /anexos`.
    #[derive(Clone, Debug)]
    pub struct EnviarRequest {
        /// O nome do arquivo
        pub name: String,
    }

    impl EnviarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                name: request.required("name")?,
            })
        }
    }

    /// O pedido de `GET /anexos`.
    #[derive(Clone, Debug)]
    pub struct ListarRequest {
        /// Um pedaço do nome
        pub search: Option<String>,
        /// O `next` da página anterior
        pub before: Option<String>,
        pub limit: i64,
    }

    impl ListarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                search: request.optional("search")?,
                before: request.optional("before")?,
                limit: request.required("limit")?,
            })
        }
    }

    /// O pedido de `GET /anexos/{id}`.
    #[derive(Clone, Debug)]
    pub struct ConsultarRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    impl ConsultarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                id: request.required("id")?,
            })
        }
    }

    /// O pedido de `GET /anexos/{id}/conteudo`.
    #[derive(Clone, Debug)]
    pub struct BaixarRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    impl BaixarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                id: request.required("id")?,
            })
        }
    }

    /// O pedido de `DELETE /anexos/{id}`.
    #[derive(Clone, Debug)]
    pub struct ExcluirRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    impl ExcluirRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                id: request.required("id")?,
            })
        }
    }

    /// O pedido de `SSE /anexos/avisos`.
    #[derive(Clone, Debug)]
    pub struct AcompanharRequest {
    }

    impl AcompanharRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            let _ = request;
            Ok(Self {
            })
        }
    }

    /// O pedido de `WS /anexos/{id}/conversa`.
    #[derive(Clone, Debug)]
    pub struct ConversarRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    impl ConversarRequest {
        pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {
            Ok(Self {
                id: request.required("id")?,
            })
        }
    }
}

/// Liga os handlers das rotas aos nomes do cadastro.
pub fn register(ui: &mut aylis::prelude::Ui) {
    aylis::api::register_route(ui, "dmStatus.consultar", |request, ctx| super::DmStatus::consultar(status::ConsultarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmConta.entrar", |request, ctx| super::DmConta::entrar(conta::EntrarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmConta.consultar", |request, ctx| super::DmConta::consultar(conta::ConsultarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmConta.trocar_senha", |request, ctx| super::DmConta::trocar_senha(conta::TrocarSenhaRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmUsuarios.listar", |request, ctx| super::DmUsuarios::listar(usuarios::ListarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmUsuarios.criar", |request, ctx| super::DmUsuarios::criar(usuarios::CriarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmAnexos.enviar", |request, ctx| super::DmAnexos::enviar(anexos::EnviarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmAnexos.listar", |request, ctx| super::DmAnexos::listar(anexos::ListarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmAnexos.consultar", |request, ctx| super::DmAnexos::consultar(anexos::ConsultarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmAnexos.baixar", |request, ctx| super::DmAnexos::baixar(anexos::BaixarRequest::from_request(request)?, ctx));
    aylis::api::register_route(ui, "dmAnexos.excluir", |request, ctx| super::DmAnexos::excluir(anexos::ExcluirRequest::from_request(request)?, ctx));
    aylis::api::register_events(ui, "dmAnexos.acompanhar", |request, socket, ctx| super::DmAnexos::acompanhar(anexos::AcompanharRequest::from_request(request)?, socket, ctx));
    aylis::api::register_socket(
        ui,
        "dmAnexos.conversar",
        |request, socket, ctx| super::DmAnexos::conversar(anexos::ConversarRequest::from_request(request)?, socket, ctx),
        |request, message, socket, ctx| super::DmAnexos::conversar_message(anexos::ConversarRequest::from_request(request)?, message, socket, ctx),
        |request, socket, ctx| super::DmAnexos::conversar_close(anexos::ConversarRequest::from_request(request)?, socket, ctx),
    );
}
