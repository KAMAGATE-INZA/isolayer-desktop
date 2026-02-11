#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// --- IMPORTS ---
// Importations nécessaires pour la gestion des fichiers, chemins, sérialisation, hachage, et fonctionnalités Tauri.
use std::{fs, sync::Arc};
use std::path::PathBuf;
use std::io::Read;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder, Manager, Emitter};
use serde::{Serialize, Deserialize};
use base64::{Engine as _, engine::general_purpose};
use sha2::{Sha256, Digest};
// Import vital pour le Deep Linking, permettant d'ouvrir l'app via des liens externes.
use tauri_plugin_deep_link::DeepLinkExt; 

// --- CONSTANTES ---
// Dossier pour la quarantaine des fichiers téléchargés.
const QUARANTINE_FOLDER: &str = "ISOLAYER_QUARANTAINE";
// Dossier pour les données persistantes de l'app (historique, paramètres).
const DATA_FOLDER: &str = "ISOLAYER_DATA";
// Titre de la fenêtre sécurisée.
const WINDOW_TITLE: &str = "IsoLayer - Zone Sécurisée";
// Nom de la fenêtre principale.
const MAIN_WINDOW: &str = "main";
// Événement émis lorsqu'un fichier est reçu en quarantaine.
const EVENT_FILE_RECEIVED: &str = "fichier-recu";

// --- STRUCTURES ---
// Structure pour les paramètres de l'app, principalement la clé API VirusTotal.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Settings {
    api_key: String,
}

// Structure pour une entrée dans l'historique des scans.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct EntreeHistorique {
    date: String,
    url: String,
    statut: String,
    score: i32,
}

// Structures pour désérialiser la réponse de l'API VirusTotal.
#[derive(Deserialize, Debug)]
struct VtResponse { data: VtData }
#[derive(Deserialize, Debug)]
struct VtData { attributes: VtAttributes }
#[derive(Deserialize, Debug)]
struct VtAttributes { last_analysis_stats: VtStats }
#[derive(Deserialize, Debug)]
struct VtStats { malicious: i32 }

// Structure pour le rapport de sécurité retourné après un scan.
#[derive(Serialize)]
struct RapportSecurite {
    url: String,
    statut: String,
    score: i32,
    message: String,
    couleur: String,
}

// --- SCRIPT DE SÉCURITÉ ---
// Script JavaScript injecté dans la webview pour renforcer la sécurité :
// - Désactive le menu contextuel, la sélection de texte, le drag-and-drop.
// - Ajoute une bannière visible indiquant la navigation protégée.
// - Bloque les raccourcis clavier pour copier/coller/imprimer/sauvegarder.
const SCRIPT_GENDARME: &str = r#"
    console.log("👮‍♂️ ISOLAYER ACTIVE");
    document.addEventListener('contextmenu', e => e.preventDefault());
    document.addEventListener('DOMContentLoaded', () => {
        const style = document.createElement('style');
        style.innerHTML = `* { -webkit-user-select: none !important; user-select: none !important; -webkit-user-drag: none !important; }`;
        document.head.appendChild(style);
        const banniere = document.createElement('div');
        banniere.innerHTML = '🔒 ISOLAYER SECURE - NAVIGATION PROTÉGÉE';
        banniere.style.cssText = 'position:fixed; bottom:0; left:0; width:100%; background:#00d4aa; color:black; text-align:center; padding:10px; z-index:99999999; font-weight:bold; border-top:3px solid black; pointer-events:none;';
        document.body.appendChild(banniere);
    });
    window.addEventListener('keydown', e => {
        if ((e.metaKey || e.ctrlKey) && ['c','v','p','s'].includes(e.key)) { e.preventDefault(); }
    });
"#;

// --- FONCTIONS AUXILIAIRES ---

// Retourne le chemin du dossier de données, en le créant s'il n'existe pas.
fn get_data_dir(app: &AppHandle) -> PathBuf {
    let path = app.path().download_dir().unwrap_or(PathBuf::from("/tmp")).join(DATA_FOLDER);
    if !path.exists() { let _ = fs::create_dir_all(&path); }
    path
}

// Récupère la clé API depuis les paramètres sauvegardés.
fn get_api_key(app: &AppHandle) -> String {
    let path = get_data_dir(app).join("settings.json");
    if let Ok(content) = fs::read_to_string(path) {
        if let Ok(settings) = serde_json::from_str::<Settings>(&content) {
            return settings.api_key;
        }
    }
    "".to_string()
}

// Ajoute une entrée à l'historique des scans.
fn ajouter_au_journal(app: &AppHandle, entree: EntreeHistorique) {
    let path = get_data_dir(app).join("historique.json");
    let mut historique: Vec<EntreeHistorique> = Vec::new();
    if let Ok(contenu) = fs::read_to_string(&path) {
        if let Ok(data) = serde_json::from_str(&contenu) { historique = data; }
    }
    historique.insert(0, entree);
    let _ = fs::write(path, serde_json::to_string_pretty(&historique).unwrap());
}

// --- FONCTIONS SCAN (API & FICHIERS) ---

// Interroge l'API VirusTotal pour scanner une URL et retourne le nombre de détections malveillantes.
async fn interroger_virustotal(api_key: &str, url: &str) -> Result<i32, String> {
    if api_key.is_empty() { return Err("Clé API manquante dans les paramètres".to_string()); }
    
    let url_b64 = general_purpose::URL_SAFE_NO_PAD.encode(url);
    let endpoint = format!("https://www.virustotal.com/api/v3/urls/{}", url_b64);
    let client = reqwest::Client::new();
    let response = client.get(&endpoint).header("x-apikey", api_key).send().await
        .map_err(|e| format!("Erreur réseau : {}", e))?;

    if response.status().is_success() {
        let json: VtResponse = response.json().await.map_err(|e| format!("JSON: {}", e))?;
        Ok(json.data.attributes.last_analysis_stats.malicious)
    } else {
        Ok(0)
    }
}

// Calcule le hash SHA256 d'un fichier et l'interroge via VirusTotal pour détecter des menaces.
async fn scanner_fichier_hash(api_key: &str, chemin: &PathBuf) -> Result<i32, String> {
    if api_key.is_empty() { return Err("Clé API manquante".to_string()); }

    let mut file = fs::File::open(chemin).map_err(|_| "Erreur fichier".to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|_| "Erreur lecture".to_string())?;
        if count == 0 { break; }
        hasher.update(&buffer[..count]);
    }
    let hash = hex::encode(hasher.finalize());
    
    let endpoint = format!("https://www.virustotal.com/api/v3/files/{}", hash);
    let client = reqwest::Client::new();
    let response = client.get(&endpoint).header("x-apikey", api_key).send().await
        .map_err(|e| format!("Erreur réseau : {}", e))?;

    if response.status().is_success() {
        let json: VtResponse = response.json().await.map_err(|e| format!("JSON: {}", e))?;
        Ok(json.data.attributes.last_analysis_stats.malicious)
    } else {
        Ok(0)
    }
}

// --- COMMANDES TAURI ---

// Commande pour scanner une URL : vérifie via VirusTotal, ouvre une webview sécurisée si saine, sinon bloque.
#[tauri::command]
async fn scan_url(app: AppHandle, url: String) -> RapportSecurite {
    let api_key = get_api_key(&app);
    
    let url_trim = url.trim();
    let url_finale = if url_trim.starts_with("http") { url_trim.to_string() } else { format!("https://{}", url_trim) };

    let (msg, danger, score) = match interroger_virustotal(&api_key, &url_finale).await {
        Ok(s) if s > 0 => (format!("DANGER : {} détections", s), true, 100),
        Ok(_) => ("Site sain détecté".to_string(), false, 0),
        Err(e) => (format!("Erreur scan : {}", e), false, -1),
    };

    let statut_final = if danger { "MENACE" } else { "SÉCURISÉ" }.to_string();

    ajouter_au_journal(&app, EntreeHistorique {
        date: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        url: url_finale.clone(),
        statut: statut_final.clone(),
        score: if danger { 100 } else { 0 },
    });

    if danger {
        return RapportSecurite { url: url_finale, statut: "DANGER".to_string(), score: 100, message: msg, couleur: "#ff4757".to_string() };
    }

    let sas_path = Arc::new(app.path().download_dir().unwrap_or(PathBuf::from("/tmp")).join(QUARANTINE_FOLDER));
    if !sas_path.exists() { let _ = fs::create_dir_all(&*sas_path); }

    let label = format!("win_{}", chrono::Local::now().timestamp_millis());
    
    let _ = WebviewWindowBuilder::new(&app, label, WebviewUrl::External(url_finale.parse().unwrap()))
        .title(WINDOW_TITLE).inner_size(1000.0, 800.0).initialization_script(SCRIPT_GENDARME)
        
        // 1. GESTION TÉLÉCHARGEMENT : Intercepte les téléchargements et les place en quarantaine avec extension .ISOLAYER_LOCK.
        .on_download(move |webview, event| {
            if let tauri::webview::DownloadEvent::Requested { destination, .. } = event {
                if let Some(filename) = destination.file_name() {
                    let nom = filename.to_string_lossy().to_string();
                    *destination = sas_path.join(format!("{}.ISOLAYER_LOCK", nom));
                }
                true
            } else if let tauri::webview::DownloadEvent::Finished { success, .. } = event {
                if success { let _ = webview.app_handle().emit_to(MAIN_WINDOW, EVENT_FILE_RECEIVED, "Fichier intercepté !"); }
                true
            } else { true }
        })

        // 2. BLOQUEUR DE PUBS : Bloque les requêtes vers des domaines de trackers/publicités connus.
        .on_web_resource_request(|request, response| {
            let url_req = request.uri().to_string();
            let blocklist = vec![
                "doubleclick.net", "googlesyndication.com", "google-analytics.com",
                "facebook.com/tr", "criteo.com", "outbrain.com", "taboola.com",
                "amazon-adsystem.com", "twitter.com/i/ads", "adnxs.com"
            ];

            for blocked_domain in blocklist {
                if url_req.contains(blocked_domain) {
                    println!("🛡️ BOUCLIER : Tracker bloqué -> {}", blocked_domain);
                    *response = tauri::http::Response::builder()
                        .status(403)
                        .body(std::borrow::Cow::from(vec![])) 
                        .unwrap();
                    return;
                }
            }
        })
        .build();

    // Retourne un rapport pour les URLs saines, avec la webview ouverte.
    RapportSecurite { url: url_finale, statut: "SÉCURISÉ".to_string(), score: score, message: "Zone isolée active".to_string(), couleur: "#00d4aa".to_string() }
}

// Commande pour fermer toutes les fenêtres secondaires (sauf la principale).
#[tauri::command]
fn terminer(app: AppHandle) {
    app.webview_windows().iter().filter(|(label, _)| *label != MAIN_WINDOW).for_each(|(_, win)| { let _ = win.close(); });
}

// Commande pour lister les fichiers en quarantaine (ceux avec extension .ISOLAYER_LOCK).
#[tauri::command]
fn lister_quarantaine(app: AppHandle) -> Vec<String> {
    let mut liste = Vec::new();
    let dir = app.path().download_dir().unwrap_or(PathBuf::from("/tmp")).join(QUARANTINE_FOLDER);
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries {
            if let Ok(e) = entry {
                if e.path().extension().and_then(|s| s.to_str()) == Some("ISOLAYER_LOCK") {
                    liste.push(e.file_name().to_string_lossy().to_string());
                }
            }
        }
    }
    liste
}

// Commande pour gérer un fichier en quarantaine : le libérer (après scan) ou le détruire.
#[tauri::command]
async fn gerer_fichier(app: AppHandle, nom: String, action: String) -> String {
    let dir = app.path().download_dir().unwrap().join(QUARANTINE_FOLDER);
    let path = dir.join(&nom);
    if !path.exists() { return "Fichier introuvable".to_string(); }

    if action == "LIBERER" {
        let api_key = get_api_key(&app);
        match scanner_fichier_hash(&api_key, &path).await {
            Ok(score) if score > 0 => return format!("⛔ REFUSÉ : Fichier infecté ({} détections)", score),
            Err(e) => return format!("⚠️ Erreur Scan : {}", e),
            _ => {}
        }
        let dest = app.path().download_dir().unwrap().join(path.file_stem().unwrap());
        match fs::rename(&path, &dest) {
            Ok(_) => format!("✅ Fichier libéré : {:?}", dest.file_name().unwrap()),
            Err(e) => format!("Erreur : {}", e),
        }
    } else if action == "DETRUIRE" {
        let _ = fs::remove_file(path);
        "🗑️ Fichier détruit.".to_string()
    } else { "Inconnu".to_string() }
}

// Commande pour lire l'historique des scans.
#[tauri::command]
fn lire_historique(app: AppHandle) -> Vec<EntreeHistorique> {
    let path = get_data_dir(&app).join("historique.json");
    if let Ok(c) = fs::read_to_string(path) { if let Ok(d) = serde_json::from_str(&c) { return d; } }
    Vec::new()
}

// Commande pour sauvegarder les paramètres (clé API).
#[tauri::command]
fn sauvegarder_parametres(app: AppHandle, api_key: String) -> String {
    let settings = Settings { api_key };
    let path = get_data_dir(&app).join("settings.json");
    match fs::write(path, serde_json::to_string_pretty(&settings).unwrap()) {
        Ok(_) => "✅ Paramètres sauvegardés !".to_string(),
        Err(e) => format!("❌ Erreur : {}", e),
    }
}

// Commande pour charger les paramètres.
#[tauri::command]
fn charger_parametres(app: AppHandle) -> Settings {
    let path = get_data_dir(&app).join("settings.json");
    if let Ok(c) = fs::read_to_string(path) { if let Ok(s) = serde_json::from_str(&c) { return s; } }
    Settings { api_key: "".to_string() }
}

// Commande pour vider l'historique.
#[tauri::command]
fn vider_donnees(app: AppHandle) -> String {
    let dir = get_data_dir(&app);
    let _ = fs::remove_file(dir.join("historique.json"));
    "🗑️ Historique effacé.".to_string()
}

// --- MAIN (POINT D'ENTRÉE) ---
// Fonction principale : configure et lance l'application Tauri avec gestion du deep linking.
fn main() {
    println!("🚀 Démarrage d'IsoLayer avec Deep Linking...");
    tauri::Builder::default()
        // 1. Initialisation du plugin deep link.
        .plugin(tauri_plugin_deep_link::init())
        
        .invoke_handler(tauri::generate_handler![
            scan_url, terminer, lister_quarantaine, gerer_fichier, 
            lire_historique, sauvegarder_parametres, charger_parametres, vider_donnees
        ])
        
        .setup(|app| {
            // 2. Gestion des liens externes via deep linking.
            let handle = app.handle().clone();
            
            app.deep_link().on_open_url(move |event| {
                // Consomme l'événement pour extraire les URLs.
                let urls = event.urls(); 
                
                println!("🔗 LIEN REÇU : {:?}", urls);
                
                if let Some(url_obj) = urls.first() {
                    let url_string = url_obj.to_string(); 
                    println!("🔗 URL brute : {}", url_string);

                    // Logique pour nettoyer l'URL : supporte isolayer://, isolayer:, ou liens HTTP/HTTPS standards.
                    let url_clean = if url_string.starts_with("isolayer://") {
                        url_string.replace("isolayer://", "")
                    } else if url_string.starts_with("isolayer:") {
                        url_string.replace("isolayer:", "")
                    } else {
                        url_string
                    };
                    
                    println!("🎯 Cible envoyée au JS : {}", url_clean);
                    let _ = handle.emit_to(MAIN_WINDOW, "demande-scan-externe", url_clean);
                }
            });
            Ok(())
        })
        
        .run(tauri::generate_context!())
        .expect("Erreur lors du lancement de l'application");
}