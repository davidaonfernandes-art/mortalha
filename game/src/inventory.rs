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
