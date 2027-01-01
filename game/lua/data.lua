-- Mortalha — dados do jogo (itens, receitas, NPCs, configuração e textos).
-- Este arquivo é embutido no executável (Rust + Lua). Editar aqui muda o jogo
-- sem tocar na lógica de simulação/renderização.

local data = {}

data.config = {
  base_life = 100,
  life_per_crystal = 20,
  max_life = 400,
  day_length = 300,      -- segundos de dia
  night_length = 150,    -- segundos de noite
  gravity = 900,
  jump_speed = 305,
  walk_speed = 135,
  reach = 5.5,           -- alcance (em blocos) para minerar/colocar
  max_enemies = 10,
  target_fps = 60,
}

-- kinds: block, torch, station, material, life, heal, pickaxe, sword, mirror, accessory, armor
data.items = {
  -- blocos --------------------------------------------------------------
  { id = "dirt", name = "Terra", kind = "block", tile = "dirt", desc = "Bloco básico do subsolo." },
  { id = "stone", name = "Pedra", kind = "block", tile = "stone", desc = "Resistente; vira tijolo na bancada." },
  { id = "sand", name = "Areia", kind = "block", tile = "sand", desc = "Comum em desertos." },
  { id = "snow", name = "Neve", kind = "block", tile = "snow", desc = "Fria e macia." },
  { id = "wood", name = "Madeira", kind = "block", tile = "wood", desc = "Cortada das árvores." },
  { id = "planks", name = "Tábuas", kind = "block", tile = "planks", desc = "Madeira trabalhada." },
  { id = "stone_bricks", name = "Tijolos de Pedra", kind = "block", tile = "stone_bricks", desc = "Blocos bem talhados." },
  { id = "obsidian_bricks", name = "Tijolos de Obsidiana", kind = "block", tile = "obsidian_bricks", desc = "Usados nas ruínas do Inferno." },
  { id = "ash", name = "Cinza", kind = "block", tile = "ash", desc = "Solo do Inferno." },
  { id = "copper_ore", name = "Minério de Cobre", kind = "block", tile = "copper_ore", desc = "Funde na fornalha." },
  { id = "iron_ore", name = "Minério de Ferro", kind = "block", tile = "iron_ore", desc = "Funde na fornalha." },
  { id = "gold_ore", name = "Minério de Ouro", kind = "block", tile = "gold_ore", desc = "Funde na fornalha." },
  { id = "hellstone_ore", name = "Pedra do Inferno", kind = "block", tile = "hellstone", desc = "Brilha no escuro. Precisa de picareta de ferro ou melhor." },
  { id = "glass", name = "Vidro", kind = "block", tile = "glass", desc = "Feito de areia na fornalha. Serve para janelas e para o Espelho Mágico." },
  { id = "corrupted_wood", name = "Madeira Corrompida", kind = "block", tile = "dead_wood", desc = "Madeira retorcida das raízes do Arauto das Raízes. Dá para colocar no mundo." },

  -- estações e tochas -----------------------------------------------------
  { id = "torch", name = "Tocha", kind = "torch", tile = "torch", light = 14, desc = "Ilumina o escuro. Coloque com o botão direito." },
  { id = "workbench", name = "Bancada de Trabalho", kind = "station", tile = "workbench", desc = "Permite criar ferramentas e móveis por perto." },
  { id = "furnace", name = "Fornalha", kind = "station", tile = "furnace", light = 10, desc = "Funde minérios em barras." },
  { id = "anvil", name = "Bigorna", kind = "station", tile = "anvil", desc = "Forja armas e picaretas melhores." },
  { id = "chest", name = "Baú", kind = "station", tile = "chest", desc = "Guarda seus itens. Dá para atravessar e subir em cima, como no Terraria." },

  -- materiais -------------------------------------------------------------
  { id = "copper_bar", name = "Barra de Cobre", kind = "material", desc = "Metal básico." },
  { id = "iron_bar", name = "Barra de Ferro", kind = "material", desc = "Metal resistente." },
  { id = "gold_bar", name = "Barra de Ouro", kind = "material", desc = "Metal precioso." },
  { id = "hellstone_bar", name = "Barra Ígnea", kind = "material", desc = "Forjada com pedra do Inferno." },
  { id = "gel", name = "Gel", kind = "material", desc = "Solta por slimes. Serve para tochas e poções." },
  { id = "mushroom", name = "Cogumelo", kind = "material", desc = "Cresce em cavernas e troncos." },
  { id = "herb", name = "Erva", kind = "material", desc = "Cresce na superfície." },
  { id = "copper_coin", name = "Moeda de Cobre", kind = "material", desc = "Moeda comum." },
  { id = "silver_coin", name = "Moeda de Prata", kind = "material", desc = "Vale 100 de cobre." },
  { id = "gold_coin", name = "Moeda de Ouro", kind = "material", desc = "Vale 100 de prata." },
  { id = "ancient_seed", name = "Semente Antiga", kind = "material", desc = "Encontrada no baú da câmara do Altar das Raízes e em baús das cavernas. Use no Altar das Raízes para despertar O Arauto das Raízes." },
  { id = "root_core", name = "Núcleo de Raiz", kind = "material", desc = "Pulsa com a energia do Arauto. Material raro do primeiro chefe." },
  { id = "root_essence", name = "Essência de Raiz", kind = "material", desc = "Seiva brilhante do Arauto. Serve para forjar a Lâmina das Raízes." },

  -- vida e cura -----------------------------------------------------------
  { id = "life_crystal", name = "Cristal de Vida", kind = "life", max_hp = 20, heal = 20, max_stack = 30,
    desc = "Use para aumentar sua vida máxima em 20." },
  { id = "healing_potion", name = "Poção de Cura", kind = "heal", heal = 50, max_stack = 30,
    desc = "Recupera 50 de vida." },
  { id = "magic_mirror", name = "Espelho Mágico", kind = "mirror", max_stack = 1,
    desc = "Use com o botão esquerdo para voltar na hora ao ponto de spawn." },
  { id = "root_heart", name = "Coração de Raiz", kind = "accessory", max_stack = 1,
    desc = "Acessório do Arauto. Clique com o botão esquerdo para equipar: alcance +1 bloco e velocidade +12%." },

  -- ferramentas -----------------------------------------------------------
  { id = "copper_pickaxe", name = "Picareta de Cobre", kind = "pickaxe", power = 1.0, damage = 3, max_stack = 1,
    desc = "Mina terra, pedra e minérios básicos." },
  { id = "iron_pickaxe", name = "Picareta de Ferro", kind = "pickaxe", power = 1.6, damage = 4, max_stack = 1,
    desc = "Mina mais rápido e alcança a pedra do Inferno." },
  { id = "gold_pickaxe", name = "Picareta de Ouro", kind = "pickaxe", power = 2.2, damage = 5, max_stack = 1,
    desc = "Picareta rápida e resistente." },
  { id = "molten_pickaxe", name = "Picareta Ígnea", kind = "pickaxe", power = 3.0, damage = 6, max_stack = 1,
    desc = "A melhor picareta: quebra tudo num instante." },

  -- armaduras --------------------------------------------------------------
  { id = "copper_helmet", name = "Capacete de Cobre", kind = "armor", slot = "helmet", defense = 1, max_stack = 1,
    desc = "Armadura para a cabeça. Defesa +1. Equipe no espaço Capacete do inventário." },
  { id = "copper_chestplate", name = "Peitoral de Cobre", kind = "armor", slot = "chest", defense = 2, max_stack = 1,
    desc = "Armadura para o tronco. Defesa +2. Equipe no espaço Peitoral do inventário." },
  { id = "copper_leggings", name = "Grevas de Cobre", kind = "armor", slot = "legs", defense = 1, max_stack = 1,
    desc = "Armadura para as pernas. Defesa +1. Equipe no espaço Grevas do inventário." },
  { id = "iron_helmet", name = "Capacete de Ferro", kind = "armor", slot = "helmet", defense = 2, max_stack = 1,
    desc = "Armadura para a cabeça. Defesa +2. Equipe no espaço Capacete do inventário." },
  { id = "iron_chestplate", name = "Peitoral de Ferro", kind = "armor", slot = "chest", defense = 4, max_stack = 1,
    desc = "Armadura para o tronco. Defesa +4. Equipe no espaço Peitoral do inventário." },
  { id = "iron_leggings", name = "Grevas de Ferro", kind = "armor", slot = "legs", defense = 2, max_stack = 1,
    desc = "Armadura para as pernas. Defesa +2. Equipe no espaço Grevas do inventário." },
  { id = "gold_helmet", name = "Capacete de Ouro", kind = "armor", slot = "helmet", defense = 3, max_stack = 1,
    desc = "Armadura para a cabeça. Defesa +3. Equipe no espaço Capacete do inventário." },
  { id = "gold_chestplate", name = "Peitoral de Ouro", kind = "armor", slot = "chest", defense = 5, max_stack = 1,
    desc = "Armadura para o tronco. Defesa +5. Equipe no espaço Peitoral do inventário." },
  { id = "gold_leggings", name = "Grevas de Ouro", kind = "armor", slot = "legs", defense = 3, max_stack = 1,
    desc = "Armadura para as pernas. Defesa +3. Equipe no espaço Grevas do inventário." },

  -- armas -----------------------------------------------------------------
  { id = "wood_sword", name = "Espada de Madeira", kind = "sword", damage = 5, max_stack = 1, desc = "Melhor que nada." },
  { id = "copper_sword", name = "Espada de Cobre", kind = "sword", damage = 8, max_stack = 1, desc = "Uma companheira leal." },
  { id = "iron_sword", name = "Espada de Ferro", kind = "sword", damage = 13, max_stack = 1, desc = "Corta slimes e zumbis com facilidade." },
  { id = "gold_sword", name = "Espada de Ouro", kind = "sword", damage = 17, max_stack = 1, desc = "Leve, brilhante e afiada." },
  { id = "molten_sword", name = "Espada Ígnea", kind = "sword", damage = 25, max_stack = 1, desc = "Forjada no fogo do Inferno." },
  { id = "root_blade", name = "Lâmina das Raízes", kind = "sword", damage = 35, max_stack = 1, desc = "Arma especial forjada com Madeira Corrompida, Essência de Raiz e Núcleo de Raiz." },
}

-- Receitas: needs = { { item, count }, ... }; station = nil | "workbench" | "furnace" | "anvil"
-- unlock = "boss_kill": só aparece depois de derrotar O Arauto das Raízes pela primeira vez
data.recipes = {
  { out = "planks", count = 2, needs = { { item = "wood", count = 1 } } },
  { out = "torch", count = 3, needs = { { item = "wood", count = 1 }, { item = "gel", count = 1 } } },
  { out = "workbench", count = 1, needs = { { item = "planks", count = 10 } } },
  { out = "stone_bricks", count = 1, needs = { { item = "stone", count = 2 } } },
  { out = "furnace", count = 1, needs = { { item = "stone", count = 20 }, { item = "wood", count = 4 }, { item = "torch", count = 3 } }, station = "workbench" },
  { out = "anvil", count = 1, needs = { { item = "iron_bar", count = 5 } }, station = "workbench" },
  { out = "chest", count = 1, needs = { { item = "planks", count = 8 }, { item = "iron_bar", count = 2 } }, station = "workbench" },
  { out = "copper_bar", count = 1, needs = { { item = "copper_ore", count = 3 } }, station = "furnace" },
  { out = "iron_bar", count = 1, needs = { { item = "iron_ore", count = 3 } }, station = "furnace" },
  { out = "gold_bar", count = 1, needs = { { item = "gold_ore", count = 4 } }, station = "furnace" },
  { out = "glass", count = 2, needs = { { item = "sand", count = 2 } }, station = "furnace" },
  { out = "magic_mirror", count = 1, needs = { { item = "glass", count = 4 }, { item = "iron_ore", count = 3 }, { item = "gold_ore", count = 2 } }, station = "workbench" },
  { out = "hellstone_bar", count = 1, needs = { { item = "hellstone_ore", count = 4 } }, station = "furnace" },
  { out = "obsidian_bricks", count = 2, needs = { { item = "ash", count = 4 }, { item = "stone_bricks", count = 2 } }, station = "furnace" },
  { out = "wood_sword", count = 1, needs = { { item = "planks", count = 6 } }, station = "workbench" },
  { out = "copper_pickaxe", count = 1, needs = { { item = "copper_bar", count = 10 }, { item = "wood", count = 4 } }, station = "workbench" },
  { out = "copper_sword", count = 1, needs = { { item = "copper_bar", count = 8 } }, station = "workbench" },
  { out = "healing_potion", count = 1, needs = { { item = "mushroom", count = 1 }, { item = "herb", count = 1 } }, station = "workbench" },
  { out = "iron_pickaxe", count = 1, needs = { { item = "iron_bar", count = 12 }, { item = "wood", count = 4 } }, station = "anvil" },
  { out = "iron_sword", count = 1, needs = { { item = "iron_bar", count = 10 } }, station = "anvil" },
  { out = "gold_pickaxe", count = 1, needs = { { item = "gold_bar", count = 12 }, { item = "wood", count = 4 } }, station = "anvil" },
  { out = "gold_sword", count = 1, needs = { { item = "gold_bar", count = 10 } }, station = "anvil" },
  { out = "molten_pickaxe", count = 1, needs = { { item = "hellstone_bar", count = 14 } }, station = "anvil" },
  { out = "molten_sword", count = 1, needs = { { item = "hellstone_bar", count = 12 } }, station = "anvil" },
  { out = "copper_helmet", count = 1, needs = { { item = "copper_bar", count = 6 } }, station = "workbench" },
  { out = "copper_chestplate", count = 1, needs = { { item = "copper_bar", count = 10 } }, station = "workbench" },
  { out = "copper_leggings", count = 1, needs = { { item = "copper_bar", count = 8 } }, station = "workbench" },
  { out = "iron_helmet", count = 1, needs = { { item = "iron_bar", count = 8 } }, station = "anvil" },
  { out = "iron_chestplate", count = 1, needs = { { item = "iron_bar", count = 12 } }, station = "anvil" },
  { out = "iron_leggings", count = 1, needs = { { item = "iron_bar", count = 10 } }, station = "anvil" },
  { out = "gold_helmet", count = 1, needs = { { item = "gold_bar", count = 8 } }, station = "anvil" },
  { out = "gold_chestplate", count = 1, needs = { { item = "gold_bar", count = 12 } }, station = "anvil" },
  { out = "gold_leggings", count = 1, needs = { { item = "gold_bar", count = 10 } }, station = "anvil" },
  { out = "ancient_seed", count = 1, needs = { { item = "corrupted_wood", count = 4 }, { item = "root_essence", count = 1 }, { item = "mushroom", count = 2 } }, station = "workbench", unlock = "boss_kill" },
  { out = "root_blade", count = 1, needs = { { item = "corrupted_wood", count = 6 }, { item = "root_essence", count = 2 }, { item = "root_core", count = 1 } }, station = "workbench" },
}

-- NPCs. move_in: nil (já mora na vila) ou condição para se mudar:
--   { type = "has_item", item = "silver_coin", count = 10 }
--   { type = "stat", stat = "life_crystals", count = 2 }
data.npcs = {
  {
    id = "guide", name = "Guia", tex = "npc_guide",
    greeting = "Bem-vindo a Mortalha, aventureiro!",
    dialogue = {
      "Mine com o botão esquerdo e coloque blocos com o botão direito.",
      "Tochas precisam de madeira e gel — slimes soltam gel à noite toda.",
      "Faça uma bancada de trabalho com tábuas e depois uma fornalha com pedra.",
      "Cristais de vida ficam escondidos nas cavernas e nos baús antigos. Cada um dá +20 de vida máxima.",
      "Dizem que no fundo do mundo existe uma passagem para o Inferno, cheia de pedra do inferno e demônios.",
      "À noite aparecem zumbis na superfície. Construa um abrigo com tochas!",
      "Pressione I para abrir o inventário e a lista de criação.",
      "Areia vira vidro na fornalha. Junte vidro, minério de ferro e minério de ouro na bancada para forjar um Espelho Mágico, que leva você de volta ao spawn.",
      "Dizem que em algum lugar da floresta existe uma árvore morta com raízes enormes. No subterrâneo dela há um altar antigo: uma Semente Antiga achada nas cavernas desperta O Arauto das Raízes.",
    },
  },
  {
    id = "merchant", name = "Mercador", tex = "npc_merchant",
    greeting = "Moedas na mão, mercadorias à vista!",
    move_in = { type = "has_item", item = "silver_coin", count = 10 },
    arrival = "O Mercador se mudou para a sua vila!",
    dialogue = {
      "Ouvi dizer que você anda juntando moedas de prata. Continue assim!",
      "Moedas caem de criaturas e de baús esquecidos pelo mundo.",
      "Ouro é bom, mas o que vale mesmo é uma boa picareta.",
      "Já visitou o deserto? Lá embaixo também tem cavernas cheias de minério.",
    },
  },
  {
    id = "blacksmith", name = "Ferreiro", tex = "npc_blacksmith",
    greeting = "Fogo alto e martelo firme! O que você trouxe?",
    move_in = { type = "has_item", item = "iron_bar", count = 3 },
    arrival = "O Ferreiro se mudou para a sua vila!",
    dialogue = {
      "Com uma bigorna dá para forjar espadas e picaretas de ferro, ouro e até de pedra do inferno.",
      "Minérios viram barras na fornalha. Três minérios, uma barra.",
      "Pedra do inferno só sai com picareta de ferro ou melhor.",
      "Uma espada melhor faz toda a diferença contra os demônios lá embaixo.",
    },
  },
  {
    id = "cleric", name = "Curandeira", tex = "npc_cleric",
    greeting = "Que a luz dos cristais guie seu caminho.",
    move_in = { type = "stat", stat = "life_crystals", count = 2 },
    arrival = "A Curandeira se mudou para a sua vila!",
    dialogue = {
      "Sinto uma energia forte em você... você já absorveu cristais de vida.",
      "Cada cristal de vida aumenta sua vida máxima em 20. Existem muitos nas profundezas.",
      "Poções de cura são feitas com cogumelos e ervas na bancada.",
      "Se a vida estiver baixa, descanse e respire fundo antes de enfrentar o Inferno.",
    },
  },
}

data.strings = {
  game_title = "MORTALHA",
  game_subtitle = "Cave, construa, forje e sobreviva até o Inferno.",
  menu_continue = "Continuar",
  menu_new = "Novo mundo",
  menu_quit = "Sair",
  menu_seed = "Semente do mundo",
  menu_seed_hint = "deixe em branco para sortear",
  menu_version = "Versão",
  hud_depth_surface = "Superfície",
  hud_depth_underground = "Subsolo",
  hud_depth_cavern = "Cavernas",
  hud_depth_hell = "Inferno",
  hud_day = "Dia",
  hud_night = "Noite",
  inv_title = "Inventário",
  craft_title = "Criação",
  craft_none = "Nenhuma receita disponível com os itens atuais.",
  craft_hint = "Clique para criar. Receitas exigem estações por perto.",
  craft_station = "Precisa de",
  craft_locked_boss = "Derrote O Arauto das Raízes uma vez",
  dialog_close = "Fechar (E)",
  pause_title = "Jogo pausado",
  pause_resume = "Continuar",
  pause_save = "Salvar",
  pause_quit = "Salvar e sair",
  dead_title = "Você morreu",
  dead_sub = "Renascendo na vila...",
  level_up = "Vida máxima aumentou!",
  picked_up = "Você pegou {item}",
  chest_found = "Baú: {item}",
  chest_empty = "Baú vazio.",
  inventory_full = "Inventário cheio!",
  need_pickaxe = "Precisa de uma picareta melhor para isso.",
  npc_talk = "E para conversar",
  chest_open = "E para abrir o baú",
  orb_used = "Vida máxima: {hp}",
  altar_awaken = "E para despertar O Arauto das Raízes",
  altar_dormant = "E para examinar o Altar das Raízes",
  altar_active = "O Arauto das Raízes está desperto!",
  saved = "Jogo salvo.",
  tip_controls = "A/D mover · Espaço pular · Clique esquerdo usar · Clique direito colocar bloco · I inventário · E interagir",
}

return data
