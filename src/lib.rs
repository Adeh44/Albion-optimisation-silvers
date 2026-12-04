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

/// Ville bonus pour raffiner les peaux (+40 %), vérifié sur 5 sources en novembre 2026.
pub const VILLE_RAFFINAGE_PEAU: &str = "Martlock";

/// Ville bonus pour fabriquer les armures en cuir (+15 %), vérifié sur 4 sources en novembre 2026.
pub const VILLE_CRAFT_VESTE: &str = "Thetford";

use serde::{Deserialize, Serialize};

pub mod transport;
pub mod ville;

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

/// Coût de base en focus (avant réduction par ta spé), tiré des données officielles du jeu (ao-bin-dumps).
/// Index = (tier - 4) + enchantement.
pub fn focus_base(famille: &str, tier: u8, ench: u8) -> f64 {
    const CUIR: [f64; 7] = [54.0, 94.0, 164.0, 287.0, 503.0, 880.0, 1539.0];
    const VESTE: [f64; 7] = [858.0, 1501.0, 2626.0, 4596.0, 8042.0, 14074.0, 24630.0];
    let i = ((tier as usize).saturating_sub(4) + ench as usize).min(6);
    if famille == "veste" { VESTE[i] } else { CUIR[i] }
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

/// Ventes passées d'un objet dans une ville (une ligne par jour).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Historique {
    pub objet: String,
    pub ville: String,
    /// (il y a combien de jours, nombre d'objets vendus ce jour-là)
    pub jours: Vec<(f64, f64)>,
}

pub struct Marche {
    pub prix: Vec<Prix>,
    pub reglages: Reglages,
    pub historique: Vec<Historique>,
}

/// Un des 4 gains possibles d'une affaire.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variante {
    /// true = tu récoltes les peaux toi-même, false = tu les achètes.
    pub recolte: bool,
    pub focus: bool,
    /// Silvers gagnés par objet vendu (None si une ressource manque au marché).
    pub gain: Option<f64>,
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
    /// Âge du prix de revente, en heures.
    pub age_prix_h: f64,
    /// Objets vendus par jour dans la ville de revente (moyenne 7 jours).
    pub ventes_jour: Option<f64>,
    pub gains: Vec<Variante>,
    pub etapes: Vec<String>,
    /// Silvers gagnés en plus grâce au focus, pour 1 000 focus dépensés (au pire, sans spé).
    pub silvers_par_1000_focus: Option<f64>,
}

fn ench_bas(tier: u8, ench: u8) -> u8 {
    if tier == 4 { 0 } else { ench }
}

fn nom_cuir(tier: u8, ench: u8) -> String {
    format!("cuir T{tier}.{ench}")
}

fn arrondi(x: f64) -> String {
    let n = x.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { out.push(' '); }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Un prix de moins de FRAIS_H heures est "frais".
pub const FRAIS_H: f64 = 6.0;

/// Si un objet a au moins un prix frais quelque part, on oublie ses prix plus vieux des autres villes
/// (sinon un vieux prix de 23 h peut battre un prix scanné il y a 10 min).
/// S'il n'y a que des vieux prix, on les garde : l'âge reste affiché sur la carte.
pub fn privilegier_frais(mut prix: Vec<Prix>) -> Vec<Prix> {
    use std::collections::HashSet;
    let vente_fraiche: HashSet<String> = prix.iter()
        .filter(|p| p.vente_min > 0.0 && p.age_vente_h <= FRAIS_H).map(|p| p.objet.clone()).collect();
    let achat_frais: HashSet<String> = prix.iter()
        .filter(|p| p.achat_max > 0.0 && p.age_achat_h <= FRAIS_H).map(|p| p.objet.clone()).collect();
    for p in &mut prix {
        if p.age_vente_h > FRAIS_H && vente_fraiche.contains(&p.objet) { p.vente_min = 0.0; }
        if p.age_achat_h > FRAIS_H && achat_frais.contains(&p.objet) { p.achat_max = 0.0; }
    }
    prix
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

    /// Meilleure revente via ordre de vente : (net de taxes, ville, prix affiché, âge en heures).
    pub fn meilleure_revente(&self, objet: &str) -> Option<(f64, String, f64, f64)> {
        let r = &self.reglages;
        self.lignes(objet)
            .filter(|p| p.vente_min > 0.0 && p.age_vente_h <= r.age_max_h)
            .map(|p| (net_ordre_vente(p.vente_min, r), p.ville.clone(), p.vente_min, p.age_vente_h))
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

    /// Moyenne des ventes par jour sur 7 jours.
    pub fn ventes_par_jour(&self, objet: &str, ville: &str) -> Option<f64> {
        let h = self.historique.iter().find(|h| h.objet == objet && h.ville == ville)?;
        let total: f64 = h.jours.iter().filter(|(age, _)| *age <= 7.0).map(|(_, n)| n).sum();
        Some(total / 7.0)
    }

    fn retour_raffinage(&self, focus: bool) -> f64 {
        let r = &self.reglages;
        taux_retour(18.0 + 40.0 + r.bonus_jour + if focus { 59.0 } else { 0.0 })
    }

    fn retour_craft(&self, focus: bool) -> f64 {
        let r = &self.reglages;
        taux_retour(
            18.0 + if r.veste_en_ville_bonus { 15.0 } else { 0.0 }
                + r.bonus_jour
                + if focus { 59.0 } else { 0.0 },
        )
    }

    /// Coût d'1 cuir raffiné. `peau` = combien te coûte une peau (0 si tu la récoltes).
    fn cout_cuir(&self, tier: u8, ench: u8, peau: f64, focus: bool) -> Option<f64> {
        let (bas, _) = self.achat_le_moins_cher(&id_objet("LEATHER", tier - 1, ench_bas(tier, ench)))?;
        Some(
            (peaux_par_cuir(tier) * peau + bas) * (1.0 - self.retour_raffinage(focus))
                + frais_atelier(valeur_ressource(tier, ench), &self.reglages),
        )
    }

    /// Coût d'1 veste à partir d'un prix de cuir.
    fn cout_veste(&self, tier: u8, ench: u8, cuir: f64, focus: bool) -> f64 {
        16.0 * cuir * (1.0 - self.retour_craft(focus))
            + frais_atelier(16.0 * valeur_ressource(tier, ench), &self.reglages)
    }

    fn ligne_focus(&self, gains: &[Variante], famille: &str, tier: u8, ench: u8) -> String {
        let g = |rec: bool, f: bool| gains.iter().find(|v| v.recolte == rec && v.focus == f).and_then(|v| v.gain);
        let focus = focus_base(famille, tier, ench);
        match (g(false, true), g(false, false)) {
            (Some(a), Some(b)) => format!(
                "🔮 Focus : +{} par objet, pour {} focus maximum (moins avec ta spé). Soit au moins {} silvers par 1 000 focus. Sans premium ton focus ne revient pas : compare ce chiffre entre les affaires et dépense-le là où il est le plus haut.",
                arrondi(a - b),
                arrondi(focus),
                arrondi((a - b) / focus * 1000.0)
            ),
            _ => "🔮 Focus : pas assez de prix pour estimer son effet.".into(),
        }
    }

    /// Raffiner 1 cuir à Martlock.
    pub fn cuir(&self, tier: u8, ench: u8) -> Option<Resultat> {
        let r = &self.reglages;
        let id_peau = id_objet("HIDE", tier, ench);
        let id_cuir = id_objet("LEATHER", tier, ench);
        let peau_brute = self.valeur_brute(&id_peau)?;
        let (vente, ville, prix_affiche, age) = self.meilleure_revente(&id_cuir)?;
        let cout = self.cout_cuir(tier, ench, peau_brute, r.focus)?;
        let achat_peau = self.achat_le_moins_cher(&id_peau);

        let mut gains = Vec::new();
        for recolte in [true, false] {
            for focus in [false, true] {
                let peau = if recolte { Some(0.0) } else { achat_peau.as_ref().map(|p| p.0) };
                let gain = peau.and_then(|p| self.cout_cuir(tier, ench, p, focus)).map(|c| vente - c);
                gains.push(Variante { recolte, focus, gain });
            }
        }

        let n = peaux_par_cuir(tier);
        let (bas, ville_bas) = self.achat_le_moins_cher(&id_objet("LEATHER", tier - 1, ench_bas(tier, ench)))?;
        let retour = self.retour_raffinage(r.focus);
        let mut etapes = vec![match &achat_peau {
            Some((p, v)) => format!("🧺 Récolte {n} peaux T{tier}.{ench} par cuir, ou achète-les à {v} ({} pièce).", arrondi(*p)),
            None => format!("🧺 Récolte {n} peaux T{tier}.{ench} par cuir (personne n'en vend en ce moment)."),
        }];
        etapes.push(format!(
            "🛒 Achète 1 {} par cuir à {ville_bas} ({} pièce).",
            nom_cuir(tier - 1, ench_bas(tier, ench)),
            arrondi(bas)
        ));
        etapes.push(format!(
            "🔥 Raffine à {VILLE_RAFFINAGE_PEAU} (ville bonus des peaux), idéalement un jour de bonus. Le retour de ressources te rend environ {:.0} % des matières : relance avec ce qui revient.",
            retour * 100.0
        ));
        etapes.push(self.ligne_focus(&gains, "cuir", tier, ench));
        etapes.push(format!(
            "💰 Vends à {ville} par ordre de vente vers {} pièce (tu touches {} après taxes).",
            arrondi(prix_affiche),
            arrondi(vente)
        ));
        etapes.push(format!(
            "🪙 Comparaison : vendre tes {n} peaux brutes te rapporterait {} tout de suite.",
            arrondi(n * peau_brute)
        ));

        Some(resultat(
            format!("Cuir T{tier}.{ench}"), "cuir", tier, ench, cout, vente, ville.clone(), age,
            self.ventes_par_jour(&id_cuir, &ville), gains, etapes,
        ))
    }

    /// Fabriquer 1 veste de mercenaire.
    pub fn veste(&self, tier: u8, ench: u8) -> Option<Resultat> {
        let r = &self.reglages;
        let id_veste = id_objet("ARMOR_LEATHER_SET1", tier, ench);
        let (cuir, ville_cuir) = self.achat_le_moins_cher(&id_objet("LEATHER", tier, ench))?;
        let (vente, ville, prix_affiche, age) = self.meilleure_revente(&id_veste)?;
        let cout = self.cout_veste(tier, ench, cuir, r.focus);

        let mut gains = Vec::new();
        for recolte in [true, false] {
            for focus in [false, true] {
                // Récolté : tu fais ton cuir toi-même avec tes peaux ; acheté : tu achètes le cuir.
                let prix_cuir = if recolte { self.cout_cuir(tier, ench, 0.0, focus) } else { Some(cuir) };
                let gain = prix_cuir.map(|c| vente - self.cout_veste(tier, ench, c, focus));
                gains.push(Variante { recolte, focus, gain });
            }
        }

        let retour = self.retour_craft(r.focus);
        let etapes = vec![
            format!(
                "🛒 Achète 16 {} à {ville_cuir} ({} pièce), ou fabrique-le toi-même : regarde la fiche Cuir T{tier}.{ench}.",
                nom_cuir(tier, ench),
                arrondi(cuir)
            ),
            format!(
                "🔨 Fabrique à {VILLE_CRAFT_VESTE} (ville bonus des armures en cuir), idéalement un jour de bonus. Le retour te rend environ {:.0} % du cuir : relance avec ce qui revient.",
                retour * 100.0
            ),
            self.ligne_focus(&gains, "veste", tier, ench),
            format!(
                "💰 Vends à {ville} par ordre de vente vers {} pièce (tu touches {} après taxes).",
                arrondi(prix_affiche),
                arrondi(vente)
            ),
        ];

        Some(resultat(
            format!("Veste de mercenaire T{tier}.{ench}"), "veste", tier, ench, cout, vente, ville.clone(), age,
            self.ventes_par_jour(&id_veste, &ville), gains, etapes,
        ))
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

/// Objets dont on veut l'historique de ventes (ce qu'on revend).
pub fn objets_vendus() -> Vec<String> {
    let mut v = Vec::new();
    for t in TIERS {
        for e in ENCHS {
            v.push(id_objet("LEATHER", t, e));
            v.push(id_objet("ARMOR_LEATHER_SET1", t, e));
        }
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn resultat(
    nom: String, famille: &str, tier: u8, ench: u8, cout: f64, vente_nette: f64, ville_vente: String,
    age_prix_h: f64, ventes_jour: Option<f64>, gains: Vec<Variante>, etapes: Vec<String>,
) -> Resultat {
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
        silvers_par_1000_focus: {
            let g = |f: bool| gains.iter().find(|v| !v.recolte && v.focus == f).and_then(|v| v.gain);
            match (g(true), g(false)) {
                (Some(a), Some(b)) => Some((a - b) / focus_base(famille, tier, ench) * 1000.0),
                _ => None,
            }
        },
        age_prix_h,
        ventes_jour,
        gains,
        etapes,
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn prix_frais_battent_les_vieux() {
        let p = |ville: &str, vente: f64, age: f64| Prix { objet: "V".into(), ville: ville.into(), vente_min: vente, achat_max: 0.0, age_vente_h: age, age_achat_h: age };
        let garde = privilegier_frais(vec![p("Martlock", 79_985.0, 23.0), p("Lymhurst", 39_983.0, 0.2)]);
        assert_eq!(garde[0].vente_min, 0.0);
        assert_eq!(garde[1].vente_min, 39_983.0);
        // Que des vieux prix : on les garde.
        let garde = privilegier_frais(vec![p("Martlock", 79_985.0, 23.0)]);
        assert_eq!(garde[0].vente_min, 79_985.0);
    }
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
    fn focus_donnees_officielles() {
        assert_eq!(focus_base("cuir", 4, 0), 54.0);
        assert_eq!(focus_base("cuir", 8, 2), 1539.0);
        assert_eq!(focus_base("veste", 4, 1), 1501.0);
    }

    #[test]
    fn milliers() {
        assert_eq!(arrondi(1234567.4), "1 234 567");
        assert_eq!(arrondi(-950.0), "-950");
    }

    #[test]
    fn noms_des_objets() {
        assert_eq!(id_objet("HIDE", 4, 0), "T4_HIDE");
        assert_eq!(id_objet("HIDE", 5, 1), "T5_HIDE_LEVEL1@1");
        assert_eq!(id_objet("ARMOR_LEATHER_SET1", 4, 2), "T4_ARMOR_LEATHER_SET1@2");
    }
}
