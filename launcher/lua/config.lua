-- Mortalha Launcher — configuração do projeto.
-- Este arquivo é embutido no binário do launcher.
-- Normalmente você NÃO precisa editá-lo: o repositório pode ser trocado
-- pelas variáveis de ambiente MORTALHA_REPO e MORTALHA_API_BASE.
return {
  app = {
    name = "Mortalha Launcher",
    game = "Mortalha",
    -- Repositório no GitHub de onde vêm as atualizações (dono/repositório).
    repo = "davidaonfernandes-art/mortalha",
    -- Endereço da API do GitHub. Só mude se souber o que está fazendo.
    api_base = "https://api.github.com",
    default_language = "pt-BR",
    languages = { "pt-BR", "en" },
  },
  -- Nomes dos arquivos publicados em cada GitHub Release.
  assets = {
    -- Pacote do jogo por plataforma (contém o executável + scripts Lua + assets).
    game = {
      linux_x64 = "mortalha-linux-x64.tar.gz",
      windows_x64 = "mortalha-windows-x64.zip",
    },
    -- Manifesto com versões e hashes dos arquivos (sha256).
    manifest = "manifest.json",
    -- Binário do próprio launcher (opcional em cada release, usado na auto-atualização).
    launcher = {
      linux_x64 = "mortalha-launcher-linux-x64",
      windows_x64 = "mortalha-launcher-windows-x64.exe",
    },
  },
  limits = {
    extra_args = 500,
    log_lines = 800,
  },
}
