//! Cœur de calcul : aucune connexion internet ici, seulement des maths.
//! Comme ça, le même code pourra tourner plus tard dans l'appli web (WebAssembly).

/// Villes sûres (on évite Caerleon : le trajet passe par des zones rouges).
pub const VILLES: [&str; 6] = [
    "Martlock",
    "Bridgewatch",
    "Lymhurst",
    "Fort Sterling",
    "Thetford",
    "Brecilien",
];

/// Ville bonus pour raffiner les peaux.
pub const VILLE_RAFFINAGE_PEAU: &str = "Martlock";

use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
pub mod web;

/// Un prix vu sur le marché.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prix {
    pub objet: String,
    pub ville: String,
    /// Ordre de vente le moins cher (ce que tu paies en achat direct).
    pub vente_min: f64,
    /// Ordre d'achat le plus haut (ce que tu touches en vente directe).
    pub achat_max: f64,
    /// Âge des données en heures.
    pub age_vente_h: f64,
    pub age_achat_h: f64,
}

/// Tes réglages de joueur.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub premium: bool,
    pub focus: bool,
    /// Bonus de production du jour dans la ville (0, 10 ou 20 en général).
    pub bonus_jour: f64,
    /// Prix de l'atelier pour 100 de nutrition.
    pub frais_atelier: f64,
    /// Au-delà de cet âge (heures), un prix est jugé trop vieux.
    pub age_max_h: f64,
    /// Tu fabriques la veste dans la ville qui a le bonus d'armure en cuir.
    pub veste_en_ville_bonus: bool,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            premium: false,
            focus: false,
            bonus_jour: 0.0,
            frais_atelier: 500.0,
            age_max_h: 24.0,
            veste_en_ville_bonus: true,
        }
    }
}

/// Taux de retour de ressources à partir du bonus de production (en %).
/// Ville royale de base = 18 %, ville spécialisée raffinage = +40 %, craft = +15 %, focus = +59 %.
pub fn taux_retour(bonus_production: f64) -> f64 {
    1.0 - 1.0 / (1.0 + bonus_production / 100.0)
}

fn taxe_vente(r: &Reglages) -> f64 {
    if r.premium { 0.04 } else { 0.08 }
}

/// Ce que tu touches vraiment avec un ordre de vente (mise en vente 2,5 % + taxe).
pub fn net_ordre_vente(prix: f64, r: &Reglages) -> f64 {
    prix * (1.0 - 0.025 - taxe_vente(r))
}

/// Ce que tu touches en vendant direct à un ordre d'achat.
pub fn net_vente_directe(prix: f64, r: &Reglages) -> f64 {
    prix * (1.0 - taxe_vente(r))
}

/// Valeur d'objet utilisée par l'atelier (ressource T4 = 16, double à chaque tier et enchantement).
pub fn valeur_ressource(tier: u8, ench: u8) -> f64 {
    16.0 * 2f64.powi((tier as i32 - 4) + ench as i32)
}

pub fn frais_atelier(valeur_objet: f64, r: &Reglages) -> f64 {
    valeur_objet * 0.1125 * r.frais_atelier / 100.0
}

/// Noms techniques des objets dans l'API.
pub fn id_objet(base: &str, tier: u8, ench: u8) -> String {
    match (base, ench) {
        ("ARMOR_LEATHER_SET1", 0) => format!("T{tier}_ARMOR_LEATHER_SET1"),
        ("ARMOR_LEATHER_SET1", e) => format!("T{tier}_ARMOR_LEATHER_SET1@{e}"),
        (b, 0) => format!("T{tier}_{b}"),
        (b, e) => format!("T{tier}_{b}_LEVEL{e}@{e}"),
    }
}

/// Peaux nécessaires pour 1 cuir.
pub fn peaux_par_cuir(tier: u8) -> f64 {
    match tier {
        4 => 2.0,
        5 => 3.0,
        6 => 4.0,
        _ => 5.0,
    }
}

pub struct Marche {
    pub prix: Vec<Prix>,
    pub reglages: Reglages,
}

/// Une occasion trouvée.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resultat {
    pub nom: String,
    /// "cuir" ou "veste".
    pub famille: String,
    pub tier: u8,
    pub ench: u8,
    pub cout: f64,
    pub vente_nette: f64,
    pub ville_vente: String,
    pub profit: f64,
    pub marge_pct: f64,
}

impl Marche {
    fn lignes<'a>(&'a self, objet: &'a str) -> impl Iterator<Item = &'a Prix> + 'a {
        self.prix
            .iter()
            .filter(move |p| p.objet == objet && VILLES.contains(&p.ville.as_str()))
    }

    /// Prix d'achat direct le moins cher (toutes villes sûres).
    pub fn achat_le_moins_cher(&self, objet: &str) -> Option<(f64, String)> {
        let max = self.reglages.age_max_h;
        self.lignes(objet)
            .filter(|p| p.vente_min > 0.0 && p.age_vente_h <= max)
            .map(|p| (p.vente_min, p.ville.clone()))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Meilleure revente via ordre de vente (net de taxes).
    pub fn meilleure_revente(&self, objet: &str) -> Option<(f64, String)> {
        let r = &self.reglages;
        self.lignes(objet)
            .filter(|p| p.vente_min > 0.0 && p.age_vente_h <= r.age_max_h)
            .map(|p| (net_ordre_vente(p.vente_min, r), p.ville.clone()))
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Ce que valent tes peaux si tu les vends brutes tout de suite (meilleur ordre d'achat).
    pub fn valeur_brute(&self, objet: &str) -> Option<f64> {
        let r = &self.reglages;
        self.lignes(objet)
            .filter(|p| p.achat_max > 0.0 && p.age_achat_h <= r.age_max_h)
            .map(|p| net_vente_directe(p.achat_max, r))
            .max_by(|a, b| a.total_cmp(b))
    }

    /// Raffiner 1 cuir à Martlock avec tes propres peaux.
    pub fn cuir(&self, tier: u8, ench: u8) -> Option<Resultat> {
        let r = &self.reglages;
        let peau = self.valeur_brute(&id_objet("HIDE", tier, ench))?;
        let ench_bas = if tier == 4 { 0 } else { ench };
        let (cuir_bas, _) = self.achat_le_moins_cher(&id_objet("LEATHER", tier - 1, ench_bas))?;
        let bonus = 18.0 + 40.0 + r.bonus_jour + if r.focus { 59.0 } else { 0.0 };
        let matieres = peaux_par_cuir(tier) * peau + cuir_bas;
        let cout = matieres * (1.0 - taux_retour(bonus))
            + frais_atelier(valeur_ressource(tier, ench), r);
        let (vente, ville) = self.meilleure_revente(&id_objet("LEATHER", tier, ench))?;
        Some(resultat(format!("Cuir T{tier}.{ench}"), "cuir", tier, ench, cout, vente, ville))
    }

    /// Fabriquer 1 veste de mercenaire avec du cuir acheté.
    pub fn veste(&self, tier: u8, ench: u8) -> Option<Resultat> {
        let r = &self.reglages;
        let (cuir, _) = self.achat_le_moins_cher(&id_objet("LEATHER", tier, ench))?;
        let bonus = 18.0
            + if r.veste_en_ville_bonus { 15.0 } else { 0.0 }
            + r.bonus_jour
            + if r.focus { 59.0 } else { 0.0 };
        let cout = 16.0 * cuir * (1.0 - taux_retour(bonus))
            + frais_atelier(16.0 * valeur_ressource(tier, ench), r);
        let (vente, ville) = self.meilleure_revente(&id_objet("ARMOR_LEATHER_SET1", tier, ench))?;
        Some(resultat(format!("Veste de mercenaire T{tier}.{ench}"), "veste", tier, ench, cout, vente, ville))
    }

    /// Toutes les chaînes, de la plus rentable à la pire.
    pub fn tout_calculer(&self) -> Vec<Resultat> {
        let mut v = Vec::new();
        for t in TIERS {
            for e in ENCHS {
                v.extend(self.cuir(t, e));
                v.extend(self.veste(t, e));
            }
        }
        v.sort_by(|a, b| b.profit.total_cmp(&a.profit));
        v
    }
}

pub const TIERS: std::ops::RangeInclusive<u8> = 4..=8;
pub const ENCHS: std::ops::RangeInclusive<u8> = 0..=2;

/// Tous les objets dont on a besoin des prix.
pub fn objets_a_suivre() -> Vec<String> {
    let mut v = vec![id_objet("LEATHER", 3, 0)];
    for t in TIERS {
        for e in ENCHS {
            for base in ["HIDE", "LEATHER", "ARMOR_LEATHER_SET1"] {
                v.push(id_objet(base, t, e));
            }
        }
    }
    v
}

fn resultat(nom: String, famille: &str, tier: u8, ench: u8, cout: f64, vente_nette: f64, ville_vente: String) -> Resultat {
    let profit = vente_nette - cout;
    Resultat {
        nom,
        famille: famille.into(),
        tier,
        ench,
        cout,
        vente_nette,
        ville_vente,
        profit,
        marge_pct: profit / cout * 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taux_de_retour_connus() {
        let arrondi = |x: f64| (x * 1000.0).round() / 10.0;
        assert_eq!(arrondi(taux_retour(18.0)), 15.3);
        assert_eq!(arrondi(taux_retour(58.0)), 36.7);
        assert_eq!(arrondi(taux_retour(117.0)), 53.9);
        assert_eq!(arrondi(taux_retour(33.0)), 24.8);
    }

    #[test]
    fn noms_des_objets() {
        assert_eq!(id_objet("HIDE", 4, 0), "T4_HIDE");
        assert_eq!(id_objet("HIDE", 5, 1), "T5_HIDE_LEVEL1@1");
        assert_eq!(id_objet("ARMOR_LEATHER_SET1", 4, 2), "T4_ARMOR_LEATHER_SET1@2");
    }
}
