//! Transport : acheter dans une ville, revendre dans une autre.

use crate::{net_ordre_vente, net_vente_directe, Prix, Reglages, VILLES};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Infos d'un objet (poids et facteur de voyage tirés des données du jeu).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjetInfo {
    pub id: String,
    pub nom: String,
    pub poids: f64,
    pub facteur: f64,
    pub groupe: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReglagesTransport {
    /// true = téléportation (Planificateur de voyage), false = à pied (gratuit mais plus long).
    pub teleport: bool,
    /// Multiplicateur du serveur pour la téléportation (exemple publié : 1,156).
    pub multiplicateur: f64,
    /// Âge max d'un prix, en heures.
    pub age_max_h: f64,
}

impl Default for ReglagesTransport {
    fn default() -> Self {
        Self { teleport: true, multiplicateur: 1.156, age_max_h: 12.0 }
    }
}

/// Une affaire de transport.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trajet {
    pub objet: String,
    pub nom: String,
    pub groupe: String,
    pub depart: String,
    pub arrivee: String,
    /// Prix payé à l'achat direct dans la ville de départ.
    pub achat: f64,
    /// Ce que tu touches à l'arrivée, taxes déduites.
    pub vente_nette: f64,
    /// true = vente directe à un ordre d'achat (argent tout de suite), false = ordre de vente (il faut attendre).
    pub vente_directe: bool,
    pub cout_voyage: f64,
    pub profit: f64,
    pub marge_pct: f64,
    /// Âge du prix le plus vieux des deux, en heures.
    pub age_h: f64,
    pub poids: f64,
}

/// Distance entre deux villes : les 5 villes royales forment un anneau
/// Thetford → Fort Sterling → Lymhurst → Bridgewatch → Martlock → Thetford.
/// Voisines = 1, sinon 2. Brecilien est à 2 de tout le monde.
pub fn distance(a: &str, b: &str) -> f64 {
    const ANNEAU: [&str; 5] = ["Thetford", "Fort Sterling", "Lymhurst", "Bridgewatch", "Martlock"];
    match (ANNEAU.iter().position(|v| *v == a), ANNEAU.iter().position(|v| *v == b)) {
        (Some(i), Some(j)) => {
            let d = (i as i32 - j as i32).rem_euclid(5);
            if d == 1 || d == 4 { 1.0 } else { 2.0 }
        }
        _ => 2.0,
    }
}

/// Coût de téléportation d'1 objet sur un trajet.
pub fn cout_teleport(o: &ObjetInfo, a: &str, b: &str, t: &ReglagesTransport) -> f64 {
    150.0 * o.poids * o.facteur * t.multiplicateur * distance(a, b)
}

pub fn trajets(prix: &[Prix], objets: &[ObjetInfo], r: &Reglages, t: &ReglagesTransport) -> Vec<Trajet> {
    let infos: HashMap<&str, &ObjetInfo> = objets.iter().map(|o| (o.id.as_str(), o)).collect();
    let mut par_objet: HashMap<&str, Vec<&Prix>> = HashMap::new();
    for p in prix.iter().filter(|p| VILLES.contains(&p.ville.as_str())) {
        par_objet.entry(p.objet.as_str()).or_default().push(p);
    }

    let mut sortie = Vec::new();
    for (id, lignes) in par_objet {
        let Some(info) = infos.get(id) else { continue };
        // Prix "normal" de l'objet = médiane des ventes des villes. Une annonce à plus de 2× ce prix
        // est sûrement une annonce farfelue que personne n'achètera : on l'ignore.
        let mut ventes: Vec<f64> = lignes.iter()
            .filter(|p| p.vente_min > 0.0 && p.age_vente_h <= t.age_max_h)
            .map(|p| p.vente_min).collect();
        ventes.sort_by(|a, b| a.total_cmp(b));
        let mediane = if ventes.len() >= 3 { Some(ventes[ventes.len() / 2]) } else { None };
        let mut meilleur: Option<Trajet> = None;
        for a in lignes.iter().filter(|p| p.vente_min > 0.0 && p.age_vente_h <= t.age_max_h) {
            for b in lignes.iter().filter(|p| p.ville != a.ville) {
                let voyage = if t.teleport { cout_teleport(info, &a.ville, &b.ville, t) } else { 0.0 };
                // Vente sûre : un ordre d'achat existe déjà à l'arrivée.
                let mut options = Vec::new();
                if b.achat_max > 0.0 && b.age_achat_h <= t.age_max_h {
                    options.push((net_vente_directe(b.achat_max, r), true, b.age_achat_h));
                }
                // Ordre de vente seulement si on a une médiane fiable (3 villes ou plus) et un prix raisonnable.
                if b.vente_min > 0.0 && b.age_vente_h <= t.age_max_h && mediane.is_some_and(|m| b.vente_min <= 2.0 * m) {
                    options.push((net_ordre_vente(b.vente_min, r), false, b.age_vente_h));
                }
                for (net, directe, age_b) in options {
                    let profit = net - a.vente_min - voyage;
                    let cout = a.vente_min + voyage;
                    // On préfère la vente directe : à profit proche, elle gagne.
                    let score = if directe { profit * 1.25 } else { profit };
                    let mieux = meilleur.as_ref().map_or(true, |m| {
                        score > if m.vente_directe { m.profit * 1.25 } else { m.profit }
                    });
                    if profit > 0.0 && mieux {
                        meilleur = Some(Trajet {
                            objet: id.to_string(),
                            nom: info.nom.clone(),
                            groupe: info.groupe.clone(),
                            depart: a.ville.clone(),
                            arrivee: b.ville.clone(),
                            achat: a.vente_min,
                            vente_nette: net,
                            vente_directe: directe,
                            cout_voyage: voyage,
                            profit,
                            marge_pct: profit / cout * 100.0,
                            age_h: a.age_vente_h.max(age_b),
                            poids: info.poids,
                        });
                    }
                }
            }
        }
        // On écarte les miettes : au moins 5 % de marge.
        if let Some(m) = meilleur.filter(|m| m.marge_pct >= 5.0) {
            sortie.push(m);
        }
    }
    sortie.sort_by(|a, b| b.profit.total_cmp(&a.profit));
    sortie.truncate(200);
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_de_l_anneau() {
        assert_eq!(distance("Thetford", "Fort Sterling"), 1.0);
        assert_eq!(distance("Thetford", "Martlock"), 1.0);
        assert_eq!(distance("Thetford", "Lymhurst"), 2.0);
        assert_eq!(distance("Lymhurst", "Brecilien"), 2.0);
    }

    fn prix(ville: &str, vente: f64, achat: f64) -> Prix {
        Prix { objet: "X".into(), ville: ville.into(), vente_min: vente, achat_max: achat, age_vente_h: 1.0, age_achat_h: 1.0 }
    }

    #[test]
    fn annonce_farfelue_ignoree() {
        let o = ObjetInfo { id: "X".into(), nom: "x".into(), poids: 1.0, facteur: 1.0, groupe: "equipement".into() };
        let p = vec![prix("Thetford", 1000.0, 0.0), prix("Lymhurst", 1100.0, 0.0), prix("Martlock", 50000.0, 0.0)];
        let t = ReglagesTransport { teleport: false, ..Default::default() };
        let r = trajets(&p, &[o], &Reglages::default(), &t);
        assert!(r.iter().all(|x| x.arrivee != "Martlock"));
    }

    #[test]
    fn teleport_ressource_t4() {
        // 1 peau T4 : 150 × 0,51 kg × facteur 2 × 1,156 × distance 1 ≈ 177
        let o = ObjetInfo { id: "T4_HIDE".into(), nom: "".into(), poids: 0.51, facteur: 2.0, groupe: "ressource".into() };
        let c = cout_teleport(&o, "Thetford", "Martlock", &ReglagesTransport::default());
        assert!((c - 176.9).abs() < 0.1);
    }
}
