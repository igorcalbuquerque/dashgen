//! Tipos **neutros** de conversa — a moeda comum entre o loop do agente e
//! qualquer provedor de LLM.
//!
//! O loop ReAct (em `agente.rs`) só conhece estes tipos. Cada provedor
//! (`provedores/*.rs`) traduz este histórico neutro para o seu próprio formato
//! de wire e de volta. Trocar/!somar provedor não toca no loop.

use crate::erro::Erro;

/// Uma mensagem no histórico neutro da conversa.
#[derive(Clone)]
pub enum Mensagem {
    /// Texto do usuário (humano ou os resultados que devolvemos não entram aqui).
    Usuario { texto: String },
    /// Turno do assistant: texto opcional + ferramentas que ele pediu.
    Assistente {
        texto: Option<String>,
        chamadas: Vec<ChamadaFerramenta>,
    },
    /// Resultados das ferramentas que executamos, devolvidos na rodada seguinte.
    ResultadosFerramenta { resultados: Vec<ResultadoChamada> },
}

/// Um pedido de ferramenta feito pelo modelo.
#[derive(Clone)]
pub struct ChamadaFerramenta {
    /// Id de correlação. Anthropic/OpenAI fornecem um id próprio; no Gemini, que
    /// casa por nome, usamos o nome da função como id.
    pub id: String,
    pub nome: String,
    /// Argumentos já como JSON estruturado (cada provedor normaliza para cá).
    pub argumentos: serde_json::Value,
}

/// O resultado de executar uma [`ChamadaFerramenta`], pronto para devolver.
#[derive(Clone)]
pub struct ResultadoChamada {
    pub id: String,
    pub nome: String,
    pub conteudo: String,
    pub erro: bool,
}

/// Declaração neutra de uma ferramenta. `schema` é um JSON Schema (subconjunto
/// OpenAPI) compatível com os três provedores.
#[derive(Clone)]
pub struct DefinicaoFerramenta {
    pub nome: String,
    pub descricao: String,
    pub schema: serde_json::Value,
}

/// O resultado de um turno do provedor: ou a resposta final, ou ferramentas a executar.
pub enum Passo {
    Final(String),
    Chamadas(Vec<ChamadaFerramenta>),
}

/// Contrato que todo provedor de LLM implementa.
///
/// Adicionar um 4º provedor = implementar este trait + um braço no enum
/// `provedores::Provedor`. O loop do agente não muda.
#[allow(async_fn_in_trait)]
pub trait ProvedorLLM {
    /// Executa um turno: monta o request no formato do provedor a partir do
    /// histórico neutro, envia, **anexa** o turno do assistant ao histórico e
    /// devolve o próximo [`Passo`].
    async fn turno(
        &self,
        sistema: &str,
        historico: &mut Vec<Mensagem>,
        ferramentas: &[DefinicaoFerramenta],
    ) -> Result<Passo, Erro>;

    /// Nome curto do provedor (para logs).
    fn nome(&self) -> &'static str;
}
