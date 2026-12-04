//! Mode « une seule ville » : acheter les ressources, crafter et revendre dans la même ville.

use crate::{frais_atelier, net_ordre_vente, net_vente_directe, taux_retour, valeur_ressource, Prix, Reglages, VILLES};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Une recette tirée des données officielles du jeu (ao-bin-dumps).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recette {
    pub id: String,
    pub nom: String,
    /// Catégorie de craft du jeu (bow, leather_armor, ...).
    pub cat: String,
    /// (ressource, quantité)
    pub ress: Vec<(String, f64)>,
    /// Coût de focus de base (sans spé).
    pub focus: f64,
}

/// Bonus de craft (+15 %) de chaque ville, vérifié sur le wiki officiel et heaven-guardian.com (décembre 2026).
pub fn ville_bonus(cat: &str) -> Option<&'static str> {
    Some(match cat {
        "crossbow" | "dagger" | "cursestaff" | "plate_armor" | "cloth_shoes" => "Bridgewatch",
        "hammer" | "spear" | "holystaff" | "cloth_armor" | "plate_helmet" => "Fort Sterling",
        "sword" | "bow" | "arcanestaff" | "leather_helmet" | "leather_shoes" => "Lymhurst",
        "axe" | "quarterstaff" | "froststaff" | "plate_shoes" | "offhand" => "Martlock",
        "mace" | "naturestaff" | "firestaff" | "leather_armor" | "cloth_helmet" => "Thetford",
        "bag" | "cape" => "Brecilien",
        _ => return None, // gants de guerre : Caerleon, pas dans nos villes sûres
    })
}

/// Tier et enchantement lus dans l'identifiant (T5_2H_BOW@1 -> 5, 1).
pub fn tier_ench(id: &str) -> (u8, u8) {
    let tier = id.get(1..2).and_then(|t| t.parse().ok()).unwrap_or(4);
    let ench = id.split('@').nth(1).and_then(|e| e.parse().ok()).unwrap_or(0);
    (tier, ench)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ligne {
    pub ressource: String,
    pub quantite: f64,
    pub prix: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Craft {
    pub objet: String,
    pub nom: String,
    pub cat: String,
    pub bonus_ville: bool,
    pub ressources: Vec<Ligne>,
    /// Prix des ressources avant retour.
    pub achat_ressources: f64,
    pub retour_pct: f64,
    pub atelier: f64,
    /// Coût réel d'1 objet (ressources - retour + atelier).
    pub cout: f64,
    pub vente_nette: f64,
    /// true = vente directe à un ordre d'achat, false = ordre de vente (il faut attendre).
    pub vente_directe: bool,
    pub prix_vente: f64,
    pub profit: f64,
    pub marge_pct: f64,
    pub focus: f64,
    /// Âge du plus vieux prix utilisé, en heures.
    pub age_h: f64,
}

/// Classe les crafts rentables dans une ville.
pub fn crafts(prix: &[Prix], recettes: &[Recette], ville: &str, r: &Reglages) -> Vec<Craft> {
    let max = r.age_max_h;
    let mut ici: HashMap<&str, &Prix> = HashMap::new();
    let mut ventes: HashMap<&str, Vec<f64>> = HashMap::new();
    for p in prix {
        if p.ville == ville { ici.insert(p.objet.as_str(), p); }
        if VILLES.contains(&p.ville.as_str()) && p.vente_min > 0.0 && p.age_vente_h <= max {
            ventes.entry(p.objet.as_str()).or_default().push(p.vente_min);
        }
    }
    let mut sortie = Vec::new();
    'recettes: for rec in recettes {
        // Ressources achetées en achat direct dans la ville.
        let mut lignes = Vec::new();
        let mut achat = 0.0;
        let mut age: f64 = 0.0;
        let mut valeur = 0.0;
        for (res, n) in &rec.ress {
            let Some(p) = ici.get(res.as_str()).filter(|p| p.vente_min > 0.0 && p.age_vente_h <= max) else { continue 'recettes };
            achat += p.vente_min * n;
            age = age.max(p.age_vente_h);
            let (t, e) = tier_ench(res);
            valeur += valeur_ressource(t, e) * n;
            lignes.push(Ligne { ressource: res.clone(), quantite: *n, prix: p.vente_min });
        }
        let Some(p) = ici.get(rec.id.as_str()) else { continue };
        let bonus_ville = ville_bonus(&rec.cat) == Some(ville);
        let bonus = 18.0 + if bonus_ville { 15.0 } else { 0.0 } + r.bonus_jour + if r.focus { 59.0 } else { 0.0 };
        let retour = taux_retour(bonus);
        let atelier = frais_atelier(valeur, r);
        let cout = achat * (1.0 - retour) + atelier;

        // Revente dans la même ville : vente directe, ou ordre de vente si le prix est raisonnable.
        let mut ventes_mediane = ventes.get(rec.id.as_str()).cloned().unwrap_or_default();
        ventes_mediane.sort_by(|a, b| a.total_cmp(b));
        let mediane = (ventes_mediane.len() >= 3).then(|| ventes_mediane[ventes_mediane.len() / 2]);
        let mut options = Vec::new();
        if p.achat_max > 0.0 && p.age_achat_h <= max {
            options.push((net_vente_directe(p.achat_max, r), true, p.achat_max, p.age_achat_h));
        }
        if p.vente_min > 0.0 && p.age_vente_h <= max && mediane.is_some_and(|m| p.vente_min <= 2.0 * m) {
            options.push((net_ordre_vente(p.vente_min, r), false, p.vente_min, p.age_vente_h));
        }
        // À profit proche, la vente directe gagne (argent tout de suite).
        let Some((net, directe, brut, age_v)) = options.into_iter()
            .max_by(|a, b| (a.0 * if a.1 { 1.25 } else { 1.0 }).total_cmp(&(b.0 * if b.1 { 1.25 } else { 1.0 })))
        else { continue };
        let profit = net - cout;
        sortie.push(Craft {
            objet: rec.id.clone(),
            nom: rec.nom.clone(),
            cat: rec.cat.clone(),
            bonus_ville,
            ressources: lignes,
            achat_ressources: achat,
            retour_pct: retour * 100.0,
            atelier,
            cout,
            vente_nette: net,
            vente_directe: directe,
            prix_vente: brut,
            profit,
            marge_pct: profit / cout * 100.0,
            focus: if r.focus { rec.focus } else { 0.0 },
            age_h: age.max(age_v),
        });
    }
    sortie.sort_by(|a, b| b.profit.total_cmp(&a.profit));
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prix(objet: &str, ville: &str, vente: f64, achat: f64) -> Prix {
        Prix { objet: objet.into(), ville: ville.into(), vente_min: vente, achat_max: achat, age_vente_h: 1.0, age_achat_h: 1.0 }
    }

    fn arc() -> Recette {
        Recette { id: "T4_2H_BOW".into(), nom: "Arc".into(), cat: "bow".into(), ress: vec![("T4_PLANKS".into(), 32.0)], focus: 1715.0 }
    }

    #[test]
    fn identifiants() {
        assert_eq!(tier_ench("T5_2H_BOW@1"), (5, 1));
        assert_eq!(tier_ench("T4_PLANKS"), (4, 0));
    }

    #[test]
    fn arc_a_lymhurst_avec_bonus() {
        // 32 planches à 100 = 3 200. Lymhurst : 18 + 15 = 33 % de bonus -> retour 24,8 %.
        // Atelier : valeur 32 × 16 = 512 × 0,1125 × 5 = 288. Coût = 3 200 × 0,752 + 288 ≈ 2 694.
        // Vente directe 4 000 - 8 % = 3 680 -> profit ≈ 986.
        let p = vec![prix("T4_PLANKS", "Lymhurst", 100.0, 0.0), prix("T4_2H_BOW", "Lymhurst", 0.0, 4000.0)];
        let c = &crafts(&p, &[arc()], "Lymhurst", &Reglages::default())[0];
        assert!(c.bonus_ville && c.vente_directe);
        assert!((c.retour_pct - 24.81).abs() < 0.01);
        assert!((c.cout - 2694.0).abs() < 1.0, "{}", c.cout);
        assert!((c.profit - 986.0).abs() < 1.0);
    }

    #[test]
    fn pas_de_bonus_ailleurs_et_ressource_manquante() {
        let p = vec![prix("T4_PLANKS", "Thetford", 100.0, 0.0), prix("T4_2H_BOW", "Thetford", 0.0, 4000.0)];
        let c = &crafts(&p, &[arc()], "Thetford", &Reglages::default())[0];
        assert!(!c.bonus_ville);
        assert!(crafts(&p, &[arc()], "Martlock", &Reglages::default()).is_empty());
    }
}
