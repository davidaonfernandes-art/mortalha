# Mortalha

**Mortalha** é um jogo de aventura e sobrevivência 2D em pixel art, inspirado em Terraria: cave, construa, forje, converse com NPCs e desça até o Inferno. O projeto é feito em **Rust + Lua** e publicado inteiro aqui no GitHub — o launcher baixa e instala cada atualização diretamente das *Releases* deste repositório.

> **Estado atual:** o **Mortalha Launcher 0.1.1** e o jogo **Mortalha 0.2.0** estão publicados. O launcher baixa, verifica e instala o jogo direto das releases `v0.x.0` deste repositório.

| Início | Novidades | Configurações |
| --- | --- | --- |
| ![Início](docs/screenshots/inicio.png) | ![Novidades](docs/screenshots/novidades.png) | ![Configurações](docs/screenshots/configuracoes.png) |

| Baixando uma atualização | Pronto para jogar |
| --- | --- |
| ![Atualizando](docs/screenshots/atualizando.png) | ![Pronto para jogar](docs/screenshots/pronto-para-jogar.png) |

## O jogo — Mortalha 0.2.0

![Mundo](docs/screenshots/jogo-mundo.png)

Mortalha é um jogo 2D de mineração, construção e sobrevivência em pixel art, com mundo gerado por semente. Você já pode:

- **Explorar** um mundo de 1000 x 480 blocos com floresta, deserto, neve, cavernas, minérios, água, lava e o **Inferno** no subsolo (com torres de obsidiana, baús e demônios).
- **Blocos pequenos, no estilo Terraria**: o personagem tem cerca de 1,2 x 2,6 blocos de altura, então a tela mostra uns 51 x 32 blocos e as construções, cavernas e árvores ficam na proporção do Terraria.
- **Árvores de verdade**: o tronco **não é sólido** — dá para passar na frente das árvores sem quebrar nada. Cavar a base do tronco derruba a árvore inteira (todos os troncos viram madeira e a copa de folhas some). O bloco de madeira colocado pelo jogador continua sólido, como no Terraria.
- **Mineração e construção** bloco a bloco, com tochas que iluminam cavernas e um sistema de luz por tiles (céu, tochas e lava).
- **Inventário e criação**: 44 itens, 21 receitas e estações (bancada de trabalho, fornalha e bigorna) — picaretas, espadas, armaduras, poções, tochas, blocos e mais.
- **NPCs** com moradia e diálogo: o **Guia** aparece desde o início; o **Mercador** e o **Ferreiro** se mudam para a vila quando certas condições são atingidas.
- **Corações de vida** que aumentam a vida máxima (até 400), baús espalhados pelo mundo, slimes, zumbis, morcegos e demônios.
- **Ciclo de dia e noite**, morte com renascimento na vila e **salvamento** local (F5 ou automático ao sair; retome pelo menu principal).

| Inventário e criação | Diálogo com NPC |
| --- | --- |
| ![Inventário](docs/screenshots/jogo-inventario.png) | ![Diálogo](docs/screenshots/jogo-dialogo.png) |

| Caverna | Inferno |
| --- | --- |
| ![Caverna](docs/screenshots/jogo-caverna.png) | ![Inferno](docs/screenshots/jogo-inferno.png) |

### Controles

| Ação | Tecla |
| --- | --- |
| Andar | `A` / `D` ou setas |
| Pular / descer | `Espaço` (ou `W` / seta cima) / `S` ou seta baixo |
| Minerar, atacar ou usar item | Mouse esquerdo (ou clique no atalho) |
| Colocar bloco ou tocha | Mouse direito |
| Selecionar item do atalho | `1`–`0` ou roda do mouse |
| Inventário e criação | `I` ou `Tab` |
| Conversar / abrir baú / avançar diálogo | `E` |
| Salvar rapidamente | `F5` |
| Pausar / fechar janela | `Esc` |

O jogo é um executável único (dados do jogo em Lua e arte pixel art procedural embutidos no binário); não precisa instalar nada além dele. O save fica em `~/.local/share/mortalha/save/world.json.gz` (ou em `$MORTALHA_SAVE_DIR`, se definido). Saves da 0.1.x (mundo menor) não são compatíveis com a 0.2.0: na primeira vez que o jogo abre, o save antigo é guardado como `world-antigo.json.gz` e é só começar um mundo novo.

```bash
mortalha                    # abre o jogo pela interface do launcher
mortalha --version | --help
mortalha --capture <pasta>  # gera capturas automáticas das telas e sai
mortalha --seed <n>         # semente usada no modo de captura (padrão: 2024)
mortalha --save-dir <pasta> # pasta de saves alternativa
```

## Baixar e instalar o launcher (Linux x64)

Opção 1 — pelo terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/davidaonfernandes-art/mortalha/main/install.sh | bash
```

O binário vai para `~/.local/bin/mortalha-launcher` (veja abaixo como colocar essa pasta no `PATH`) e o instalador cria sozinho o atalho **Mortalha Launcher** no menu de aplicativos e na área de trabalho.

Opção 2 — manual: baixe o arquivo `mortalha-launcher-linux-x64` na página de releases, torne-o executável e rode:

```bash
chmod +x mortalha-launcher-linux-x64
./mortalha-launcher-linux-x64
```

Requisitos no Linux: bibliotecas gráficas X11 ou Wayland + OpenGL (padrão na maioria das distribuições com ambiente gráfico).

## O que o launcher faz

- **Baixa, verifica e instala** a versão mais recente do jogo publicada nas Releases (SHA-256 do pacote + de cada arquivo do `manifest.json`).
- **Inicia o jogo** com um clique e mostra o progresso da saída nos registros.
- **Se atualiza sozinho** quando uma release traz um launcher mais novo.
- **Novidades**: mostra as notas de cada versão em seções (Novidades, Correções...).
- **Configurações**: idioma (Português BR / English), verificar ao abrir, minimizar ao jogar e argumentos extras do jogo.
- **Registros**: logs do launcher e do jogo, com copiar/abrir pasta/limpar.
- **Funciona offline**: se o GitHub estiver fora do ar, usa a última verificação guardada em cache e deixa jogar a versão instalada.

### Linha de comando

O mesmo executável tem modos sem interface gráfica (útil para automação e diagnóstico):

```text
mortalha-launcher              Abre a interface gráfica
mortalha-launcher --check      Verifica atualizações e mostra o resumo
mortalha-launcher --update     Baixa e instala a versão mais recente
mortalha-launcher --play       Inicia o jogo instalado
mortalha-launcher --status     Mostra versões, pastas e última verificação
mortalha-launcher --lua-test   Testa a lógica Lua embutida
mortalha-launcher --capture <pasta> [--capture-update]   Salva capturas de todas as telas
mortalha-launcher --version | --help
```

Opções: `--home <pasta>`, `--repo <dono/repo>`, `--api-base <url>`. Variáveis de ambiente equivalentes: `MORTALHA_HOME`, `MORTALHA_REPO`, `MORTALHA_API_BASE`, `GITHUB_TOKEN`.

### Onde ficam as coisas (Linux)

| Pasta | Conteúdo |
| --- | --- |
| `~/.config/mortalha/` | preferências (`settings.json`) |
| `~/.local/share/mortalha/versions/<versão>/` | versões do jogo instaladas |
| `~/.local/share/mortalha/logs/` | `launcher.log`, `game.log` |
| `~/.cache/mortalha/` | downloads, cache da última verificação e atualização do launcher |

## Como as atualizações funcionam

Cada release do jogo (`v0.1.0`, `v0.2.0`, ...) publica estes arquivos:

| Arquivo | Para que serve |
| --- | --- |
| `mortalha-linux-x64.tar.gz` | pacote do jogo (executável `mortalha` + Lua + assets) |
| `manifest.json` | versão, executável, argumentos, **sha256 de cada arquivo** e informações do launcher (`launcher: {version, asset, sha256}`) |
| `mortalha-launcher-linux-x64` | binário do launcher (permite a auto-atualização do launcher) |

O launcher consulta `GET /repos/davidaonfernandes-art/mortalha/releases`, normaliza tudo pela lógica em Lua (`launcher/lua/launcher.lua`), baixa o pacote da versão mais recente compatível com a plataforma, confere o hash, extrai em `versions/<versão>/`, verifica cada arquivo contra o `manifest.json` e só então troca a versão ativa.

Releases só do launcher usam a tag `launcher-v<versão>` (ex.: `launcher-v0.1.0`) e contêm apenas o binário do launcher — o launcher ignora essas releases ao procurar versões do jogo.

## Estrutura do repositório

```text
launcher/                 Mortalha Launcher (Rust + Lua)
  Cargo.toml, Cargo.lock
  lua/config.lua          configuração embutida (repositório, nomes dos assets)
  lua/launcher.lua        toda a lógica: textos PT/EN, versões, decisão do botão, notas...
  lua/tests/              36 testes da lógica Lua
  src/main.rs, cli.rs     entrada e modos de linha de comando
  src/app.rs, views.rs    interface (egui/eframe), telas, captura automática
  src/lua_engine.rs       ponte Rust <-> Lua (mlua, Lua 5.4 embutido)
  src/github.rs           cliente da API de releases
  src/updater.rs          download, verificação, extração, instalação e auto-atualização
  src/game.rs             execução do jogo com logs e argumentos
  src/service.rs          verificação compartilhada + cache offline
  src/settings.rs, paths.rs, model.rs, util.rs, theme.rs, icons.rs
  assets/fonts, assets/art, assets/licenses
game/                     Mortalha (Rust + Lua)
  Cargo.toml, Cargo.lock
  lua/data.lua            configuração, 44 itens, 21 receitas, 4 NPCs e textos
  src/main.rs             linha de comando, loop do app, captura automática
  src/game.rs             simulação: jogador, física, NPCs, inimigos, criação
  src/world.rs            geração do mundo (biomas, cavernas, minérios, árvores, Inferno) e luz
  src/inventory.rs        inventário, pilhas e receitas
  src/data.rs             carrega o data.lua via mlua
  src/sprites.rs          arte pixel art procedural (tiles, personagens, itens) e atlas
  src/render.rs           céu, tiles, luz, partículas, jogador, inimigos
  src/ui.rs               menu, HUD, inventário/criação, diálogo, pausa
  src/save.rs             save em gzip (RLE dos tiles + JSON)
  src/theme.rs            fontes e paleta
  assets/fonts, assets/licenses
tools/
  publish.sh              publica releases no GitHub (launcher ou jogo)
  gh_release.py           criador de releases/assets via API do GitHub
  make_fake_release.py    gera um "GitHub Releases" falso para testes locais
  mock_github.py          servidor local que imita a API de releases
  gen_art.py              gera a arte do launcher (capa e ícone)
docs/screenshots/         capturas das telas
install.sh                instalador do launcher (baixa da última release)
```

## Compilar e testar

```bash
cd launcher
cargo build --release        # binário em target/release/mortalha-launcher
cargo test                   # testes de Rust e Lua embutido
lua lua/tests/test_launcher.lua   # testes da lógica Lua (precisa de lua 5.4+)
./target/release/mortalha-launcher --lua-test
```

Testes do jogo:

```bash
cd game
cargo test                   # 19 testes: dados, mundo, inventário, jogo, save, sprites
cargo build --release        # binário em target/release/mortalha
```

### Testes de ponta a ponta sem tocar no GitHub

```bash
python3 tools/make_fake_release.py --out /tmp/mockgh --port 8099 \
  --launcher-bin launcher/target/release/mortalha-launcher
python3 tools/mock_github.py --dir /tmp/mockgh --port 8099 &

MORTALHA_HOME=/tmp/mhome MORTALHA_API_BASE=http://127.0.0.1:8099 MORTALHA_REPO=dono/mortalha \
  launcher/target/release/mortalha-launcher --update
# idem para --check, --status, --play e --capture <pasta> [--capture-update]
```

## Publicar uma nova versão

Pré-requisito: um token do GitHub com permissão **Contents: Read and write** neste repositório, salvo em `~/.config/mortalha/github_token` (ou na variável `GITHUB_TOKEN`).

```bash
tools/publish.sh check                         # confere repo, versão e token
tools/publish.sh launcher                      # publica launcher-v<versão>
tools/publish.sh game <pasta-do-jogo> <versão> --title "Mortalha 0.1.0" --notes notas.md
```

O comando `game` compila o launcher, empacota `<pasta-do-jogo>` (que precisa conter o executável `mortalha`), gera o `manifest.json` com os hashes e envia tudo como uma nova release `v<versão>`. Para lançar uma atualização, basta aumentar a versão — quem já tem o launcher recebe o aviso e instala com um clique.

## Roteiro do jogo

Já nesta versão (0.1.0):

- [x] Geração de mundo por semente: superfície, floresta, deserto, neve, cavernas, minérios e **Inferno**
- [x] Blocos pequenos e árvores não sólidas no estilo Terraria (0.2.0)
- [x] Mineração e construção bloco a bloco, tochas e iluminação
- [x] **Inventário** e baús, **criação** de itens (bancada, fornalha, bigorna)
- [x] **NPCs** com moradia e diálogo
- [x] Combate corpo a corpo (espadas) e inimigos (slimes, zumbis, morcegos, demônios)
- [x] **Corações de vida** que aumentam a vida máxima (até 400)
- [x] Gráficos em pixel art, ciclo de dia/noite e salvamento local

Próximas etapas:

- [ ] Armas à distância (arco e flecha) e magias; chefes
- [ ] Mais NPCs, móveis e moradias construíveis
- [ ] Clima, sons e música
- [ ] Andares mais profundos e progressão pós-Inferno

Acompanhe as releases para ver cada etapa.

## Licença e créditos

Código sob licença MIT (veja `LICENSE`). Fontes embutidas: Cinzel, Inter e Pixelify Sans, cada uma sob SIL Open Font License (textos em `launcher/assets/licenses/`).
