// Frontend do DashGen. Sem framework/bundler: usa os globais do Tauri
// (habilitados por `withGlobalTauri` no tauri.conf.json).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const dialog = window.__TAURI__.dialog;

const el = (id) => document.getElementById(id);

// ----- i18n -----
const I18N = {
  "pt-br": {
    sub: "CSV/planilha → dashboard HTML, via agente de IA.",
    provedor_label: "Provedor",
    usar_browser: "Entrar pelo navegador (Anthropic, via <code>ant auth login</code>)",
    login_btn: "Entrar no navegador…",
    chave_label: "Chave de API",
    chave_hint: "(em branco = usar a salva / ambiente / .env)",
    chave_ph: "cole a chave, ou deixe em branco",
    salvar_label: "Salvar a chave com segurança (keychain do sistema)",
    chave_salva: "✓ chave salva para este provedor",
    remover: "Remover",
    modelo_label: "Modelo (opcional)",
    modelo_ph: "padrão do provedor",
    csv_label: "Arquivo de dados",
    csv_ph: "nenhum arquivo escolhido",
    filtro_dados: "Dados (CSV ou planilha)",
    escolher: "Escolher…",
    gerar: "Gerar dashboard",
    gerando: "Gerando…",
    resultado_titulo: "Dashboard gerado",
    abrir: "Abrir no navegador",
    iniciando: "Iniciando…",
    salvo_em: "Salvo em: ",
    escolha_csv: "Escolha um arquivo CSV ou planilha.",
    login_verificando: "verificando…",
    login_logado: "✓ já logado",
    login_nao: "não logado — clique para entrar",
    login_abrindo: "abrindo o navegador…",
    dica_browser: "Login via navegador (Anthropic) — sem chave de API.",
    dica_detectada: "Credencial detectada no ambiente — pode deixar a chave em branco.",
    dica_padrao: "Cole a chave, ou defina a variável de ambiente do provedor.",
    salvar_erro: "não consegui salvar a chave: ",
  },
  en: {
    sub: "CSV/spreadsheet → HTML dashboard, via an AI agent.",
    provedor_label: "Provider",
    usar_browser: "Sign in via browser (Anthropic, via <code>ant auth login</code>)",
    login_btn: "Sign in via browser…",
    chave_label: "API key",
    chave_hint: "(blank = use the saved / environment / .env one)",
    chave_ph: "paste the key, or leave blank",
    salvar_label: "Save the key securely (system keychain)",
    chave_salva: "✓ key saved for this provider",
    remover: "Remove",
    modelo_label: "Model (optional)",
    modelo_ph: "provider default",
    csv_label: "Data file",
    csv_ph: "no file selected",
    filtro_dados: "Data (CSV or spreadsheet)",
    escolher: "Choose…",
    gerar: "Generate dashboard",
    gerando: "Generating…",
    resultado_titulo: "Dashboard generated",
    abrir: "Open in browser",
    iniciando: "Starting…",
    salvo_em: "Saved to: ",
    escolha_csv: "Choose a CSV or spreadsheet file.",
    login_verificando: "checking…",
    login_logado: "✓ already signed in",
    login_nao: "not signed in — click to sign in",
    login_abrindo: "opening the browser…",
    dica_browser: "Browser login (Anthropic) — no API key.",
    dica_detectada: "Credential detected in the environment — you can leave the key blank.",
    dica_padrao: "Paste the key, or set the provider's environment variable.",
    salvar_erro: "couldn't save the key: ",
  },
};

let idioma = localStorage.getItem("dashgen_idioma") || "pt-br";
const t = (k) => (I18N[idioma] && I18N[idioma][k]) || k;

function aplicarIdioma() {
  document.documentElement.lang = idioma;
  document.querySelectorAll("[data-i18n]").forEach((node) => {
    node.innerHTML = t(node.dataset.i18n); // strings são constantes confiáveis
  });
  document.querySelectorAll("[data-i18n-ph]").forEach((node) => {
    node.placeholder = t(node.dataset.i18nPh);
  });
  seletorIdioma.value = idioma;
  // Re-renderiza os textos dinâmicos no novo idioma.
  atualizarUI();
}

// ----- Elementos -----
const seletorIdioma = el("idioma");
const provedor = el("provedor");
const campoBrowser = el("campo-browser");
const usarBrowser = el("usar-browser");
const blocoLogin = el("bloco-login");
const botaoLogin = el("login");
const loginStatus = el("login-status");
const campoChave = el("campo-chave");
const chave = el("chave");
const campoSalvar = el("campo-salvar");
const salvar = el("salvar");
const blocoSalva = el("bloco-salva");
const botaoRemover = el("remover");
const modelo = el("modelo");
const csv = el("csv");
const botaoEscolher = el("escolher");
const botaoGerar = el("gerar");
const dica = el("dica");
const erro = el("erro");
const progresso = el("progresso");
const status = el("status");
const secaoResultado = el("secao-resultado");
const textoFinal = el("texto-final");
const caminhoSalvo = el("caminho-salvo");
const botaoAbrir = el("abrir");

let ultimoCaminho = "";
let detectado = { anthropic: false, openai: false, gemini: false };

seletorIdioma.addEventListener("change", () => {
  idioma = seletorIdioma.value;
  localStorage.setItem("dashgen_idioma", idioma);
  aplicarIdioma();
});

botaoAbrir.addEventListener("click", () => {
  if (ultimoCaminho) invoke("abrir_no_navegador", { caminho: ultimoCaminho });
});

function atualizarDica() {
  const p = provedor.value;
  if (usarBrowser.checked) dica.textContent = t("dica_browser");
  else if (detectado[p]) dica.textContent = t("dica_detectada");
  else dica.textContent = t("dica_padrao");
}

function atualizarUI() {
  const ehAnthropic = provedor.value === "anthropic";
  campoBrowser.classList.toggle("oculto", !ehAnthropic);
  if (!ehAnthropic) usarBrowser.checked = false;

  const browser = usarBrowser.checked;
  campoChave.classList.toggle("oculto", browser);
  campoSalvar.classList.toggle("oculto", browser);
  blocoLogin.classList.toggle("oculto", !browser);

  atualizarDica();
  if (browser) verificarLogin();
  atualizarSalva();
}

async function atualizarSalva() {
  if (usarBrowser.checked) {
    blocoSalva.classList.add("oculto");
    return;
  }
  try {
    const temSalva = await invoke("tem_chave_salva", { provedor: provedor.value });
    blocoSalva.classList.toggle("oculto", !temSalva);
  } catch (_) {
    blocoSalva.classList.add("oculto");
  }
}

async function verificarLogin() {
  loginStatus.textContent = t("login_verificando");
  try {
    const ok = await invoke("login_status");
    loginStatus.textContent = ok ? t("login_logado") : t("login_nao");
  } catch (_) {
    loginStatus.textContent = "";
  }
}

provedor.addEventListener("change", atualizarUI);
usarBrowser.addEventListener("change", atualizarUI);

botaoLogin.addEventListener("click", async () => {
  loginStatus.textContent = t("login_abrindo");
  try {
    await invoke("login_browser");
  } catch (e) {
    mostrarErro(typeof e === "string" ? e : JSON.stringify(e));
  }
  verificarLogin();
});

botaoRemover.addEventListener("click", async () => {
  try {
    await invoke("apagar_chave", { provedor: provedor.value });
  } catch (e) {
    mostrarErro(typeof e === "string" ? e : JSON.stringify(e));
  }
  atualizarSalva();
});

async function detectar() {
  try {
    detectado = await invoke("status_credenciais");
    const primeiro = ["anthropic", "openai", "gemini"].find((p) => detectado[p]);
    if (primeiro) provedor.value = primeiro;
  } catch (_) {
    // segue com os defaults.
  }
  atualizarUI();
}

botaoEscolher.addEventListener("click", async () => {
  const escolhido = await dialog.open({
    multiple: false,
    filters: [
      {
        name: t("filtro_dados"),
        extensions: ["csv", "xls", "xlsx", "xlsm", "xlsb", "ods"],
      },
    ],
  });
  if (typeof escolhido === "string") csv.value = escolhido;
});

// Progresso ao vivo: a barra fica animada; o status mostra a etapa atual.
listen("progresso", (evento) => {
  status.textContent = String(evento.payload).replace(/^·\s*/, "");
});

function mostrarErro(msg) {
  erro.textContent = msg;
  erro.classList.remove("oculto");
}

botaoGerar.addEventListener("click", async () => {
  erro.classList.add("oculto");
  secaoResultado.classList.add("oculto");

  if (!csv.value) {
    mostrarErro(t("escolha_csv"));
    return;
  }

  let credencial;
  if (usarBrowser.checked) {
    credencial = { tipo: "navegador" };
  } else if (chave.value.trim()) {
    if (salvar.checked) {
      try {
        await invoke("salvar_chave", { provedor: provedor.value, valor: chave.value });
      } catch (e) {
        mostrarErro(t("salvar_erro") + (typeof e === "string" ? e : JSON.stringify(e)));
      }
    }
    credencial = { tipo: "api_key", valor: chave.value };
  } else {
    credencial = { tipo: "ambiente" };
  }

  botaoGerar.disabled = true;
  botaoGerar.textContent = t("gerando");
  status.textContent = t("iniciando");
  progresso.classList.remove("oculto");
  try {
    const saida = await invoke("gerar", {
      cfg: {
        provedor: provedor.value,
        credencial,
        modelo: modelo.value || null,
        caminho_csv: csv.value,
        idioma,
      },
    });
    textoFinal.textContent = saida.texto;
    ultimoCaminho = saida.caminho;
    caminhoSalvo.textContent = t("salvo_em") + saida.caminho;
    secaoResultado.classList.remove("oculto");
    atualizarSalva();
  } catch (e) {
    mostrarErro(typeof e === "string" ? e : JSON.stringify(e));
  } finally {
    progresso.classList.add("oculto");
    botaoGerar.disabled = false;
    botaoGerar.textContent = t("gerar");
  }
});

aplicarIdioma(); // aplica idioma salvo (chama atualizarUI internamente)
detectar();
