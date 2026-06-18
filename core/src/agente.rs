//! O loop ReAct, implementado à mão e **independente de provedor e de interface**.
//!
//! O loop só fala em tipos neutros (`tipos::Mensagem`, `Passo`, ...). Quem
//! traduz para Anthropic / OpenAI / Gemini é o `Provedor`. A cada volta:
//! pedimos um turno ao provedor (que anexa o turno do assistant ao histórico),
//! e se ele pediu ferramentas, executamos e devolvemos os resultados. Termina
//! quando o provedor sinaliza [`Passo::Final`].
//!
//! O progresso é reportado por um callback (`log`), então a CLI imprime no
//! terminal e a GUI emite eventos — o loop não sabe a diferença.

use std::path::PathBuf;

use crate::erro::Erro;
use crate::ferramentas::{self, Contexto};
use crate::provedores::Provedor;
use crate::tipos::{Idioma, Mensagem, Passo, ResultadoChamada};

const MAX_ITERACOES: usize = 10;

pub const SYSTEM_PROMPT: &str = "\
Você é um analista de dados que gera dashboards HTML interativos a partir de \
arquivos de dados (CSV ou planilhas .xls/.xlsx/.ods).

Fluxo obrigatório:
1. Chame SEMPRE `analisar_dados` primeiro, com o caminho informado pelo usuário.
2. ENTENDA a estrutura antes de plotar. O resultado separa claramente:
   - `cabecalho`: os nomes das colunas (NÃO são dados — nunca vire um ponto/categoria);
   - `amostra`: as primeiras linhas de DADOS reais, alinhadas ao `cabecalho`. Use a
     amostra só para entender o SIGNIFICADO de cada coluna e escrever insights — NÃO a plote;
   - `colunas`: tipo e agregações de cada coluna.
   Combine o nome (cabecalho), os tipos e a amostra para deduzir o que cada coluna mede.
3. Use SOMENTE os números das agregações para os gráficos (`top_categorias`,
   `histograma`, `series_temporais`, min/max/média). NUNCA invente valores nem rótulos —
   se um dado não está lá, não plote.
4. Escolha as visualizações pelos TIPOS reais, UMA por relação. NÃO repita o mesmo
   gráfico nem crie dois gráficos com os mesmos dados:
   - categórica            -> barra (use `top_categorias`);
   - data + numérica       -> linha (use `series_temporais`);
   - numérica (distribuição) -> histograma (use `histograma`);
   - duas numéricas (correlação) -> scatter, só se fizer sentido.
5. Inclua uma seção \"Insights\" no dashboard com 3 a 5 observações ACIONÁVEIS tiradas
   dos dados (tendências, concentrações, outliers, comparações) — algo que ajude a
   tomar decisão, não descrição óbvia.
6. Gere UM HTML completo, self-contained e bonito, com Chart.js via CDN
   (<script src=\"https://cdn.jsdelivr.net/npm/chart.js\">) e os dados embutidos no
   <script>. Chame `salvar_dashboard`. Se a validação falhar, corrija e tente de novo.

Na resposta final (texto), resuma os principais insights em 1 a 3 frases.";

/// Resultado de uma execução do agente.
pub struct Resultado {
    /// Frase final do agente.
    pub texto: String,
    /// Caminho do dashboard gerado, se foi salvo com sucesso.
    pub dashboard: Option<PathBuf>,
}

/// Roda o agente até o provedor encerrar o turno.
///
/// `contexto` define onde o dashboard é gravado; `log` recebe as linhas de
/// progresso (ex.: `· ferramenta: analisar_dados`).
pub async fn rodar(
    provedor: &Provedor,
    caminho_csv: &str,
    idioma: Idioma,
    contexto: &Contexto,
    log: &mut (dyn FnMut(String) + Send),
) -> Result<Resultado, Erro> {
    let ferramentas = ferramentas::definicoes();
    // O idioma escolhido vira uma instrução no fim do system prompt.
    let sistema = format!("{SYSTEM_PROMPT}\n\n{}", idioma.instrucao());

    let mut historico: Vec<Mensagem> = vec![Mensagem::Usuario {
        texto: format!(
            "Gere um dashboard a partir do arquivo em '{caminho_csv}'. \
             Comece analisando o arquivo."
        ),
    }];

    for _ in 0..MAX_ITERACOES {
        // O provedor monta o request no seu formato, envia, anexa o turno do
        // assistant ao `historico` e devolve o próximo passo.
        let passo = provedor.turno(&sistema, &mut historico, &ferramentas).await?;

        let chamadas = match passo {
            Passo::Final(texto) => {
                let caminho = contexto.caminho_dashboard();
                let dashboard = caminho.exists().then_some(caminho);
                return Ok(Resultado { texto, dashboard });
            }
            Passo::Chamadas(c) => c,
        };

        // Executa cada ferramenta e devolve os resultados, casando o id.
        let mut resultados = Vec::with_capacity(chamadas.len());
        for c in &chamadas {
            log(format!("· ferramenta: {}", c.nome));
            let r = ferramentas::executar(&c.nome, &c.argumentos, contexto);
            resultados.push(ResultadoChamada {
                id: c.id.clone(),
                nome: c.nome.clone(),
                conteudo: r.conteudo,
                erro: r.erro,
            });
        }
        historico.push(Mensagem::ResultadosFerramenta { resultados });
    }

    Err(Erro::LimiteIteracoes(MAX_ITERACOES))
}
