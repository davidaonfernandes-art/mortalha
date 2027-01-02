# Mortalha

**Mortalha** é um jogo de aventura e sobrevivência 2D em pixel art, inspirado em Terraria: cave, construa, forje, converse com NPCs e desça até o Inferno. O projeto é feito em **Rust + Lua** e publicado inteiro aqui no GitHub — o launcher baixa e instala cada atualização diretamente das *Releases* deste repositório.

> **Estado atual:** o **Mortalha Launcher 0.2.0** e o jogo **Mortalha 0.3.15** estão publicados para **Linux x64 e Windows x64**. O launcher baixa, verifica e instala o jogo direto das releases `v0.x.0` deste repositório.

| Início | Novidades | Configurações |
| --- | --- | --- |
| ![Início](docs/screenshots/inicio.png) | ![Novidades](docs/screenshots/novidades.png) | ![Configurações](docs/screenshots/configuracoes.png) |

| Baixando uma atualização | Pronto para jogar |
| --- | --- |
| ![Atualizando](docs/screenshots/atualizando.png) | ![Pronto para jogar](docs/screenshots/pronto-para-jogar.png) |

## O jogo — Mortalha 0.3.15

![Mundo](docs/screenshots/jogo-mundo.png)

Mortalha é um jogo 2D de mineração, construção e sobrevivência em pixel art, com mundo gerado por semente. Você já pode:

- **Explorar um mundo gigante**: 6000 x 480 blocos (6x mais largo que antes), com floresta, deserto, neve, cavernas, minérios, água, lava e o **Inferno** no subsolo (com torres de obsidiana, baús e demônios). Mundos salvos das versões anteriores (1000 x 480) são encaixados automaticamente no centro do mapa maior, com jogador, baús e NPCs deslocados junto.
- **Água de verdade por quantidade (0.3.15)**: cada bloco agora guarda uma quantidade de água (preenchimento parcial) e a simulação física roda em passos fixos: a água **cai em espaços vazios**, forma **cascatas contínuas**, **escapa e se espalha** para os lados quando encontra o piso, **equaliza os níveis** entre blocos vizinhos, **enche depressões e poças** até assentar e **respeita paredes, blocos, tochas e lava** — sem atravessar sólidos, sem sumir e sem se multiplicar. Minerar um bloco ao lado de um reservatório abre caminho para a água escoar; construir blocos contém ou redireciona o fluxo. A renderização desenha a superfície na altura proporcional ao preenchimento, com ondas sutis, brilhos, bordas discretas, transição suave entre tiles e cascatas animadas, e a iluminação subterrânea continua valendo sobre a água. A simulação usa uma fila de **células ativas** (só a água perto do jogador e a que acabou de mudar é atualizada, com limite de células por passo), então grandes reservatórios não pesam no FPS. Os saves guardam a quantidade exata de cada bloco e a simulação continua de onde parou; saves antigos (sem quantidades) continuam carregando. A lava permanece estática nesta versão.
- **Cavernas orgânicas em três escalas (0.3.14)**: o subsolo foi reformulado por completo: **micro** (rugosidade fina nas paredes), **média** (túneis sinuosos, ramificações, corredores, poços e bolsões) e **macro** (grandes salões e sistemas subterrâneos) geram formas arredondadas e irregulares, sem salas retangulares nem escadas artificiais. Há entradas naturais na superfície, variação por profundidade e bioma (deserto mais aberto, neve mais fechada), conectividade garantida entre os sistemas e preservação de áreas sólidas para minerar e construir. Minérios, água, baús e cristais continuam distribuídos pelo novo relevo, e a câmara do Altar das Raízes integra as aberturas naturais sem bloquear o piso.
- **Blocos pequenos, no estilo Terraria**: o personagem tem cerca de 1,2 x 2,6 blocos de altura, então a tela mostra uns 51 x 32 blocos e as construções, cavernas e árvores ficam na proporção do Terraria.
- **Personagem de perfil (estilo Terraria)**: o herói é um esqueleto encapuzado visto **de lado**, virado para a direita (e espelhado para a esquerda), com capuz roxo, rosto de osso, olho vermelho e capa que balança. São **12 quadros animados**: parado (com piscada), andando em 4 quadros (pernas e braços alternando, com balanço do corpo), pulando, caindo, atacando com espada (2 quadros) e minerando com picareta (2 quadros) — o braço acompanha a ferramenta.
- **Botão de Skins**: no menu principal e na pausa, o botão **Skins** abre a tela de escolha de aparência do personagem. O jogo vem com o **Esqueleto Encapuzado** e aceita skins novas: digite o caminho de um `.zip` de export de personagem (com `Idle/rotations/east.png`), de um `.png` único com fundo transparente virado para a direita (ou de uma pasta), ou arraste e solte o arquivo na janela; também tem o botão **Abrir pasta de skins**. Skins de imagem única ganham animação procedural (balanço ao andar, inclinação ao pular/cair, impulso ao atacar e ao minerar) e, se quiser, uma corrida própria com `.gif` (ex.: `Idle_v3_full_sprinting_east.gif`; arquivos com `west` no nome são espelhados).
- **Móveis atravessáveis (estilo Terraria)**: baú, bancada de trabalho, fornalha e bigorna podem ser atravessados andando na horizontal e só bloqueiam quando você cai ou fica em cima deles — dá para andar por dentro e subir em cima.
- **Baús craftáveis e com estoque**: dá para criar um baú na bancada (8 tábuas + 2 barras de ferro), colocar no mundo com o botão direito e, com E, abrir a tela do baú para guardar e pegar itens com a mesma movimentação livre do inventário (tem botão "Pegar tudo"). Quebrar o baú devolve o item baú e o conteúdo. Os baús espalhados pelo mundo também abrem nessa tela.
- **Árvores de verdade**: o tronco **não é sólido** — dá para passar na frente das árvores sem quebrar nada. Cavar a base do tronco derruba a árvore inteira (todos os troncos viram madeira e a copa de folhas some). O bloco de madeira colocado pelo jogador continua sólido, como no Terraria.
- **Inventário livre (estilo Minecraft/Terraria)**: clique para pegar e soltar pilhas, arraste de um espaço para outro, botão direito pega metade ou solta 1 unidade, itens iguais se juntam, itens diferentes trocam de lugar, Shift+clique move entre atalho e mochila e soltar fora do painel joga o item no chão. As teclas 1-0 continuam escolhendo o atalho com o inventário aberto.
- **Seletor de mundos**: o menu lista todos os mundos salvos (nome, dia, vida, abates) com botões **Jogar** e **Apagar**, além de **Novo mundo** com nome e semente opcionais. O save principal continua em `world.json.gz` e os demais em `world-2.json.gz`, `world-3.json.gz`...
- **Mineração e construção** bloco a bloco, com tochas que iluminam na hora (a luz é recalculada assim que um bloco ou tocha muda) e um sistema de luz por tiles (céu, tochas e lava).
- **Mundos antigos e árvores**: ao carregar mundos anteriores à 0.3.15 (sem quantidades de água), água flutuante é removida em qualquer profundidade, lacunas no tronco das árvores são fechadas e restos de árvore flutuando são limpos; saves novos preservam a água exatamente onde está. Cortar a base de uma árvore com tronco "quebrado" derruba tudo.
- **Primeiro chefe: O Arauto das Raízes**: uma criatura grande, mas não gigantesca, feita de raízes retorcidas, com **um olho vermelho no centro da cabeça**, pequenos **espinhos dourados** e a parte de baixo enterrada no chão. Explore a floresta perto do spawn até encontrar uma **árvore morta com raízes enormes**; desça pelo tronco oco até a câmara subterrânea e ache o **Altar das Raízes**. Junte uma **Semente Antiga** (aparece em baús das cavernas e num baú da própria câmara) e pressione **E** no altar para despertá-lo. Ataques: **Raízes** irrompem do chão (com aviso antes), **Investida** avança na horizontal e o deixa atordoado se bater na parede, **Sementes** disparam em arco e **Fúria** deixa tudo mais rápido, forte e numeroso com pouca vida. A luta acontece no mundo real, sem arena fechada: dá para construir plataformas, tochas e abrigos de madeira antes de invocá-lo. Recompensas: **Madeira Corrompida** (bloco), **Núcleo de Raiz**, **Essência de Raiz**, o acessório **Coração de Raiz** (clique esquerdo para equipar: +1 bloco de alcance e +12% de velocidade) e a receita da **Lâmina das Raízes** na bancada (6 Madeira Corrompida + 2 Essência de Raiz + 1 Núcleo de Raiz). Por enquanto o chefe é opcional; no futuro será necessário para avançar na progressão.
- **Semente Antiga nos baús comuns de caverna em mundos antigos**: saves anteriores à 0.3.9 não tinham a semente nos baús normais das cavernas. Ao carregar um mundo assim pela primeira vez, os baús subterrâneos existentes são atualizados com a mesma chance de 14% dos mundos novos e pelo menos um baú de caverna recebe uma Semente Antiga (com aviso na tela). Isso acontece uma única vez por mundo e não se repete depois de salvar.
- **Semente Antiga garantida em mundos antigos**: ao carregar um mundo de versão antiga sem a estrutura do Arauto das Raízes, o altar é construído perto do spawn com um baú ao lado contendo a **Semente Antiga**; se a semente sumir antes de derrotar o chefe, ela é reposta nesse baú ao carregar o mundo. A posição do terreno e dos biomas é recalculada a partir do mapa salvo para o altar aparecer no lugar certo. Uma dica no carregamento indica onde está a semente.
- **Invocador craftável depois de vencer o chefe**: depois de derrotar **O Arauto das Raízes** pela primeira vez, a receita da **Semente Antiga** é liberada na **bancada de trabalho**: **4 Madeira Corrompida + 1 Essência de Raiz + 2 Cogumelos → 1 Semente Antiga**. Antes disso a receita aparece bloqueada na lista de criação ("Derrote O Arauto das Raízes") e não gasta materiais. Assim dá para invocar o chefe de novo quantas vezes quiser.
- **Armaduras e espaços para equipar**: o inventário ganhou uma área de **Equipamento** com **Capacete**, **Peitoral**, **Grevas** e **dois espaços de Acessório**. Há três conjuntos de armadura: **Cobre** (bancada, defesa 1/2/1), **Ferro** (bigorna, defesa 2/4/2) e **Ouro** (bigorna, defesa 3/5/3); a defesa total reduz o dano recebido (mínimo 1). Para vestir, arraste/clique no item e depois no espaço certo ou use **Shift+clique** no inventário; clique no espaço equipado para retirar (botão direito devolve direto para a mochila). O **Coração de Raiz** e outros acessórios vão nos dois espaços de acessório — equipado, o Coração de Raiz dá +1 bloco de alcance e +12% de velocidade.
- **Vidro e Espelho Mágico**: na fornalha, **2 Areia → 2 Vidro**; o vidro é um bloco decorativo colocável e também serve para forjar o **Espelho Mágico** na bancada: **4 Vidro + 3 Minério de Ferro + 2 Minério de Ouro**. Selecione o espelho e clique com o botão esquerdo para teleportar na hora ao ponto de spawn (o espelho não é consumido).
- **Inventário e criação**: 56 itens, 35 receitas e estações (bancada de trabalho, fornalha e bigorna) — picaretas, espadas, armaduras, acessórios, poções, tochas, baús, vidro, espelho, itens do chefe, blocos e mais.
- **NPCs** com moradia e diálogo: o **Guia** aparece desde o início; o **Mercador** e o **Ferreiro** se mudam para a vila quando certas condições são atingidas.
- **Corações de vida** que aumentam a vida máxima (até 400), baús espalhados pelo mundo, slimes, zumbis, morcegos e demônios.
- **Ciclo de dia e noite**, morte com renascimento na vila e **salvamento** local (F5 ou automático ao sair; retome pelo menu principal).

| Inventário e criação | Diálogo com NPC |
| --- | --- |
| ![Inventário](docs/screenshots/jogo-inventario.png) | ![Diálogo](docs/screenshots/jogo-dialogo.png) |

| Caverna | Inferno |
| --- | --- |
| ![Caverna](docs/screenshots/jogo-caverna.png) | ![Inferno](docs/screenshots/jogo-inferno.png) |

| Baú (craftável) | Minerando com a picareta |
| --- | --- |
| ![Baú](docs/screenshots/jogo-bau.png) | ![Mineração](docs/screenshots/jogo-picareta.png) |

| Chefe: O Arauto das Raízes | Estrutura: árvore morta e raízes enormes |
| --- | --- |
| ![Chefe](docs/screenshots/jogo-chefe.png) | ![Estrutura do Arauto](docs/screenshots/jogo-estrutura.png) |

| Tela de Skins |
| --- |
| ![Skins](docs/screenshots/jogo-skins.png) |

| Água represada | Dique minerado: cascata e fluxo | Poça equalizada na bacia |
| --- | --- | --- |
| ![Água antes](docs/screenshots/jogo-agua-antes.png) | ![Água durante](docs/screenshots/jogo-agua-durante.png) | ![Água depois](docs/screenshots/jogo-agua-depois.png) |

### Cavernas: antes e depois (semente 2024)

Mesma semente e mesma área perto do spawn: o gerador antigo (0.3.13) fazia uma rede uniforme de bolhas e túneis finos; o novo (0.3.14) combina salões macro, túneis curvos com ramificações e micro irregularidade nas paredes, mantendo grandes maciços de pedra para mineração.

![Cavernas: antes e depois](docs/screenshots/cavernas-antes-depois-2024.png)

![Cavernas: mapa completo antes e depois](docs/screenshots/cavernas-mapa-completo-antes-depois-2024.png)

### Água: antes, durante e depois (semente 2024)

Na mesma caverna real da semente 2024: à esquerda, o reservatório elevado com superfície parcial represado por um dique de pedra; no centro, o bloco de baixo do dique é minerado e a água despenca em cascata até o piso; à direita, a água termina de equalizar e forma uma poça estável na bacia, sem vazar nem se perder.

![Água: antes, durante e depois](docs/screenshots/agua-antes-durante-depois-2024.png)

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

O jogo é um executável único (dados do jogo em Lua e arte pixel art procedural embutidos no binário); não precisa instalar nada além dele. O save fica em `~/.local/share/mortalha/save/world.json.gz` (ou em `$MORTALHA_SAVE_DIR`, se definido) e as skins importadas ficam na pasta `skins/` ao lado do save. Saves da 0.1.x (formato antigo, anterior à 0.2.0) são guardados como `world-antigo.json.gz`; os mundos 1000 x 480 das versões 0.2.x–0.3.7 são carregados normalmente e ampliados para o centro do novo mundo de 6000 x 480. A partir da 0.3.15 o save guarda a quantidade exata de água em cada bloco; saves anteriores continuam compatíveis (cada bloco de água antigo vira um bloco cheio e a limpeza legada de água flutuante é mantida). Saves anteriores à 0.3.9 ganham automaticamente a estrutura do Arauto das Raízes ao carregar (e mundos antigos sem a Semente Antiga recebem uma no baú ao lado do altar, com aviso ao carregar); o acessório único equipado em saves antigos passa para o primeiro espaço de acessório.

```bash
mortalha                    # abre o jogo pela interface do launcher
mortalha --version | --help
mortalha --capture <pasta>  # gera capturas automáticas das telas e sai
mortalha --seed <n>         # semente usada no modo de captura (padrão: 2024)
mortalha --save-dir <pasta> # pasta de saves alternativa
```

## Baixar e instalar o launcher (Linux x64 e Windows x64)

### Windows 10/11 x64

1. Baixe `mortalha-launcher-windows-x64.exe` na página de releases e execute.
2. Clique em **Jogar/Instalar** — o launcher baixa `mortalha-windows-x64.zip`, confere os hashes e inicia `mortalha.exe`.
3. Se o SmartScreen avisar sobre app desconhecido: "Mais informações → Executar assim mesmo".

Sem launcher: baixe `mortalha-windows-x64.zip`, extraia e execute `mortalha.exe`. O save fica em `%LOCALAPPDATA%\mortalha\save\world.json.gz`.

### Linux x64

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

### Onde ficam as coisas

| Pasta (Linux) | Pasta (Windows) | Conteúdo |
| --- | --- | --- |
| `~/.config/mortalha/` | `%APPDATA%\mortalha\config\` | preferências (`settings.json`) |
| `~/.local/share/mortalha/versions/<versão>/` | `%APPDATA%\mortalha\data\versions\<versão>\` | versões do jogo instaladas |
| `~/.local/share/mortalha/logs/` | `%APPDATA%\mortalha\data\logs\` | `launcher.log`, `game.log` |
| `~/.cache/mortalha/` | `%LOCALAPPDATA%\mortalha\cache\` | downloads, cache da última verificação e atualização do launcher |
| `~/.local/share/mortalha/save/` | `%LOCALAPPDATA%\mortalha\save\` | save do jogo (`world.json.gz`) |

## Como as atualizações funcionam

Cada release do jogo (`v0.1.0`, `v0.2.0`, ...) publica estes arquivos:

| Arquivo | Para que serve |
| --- | --- |
| `mortalha-linux-x64.tar.gz` | pacote do jogo para Linux (executável `mortalha` + licenças/LEIA-ME; Lua e arte são embutidos) |
| `mortalha-windows-x64.zip` | pacote do jogo para Windows (executável `mortalha.exe` + licenças/LEIA-ME) |
| `manifest.json` | versão, **sha256 de cada arquivo por plataforma** (`platforms.linux_x64` e `platforms.windows_x64`, cada uma com `executable`, `args`, `files` e `launcher`) — os campos do topo continuam sendo o padrão Linux, para launchers antigos |
| `mortalha-launcher-linux-x64` | binário do launcher para Linux (auto-atualização) |
| `mortalha-launcher-windows-x64.exe` | binário do launcher para Windows (auto-atualização) |

O launcher consulta `GET /repos/davidaonfernandes-art/mortalha/releases`, normaliza tudo pela lógica em Lua (`launcher/lua/launcher.lua`), escolhe o pacote da plataforma atual (`linux_x64` → `.tar.gz`, `windows_x64` → `.zip`), confere o hash, extrai em `versions/<versão>/`, verifica cada arquivo contra a seção da plataforma no `manifest.json` e só então troca a versão ativa. No Windows o save do jogo fica em `%LOCALAPPDATA%\mortalha\save` e o launcher usa `%APPDATA%\mortalha` para config/versões/logs.

Releases só do launcher usam a tag `launcher-v<versão>` (ex.: `launcher-v0.2.0`) e contêm apenas os binários do launcher — o launcher ignora essas releases ao procurar versões do jogo.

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
  src/world.rs            geração do mundo (biomas, cavernas, minérios, árvores, Inferno), luz e simulação de água por quantidade
  src/inventory.rs        inventário, pilhas e receitas
  src/data.rs             carrega o data.lua via mlua
  src/sprites.rs          arte pixel art procedural (tiles, personagens, itens) e atlas
  src/render.rs           céu, tiles, água procedural (superfície e cascatas), luz, partículas, jogador, inimigos
  src/ui.rs               menu, HUD, inventário/criação, diálogo, pausa
  src/save.rs             save em gzip (RLE dos tiles e da água + JSON)
  src/theme.rs            fontes e paleta
  assets/fonts, assets/licenses
tools/
  publish.sh              publica releases no GitHub (launcher ou jogo, com --windows para incluir o pacote .zip)
  build_windows.sh        compila jogo e launcher para Windows (cargo-xwin) e monta dist/windows-stage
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
cargo test                   # 68 testes: dados, mundo, água, inventário, jogo, save, sprites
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
tools/build_windows.sh                         # (opcional) compila jogo + launcher para Windows
tools/publish.sh launcher                      # publica launcher-v<versão> (Linux e, se houver, Windows)
tools/publish.sh game <pasta-linux> <versão> --windows dist/windows-stage --title "Mortalha 0.3.13" --notes notas.md
```

O comando `game` compila o launcher (Linux), empacota `<pasta-linux>` (que precisa conter `mortalha`), e com `--windows` empacota também `dist/windows-stage` (que precisa conter `mortalha.exe`, gerado por `tools/build_windows.sh`) em `mortalha-windows-x64.zip`. O `manifest.json` sai com os hashes das duas plataformas e a release `v<versão>` recebe os dois pacotes e os dois launchers. Para lançar uma atualização, basta aumentar a versão — quem já tem o launcher (em qualquer sistema) recebe o aviso e instala com um clique.

Para compilar o jogo/launcher para Windows no Linux são necessários (uma vez): `rustup target add x86_64-pc-windows-msvc`, `cargo install --locked cargo-xwin` e `clang-cl`/`lld-link` (LLVM) no PATH.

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
