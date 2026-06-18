//! Provedor Google Gemini — `POST /v1beta/models/{modelo}:generateContent`.
//!
//! Terceiro formato distinto: a conversa é uma lista de `contents` com papéis
//! `user`/`model`, e as "parts" são objetos com campos opcionais (`text`,
//! `functionCall`, `functionResponse`). Não há id de tool call — o casamento é
//! por nome da função, então usamos o nome como id no modelo neutro.

use serde::{Deserialize, Serialize};

use super::{cliente_http, enviar_json};
use crate::erro::Erro;
use crate::tipos::{ChamadaFerramenta, DefinicaoFerramenta, Mensagem, Passo, ProvedorLLM};

const BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";
const MODELO_PADRAO: &str = "gemini-2.5-flash";
const MAX_TOKENS: u32 = 16_000;

pub struct Gemini {
    http: reqwest::Client,
    api_key: String,
    modelo: String,
}

impl Gemini {
    pub fn nova(api_key: String, modelo: Option<String>) -> Result<Self, Erro> {
        Ok(Self {
            http: cliente_http()?,
            api_key,
            modelo: modelo.unwrap_or_else(|| MODELO_PADRAO.to_string()),
        })
    }

    pub fn modelo(&self) -> &str {
        &self.modelo
    }
}

// ----- Wire format -----

#[derive(Serialize)]
struct Requisicao {
    system_instruction: Conteudo,
    contents: Vec<Conteudo>,
    tools: Vec<Tool>,
    #[serde(rename = "generationConfig")]
    generation_config: GenConfig,
}

#[derive(Serialize)]
struct GenConfig {
    #[serde(rename = "maxOutputTokens")]
    max_output_tokens: u32,
}

#[derive(Serialize)]
struct Tool {
    #[serde(rename = "functionDeclarations")]
    function_declarations: Vec<FuncaoDecl>,
}

#[derive(Serialize)]
struct FuncaoDecl {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
struct Conteudo {
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    parts: Vec<Parte>,
}

/// Uma "part" do Gemini: exatamente um dos campos vem preenchido.
#[derive(Serialize, Deserialize, Default)]
struct Parte {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(rename = "functionCall", skip_serializing_if = "Option::is_none")]
    function_call: Option<FunctionCall>,
    #[serde(rename = "functionResponse", skip_serializing_if = "Option::is_none")]
    function_response: Option<FunctionResponse>,
}

#[derive(Serialize, Deserialize)]
struct FunctionCall {
    name: String,
    #[serde(default)]
    args: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
struct FunctionResponse {
    name: String,
    response: serde_json::Value,
}

#[derive(Deserialize)]
struct Resposta {
    #[serde(default)]
    candidates: Vec<Candidato>,
}

#[derive(Deserialize)]
struct Candidato {
    content: Option<Conteudo>,
}

impl ProvedorLLM for Gemini {
    async fn turno(
        &self,
        sistema: &str,
        historico: &mut Vec<Mensagem>,
        ferramentas: &[DefinicaoFerramenta],
    ) -> Result<Passo, Erro> {
        let req = Requisicao {
            system_instruction: Conteudo {
                role: None,
                parts: vec![Parte {
                    text: Some(sistema.to_string()),
                    ..Default::default()
                }],
            },
            contents: montar_contents(historico),
            tools: vec![Tool {
                function_declarations: ferramentas
                    .iter()
                    .map(|f| FuncaoDecl {
                        name: f.nome.clone(),
                        description: f.descricao.clone(),
                        parameters: f.schema.clone(),
                    })
                    .collect(),
            }],
            generation_config: GenConfig {
                max_output_tokens: MAX_TOKENS,
            },
        };

        let url = format!("{BASE}/{}:generateContent", self.modelo);
        let rb = self.http.post(url).header("x-goog-api-key", &self.api_key);
        let resp: Resposta = enviar_json(rb, &req).await?;

        let partes = resp
            .candidates
            .into_iter()
            .next()
            .and_then(|c| c.content)
            .map(|c| c.parts)
            .unwrap_or_default();

        let mut texto = String::new();
        let mut chamadas = Vec::new();
        for parte in partes {
            if let Some(t) = parte.text {
                texto.push_str(&t);
            }
            if let Some(fc) = parte.function_call {
                let argumentos = if fc.args.is_null() {
                    serde_json::json!({})
                } else {
                    fc.args
                };
                chamadas.push(ChamadaFerramenta {
                    // Gemini casa por nome (não há id) — usamos o nome como id.
                    id: fc.name.clone(),
                    nome: fc.name,
                    argumentos,
                });
            }
        }

        historico.push(Mensagem::Assistente {
            texto: (!texto.is_empty()).then(|| texto.clone()),
            chamadas: chamadas.clone(),
        });

        if chamadas.is_empty() {
            Ok(Passo::Final(texto))
        } else {
            Ok(Passo::Chamadas(chamadas))
        }
    }

    fn nome(&self) -> &'static str {
        "gemini"
    }
}

/// Traduz o histórico neutro para `contents` do Gemini.
fn montar_contents(historico: &[Mensagem]) -> Vec<Conteudo> {
    historico
        .iter()
        .map(|m| match m {
            Mensagem::Usuario { texto } => Conteudo {
                role: Some("user".to_string()),
                parts: vec![Parte {
                    text: Some(texto.clone()),
                    ..Default::default()
                }],
            },
            Mensagem::Assistente { texto, chamadas } => {
                let mut parts = Vec::new();
                if let Some(t) = texto {
                    parts.push(Parte {
                        text: Some(t.clone()),
                        ..Default::default()
                    });
                }
                for c in chamadas {
                    parts.push(Parte {
                        function_call: Some(FunctionCall {
                            name: c.nome.clone(),
                            args: c.argumentos.clone(),
                        }),
                        ..Default::default()
                    });
                }
                Conteudo {
                    role: Some("model".to_string()),
                    parts,
                }
            }
            Mensagem::ResultadosFerramenta { resultados } => Conteudo {
                role: Some("user".to_string()),
                parts: resultados
                    .iter()
                    .map(|r| {
                        let chave = if r.erro { "erro" } else { "resultado" };
                        Parte {
                            function_response: Some(FunctionResponse {
                                name: r.nome.clone(),
                                response: serde_json::json!({ chave: r.conteudo }),
                            }),
                            ..Default::default()
                        }
                    })
                    .collect(),
            },
        })
        .collect()
}
