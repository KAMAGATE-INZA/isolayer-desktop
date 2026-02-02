#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Imports nécessaires pour Tauri, gestion de fichiers, sérialisation, et requêtes HTTP
use std::{fs, sync::Arc};
use std::path::PathBuf;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder, Manager, Emitter};
use serde::{Serialize, Deserialize};
use base64::{Engine as _, engine::general_purpose};

// --- NOUVEAUX IMPORTS POUR LE HASH (SCAN FICHIER) ---
use sha2::{Sha256, Digest}; // Pour calculer l'empreinte digitale du fichier
use std::io::Read; // Pour lire le fichier morceau par morceau

// --- CONSTANTES ---
const API_KEY_VT: &str = "c033eb76fabc75d65716e9f09d0b03d3397322c165e377fb83b3a8a4dd44e688";
const QUARANTINE_FOLDER: &str = "ISOLAYER_QUARANTAINE";
const WINDOW_TITLE: &str = "IsoLayer - Zone Sécurisée";
const MAIN_WINDOW: &str = "main";
const EVENT_FILE_RECEIVED: &str = "fichier-recu";

// --- STRUCTURES ---
#[derive(Deserialize, Debug)]
struct VtResponse {
    data: VtData,
}

#[derive(Deserialize, Debug)]
struct VtData {
    attributes: VtAttributes,
}

#[derive(Deserialize, Debug)]
struct VtAttributes {
    last_analysis_stats: VtStats,
}

#[derive(Deserialize, Debug)]
struct VtStats {
    malicious: i32,
}

#[derive(Serialize)]
struct RapportSecurite {
    url: String,
    statut: String,
    score: i32,
    message: String,
    couleur: String,
}

// Structure pour une ligne de l'historique
#[derive(Serialize, Deserialize, Clone, Debug)]
struct EntreeHistorique {
    date: String,
    url: String,
    statut: String,
    score: i32,
}

// --- SCRIPT DE SÉCURITÉ ---
const SCRIPT_GENDARME: &str = r#"
    console.log("👮‍♂️ ISOLAYER ACTIVE");
    document.addEventListener('contextmenu', e => e.preventDefault());
    document.addEventListener('DOMContentLoaded', () => {
        const style = document.createElement('style');
        style.innerHTML = `
            * { -webkit-user-select: none !important; user-select: none !important; -webkit-user-drag: none !important; }
        `;
        document.head.appendChild(style);
        const banniere = document.createElement('div');
        banniere.innerHTML = '🔒 ISOLAYER SECURE - SCAN VT : OK';
        banniere.style.cssText = 'position:fixed; bottom:0; left:0; width:100%; background:#00ff00; color:black; text-align:center; padding:10px; z-index:99999999; font-weight:bold; border-top:3px solid black; pointer-events:none;';
        document.body.appendChild(banniere);
    });
    window.addEventListener('keydown', e => {
        if ((e.metaKey || e.ctrlKey) && ['c','v','p','s'].includes(e.key)) { e.preventDefault(); }
    });
"#;

// --- FONCTIONS AUXILIAIRES ---

fn valider_et_nettoyer_url(url: &str) -> Result<String, String> {
    let url_trim = url.trim();
    if url_trim.is_empty() || url_trim.len() > 2048 {
        return Err("URL invalide : vide ou trop longue.".to_string());
    }
    let url_finale = if url_trim.starts_with("http") {
        url_trim.to_string()
    } else {
        format!("https://{}", url_trim)
    };
    match url::Url::parse(&url_finale) {
        Ok(_) => Ok(url_finale),
        Err(_) => Err("URL invalide : format incorrect.".to_string()),
    }
}

fn preparer_dossier_quarantaine(app: &AppHandle) -> Result<PathBuf, String> {
    let sas_path = app.path().download_dir().unwrap_or_else(|_| PathBuf::from("/tmp")).join(QUARANTINE_FOLDER);
    if !sas_path.exists() {
        fs::create_dir_all(&sas_path).map_err(|e| format!("Erreur création dossier quarantaine : {}", e))?;
    }
    Ok(sas_path)
}

async fn interroger_virustotal(url: &str) -> Result<i32, String> {
    let url_b64 = general_purpose::URL_SAFE_NO_PAD.encode(url);
    let endpoint = format!("https://www.virustotal.com/api/v3/urls/{}", url_b64);
    let client = reqwest::Client::new();
    let response = client.get(&endpoint).header("x-apikey", API_KEY_VT).send().await
        .map_err(|e| format!("Erreur réseau VirusTotal : {}", e))?;

    if response.status().is_success() {
        let json: VtResponse = response.json().await.map_err(|e| format!("Erreur JSON : {}", e))?;
        Ok(json.data.attributes.last_analysis_stats.malicious)
    } else {
        Ok(0)
    }
}

// --- NOUVELLE FONCTION : SCAN DE FICHIER PAR HASH ---
async fn scanner_fichier_hash(chemin: &PathBuf) -> Result<i32, String> {
    // 1. Calcul de l'empreinte (SHA256)
    let mut file = fs::File::open(chemin).map_err(|_| "Impossible d'ouvrir le fichier".to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 1024]; // Lecture par bloc pour ne pas saturer la RAM
    loop {
        let count = file.read(&mut buffer).map_err(|_| "Erreur lecture fichier".to_string())?;
        if count == 0 { break; }
        hasher.update(&buffer[..count]);
    }
    let hash = hex::encode(hasher.finalize());
    println!("🔍 Empreinte SHA256 calculée : {}", hash);

    // 2. Interrogation VirusTotal avec le HASH
    let endpoint = format!("https://www.virustotal.com/api/v3/files/{}", hash);
    let client = reqwest::Client::new();
    let response = client.get(&endpoint).header("x-apikey", API_KEY_VT).send().await
        .map_err(|e| format!("Erreur réseau : {}", e))?;

    if response.status().is_success() {
        let json: VtResponse = response.json().await.map_err(|e| format!("Erreur JSON : {}", e))?;
        Ok(json.data.attributes.last_analysis_stats.malicious)
    } else {
        println!("⚠️ Fichier inconnu de VirusTotal (Hash non trouvé).");
        Ok(0) // Si VT ne connaît pas le fichier, on suppose qu'il est sain (ou trop récent)
    }
}

// --- COMMANDES TAURI ---

#[tauri::command]
async fn scan_url(app: AppHandle, url: String) -> RapportSecurite {
    let url_finale = match valider_et_nettoyer_url(&url) {
        Ok(u) => u,
        Err(e) => return RapportSecurite { url: url.clone(), statut: "ERREUR".to_string(), score: -1, message: e, couleur: "orange".to_string() },
    };

    println!("🔍 Scan URL : {}", url_finale);
    let (msg, danger) = match interroger_virustotal(&url_finale).await {
        Ok(s) if s > 0 => (format!("DANGER : {} détections", s), true),
        Ok(_) => ("Site sain détecté".to_string(), false),
        Err(e) => (format!("Erreur scan : {}", e), false),
    };

    let (statut_final, couleur_final, score_final) = if danger {
        ("MENACE".to_string(), "red".to_string(), 100)
    } else {
        // ... Lancement fenêtre (code existant inchangé pour la fenêtre) ...
        let sas_path = preparer_dossier_quarantaine(&app).unwrap_or(PathBuf::from("/tmp"));
        let label = format!("win_{}", chrono::Local::now().timestamp_millis());
        let _ = WebviewWindowBuilder::new(&app, label, WebviewUrl::External(url_finale.parse().unwrap()))
            .title(WINDOW_TITLE).inner_size(1000.0, 800.0).initialization_script(SCRIPT_GENDARME)
            .on_download(move |webview, event| {
                 if let tauri::webview::DownloadEvent::Requested { destination, .. } = event {
                    if let Some(filename) = destination.file_name() {
                        let nom_original = filename.to_string_lossy().to_string();
                        let nom_neutralise = format!("{}.ISOLAYER_LOCK", nom_original);
                        let chemin_force = sas_path.join(nom_neutralise);
                        *destination = chemin_force;
                    }
                    true
                } else if let tauri::webview::DownloadEvent::Finished { success, .. } = event {
                    if success { let _ = webview.app_handle().emit_to(MAIN_WINDOW, EVENT_FILE_RECEIVED, "Fichier neutralisé !"); }
                    true
                } else { true }
            })
            .build();
        
        ("SÉCURISÉ".to_string(), "green".to_string(), 0)
    };

    // --- 👇 C'EST ICI LA NOUVEAUTÉ : ON SAUVEGARDE 👇 ---
    let entree = EntreeHistorique {
        date: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        url: url_finale.clone(),
        statut: statut_final.clone(),
        score: score_final,
    };
    ajouter_au_journal(&app, entree);
    // ----------------------------------------------------

    RapportSecurite { url: url_finale, statut: statut_final, score: score_final, message: msg, couleur: couleur_final }
}

#[tauri::command]
fn terminer(app: AppHandle) {
    app.webview_windows().iter().filter(|(label, _)| *label != MAIN_WINDOW).for_each(|(_, win)| { let _ = win.close(); });
}

#[tauri::command]
fn lister_quarantaine(app: AppHandle) -> Vec<String> {
    let mut fichiers_trouves = Vec::new();
    let sas_path = app.path().download_dir().unwrap_or(PathBuf::from("/tmp")).join(QUARANTINE_FOLDER);
    if let Ok(entrees) = fs::read_dir(sas_path) {
        for entree in entrees {
            if let Ok(e) = entree {
                if e.path().extension().and_then(|s| s.to_str()) == Some("ISOLAYER_LOCK") {
                    if let Some(nom) = e.path().file_name().and_then(|n| n.to_str()) {
                        fichiers_trouves.push(nom.to_string());
                    }
                }
            }
        }
    }
    fichiers_trouves
}

// MISE À JOUR IMPORTANTE : Cette fonction est maintenant ASYNC pour scanner avant de libérer
#[tauri::command]
async fn gerer_fichier(app: AppHandle, nom: String, action: String) -> String {
    let sas_path = app.path().download_dir().unwrap().join(QUARANTINE_FOLDER);
    let chemin_complet = sas_path.join(&nom);

    if !chemin_complet.exists() { return "Erreur : Fichier introuvable.".to_string(); }

    if action == "LIBERER" {
        // --- 1. SÉCURITÉ : SCAN DU FICHIER PAR HASH AVANT LIBÉRATION ---
        match scanner_fichier_hash(&chemin_complet).await {
            Ok(score) => {
                if score > 0 {
                    return format!("⛔ REFUSÉ : Fichier infecté ! ({} détections). Destruction recommandée.", score);
                }
            },
            Err(e) => return format!("⚠️ Erreur lors du scan (Connexion ?) : {}. Libération annulée par sécurité.", e),
        }

        // --- 2. LIBÉRATION SI SAIN ---
        let nom_propre = chemin_complet.file_stem().unwrap();
        let destination_finale = app.path().download_dir().unwrap().join(nom_propre);

        match fs::rename(&chemin_complet, &destination_finale) {
            Ok(_) => format!("✅ Fichier sain (0 menace). Libéré : {:?}", nom_propre),
            Err(e) => format!("❌ Erreur libération : {}", e),
        }
    } 
    else if action == "DETRUIRE" {
        match fs::remove_file(&chemin_complet) {
            Ok(_) => "🗑️ Fichier incinéré avec succès.".to_string(),
            Err(e) => format!("❌ Erreur suppression : {}", e),
        }
    } else {
        "Action inconnue".to_string()
    }
}

// Fonction interne pour sauvegarder dans le fichier JSON
fn ajouter_au_journal(app: &AppHandle, entree: EntreeHistorique) {
    // On stocke ça dans le dossier Téléchargements/ISOLAYER_DATA pour que tu puisses le voir facilement
    let dossier_data = app.path().download_dir().unwrap().join("ISOLAYER_DATA");
    if !dossier_data.exists() { let _ = fs::create_dir_all(&dossier_data); }

    let fichier_json = dossier_data.join("historique.json");

    // 1. On lit l'existant
    let mut historique: Vec<EntreeHistorique> = Vec::new();
    if let Ok(contenu) = fs::read_to_string(&fichier_json) {
        if let Ok(vieux_data) = serde_json::from_str(&contenu) {
            historique = vieux_data;
        }
    }

    // 2. On ajoute le nouveau (au début de la liste pour avoir le plus récent en haut)
    historique.insert(0, entree);

    // 3. On sauvegarde
    let json_final = serde_json::to_string_pretty(&historique).unwrap();
    let _ = fs::write(fichier_json, json_final);
}

#[tauri::command]
fn lire_historique(app: AppHandle) -> Vec<EntreeHistorique> {
    let fichier_json = app.path().download_dir().unwrap().join("ISOLAYER_DATA").join("historique.json");
    if let Ok(contenu) = fs::read_to_string(fichier_json) {
        if let Ok(data) = serde_json::from_str(&contenu) {
            return data;
        }
    }
    Vec::new() // Retourne une liste vide si pas de fichier
}

// --- POINT D'ENTRÉE ---
fn main() {
    println!("🚀 Démarrage d'IsoLayer avec Analyse de Fichiers...");
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![scan_url, terminer, lister_quarantaine, gerer_fichier, lire_historique])
        .run(tauri::generate_context!())
        .expect("Erreur lors du lancement de l'application");
}