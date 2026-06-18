//! Tipo de erro próprio do DashGen.
//!
//! Em vez de puxar `anyhow`/`thiserror`, modelamos os erros à mão com um enum e
//! implementações manuais de [`Display`] e [`std::error::Error`]. Isso mantém a
//! regra de dependências mínimas ("nada além disso") e deixa explícito, no nível
//! de tipos, tudo que pode dar errado no agente.

use std::fmt;

/// Todos os modos de falha do agente.
#[derive(Debug)]
pub enum Erro {
    /// Variável de ambiente obrigatória ausente (ex.: `ANTHROPIC_API_KEY`).
    Configuracao(String),
    /// Falha de I/O ao ler o CSV ou gravar o dashboard.
    Io(std::io::Error),
    /// Falha de transporte HTTP (conexão, timeout, TLS...).
    Http(reqwest::Error),
    /// Falha ao serializar/desserializar JSON.
    Json(serde_json::Error),
    /// A API respondeu com status != 2xx. Carrega o corpo de erro tipado.
    Api {
        status: u16,
        kind: String,
        message: String,
    },
    /// O loop atingiu o teto de iterações sem o modelo encerrar o turno.
    LimiteIteracoes(usize),
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Erro::Configuracao(msg) => write!(f, "erro de configuração: {msg}"),
            Erro::Io(e) => write!(f, "erro de I/O: {e}"),
            Erro::Http(e) => write!(f, "erro de HTTP: {e}"),
            Erro::Json(e) => write!(f, "erro de JSON: {e}"),
            Erro::Api {
                status,
                kind,
                message,
            } => write!(f, "erro da API ({status} / {kind}): {message}"),
            Erro::LimiteIteracoes(n) => {
                write!(f, "agente não convergiu em {n} iterações")
            }
        }
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Erro::Io(e) => Some(e),
            Erro::Http(e) => Some(e),
            Erro::Json(e) => Some(e),
            _ => None,
        }
    }
}

// Conversões `?`-friendly a partir dos erros das crates externas.
impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Erro::Io(e)
    }
}

impl From<reqwest::Error> for Erro {
    fn from(e: reqwest::Error) -> Self {
        Erro::Http(e)
    }
}

impl From<serde_json::Error> for Erro {
    fn from(e: serde_json::Error) -> Self {
        Erro::Json(e)
    }
}
