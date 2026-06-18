#!/usr/bin/env bash
#
# DashGen — instala TODAS as dependências de sistema necessárias para compilar e
# rodar o projeto (inclusive a GUI Tauri), de uma vez, sem tentativa e erro.
#
# Uso:
#   bash scripts/setup.sh             # Rust + libs de sistema
#   bash scripts/setup.sh --with-ant  # também instala a Anthropic CLI (login via browser)
#
# É idempotente: rodar de novo não quebra nada.

set -euo pipefail

WITH_ANT=0
for arg in "$@"; do
  case "$arg" in
    --with-ant) WITH_ANT=1 ;;
    -h | --help)
      echo "uso: bash scripts/setup.sh [--with-ant]"
      exit 0
      ;;
    *)
      echo "argumento desconhecido: $arg" >&2
      exit 1
      ;;
  esac
done

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
aviso() { printf '\033[1;33maviso:\033[0m %s\n' "$*" >&2; }
erro() { printf '\033[1;31merro:\033[0m %s\n' "$*" >&2; }

# Usa sudo só se não for root e o sudo existir.
SUDO=""
if [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null 2>&1; then
  SUDO="sudo"
fi

instalar_rust() {
  if command -v cargo >/dev/null 2>&1; then
    info "Rust já instalado ($(cargo --version))."
    return
  fi
  info "Instalando Rust via rustup…"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
}

instalar_linux() {
  # /etc/os-release define ID e ID_LIKE.
  # shellcheck disable=SC1091
  . /etc/os-release 2>/dev/null || true
  local marca="${ID:-} ${ID_LIKE:-}"

  case "$marca" in
    *arch* | *manjaro*)
      info "Detectado Arch/Manjaro (pacman)."
      $SUDO pacman -S --needed --noconfirm \
        base-devel curl wget file openssl pkgconf \
        webkit2gtk-4.1 gtk3 libsoup3 librsvg gnome-keyring
      ;;
    *debian* | *ubuntu* | *mint*)
      info "Detectado Debian/Ubuntu (apt)."
      $SUDO apt-get update
      $SUDO apt-get install -y \
        build-essential curl wget file pkg-config libssl-dev \
        libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev gnome-keyring
      ;;
    *fedora* | *rhel* | *centos*)
      info "Detectado Fedora/RHEL (dnf)."
      $SUDO dnf install -y \
        @development-tools curl wget file openssl-devel \
        webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel gnome-keyring
      ;;
    *suse*)
      info "Detectado openSUSE (zypper)."
      $SUDO zypper install -y -t pattern devel_basis || true
      $SUDO zypper install -y \
        curl wget file libopenssl-devel \
        webkit2gtk3-soup3-devel gtk3-devel librsvg-devel gnome-keyring
      ;;
    *)
      erro "distro não reconhecida ('$marca')."
      aviso "Instale manualmente: ferramentas de build, webkit2gtk-4.1, gtk3, libsoup3, librsvg, openssl, pkg-config."
      return 1
      ;;
  esac
}

instalar_macos() {
  if xcode-select -p >/dev/null 2>&1; then
    info "Command Line Tools do Xcode já presentes."
  else
    info "Instalando as Command Line Tools do Xcode…"
    xcode-select --install || true
    aviso "Conclua a instalação na janela que abriu e rode o script novamente."
  fi
  # macOS usa o WKWebView do sistema — não há libs extras para o Tauri.
}

instalar_ant() {
  if command -v ant >/dev/null 2>&1; then
    info "Anthropic CLI (ant) já instalada."
    return
  fi
  info "Instalando a Anthropic CLI (ant) para login via browser…"

  # 1) Caminho preferido no Linux/macOS: binário oficial do GitHub (sem go).
  local os arch ver url
  os="$(uname -s | tr '[:upper:]' '[:lower:]')"
  arch="$(uname -m | sed -e 's/x86_64/amd64/' -e 's/aarch64/arm64/')"
  ver="$(curl -fsSL https://api.github.com/repos/anthropics/anthropic-cli/releases/latest 2>/dev/null \
    | grep -m1 '"tag_name"' | sed -E 's/.*"v?([^"]+)".*/\1/')" || true

  if [ -n "${ver:-}" ]; then
    url="https://github.com/anthropics/anthropic-cli/releases/download/v${ver}/ant_${ver}_${os}_${arch}.tar.gz"
    info "Baixando ant v${ver} ($os/$arch)…"
    if curl -fsSL "$url" | $SUDO tar -xz -C /usr/local/bin ant 2>/dev/null; then
      $SUDO chmod +x /usr/local/bin/ant 2>/dev/null || true
      [ "$os" = "darwin" ] && $SUDO xattr -d com.apple.quarantine /usr/local/bin/ant 2>/dev/null || true
      info "ant instalado em /usr/local/bin/ant."
      return
    fi
    aviso "download do binário falhou; tentando alternativas."
  fi

  # 2) Fallbacks.
  if command -v brew >/dev/null 2>&1; then
    info "Tentando via Homebrew…"
    brew install anthropics/tap/ant && return || true
  fi
  if command -v go >/dev/null 2>&1; then
    info "Tentando via go install…"
    if go install github.com/anthropics/anthropic-cli/cmd/ant@latest; then
      aviso "ant instalado em \$(go env GOPATH)/bin — garanta que esse diretório está no PATH."
      return
    fi
  fi

  aviso "não consegui instalar o ant automaticamente."
  aviso "Baixe manualmente em https://github.com/anthropics/anthropic-cli/releases"
  aviso "Ou pule o browser login e use uma chave de API na janela."
}

verificar() {
  if [ "$(uname -s)" = "Linux" ]; then
    if pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
      info "OK: webkit2gtk-4.1 encontrado pelo pkg-config."
    else
      erro "webkit2gtk-4.1 ainda não foi encontrado — revise a instalação acima."
      exit 1
    fi
  fi
}

main() {
  instalar_rust
  case "$(uname -s)" in
    Linux) instalar_linux ;;
    Darwin) instalar_macos ;;
    *)
      erro "SO não suportado por este script: $(uname -s). No Windows use scripts/setup.ps1."
      exit 1
      ;;
  esac
  if [ "$WITH_ANT" -eq 1 ]; then
    instalar_ant
  fi
  verificar
  info "Pronto! Agora rode:"
  info "  cargo run -p dashgen-gui    # interface gráfica"
  info "  cargo run -p dashgen-cli    # linha de comando"
}

main
