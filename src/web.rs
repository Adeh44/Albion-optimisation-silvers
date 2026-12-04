//! Pont entre la page web (JavaScript) et le calcul Rust.
//! La page envoie un JSON { reglages, prix } et reçoit la liste des résultats en JSON.

use crate::{objets_a_suivre, objets_vendus, Historique, Marche, Prix, Reglages};
use serde::Deserialize;

#[derive(Deserialize)]
struct Entree {
    reglages: Reglages,
    prix: Vec<Prix>,
    #[serde(default)]
    historique: Vec<Historique>,
}

static mut SORTIE: Vec<u8> = Vec::new();

/// La page réserve de la place pour écrire son JSON.
#[no_mangle]
pub extern "C" fn reserver(taille: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(taille);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

fn sortir(texte: String) -> *const u8 {
    // Une seule page, un seul fil : pas de risque de collision ici.
    unsafe {
        SORTIE = texte.into_bytes();
        #[allow(static_mut_refs)]
        SORTIE.as_ptr()
    }
}

#[no_mangle]
pub extern "C" fn taille_sortie() -> usize {
    #[allow(static_mut_refs)]
    unsafe { SORTIE.len() }
}

/// Liste des objets à demander à l'API des prix.
#[no_mangle]
pub extern "C" fn objets() -> *const u8 {
    sortir(objets_a_suivre().join(","))
}

/// Liste des objets dont on veut l'historique de ventes.
#[no_mangle]
pub extern "C" fn objets_historique() -> *const u8 {
    sortir(objets_vendus().join(","))
}

/// Le calcul complet.
#[no_mangle]
pub extern "C" fn calculer(ptr: *mut u8, taille: usize) -> *const u8 {
    let octets = unsafe { Vec::from_raw_parts(ptr, taille, taille) };
    let texte = match serde_json::from_slice::<Entree>(&octets) {
        Ok(e) => {
            let marche = Marche { prix: crate::privilegier_frais(e.prix), reglages: e.reglages, historique: e.historique };
            serde_json::to_string(&marche.tout_calculer()).unwrap_or_else(|_| "[]".into())
        }
        Err(err) => format!("{{\"erreur\":{:?}}}", err.to_string()),
    };
    sortir(texte)
}

#[derive(Deserialize)]
struct EntreeTransport {
    reglages: Reglages,
    transport: crate::transport::ReglagesTransport,
    prix: Vec<Prix>,
    objets: Vec<crate::transport::ObjetInfo>,
}

/// Les affaires de transport entre villes.
#[no_mangle]
pub extern "C" fn transporter(ptr: *mut u8, taille: usize) -> *const u8 {
    let octets = unsafe { Vec::from_raw_parts(ptr, taille, taille) };
    let texte = match serde_json::from_slice::<EntreeTransport>(&octets) {
        Ok(e) => serde_json::to_string(&crate::transport::trajets(&crate::privilegier_frais(e.prix), &e.objets, &e.reglages, &e.transport))
            .unwrap_or_else(|_| "[]".into()),
        Err(err) => format!("{{\"erreur\":{:?}}}", err.to_string()),
    };
    sortir(texte)
}

#[derive(Deserialize)]
struct EntreeVille {
    reglages: Reglages,
    ville: String,
    prix: Vec<Prix>,
    recettes: Vec<crate::ville::Recette>,
}

/// Mode « une seule ville » : les crafts classés du plus rentable au moins rentable.
#[no_mangle]
pub extern "C" fn crafter_ville(ptr: *mut u8, taille: usize) -> *const u8 {
    let octets = unsafe { Vec::from_raw_parts(ptr, taille, taille) };
    let texte = match serde_json::from_slice::<EntreeVille>(&octets) {
        Ok(e) => serde_json::to_string(&crate::ville::crafts(&crate::privilegier_frais(e.prix), &e.recettes, &e.ville, &e.reglages))
            .unwrap_or_else(|_| "[]".into()),
        Err(err) => format!("{{\"erreur\":{:?}}}", err.to_string()),
    };
    sortir(texte)
}
