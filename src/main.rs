//! L'outil en ligne de commande : récupère les prix Europe puis affiche les meilleures occasions.
//!
//! Options : --focus  --premium  --bonus-jour 10  --veste-sans-bonus  --atelier 500

use chrono::{NaiveDateTime, Utc};
use outil_silvers::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Ligne {
    item_id: String,
    city: String,
    sell_price_min: f64,
    sell_price_min_date: String,
    buy_price_max: f64,
    buy_price_max_date: String,
}

fn age_heures(date: &str) -> f64 {
    match NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%M:%S") {
        Ok(d) => (Utc::now().naive_utc() - d).num_minutes() as f64 / 60.0,
        Err(_) => f64::INFINITY,
    }
}

fn lire_reglages() -> Reglages {
    let args: Vec<String> = std::env::args().collect();
    let valeur = |nom: &str| {
        args.iter()
            .position(|a| a == nom)
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse::<f64>().ok())
    };
    let mut r = Reglages::default();
    r.focus = args.iter().any(|a| a == "--focus");
    r.premium = args.iter().any(|a| a == "--premium");
    r.veste_en_ville_bonus = !args.iter().any(|a| a == "--veste-sans-bonus");
    if let Some(b) = valeur("--bonus-jour") { r.bonus_jour = b; }
    if let Some(a) = valeur("--atelier") { r.frais_atelier = a; }
    r
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let reglages = lire_reglages();
    let tiers = 4..=8u8;
    let enchs = 0..=2u8;

    let mut objets = vec![id_objet("LEATHER", 3, 0)];
    for t in tiers.clone() {
        for e in enchs.clone() {
            for base in ["HIDE", "LEATHER", "ARMOR_LEATHER_SET1"] {
                objets.push(id_objet(base, t, e));
            }
        }
    }
    let url = format!(
        "https://europe.albion-online-data.com/api/v2/stats/prices/{}.json?locations={}&qualities=1",
        objets.join(","),
        VILLES.join(",").replace(' ', "%20")
    );
    println!("📡 Je récupère les prix du marché Europe...");
    // Connexion sécurisée avec les certificats du système, et proxy si l'ordi en utilise un.
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(native_tls::TlsConnector::new()?))
        .try_proxy_from_env(true)
        .build();
    let lignes: Vec<Ligne> = agent.get(&url).call()?.into_json()?;
    let prix = lignes
        .into_iter()
        .map(|l| Prix {
            age_vente_h: age_heures(&l.sell_price_min_date),
            age_achat_h: age_heures(&l.buy_price_max_date),
            objet: l.item_id,
            ville: l.city,
            vente_min: l.sell_price_min,
            achat_max: l.buy_price_max,
        })
        .collect();
    let marche = Marche { prix, reglages: reglages.clone() };

    let mut resultats = Vec::new();
    for t in tiers {
        for e in enchs.clone() {
            resultats.extend(marche.cuir(t, e));
            resultats.extend(marche.veste(t, e));
        }
    }
    resultats.sort_by(|a, b| b.profit.total_cmp(&a.profit));

    println!(
        "⚙️  Focus : {} | Premium : {} | Bonus du jour : {} % | Veste en ville bonus : {}\n",
        oui_non(reglages.focus),
        oui_non(reglages.premium),
        reglages.bonus_jour,
        oui_non(reglages.veste_en_ville_bonus)
    );
    for r in &resultats {
        let medaille = if r.profit > 0.0 { "💰" } else { "💀" };
        println!(
            "{medaille} {:<38} coût {:>7.0}  vente {:>7.0} ({:<13})  profit {:>+7.0}  ({:>+4.0} %)",
            r.nom, r.cout, r.vente_nette, r.ville_vente, r.profit, r.marge_pct
        );
    }
    if resultats.is_empty() {
        println!("Aucun prix assez récent trouvé 🤷");
    }
    Ok(())
}

fn oui_non(b: bool) -> &'static str {
    if b { "oui" } else { "non" }
}
