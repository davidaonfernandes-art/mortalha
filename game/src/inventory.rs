//! Inventário (atalho + mochila) e criação de itens a partir das receitas do Lua.

use crate::data::{Data, RecipeDef};
use serde::{Deserialize, Serialize};

pub const SLOTS: usize = 40;
pub const HOTBAR: usize = 10;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stack {
    pub item: String,
    pub count: u32,
}

impl Stack {
    pub fn new(item: &str, count: u32) -> Self {
        Self {
            item: item.to_string(),
            count,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Inventory {
    pub slots: Vec<Option<Stack>>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: vec![None; SLOTS],
        }
    }
}

impl Inventory {
    pub fn starter() -> Self {
        let mut inv = Inventory::default();
        inv.slots[0] = Some(Stack::new("copper_pickaxe", 1));
        inv.slots[1] = Some(Stack::new("copper_sword", 1));
        inv.slots[2] = Some(Stack::new("torch", 12));
        inv
    }

    pub fn count(&self, item: &str) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    pub fn max_stack(&self, data: &Data, item: &str) -> u32 {
        data.item(item).map(|d| d.stack_max()).unwrap_or(999)
    }

    /// Quanto ainda cabe de `item` no inventário.
    pub fn space_for(&self, data: &Data, item: &str) -> u32 {
        let max = self.max_stack(data, item);
        let mut total = 0u32;
        for s in self.slots.iter().flatten() {
            if s.item == item && s.count < max {
                total += max - s.count;
            }
        }
        let empty = self.slots.iter().filter(|s| s.is_none()).count() as u32;
        total + empty * max
    }

    /// Adiciona itens; devolve a quantidade que não coube.
    pub fn add(&mut self, data: &Data, item: &str, mut count: u32) -> u32 {
        if count == 0 || data.item(item).is_none() {
            return count;
        }
        let max = self.max_stack(data, item);
        // 1) completa pilhas existentes
        for s in self.slots.iter_mut().flatten() {
            if s.item == item && s.count < max && count > 0 {
                let take = (max - s.count).min(count);
                s.count += take;
                count -= take;
            }
        }
        // 2) ocupa espaços vazios
        for slot in self.slots.iter_mut() {
            if slot.is_none() && count > 0 {
                let take = max.min(count);
                *slot = Some(Stack::new(item, take));
                count -= take;
            }
        }
        count
    }

    /// Remove `count` unidades de `item`; devolve false (sem alterar nada) se não houver.
    pub fn remove(&mut self, item: &str, count: u32) -> bool {
        if self.count(item) < count {
            return false;
        }
        let mut left = count;
        // remove primeiro dos slots mais ao fim (mochila) para preservar o atalho
        for i in (0..self.slots.len()).rev() {
            if left == 0 {
                break;
            }
            if let Some(s) = self.slots[i].as_mut() {
                if s.item == item {
                    let take = s.count.min(left);
                    s.count -= take;
                    left -= take;
                    if s.count == 0 {
                        self.slots[i] = None;
                    }
                }
            }
        }
        true
    }

    /// Interação de slot estilo Minecraft/Terraria. `held` é a pilha que está
    /// "na mão" do cursor.
    /// - sem nada na mão: pega a pilha inteira; com botão direito pega a metade
    /// - com algo na mão: botão esquerdo solta tudo (junta se for o mesmo item
    ///   ou troca se for outro); botão direito solta 1 unidade
    /// - Shift + clique (sem nada na mão): move a pilha entre atalho e mochila
    pub fn interact_slot(&mut self, data: &Data, held: &mut Option<Stack>, slot: usize, right: bool, shift: bool) {
        if slot >= self.slots.len() {
            return;
        }
        if shift && held.is_none() {
            let Some(st) = self.slots[slot].clone() else {
                return;
            };
            let (start, end) = if slot < HOTBAR {
                (HOTBAR, self.slots.len())
            } else {
                (0, HOTBAR.min(self.slots.len()))
            };
            let max = self.max_stack(data, &st.item);
            let mut left = st.count;
            // 1) completa pilhas do mesmo item na região de destino
            for s in self.slots[start..end].iter_mut().flatten() {
                if s.item == st.item && s.count < max && left > 0 {
                    let take = (max - s.count).min(left);
                    s.count += take;
                    left -= take;
                }
            }
            // 2) ocupa espaços vazios
            for idx in start..end {
                if left == 0 {
                    break;
                }
                if self.slots[idx].is_none() {
                    let take = max.min(left);
                    self.slots[idx] = Some(Stack::new(&st.item, take));
                    left -= take;
                }
            }
            if left == 0 {
                self.slots[slot] = None;
            } else if let Some(s) = self.slots[slot].as_mut() {
                s.count = left;
            }
            return;
        }

        if held.is_none() {
            let Some(st) = self.slots[slot].take() else {
                return;
            };
            if right && st.count > 1 {
                let take = (st.count + 1) / 2;
                self.slots[slot] = Some(Stack::new(&st.item, st.count - take));
                *held = Some(Stack::new(&st.item, take));
            } else {
                *held = Some(st);
            }
            return;
        }

        let h_item = held.as_ref().unwrap().item.clone();
        let max = self.max_stack(data, &h_item);
        match self.slots[slot].as_ref().map(|s| (s.item.clone(), s.count)) {
            None => {
                let h = held.as_mut().unwrap();
                if right {
                    h.count -= 1;
                    self.slots[slot] = Some(Stack::new(&h_item, 1));
                    if h.count == 0 {
                        *held = None;
                    }
                } else {
                    self.slots[slot] = held.take();
                }
            }
            Some((t_item, t_count)) if t_item == h_item => {
                let space = max.saturating_sub(t_count);
                if space > 0 {
                    let h = held.as_mut().unwrap();
                    let take = if right { 1.min(h.count).min(space) } else { h.count.min(space) };
                    if let Some(s) = self.slots[slot].as_mut() {
                        s.count += take;
                    }
                    h.count -= take;
                    if h.count == 0 {
                        *held = None;
                    }
                }
            }
            Some(_) => {
                // botão esquerdo troca; direito em item diferente não faz nada
                if !right {
                    let old = self.slots[slot].take();
                    self.slots[slot] = held.take();
                    *held = old;
                }
            }
        }
    }

    pub fn can_craft(&self, recipe: &RecipeDef, stations: &[&str]) -> bool {
        if let Some(st) = &recipe.station {
            if !stations.iter().any(|s| s == st) {
                return false;
            }
        }
        recipe.needs.iter().all(|n| self.count(&n.item) >= n.count)
    }

    pub fn missing(&self, recipe: &RecipeDef) -> Vec<(String, u32, u32)> {
        recipe
            .needs
            .iter()
            .map(|n| (n.item.clone(), self.count(&n.item).min(n.count), n.count))
            .collect()
    }

    /// Tenta criar a receita. Só consome os materiais se o resultado couber inteiro.
    pub fn craft(&mut self, data: &Data, recipe: &RecipeDef, stations: &[&str]) -> Result<u32, String> {
        if let Some(st) = &recipe.station {
            if !stations.iter().any(|s| s == st) {
                return Err(format!("precisa de {}", station_label(st)));
            }
        }
        for n in &recipe.needs {
            if self.count(&n.item) < n.count {
                return Err("materiais insuficientes".into());
            }
        }
        // simula para conferir espaço
        let mut probe = self.clone();
        for n in &recipe.needs {
            probe.remove(&n.item, n.count);
        }
        let left = probe.add(data, &recipe.out, recipe.count);
        if left > 0 {
            return Err("inventário cheio".into());
        }
        *self = probe;
        Ok(recipe.count)
    }
}

pub fn station_label(station: &str) -> &'static str {
    match station {
        "workbench" => "Bancada de Trabalho",
        "furnace" => "Fornalha",
        "anvil" => "Bigorna",
        other => match other {
            _ => "estação",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data::load().unwrap()
    }

    #[test]
    fn adicionar_remover_e_pilhas() {
        let d = data();
        let mut inv = Inventory::default();
        assert_eq!(inv.add(&d, "wood", 1200), 0);
        assert_eq!(inv.count("wood"), 1200);
        // 999 na primeira pilha + 201 na segunda
        assert_eq!(inv.slots.iter().flatten().filter(|s| s.item == "wood").count(), 2);
        assert!(inv.remove("wood", 1000));
        assert_eq!(inv.count("wood"), 200);
        assert!(!inv.remove("wood", 201));
        assert_eq!(inv.count("wood"), 200);
        assert_eq!(inv.add(&d, "nao_existe", 5), 5);
    }

    #[test]
    fn mexer_itens_livremente_entre_slots() {
        let d = data();
        let mut inv = Inventory::default();
        inv.slots[0] = Some(Stack::new("wood", 600));
        inv.slots[10] = Some(Stack::new("wood", 700));
        inv.slots[11] = Some(Stack::new("torch", 10));
        let mut held: Option<Stack> = None;

        // clique esquerdo pega a pilha inteira
        inv.interact_slot(&d, &mut held, 0, false, false);
        assert!(inv.slots[0].is_none());
        assert_eq!(held, Some(Stack::new("wood", 600)));

        // solta sobre pilha do mesmo item: junta até o máximo (999) e segura o resto
        inv.interact_slot(&d, &mut held, 10, false, false);
        assert_eq!(inv.slots[10], Some(Stack::new("wood", 999)));
        assert_eq!(held, Some(Stack::new("wood", 301)));

        // solta num slot vazio
        inv.interact_slot(&d, &mut held, 12, false, false);
        assert_eq!(inv.slots[12], Some(Stack::new("wood", 301)));
        assert!(held.is_none());

        // botão direito pega metade (arredonda para cima)
        inv.interact_slot(&d, &mut held, 12, true, false);
        assert_eq!(held, Some(Stack::new("wood", 151)));
        assert_eq!(inv.slots[12], Some(Stack::new("wood", 150)));

        // botão direito solta 1 unidade num slot vazio
        inv.interact_slot(&d, &mut held, 13, true, false);
        assert_eq!(inv.slots[13], Some(Stack::new("wood", 1)));
        assert_eq!(held, Some(Stack::new("wood", 150)));

        // botão esquerdo sobre item diferente troca as pilhas
        inv.interact_slot(&d, &mut held, 11, false, false);
        assert_eq!(inv.slots[11], Some(Stack::new("wood", 150)));
        assert_eq!(held, Some(Stack::new("torch", 10)));

        // botão direito sobre item diferente não faz nada
        inv.interact_slot(&d, &mut held, 11, true, false);
        assert_eq!(inv.slots[11], Some(Stack::new("wood", 150)));
        assert_eq!(held, Some(Stack::new("torch", 10)));

        // solta a tocha de volta do lado de fora (slot 14) e pega metade áspera
        inv.interact_slot(&d, &mut held, 14, false, false);
        assert_eq!(inv.slots[14], Some(Stack::new("torch", 10)));
        assert!(held.is_none());

        // nada se perde nem é duplicado
        let total: u32 = inv.slots.iter().flatten().map(|s| s.count).sum();
        assert_eq!(total, 600 + 700 + 10);
    }

    #[test]
    fn shift_clique_move_entre_atalho_e_mochila() {
        let d = data();
        let mut inv = Inventory::default();
        inv.slots[0] = Some(Stack::new("torch", 12));
        inv.slots[11] = Some(Stack::new("torch", 990));
        let mut held: Option<Stack> = None;

        // atalho -> mochila: completa a pilha 990 até 999 e manda o resto para o primeiro vazio
        inv.interact_slot(&d, &mut held, 0, false, true);
        assert!(inv.slots[0].is_none());
        assert_eq!(inv.slots[11], Some(Stack::new("torch", 999)));
        assert_eq!(inv.slots[10], Some(Stack::new("torch", 3)));
        assert!(held.is_none());

        // mochila -> atalho: volta para o primeiro espaço do atalho
        inv.interact_slot(&d, &mut held, 11, false, true);
        assert!(inv.slots[11].is_none());
        assert_eq!(inv.slots[0], Some(Stack::new("torch", 999)));
        inv.interact_slot(&d, &mut held, 10, false, true);
        assert_eq!(inv.slots[1], Some(Stack::new("torch", 3)));
        assert!(held.is_none());
    }

    #[test]
    fn ferramenta_nao_empilha() {
        let d = data();
        let mut inv = Inventory::default();
        inv.add(&d, "copper_pickaxe", 2);
        assert_eq!(inv.slots.iter().flatten().filter(|s| s.item == "copper_pickaxe").count(), 2);
    }

    #[test]
    fn craft_respeita_estacao_e_materiais() {
        let d = data();
        let mut inv = Inventory::default();
        inv.add(&d, "wood", 3);
        inv.add(&d, "gel", 1);
        let torches = d.recipes.iter().find(|r| r.out == "torch").unwrap();
        assert!(inv.craft(&d, torches, &[]).is_ok());
        assert_eq!(inv.count("torch"), 3);
        assert_eq!(inv.count("wood"), 2);
        assert_eq!(inv.count("gel"), 0);

        // picareta de cobre precisa de bancada
        inv.add(&d, "copper_bar", 20);
        inv.add(&d, "wood", 4);
        let pick = d.recipes.iter().find(|r| r.out == "copper_pickaxe").unwrap();
        assert!(inv.craft(&d, pick, &[]).is_err());
        assert_eq!(inv.count("copper_bar"), 20, "não pode consumir em erro");
        assert!(inv.craft(&d, pick, &["workbench"]).is_ok());
        assert_eq!(inv.count("copper_pickaxe"), 1);
        assert_eq!(inv.count("copper_bar"), 10);
    }

    #[test]
    fn craft_nao_perde_itens_se_inventario_cheio() {
        let d = data();
        let mut inv = Inventory::default();
        for i in 0..SLOTS {
            inv.slots[i] = Some(Stack::new("copper_pickaxe", 1));
        }
        // libera 2 espaços e coloca madeira+gel num deles
        inv.slots[0] = Some(Stack::new("wood", 1));
        inv.slots[1] = Some(Stack::new("gel", 1));
        let torches = d.recipes.iter().find(|r| r.out == "torch").unwrap();
        // sobra 1 espaço após consumir madeira e gel → cabe (3 tochas)
        assert!(inv.craft(&d, torches, &[]).is_ok());
        assert_eq!(inv.count("torch"), 3);
    }

    #[test]
    fn espaco_disponivel() {
        let d = data();
        let mut inv = Inventory::default();
        assert_eq!(inv.space_for(&d, "wood"), SLOTS as u32 * 999);
        inv.add(&d, "wood", 999);
        assert_eq!(inv.space_for(&d, "wood"), (SLOTS - 1) as u32 * 999);
    }
}
