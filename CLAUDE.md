# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

DashGen é um agente de IA (loop ReAct **escrito à mão**, sem framework e **sem SDK de
LLM**) que transforma um CSV cru em um dashboard HTML interativo (Chart.js via CDN). É
multi-provedor (Anthropic / OpenAI / Gemini) e tem duas interfaces sobre o mesmo núcleo: CLI
e GUI desktop (Tauri).

## Comandos

```bash
# Build / test do núcleo + CLI (NÃO exigem libs de sistema)
cargo build -p dashgen-core -p dashgen-cli
cargo test  -p dashgen-core
cargo test  -p dashgen-core nome_do_teste      # um único teste

# Rodar a CLI (default: vendas.csv)
cargo run -p dashgen-cli -- [caminho.csv]

# Rodar a GUI (exige as libs de sistema — ver abaixo)
cargo run -p dashgen-gui

# Instalar TODAS as dependências de sistema (Rust + WebKitGTK + keyring) de uma vez
bash scripts/setup.sh            # Linux/macOS
bash scripts/setup.sh --with-ant # idem + Anthropic CLI (login via browser)
./scripts/setup.ps1              # Windows (winget)
```

> **A GUI (`dashgen-gui`) não compila sem as libs do WebKitGTK** (`webkit2gtk-4.1`,
> `javascriptcoregtk-4.1`) no Linux. `cargo build --workspace` falhará num `*-sys` crate se
> elas faltarem — isso é pré-requisito de sistema, não erro de código. Rode `scripts/setup.sh`
> primeiro. macOS usa WKWebView do sistema; Windows usa WebView2.

Sempre validar mudanças com `cargo test -p dashgen-core` — o núcleo é puro (sem rede, sem
GUI) e cobre o parsing de CSV. Não há como compilar/rodar a GUI em ambientes sem WebKitGTK.

## Arquitetura

Workspace Cargo com três crates; **toda a lógica vive em `core`**, e CLI/GUI são camadas finas:

- **`core/`** (lib `dashgen_core`): o agente, independente de provedor **e** de interface.
  - `agente.rs` — o loop ReAct. Opera **só** em tipos neutros e reporta progresso por um
    callback `&mut (dyn FnMut(String) + Send)` (CLI imprime; GUI emite eventos). Devolve
    `Resultado { texto, dashboard: Option<PathBuf> }`.
  - `tipos.rs` — tipos **neutros** de conversa (`Mensagem`, `ChamadaFerramenta`,
    `ResultadoChamada`, `Passo`) + o trait **`ProvedorLLM`**. O loop nunca sabe qual provedor
    está falando.
  - `provedores/` — um módulo por API, cada um implementando `ProvedorLLM` via **raw HTTP**
    (`reqwest`), traduzindo o histórico neutro ⇄ o wire format do provedor:
    `anthropic.rs` (`/v1/messages`, content blocks `tool_use`/`tool_result`),
    `openai.rs` (`/v1/chat/completions`, `tool_calls` + msgs `role:"tool"`, `arguments` é
    string JSON), `gemini.rs` (`:generateContent`, `functionCall`/`functionResponse`,
    casamento por nome). `mod.rs` tem o enum `Provedor` (dispatch em runtime) + helpers HTTP/erro
    compartilhados.
  - `ferramentas.rs` — as duas tools (`analisar_dados`, `salvar_dashboard`). `analisar_dados`
    lê CSV (parse só com a `std`) **ou** planilha Excel/ODS (`.xls`/`.xlsx`/…, via `calamine`);
    os dois caminhos produzem a mesma tabela neutra `(nomes, colunas)` e daí a análise é única
    (`montar_metadados`). `Contexto { dir_saida }` define onde o dashboard é gravado.
  - `erro.rs` — enum `Erro` próprio (Display + std::error::Error à mão; **sem anyhow/thiserror**).
- **`cli/`** (bin `dashgen`): lê env/`.env`, monta `Provedor::da_env()`, grava no diretório atual.
- **`gui/`** (bin `dashgen-gui`): app **Tauri v2**, frontend **estático** (sem Node/bundler).
  Comandos em `gui/src/main.rs`; progresso via eventos `progresso`; chaves salvas no keychain
  do SO (`keyring`); dashboard salvo na pasta **Downloads** e aberto no navegador externo.

**Adicionar um 4º provedor** = implementar `ProvedorLLM` + um braço no enum `Provedor`. O loop
e as ferramentas não mudam. **Trocar de interface** = nova camada fina sobre `core`.

### Como o agente decide os gráficos (importante)

`analisar_dados` devolve **agregações reais e prontas para plotar** (`top_categorias`,
`histograma`, `series_temporais`, min/max/média) **+ `cabecalho` e `amostra`** (as primeiras
linhas de dados reais) para o agente distinguir cabeçalho de dados e ancorar os insights —
a amostra é para ENTENDER, não para plotar. Antes disso, `montar_metadados` chama
`limpar_tabela` (descarta colunas sem nome ou vazias) e a leitura de planilha pula linhas
em branco antes do cabeçalho — robustez contra o "padding" de `.xls`/`.xlsx` reais.
O system prompt (`agente.rs::SYSTEM_PROMPT`)
exige usar **somente** esses números — **nunca inventar dados** — e **um gráfico por relação**
(sem duplicar), além de uma seção de Insights. Regressões de qualidade do dashboard (dados
inventados, gráficos duplicados, "sem sentido") quase sempre se resolvem **fortalecendo o
analisar_dados (mais agregações reais) e/ou o prompt**, não mexendo na renderização.

O parsing de CSV é tolerante a **formato financeiro/locale** (`normalizar_numero` aceita `R$`,
milhar com ponto/espaço, vírgula decimal; `normalizar_data` aceita ISO e `dd/mm/aaaa`). Datas
são normalizadas para ISO para ordenar/plotar.

## Restrições do projeto

- **Núcleo (`core`) com dependências mínimas**: `reqwest`, `serde`, `serde_json`, `tokio` +
  `calamine` (leitura de planilhas `.xls`/`.xlsx`/`.ods`, com feature `dates`). O `calamine`
  é a única forma limpa de ler o formato binário legado `.xls` — parseá-lo à mão fugiria do
  "clean code". **Sem SDK de LLM e sem framework de agente** — falar com as APIs por **raw
  HTTP**. O peso de GUI (Tauri, keyring) fica **isolado no crate `gui`**; não traga essas deps
  para `core`.
- **Edition `2024`** (o toolchain rejeita valores como `2026`).
- Modelos padrão por provedor: Anthropic `claude-sonnet-4-6`, OpenAI `gpt-4o`, Gemini
  `gemini-2.5-flash` (sobrescrevíveis via `DASHGEN_MODELO`).
- Login via browser só existe na Anthropic (delegado à CLI `ant`); OpenAI/Gemini são por chave.
