//! Provedores de LLM e o dispatch entre eles.
//!
//! Cada submódulo implementa o trait [`ProvedorLLM`] falando raw HTTP com a API
//! do seu provedor (sem SDK). O enum [`Provedor`] escolhe um em tempo de execução
//! a partir de `DASHGEN_PROVEDOR` e despacha para o concreto.

mod anthropic;
mod gemini;
mod openai;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::erro::Erro;
use crate::tipos::{DefinicaoFerramenta, Mensagem, Passo, ProvedorLLM};

pub use anthropic::Anthropic;
pub use gemini::Gemini;
pub use openai::OpenAI;

/// Credencial fornecida explicitamente (ex.: por um formulário de GUI).
#[derive(Clone)]
pub enum Credencial {
    /// Chave de API.
    ApiKey(String),
    /// Login via browser — disponível apenas na Anthropic (via `ant`).
    NavegadorAnthropic,
}

/// Seleção explícita de provedor. A CLI usa [`Provedor::da_env`]; a GUI monta
/// uma `Selecao` a partir do formulário e chama [`Provedor::construir`].
pub struct Selecao {
    pub nome: String,
    pub credencial: Credencial,
    pub modelo: Option<String>,
}

/// Provedor selecionado em runtime.
pub enum Provedor {
    Anthropic(Anthropic),
    OpenAI(OpenAI),
    Gemini(Gemini),
}

impl Provedor {
    /// Constrói um provedor a partir de uma seleção explícita (sem tocar no
    /// ambiente). Valida chave vazia e a combinação provedor × credencial.
    pub fn construir(sel: Selecao) -> Result<Self, Erro> {
        let nome = sel.nome.trim().to_lowercase();
        match (nome.as_str(), sel.credencial) {
            ("anthropic" | "claude", Credencial::ApiKey(k)) => {
                Ok(Provedor::Anthropic(Anthropic::com_api_key(exigir(k)?, sel.modelo)?))
            }
            ("anthropic" | "claude", Credencial::NavegadorAnthropic) => {
                Ok(Provedor::Anthropic(Anthropic::com_browser(sel.modelo)?))
            }
            ("openai" | "gpt", Credencial::ApiKey(k)) => {
                Ok(Provedor::OpenAI(OpenAI::nova(exigir(k)?, sel.modelo)?))
            }
            ("gemini" | "google", Credencial::ApiKey(k)) => {
                Ok(Provedor::Gemini(Gemini::nova(exigir(k)?, sel.modelo)?))
            }
            ("openai" | "gpt" | "gemini" | "google", Credencial::NavegadorAnthropic) => {
                Err(Erro::Configuracao(
                    "login via browser só está disponível na Anthropic; \
                     para OpenAI/Gemini use uma chave de API."
                        .to_string(),
                ))
            }
            (outro, _) => Err(Erro::Configuracao(format!(
                "provedor desconhecido: '{outro}'. Use anthropic | openai | gemini."
            ))),
        }
    }

    /// Seleciona o provedor e lê a chave + modelo (`DASHGEN_MODELO`, opcional).
    ///
    /// Se `DASHGEN_PROVEDOR` estiver setado, ele manda. Senão, auto-detecta pelo
    /// provedor cuja chave de API está presente — assim, no caso comum, basta
    /// definir UMA chave e rodar.
    pub fn da_env() -> Result<Self, Erro> {
        let modelo = std::env::var("DASHGEN_MODELO").ok();
        let nome = match std::env::var("DASHGEN_PROVEDOR") {
            Ok(v) => v.trim().to_lowercase(),
            Err(_) => detectar_por_chave()?,
        };
        Self::da_env_para(&nome, modelo)
    }

    /// Constrói um provedor específico a partir do ambiente (sem auto-detecção):
    /// chave de API na variável correspondente, ou — na Anthropic — login via `ant`.
    pub fn da_env_para(nome: &str, modelo: Option<String>) -> Result<Self, Erro> {
        match nome.trim().to_lowercase().as_str() {
            "anthropic" | "claude" => Ok(Provedor::Anthropic(Anthropic::da_env(modelo)?)),
            "openai" | "gpt" => {
                Ok(Provedor::OpenAI(OpenAI::nova(chave("OPENAI_API_KEY")?, modelo)?))
            }
            "gemini" | "google" => {
                Ok(Provedor::Gemini(Gemini::nova(chave("GEMINI_API_KEY")?, modelo)?))
            }
            outro => Err(Erro::Configuracao(format!(
                "provedor desconhecido: '{outro}'. Use anthropic | openai | gemini."
            ))),
        }
    }

    pub async fn turno(
        &self,
        sistema: &str,
        historico: &mut Vec<Mensagem>,
        ferramentas: &[DefinicaoFerramenta],
    ) -> Result<Passo, Erro> {
        match self {
            Provedor::Anthropic(p) => p.turno(sistema, historico, ferramentas).await,
            Provedor::OpenAI(p) => p.turno(sistema, historico, ferramentas).await,
            Provedor::Gemini(p) => p.turno(sistema, historico, ferramentas).await,
        }
    }

    pub fn nome(&self) -> &'static str {
        match self {
            Provedor::Anthropic(p) => p.nome(),
            Provedor::OpenAI(p) => p.nome(),
            Provedor::Gemini(p) => p.nome(),
        }
    }

    pub fn modelo(&self) -> &str {
        match self {
            Provedor::Anthropic(p) => p.modelo(),
            Provedor::OpenAI(p) => p.modelo(),
            Provedor::Gemini(p) => p.modelo(),
        }
    }

    /// Modo de autenticação em uso (para o log de início).
    pub fn auth(&self) -> &'static str {
        match self {
            Provedor::Anthropic(p) => p.auth_label(),
            _ => "api-key",
        }
    }
}

/// Provedores conhecidos, na ordem de detecção: (nome, variável da chave).
const PROVEDORES: [(&str, &str); 3] = [
    ("anthropic", "ANTHROPIC_API_KEY"),
    ("openai", "OPENAI_API_KEY"),
    ("gemini", "GEMINI_API_KEY"),
];

/// Auto-detecta o provedor pela chave presente quando `DASHGEN_PROVEDOR` não foi
/// definido. Erros são acionáveis: dizem exatamente o que falta.
fn detectar_por_chave() -> Result<String, Erro> {
    let presentes: Vec<&str> = PROVEDORES
        .iter()
        .filter(|(_, var)| tem_chave(var))
        .map(|(nome, _)| *nome)
        .collect();

    match presentes.as_slice() {
        // Sem chave de API: ainda dá pra usar a Anthropic se houver login via
        // browser (`ant auth login`).
        [] if anthropic::ant_tem_login() => Ok("anthropic".to_string()),
        [] => Err(Erro::Configuracao(
            "nenhuma credencial encontrada. Defina UMA de ANTHROPIC_API_KEY, \
             OPENAI_API_KEY ou GEMINI_API_KEY — ou faça login no browser com \
             `ant auth login` (Anthropic). Veja `--help`."
                .to_string(),
        )),
        [unico] => Ok(unico.to_string()),
        varios => Err(Erro::Configuracao(format!(
            "encontrei chaves de mais de um provedor ({}). Defina DASHGEN_PROVEDOR \
             para escolher.",
            varios.join(", ")
        ))),
    }
}

// ----- Utilidades compartilhadas pelos provedores -----

/// `true` se há um login da Anthropic CLI (`ant auth login`) utilizável.
pub fn login_anthropic_disponivel() -> bool {
    anthropic::ant_tem_login()
}

/// Rejeita uma chave de API vazia (erro amigável em vez de 401 lá na frente).
fn exigir(chave: String) -> Result<String, Erro> {
    if chave.trim().is_empty() {
        Err(Erro::Configuracao("a chave de API está vazia.".to_string()))
    } else {
        Ok(chave)
    }
}

/// `true` se a variável existe e não está vazia.
fn tem_chave(var: &str) -> bool {
    std::env::var(var).map(|v| !v.trim().is_empty()).unwrap_or(false)
}

fn chave(var: &str) -> Result<String, Erro> {
    match std::env::var(var) {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ => Err(Erro::Configuracao(format!(
            "defina {var} no ambiente ou em um arquivo .env"
        ))),
    }
}

/// Cliente HTTP com timeout generoso (sem streaming; o HTML pode ser grande).
fn cliente_http() -> Result<reqwest::Client, Erro> {
    Ok(reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()?)
}

/// Envia um corpo JSON e desserializa a resposta, mapeando status != 2xx para
/// [`Erro::Api`]. Os três provedores aninham o erro em `{"error": {"message": ...}}`,
/// então um parser serve para todos.
async fn enviar_json<Req, Resp>(rb: reqwest::RequestBuilder, corpo: &Req) -> Result<Resp, Erro>
where
    Req: Serialize,
    Resp: DeserializeOwned,
{
    let resp = rb.json(corpo).send().await?;
    let status = resp.status();
    let texto = resp.text().await?;

    if !status.is_success() {
        return Err(erro_api(status.as_u16(), texto));
    }
    Ok(serde_json::from_str(&texto)?)
}

#[derive(Deserialize)]
struct EnvelopeErro {
    error: CorpoErro,
}

#[derive(Deserialize)]
struct CorpoErro {
    message: String,
    #[serde(default, rename = "type")]
    tipo: Option<String>,
}

fn erro_api(status: u16, corpo: String) -> Erro {
    match serde_json::from_str::<EnvelopeErro>(&corpo) {
        Ok(env) => Erro::Api {
            status,
            kind: env.error.tipo.unwrap_or_else(|| "erro".to_string()),
            message: env.error.message,
        },
        Err(_) => Erro::Api {
            status,
            kind: "desconhecido".to_string(),
            message: corpo,
        },
    }
}
