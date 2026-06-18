//! As duas ferramentas do agente: `analisar_dados` e `salvar_dashboard`.
//!
//! `analisar_dados` aceita CSV (parseado só com a `std`) e planilhas Excel/ODS
//! (`.xls`/`.xlsx`/..., via `calamine`). Ambos os caminhos produzem a **mesma**
//! tabela neutra `(nomes, colunas)`, e daí pra frente a lógica é uma só: a
//! inferência de tipo de cada coluna é o que permite ao agente **decidir** os
//! gráficos — ela não escolhe gráfico nenhum, só descreve os dados; a decisão
//! emerge no modelo a partir desses tipos.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::tipos::DefinicaoFerramenta;

/// Nome do arquivo do dashboard gerado (dentro do diretório de saída).
pub const ARQUIVO_DASHBOARD: &str = "dashboard.html";

/// Contexto de execução das ferramentas — onde gravar artefatos.
///
/// A CLI usa o diretório atual (`.`); a GUI usa uma pasta de dados/temp com
/// caminho absoluto e gravável nos três sistemas.
pub struct Contexto {
    dir_saida: PathBuf,
}

impl Contexto {
    pub fn novo(dir_saida: impl Into<PathBuf>) -> Self {
        Self {
            dir_saida: dir_saida.into(),
        }
    }

    /// Caminho completo do dashboard dentro do diretório de saída.
    pub fn caminho_dashboard(&self) -> PathBuf {
        self.dir_saida.join(ARQUIVO_DASHBOARD)
    }
}

/// Resultado de executar uma ferramenta — vira um `ToolResult` no histórico.
pub struct ResultadoFerramenta {
    pub conteudo: String,
    pub erro: bool,
}

impl ResultadoFerramenta {
    fn ok(conteudo: String) -> Self {
        Self {
            conteudo,
            erro: false,
        }
    }
    fn falha(conteudo: String) -> Self {
        Self {
            conteudo,
            erro: true,
        }
    }
}

// ----- Inputs tipados por ferramenta (parseados a partir do `input` Value) -----

#[derive(Deserialize)]
struct EntradaAnalisar {
    caminho: String,
}

#[derive(Deserialize)]
struct EntradaSalvarDashboard {
    html: String,
}

// ----- Metadados retornados por `analisar_dados` (serializados como JSON) -----

#[derive(Serialize)]
struct MetadadosTabela {
    arquivo: String,
    linhas: usize,
    /// Os nomes das colunas (o cabeçalho), na ordem. Deixa explícito para o
    /// agente o que é cabeçalho vs. o que são dados (ver `amostra`).
    cabecalho: Vec<String>,
    /// As primeiras linhas de DADOS (sem o cabeçalho), cada uma alinhada a
    /// `cabecalho`. Serve para o agente entender o significado de cada coluna e
    /// escrever insights ancorados — não para plotar (gráficos vêm das agregações).
    amostra: Vec<Vec<String>>,
    colunas: Vec<ColunaMeta>,
    /// Séries data × numérica (soma por data), prontas para gráfico de linha.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    series_temporais: Vec<SerieTemporal>,
}

#[derive(Serialize)]
struct ColunaMeta {
    nome: String,
    tipo: TipoColuna,
    nulos: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    estatisticas: Option<Estatisticas>,
}

#[derive(Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TipoColuna {
    Numerica,
    Categorica,
    Data,
    Texto,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Estatisticas {
    Numerica {
        min: f64,
        max: f64,
        media: f64,
        /// Distribuição real em faixas — pronta para histograma.
        histograma: Vec<FaixaHistograma>,
    },
    Categorica {
        valores_unicos: usize,
        top_categorias: Vec<TopCategoria>,
    },
    Data {
        inicio: String,
        fim: String,
    },
}

#[derive(Serialize)]
struct TopCategoria {
    categoria: String,
    contagem: usize,
}

#[derive(Serialize)]
struct FaixaHistograma {
    de: f64,
    ate: f64,
    contagem: usize,
}

#[derive(Serialize)]
struct SerieTemporal {
    coluna_data: String,
    coluna_valor: String,
    pontos: Vec<PontoSerie>,
}

#[derive(Serialize)]
struct PontoSerie {
    data: String,
    valor: f64,
}

// ----- Declaração das ferramentas (JSON Schema) -----

/// Declarações neutras das ferramentas. Cada provedor traduz para o seu formato.
/// O `schema` é um JSON Schema enxuto (subconjunto OpenAPI) que os três aceitam.
pub fn definicoes() -> Vec<DefinicaoFerramenta> {
    vec![
        DefinicaoFerramenta {
            nome: "analisar_dados".to_string(),
            descricao: "Lê um arquivo local de dados — CSV ou planilha Excel/ODS \
                (.xls, .xlsx, .xlsm, .xlsb, .ods; usa a primeira aba) — e retorna \
                metadados + agregações reais prontas para plotar: tipo de cada coluna \
                (numerica/categorica/data/texto), nº de linhas, nulos; para numéricas \
                min/max/média e um `histograma` em faixas; para categóricas \
                `top_categorias` com contagem; para datas início/fim; e \
                `series_temporais` (soma de cada numérica por data). Use SEMPRE primeiro \
                e plote SOMENTE esses números — não invente dados."
                .to_string(),
            schema: json!({
                "type": "object",
                "properties": {
                    "caminho": {
                        "type": "string",
                        "description": "Caminho do arquivo no disco local (CSV ou planilha \
                            .xls/.xlsx/.ods)."
                    }
                },
                "required": ["caminho"]
            }),
        },
        DefinicaoFerramenta {
            nome: "salvar_dashboard".to_string(),
            descricao: "Salva o HTML do dashboard em disco. Valida que o documento \
                está bem formado (tags <html>/<head>/<body> abertas e fechadas) e que \
                inclui um <script> de CDN do Chart.js. Se a validação falhar, NÃO grava \
                e retorna um erro descritivo para você corrigir e tentar de novo."
                .to_string(),
            schema: json!({
                "type": "object",
                "properties": {
                    "html": {
                        "type": "string",
                        "description": "Documento HTML completo e self-contained, com \
                            Chart.js via CDN."
                    }
                },
                "required": ["html"]
            }),
        },
    ]
}

/// Dispatcher: roteia pelo nome da ferramenta pedido pelo modelo.
pub fn executar(nome: &str, input: &serde_json::Value, ctx: &Contexto) -> ResultadoFerramenta {
    match nome {
        "analisar_dados" => match serde_json::from_value::<EntradaAnalisar>(input.clone()) {
            Ok(e) => analisar_dados(&e.caminho),
            Err(err) => {
                ResultadoFerramenta::falha(format!("input inválido para analisar_dados: {err}"))
            }
        },
        "salvar_dashboard" => {
            match serde_json::from_value::<EntradaSalvarDashboard>(input.clone()) {
                Ok(e) => salvar_dashboard(&e.html, &ctx.caminho_dashboard()),
                Err(err) => ResultadoFerramenta::falha(format!(
                    "input inválido para salvar_dashboard: {err}"
                )),
            }
        }
        outro => ResultadoFerramenta::falha(format!("ferramenta desconhecida: {outro}")),
    }
}

// ----- analisar_dados -----

/// Tabela neutra produzida por qualquer leitor: nomes das colunas + as células
/// de cada coluna (já como texto). É a fronteira entre "ler o arquivo" e
/// "analisar os dados".
type Tabela = (Vec<String>, Vec<Vec<String>>);

/// Formato do arquivo de entrada, deduzido pela extensão.
enum Formato {
    Csv,
    Planilha,
}

impl Formato {
    /// CSV é o default; só as extensões de planilha conhecidas pelo `calamine`
    /// caem em `Planilha`.
    fn detectar(caminho: &str) -> Self {
        let ext = Path::new(caminho)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" => Formato::Planilha,
            _ => Formato::Csv,
        }
    }
}

/// Lê o arquivo (CSV ou planilha), monta os metadados e os devolve como JSON.
fn analisar_dados(caminho: &str) -> ResultadoFerramenta {
    let tabela = match Formato::detectar(caminho) {
        Formato::Csv => ler_csv(caminho),
        Formato::Planilha => ler_planilha(caminho),
    };

    let (nomes, colunas) = match tabela {
        Ok(t) => t,
        Err(msg) => return ResultadoFerramenta::falha(msg),
    };

    let meta = montar_metadados(caminho, nomes, colunas);

    match serde_json::to_string_pretty(&meta) {
        Ok(json) => ResultadoFerramenta::ok(json),
        Err(e) => ResultadoFerramenta::falha(format!("falha ao serializar metadados: {e}")),
    }
}

/// Lê um CSV do disco e o reduz à tabela neutra `(nomes, colunas)`.
fn ler_csv(caminho: &str) -> Result<Tabela, String> {
    let texto = std::fs::read_to_string(caminho)
        .map_err(|e| format!("não foi possível ler o CSV em '{caminho}': {e}"))?;
    tabela_de_csv(&texto)
}

/// Núcleo testável do CSV: do texto à tabela neutra (sem I/O).
fn tabela_de_csv(texto: &str) -> Result<Tabela, String> {
    let mut linhas = texto.lines().filter(|l| !l.trim().is_empty());

    let cabecalho = linhas.next().ok_or_else(|| "CSV vazio".to_string())?;
    let nomes: Vec<String> = dividir_linha(cabecalho);

    let mut colunas: Vec<Vec<String>> = vec![Vec::new(); nomes.len()];
    for linha in linhas {
        let celulas = dividir_linha(linha);
        for (i, coluna) in colunas.iter_mut().enumerate() {
            coluna.push(celulas.get(i).cloned().unwrap_or_default());
        }
    }

    Ok((nomes, colunas))
}

/// Lê a primeira aba de uma planilha Excel/ODS e a reduz à tabela neutra.
/// Cada célula vira texto pelo mesmo caminho do CSV — datas viram ISO e números
/// viram dígitos —, então toda a inferência adiante é compartilhada.
fn ler_planilha(caminho: &str) -> Result<Tabela, String> {
    use calamine::{open_workbook_auto, Data, Reader};

    let mut wb = open_workbook_auto(caminho)
        .map_err(|e| format!("não foi possível abrir a planilha '{caminho}': {e}"))?;

    let aba = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| format!("a planilha '{caminho}' não tem nenhuma aba"))?;
    let range = wb
        .worksheet_range(&aba)
        .map_err(|e| format!("não foi possível ler a aba '{aba}' de '{caminho}': {e}"))?;

    // Planilhas reais costumam ter linhas em branco (ou de título) antes do
    // cabeçalho — pula-as e toma a primeira linha não-vazia como cabeçalho.
    let mut linhas = range
        .rows()
        .skip_while(|linha| linha.iter().all(|c| matches!(c, Data::Empty)));
    let cabecalho = linhas
        .next()
        .ok_or_else(|| format!("a aba '{aba}' está vazia"))?;
    let nomes: Vec<String> = cabecalho.iter().map(celula_para_texto).collect();

    let mut colunas: Vec<Vec<String>> = vec![Vec::new(); nomes.len()];
    for linha in linhas {
        // Pula linhas totalmente vazias (comuns no fim de planilhas).
        if linha.iter().all(|c| matches!(c, Data::Empty)) {
            continue;
        }
        for (i, coluna) in colunas.iter_mut().enumerate() {
            coluna.push(linha.get(i).map(celula_para_texto).unwrap_or_default());
        }
    }

    Ok((nomes, colunas))
}

/// Converte uma célula da planilha em texto, normalizando datas para ISO
/// (`YYYY-MM-DD`) — assim `normalizar_data`/`inferir_tipo` as reconhecem como
/// o CSV faz. As demais variantes usam o `Display` do `calamine`.
fn celula_para_texto(celula: &calamine::Data) -> String {
    use calamine::Data;
    match celula {
        Data::Empty => String::new(),
        // `NaiveDate` já imprime em ISO `YYYY-MM-DD` — o que `normalizar_data` espera.
        Data::DateTime(dt) => dt
            .as_datetime()
            .map(|d| d.date().to_string())
            .unwrap_or_else(|| dt.to_string()),
        outro => outro.to_string().trim().to_string(),
    }
}

/// Número de linhas de dados reais incluídas como amostra para o agente.
const LINHAS_AMOSTRA: usize = 5;

/// Descarta colunas inúteis: sem nome no cabeçalho ou inteiramente vazias —
/// o "padding" típico de planilhas, que polui a análise e confunde o agente.
fn limpar_tabela((nomes, colunas): Tabela) -> Tabela {
    nomes
        .into_iter()
        .zip(colunas)
        .filter(|(nome, col)| {
            !nome.trim().is_empty() && col.iter().any(|v| !v.trim().is_empty())
        })
        .unzip()
}

/// Primeiras `LINHAS_AMOSTRA` linhas de dados, orientadas por linha (cada uma
/// alinhada às colunas) — para o agente "ver" os dados, não para plotar.
fn extrair_amostra(colunas: &[Vec<String>], n_linhas: usize) -> Vec<Vec<String>> {
    (0..n_linhas.min(LINHAS_AMOSTRA))
        .map(|r| colunas.iter().map(|c| c[r].clone()).collect())
        .collect()
}

/// Núcleo compartilhado: da tabela neutra `(nomes, colunas)` aos metadados.
/// Vale tanto para CSV quanto para planilha — é onde mora toda a inferência.
fn montar_metadados(arquivo: &str, nomes: Vec<String>, colunas: Vec<Vec<String>>) -> MetadadosTabela {
    let (nomes, colunas) = limpar_tabela((nomes, colunas));
    let n_linhas = colunas.first().map_or(0, Vec::len);

    // Tipos inferidos uma vez (reusados para montar as séries temporais).
    let tipos: Vec<TipoColuna> = colunas
        .iter()
        .map(|col| {
            let nv: Vec<&String> = col.iter().filter(|v| !v.is_empty()).collect();
            inferir_tipo(&nv)
        })
        .collect();

    let series_temporais = calcular_series(&nomes, &colunas, &tipos);
    let amostra = extrair_amostra(&colunas, n_linhas);

    let colunas_meta = nomes
        .iter()
        .cloned()
        .zip(colunas.iter())
        .map(|(nome, valores)| descrever_coluna(nome, valores))
        .collect();

    MetadadosTabela {
        arquivo: arquivo.to_string(),
        linhas: n_linhas,
        cabecalho: nomes,
        amostra,
        colunas: colunas_meta,
        series_temporais,
    }
}

/// Séries data × numérica: para a primeira coluna de data, soma cada coluna
/// numérica agrupada pelo valor da data (ordenado — ISO 8601 ordena no tempo).
fn calcular_series(
    nomes: &[String],
    colunas: &[Vec<String>],
    tipos: &[TipoColuna],
) -> Vec<SerieTemporal> {
    let di = match tipos.iter().position(|t| *t == TipoColuna::Data) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let linhas = colunas[di].len();

    let mut series = Vec::new();
    for (ni, tipo) in tipos.iter().enumerate() {
        if *tipo != TipoColuna::Numerica {
            continue;
        }
        let mut agg: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
        for r in 0..linhas {
            // Chave de data normalizada (ISO) → ordena cronologicamente.
            let data = match colunas[di].get(r).and_then(|c| normalizar_data(c)) {
                Some(d) => d,
                None => continue,
            };
            if let Some(v) = colunas[ni].get(r).and_then(|c| normalizar_numero(c)) {
                *agg.entry(data).or_insert(0.0) += v;
            }
        }
        if agg.is_empty() {
            continue;
        }
        series.push(SerieTemporal {
            coluna_data: nomes[di].clone(),
            coluna_valor: nomes[ni].clone(),
            pontos: agg
                .into_iter()
                .map(|(data, valor)| PontoSerie { data, valor })
                .collect(),
        });
    }
    series
}

/// Distribui valores numéricos reais em 10 faixas (histograma).
fn calcular_histograma(nums: &[f64], min: f64, max: f64) -> Vec<FaixaHistograma> {
    const BINS: usize = 10;
    if min == max {
        return vec![FaixaHistograma {
            de: min,
            ate: max,
            contagem: nums.len(),
        }];
    }
    let largura = (max - min) / BINS as f64;
    let mut contagens = vec![0usize; BINS];
    for &x in nums {
        let mut i = ((x - min) / largura) as usize;
        if i >= BINS {
            i = BINS - 1; // o próprio máximo cai na última faixa
        }
        contagens[i] += 1;
    }
    (0..BINS)
        .map(|i| FaixaHistograma {
            de: min + largura * i as f64,
            ate: min + largura * (i as f64 + 1.0),
            contagem: contagens[i],
        })
        .collect()
}

/// Split simples por vírgula, com trim e remoção de aspas externas. Suficiente
/// para o CSV de exemplo (campos sem vírgula interna), conforme o enunciado.
fn dividir_linha(linha: &str) -> Vec<String> {
    linha
        .split(',')
        .map(|c| c.trim().trim_matches('"').to_string())
        .collect()
}

/// Infere tipo + estatísticas de uma coluna a partir das suas células.
fn descrever_coluna(nome: String, valores: &[String]) -> ColunaMeta {
    let nao_vazios: Vec<&String> = valores.iter().filter(|v| !v.is_empty()).collect();
    let nulos = valores.len() - nao_vazios.len();

    let tipo = inferir_tipo(&nao_vazios);
    let estatisticas = match tipo {
        TipoColuna::Numerica => {
            let nums: Vec<f64> = nao_vazios.iter().filter_map(|v| normalizar_numero(v)).collect();
            if nums.is_empty() {
                None
            } else {
                let min = nums.iter().cloned().fold(f64::INFINITY, f64::min);
                let max = nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let media = nums.iter().sum::<f64>() / nums.len() as f64;
                let histograma = calcular_histograma(&nums, min, max);
                Some(Estatisticas::Numerica {
                    min,
                    max,
                    media,
                    histograma,
                })
            }
        }
        TipoColuna::Categorica => {
            let mut contagens: HashMap<&str, usize> = HashMap::new();
            for v in &nao_vazios {
                *contagens.entry(v.as_str()).or_insert(0) += 1;
            }
            let valores_unicos = contagens.len();
            let mut top: Vec<TopCategoria> = contagens
                .into_iter()
                .map(|(categoria, contagem)| TopCategoria {
                    categoria: categoria.to_string(),
                    contagem,
                })
                .collect();
            top.sort_by(|a, b| b.contagem.cmp(&a.contagem).then(a.categoria.cmp(&b.categoria)));
            top.truncate(5);
            Some(Estatisticas::Categorica {
                valores_unicos,
                top_categorias: top,
            })
        }
        TipoColuna::Data => {
            // Normaliza para ISO antes de ordenar (ISO ordena cronologicamente).
            let mut datas: Vec<String> =
                nao_vazios.iter().filter_map(|v| normalizar_data(v)).collect();
            datas.sort_unstable();
            match (datas.first(), datas.last()) {
                (Some(i), Some(f)) => Some(Estatisticas::Data {
                    inicio: i.clone(),
                    fim: f.clone(),
                }),
                _ => None,
            }
        }
        TipoColuna::Texto => None,
    };

    ColunaMeta {
        nome,
        tipo,
        nulos,
        estatisticas,
    }
}

/// Regra de inferência: numérica → data → (categórica | texto) por cardinalidade.
fn inferir_tipo(nao_vazios: &[&String]) -> TipoColuna {
    if nao_vazios.is_empty() {
        return TipoColuna::Texto;
    }
    if nao_vazios.iter().all(|v| normalizar_numero(v).is_some()) {
        return TipoColuna::Numerica;
    }
    if nao_vazios.iter().all(|v| normalizar_data(v).is_some()) {
        return TipoColuna::Data;
    }
    let unicos: std::collections::HashSet<&str> =
        nao_vazios.iter().map(|v| v.as_str()).collect();
    // Poucos valores distintos (em absoluto ou relativo) ⇒ categórica.
    if unicos.len() <= 20 || unicos.len() * 2 <= nao_vazios.len() {
        TipoColuna::Categorica
    } else {
        TipoColuna::Texto
    }
}

/// Interpreta um valor como número, tolerante a formatação financeira: símbolos
/// de moeda (R$, $, €, £), separador de milhar (ponto ou espaço/NBSP) e vírgula
/// decimal. Ex.: "R$ 16 406" → 16406, "1.234,56" → 1234.56. `None` se não for número.
fn normalizar_numero(bruto: &str) -> Option<f64> {
    // Remove moeda, percentuais e qualquer tipo de espaço.
    let limpo: String = bruto
        .chars()
        .filter(|c| !matches!(c, 'R' | '$' | '€' | '£' | '%' | ' ' | '\u{00a0}' | '\u{202f}' | '\t'))
        .collect();
    let limpo = limpo.trim();
    if limpo.is_empty() {
        return None;
    }
    // Sobrando algo que não seja dígito/separador/sinal (ex.: '/' de data, letras),
    // não é número.
    if !limpo
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'))
    {
        return None;
    }

    let s = match (limpo.contains('.'), limpo.contains(',')) {
        // Ambos: o separador mais à direita é o decimal.
        (true, true) => {
            if limpo.rfind(',') > limpo.rfind('.') {
                limpo.replace('.', "").replace(',', ".")
            } else {
                limpo.replace(',', "")
            }
        }
        // Só vírgula → decimal (padrão brasileiro).
        (false, true) => limpo.replace(',', "."),
        // Só ponto → se for agrupamento de milhar, remove; senão é decimal.
        (true, false) if eh_milhar_com_ponto(limpo) => limpo.replace('.', ""),
        _ => limpo.to_string(),
    };
    s.parse::<f64>().ok()
}

/// `true` se a string parece "1.234" / "16.406" / "1.234.567" (milhar com ponto).
fn eh_milhar_com_ponto(s: &str) -> bool {
    let t = s.strip_prefix(['-', '+']).unwrap_or(s);
    let partes: Vec<&str> = t.split('.').collect();
    partes.len() >= 2
        && (1..=3).contains(&partes[0].len())
        && partes[0].chars().all(|c| c.is_ascii_digit())
        && partes[1..]
            .iter()
            .all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))
}

/// Reconhece datas e normaliza para ISO `YYYY-MM-DD` (para ordenar/plotar).
/// Aceita ISO e `dd/mm/aaaa` (ou `dd-mm-aaaa`). `None` se não for data.
fn normalizar_data(s: &str) -> Option<String> {
    let s = s.trim();
    if eh_iso(s) {
        return Some(s.to_string());
    }
    let sep = if s.contains('/') {
        '/'
    } else if s.contains('-') {
        '-'
    } else {
        return None;
    };
    let p: Vec<&str> = s.split(sep).collect();
    let digitos = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit());
    if p.len() == 3 && (1..=2).contains(&p[0].len()) && (1..=2).contains(&p[1].len()) && p[2].len() == 4
        && p.iter().all(|x| digitos(x))
    {
        return Some(format!("{}-{:0>2}-{:0>2}", p[2], p[1], p[0]));
    }
    None
}

/// `true` se é exatamente `YYYY-MM-DD`.
fn eh_iso(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
}

// ----- salvar_dashboard -----

/// Valida e (se válido) grava o HTML do dashboard no caminho dado.
fn salvar_dashboard(html: &str, caminho: &Path) -> ResultadoFerramenta {
    if let Err(problemas) = validar_html(html) {
        return ResultadoFerramenta::falha(format!(
            "HTML inválido, NÃO foi gravado. Corrija e chame salvar_dashboard de novo. \
             Problemas: {}",
            problemas.join("; ")
        ));
    }

    // Garante que o diretório de saída exista.
    if let Some(dir) = caminho.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            return ResultadoFerramenta::falha(format!("falha ao criar diretório de saída: {e}"));
        }
    }

    match std::fs::write(caminho, html) {
        Ok(()) => ResultadoFerramenta::ok(format!(
            "dashboard salvo ({} bytes). Tarefa concluída.",
            html.len()
        )),
        Err(e) => ResultadoFerramenta::falha(format!("falha ao gravar o dashboard: {e}")),
    }
}

/// Validação mínima de boa-formação. Devolve a lista de problemas, se houver.
fn validar_html(html: &str) -> Result<(), Vec<String>> {
    let h = html.to_lowercase();
    let mut problemas = Vec::new();

    for tag in ["html", "head", "body"] {
        if !h.contains(&format!("<{tag}")) {
            problemas.push(format!("tag de abertura <{tag}> ausente"));
        }
        if !h.contains(&format!("</{tag}>")) {
            problemas.push(format!("tag de fechamento </{tag}> ausente"));
        }
    }

    if !contem_chartjs_cdn(&h) {
        problemas.push(
            "nenhum <script src=...> de CDN do Chart.js encontrado".to_string(),
        );
    }

    if problemas.is_empty() {
        Ok(())
    } else {
        Err(problemas)
    }
}

/// Heurística: existe um `<script>` e uma referência reconhecível ao Chart.js
/// (cobre jsdelivr `chart.js`, cdnjs `chart.umd`/`chart.min`, ou `chart@`).
fn contem_chartjs_cdn(html_lower: &str) -> bool {
    html_lower.contains("<script")
        && ["chart.js", "chart.umd", "chart.min", "chart@"]
            .iter()
            .any(|marca| html_lower.contains(marca))
}

// ----- Testes (não acessam rede) -----

#[cfg(test)]
mod testes {
    use super::*;

    const CSV: &str = "data,categoria,regiao,unidades,receita\n\
                       2024-01-01,Eletrônicos,Sudeste,120,15000.50\n\
                       2024-01-01,Vestuário,Sul,80,4200.00\n\
                       2024-02-01,Eletrônicos,Sudeste,150,18250.75\n";

    fn tipo_de<'a>(meta: &'a MetadadosTabela, nome: &str) -> &'a TipoColuna {
        &meta
            .colunas
            .iter()
            .find(|c| c.nome == nome)
            .expect("coluna existe")
            .tipo
    }

    /// Atalho de teste: do texto do CSV direto aos metadados (CSV + montagem).
    fn analisar_texto_csv(arquivo: &str, texto: &str) -> Result<MetadadosTabela, String> {
        let (nomes, colunas) = tabela_de_csv(texto)?;
        Ok(montar_metadados(arquivo, nomes, colunas))
    }

    #[test]
    fn infere_tipos_das_colunas() {
        let meta = analisar_texto_csv("memoria.csv", CSV).expect("parse ok");
        assert_eq!(meta.linhas, 3);
        assert_eq!(tipo_de(&meta, "data"), &TipoColuna::Data);
        assert_eq!(tipo_de(&meta, "categoria"), &TipoColuna::Categorica);
        assert_eq!(tipo_de(&meta, "regiao"), &TipoColuna::Categorica);
        assert_eq!(tipo_de(&meta, "unidades"), &TipoColuna::Numerica);
        assert_eq!(tipo_de(&meta, "receita"), &TipoColuna::Numerica);
    }

    #[test]
    fn expoe_cabecalho_e_amostra_de_dados() {
        let meta = analisar_texto_csv("memoria.csv", CSV).expect("parse ok");
        // O cabeçalho são os nomes das colunas, não dados.
        assert_eq!(meta.cabecalho, ["data", "categoria", "regiao", "unidades", "receita"]);
        // A amostra traz as linhas de DADOS reais (no máx. LINHAS_AMOSTRA), alinhadas.
        assert_eq!(meta.amostra.len(), 3);
        assert_eq!(meta.amostra[0], ["2024-01-01", "Eletrônicos", "Sudeste", "120", "15000.50"]);
        // O cabeçalho nunca vaza para dentro da amostra.
        assert!(!meta.amostra.contains(&meta.cabecalho));
    }

    #[test]
    fn descarta_colunas_sem_nome_ou_vazias() {
        // Coluna sem nome no cabeçalho e coluna nomeada porém toda vazia (padding
        // típico de planilha) devem sumir; as úteis permanecem.
        let csv = "categoria,,vazia,unidades\n\
                   A,lixo1,,10\n\
                   B,lixo2,,20\n";
        let meta = analisar_texto_csv("planilha.csv", csv).expect("parse ok");
        assert_eq!(meta.cabecalho, ["categoria", "unidades"]);
        assert_eq!(meta.colunas.len(), 2);
        assert_eq!(meta.amostra[0], ["A", "10"]);
    }

    #[test]
    fn gera_series_temporais_reais() {
        let meta = analisar_texto_csv("memoria.csv", CSV).expect("parse ok");
        // data × (unidades, receita) → duas séries.
        assert_eq!(meta.series_temporais.len(), 2);
        let unidades = meta
            .series_temporais
            .iter()
            .find(|s| s.coluna_valor == "unidades")
            .expect("série de unidades");
        // Duas datas distintas no CSV de teste (2024-01-01, 2024-02-01).
        assert_eq!(unidades.pontos.len(), 2);
        // 2024-01-01: 120 + 80 = 200 (soma agregada por data).
        assert_eq!(unidades.pontos[0].data, "2024-01-01");
        assert_eq!(unidades.pontos[0].valor, 200.0);
    }

    #[test]
    fn reconhece_datas() {
        assert_eq!(normalizar_data("2024-12-31").as_deref(), Some("2024-12-31"));
        // dd/mm/aaaa normaliza para ISO.
        assert_eq!(normalizar_data("31/12/2024").as_deref(), Some("2024-12-31"));
        assert_eq!(normalizar_data("1/2/2024").as_deref(), Some("2024-02-01"));
        assert_eq!(normalizar_data("Janeiro"), None);
    }

    #[test]
    fn normaliza_numeros_em_formato_financeiro() {
        assert_eq!(normalizar_numero("R$130"), Some(130.0));
        assert_eq!(normalizar_numero("R$ 16 406"), Some(16406.0)); // espaço como milhar
        assert_eq!(normalizar_numero("1.234,56"), Some(1234.56)); // BR
        assert_eq!(normalizar_numero("16.406"), Some(16406.0)); // ponto = milhar
        assert_eq!(normalizar_numero("16.40"), Some(16.40)); // ponto = decimal
        assert_eq!(normalizar_numero("-R$ 1.000,00"), Some(-1000.0));
        assert_eq!(normalizar_numero("1,5"), Some(1.5));
        assert_eq!(normalizar_numero("16/04/2024"), None); // data não é número
        assert_eq!(normalizar_numero("abc"), None);
        assert_eq!(normalizar_numero(""), None);
    }

    #[test]
    fn coluna_de_dinheiro_brl_vira_numerica() {
        let csv = "mes,valor\n\
                   01/2024,R$ 1.200,50\n\
                   02/2024,R$ 980,00\n\
                   03/2024,R$ 16 406\n";
        let meta = analisar_texto_csv("fin.csv", csv).expect("parse ok");
        assert_eq!(tipo_de(&meta, "valor"), &TipoColuna::Numerica);
    }

    #[test]
    fn detecta_planilha_por_extensao() {
        assert!(matches!(Formato::detectar("dados.xls"), Formato::Planilha));
        assert!(matches!(Formato::detectar("/tmp/Dados.XLSX"), Formato::Planilha));
        assert!(matches!(Formato::detectar("relatorio.ods"), Formato::Planilha));
        // CSV é o default — inclusive sem extensão.
        assert!(matches!(Formato::detectar("vendas.csv"), Formato::Csv));
        assert!(matches!(Formato::detectar("vendas.txt"), Formato::Csv));
        assert!(matches!(Formato::detectar("vendas"), Formato::Csv));
    }

    #[test]
    fn celulas_de_planilha_viram_texto() {
        use calamine::Data;
        assert_eq!(celula_para_texto(&Data::Empty), "");
        assert_eq!(celula_para_texto(&Data::String("  Sul ".into())), "Sul");
        assert_eq!(celula_para_texto(&Data::Int(120)), "120");
        // Excel guarda inteiros como float; não pode virar "120.0".
        assert_eq!(celula_para_texto(&Data::Float(120.0)), "120");
        assert_eq!(celula_para_texto(&Data::Float(15000.5)), "15000.5");
    }

    #[test]
    fn data_de_planilha_vira_iso() {
        use calamine::{Data, ExcelDateTime, ExcelDateTimeType};
        // Serial 45292 (sistema 1900) = 2024-01-01; deve sair como ISO,
        // para `normalizar_data`/`inferir_tipo` tratá-la como Data.
        let celula = Data::DateTime(ExcelDateTime::new(45292.0, ExcelDateTimeType::DateTime, false));
        let texto = celula_para_texto(&celula);
        assert_eq!(texto, "2024-01-01");
        assert_eq!(normalizar_data(&texto).as_deref(), Some("2024-01-01"));
    }

    #[test]
    fn html_sem_chartjs_e_rejeitado() {
        let html = "<html><head></head><body></body></html>";
        assert!(validar_html(html).is_err());
    }

    #[test]
    fn html_bem_formado_passa() {
        let html = "<html><head>\
            <script src=\"https://cdn.jsdelivr.net/npm/chart.js\"></script>\
            </head><body><canvas></canvas></body></html>";
        assert!(validar_html(html).is_ok());
    }
}
