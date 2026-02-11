const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// On utilise "defer" dans le HTML, donc le script se lance quand le HTML est prêt.
console.log("🚀 Démarrage du script principal...");

// --- 1. GESTION DES ONGLETS (TABS) ---
const tabs = document.querySelectorAll('.tab-btn');
const contents = document.querySelectorAll('.tab-content');

if (tabs.length > 0) {
    console.log("✅ Système d'onglets détecté.");
    tabs.forEach(tab => {
        tab.addEventListener('click', () => {
            // Retirer 'active' de partout
            tabs.forEach(t => t.classList.remove('active'));
            contents.forEach(c => c.classList.remove('active'));

            // Activer l'onglet cliqué
            tab.classList.add('active');
            const targetId = tab.getAttribute('data-tab');
            const targetContent = document.getElementById(targetId);
            
            if (targetContent) {
                targetContent.classList.add('active');
            } else {
                console.error(`❌ Impossible de trouver le contenu pour l'onglet : ${targetId}`);
            }

            // Charger la quarantaine si on clique dessus
            if (targetId === 'quarantine') {
                chargerQuarantaine();
            }
        });
    });
} else {
    console.error("❌ ERREUR CRITIQUE : Les onglets (.tab-btn) sont introuvables !");
}

// --- 2. LOGIQUE DU SCANNER ---
const btnScan = document.getElementById("scan-btn");
const inputUrl = document.getElementById("url-input");
const dashboard = document.getElementById("dashboard");
const messageEl = document.getElementById("message");
const loader = document.getElementById("loader");
const btnKill = document.getElementById("kill-btn");

if (btnScan && inputUrl) {
    console.log("✅ Bouton Scan et Input trouvés.");
    
    btnScan.addEventListener("click", async () => {
        console.log("🖱️ Clic sur SCAN détecté !");
        
        const url = inputUrl.value.trim();
        if (!url) {
            alert("Veuillez entrer une URL valide.");
            return;
        }

        // Afficher loader, cacher dashboard
        if(loader) loader.style.display = "flex";
        if(dashboard) dashboard.style.display = "none";
        btnScan.disabled = true;

        try {
            console.log(`⚡ Envoi de l'URL à Rust : ${url}`);
            let rapport = await invoke("scan_url", { url: url });
            console.log("📦 Réponse reçue :", rapport);

            // Cacher loader, afficher dashboard
            if(loader) loader.style.display = "none";
            if(dashboard) dashboard.style.display = "block";
            
            if(messageEl) {
                messageEl.textContent = rapport.message;
                // Gestion de la couleur selon le score
                messageEl.style.color = (rapport.score > 0) ? "#ff4757" : "#00d4aa";
            }
        } catch (e) {
            console.error("❌ Erreur Scan :", e);
            if(loader) loader.style.display = "none";
            alert("Erreur technique : " + e);
        } finally {
            btnScan.disabled = false;
        }
    });
} else {
    console.error("❌ ERREUR : Le bouton 'scan-btn' ou l'input 'url-input' n'existe pas dans le HTML !");
}

// --- 3. LOGIQUE KILL SWITCH ---
if (btnKill) {
    btnKill.addEventListener("click", async () => {
        try {
            await invoke("terminer");
            if(dashboard) dashboard.style.display = "none";
            if(inputUrl) inputUrl.value = "";
            chargerQuarantaine(); // On recharge la liste au cas où
        } catch (e) {
            console.error("Erreur Kill:", e);
        }
    });
}

// --- 4. GESTIONNAIRE DE QUARANTAINE ---
const quarantineList = document.getElementById("quarantine-list"); // ID corrigé selon ton HTML
const btnRefreshQuarantine = document.getElementById("refresh-quarantine"); // ID corrigé

async function chargerQuarantaine() {
    // Si l'élément n'existe pas (ex: on est sur une autre page), on arrête
    if (!quarantineList) return;
    
    console.log("🔄 Chargement Quarantaine...");
    quarantineList.innerHTML = '<li style="text-align:center; color:#888;">Chargement...</li>';

    try {
        const fichiers = await invoke("lister_quarantaine");
        quarantineList.innerHTML = "";

        if (fichiers.length === 0) {
            quarantineList.innerHTML = '<li style="text-align:center; color:#888;">Le sas est vide.</li>';
            return;
        }

        fichiers.forEach(nom => {
            const li = document.createElement("li");
            // On ajoute le style CSS "list li" via JS ou on laisse le CSS faire s'il cible "ul li"
            // Structure adaptée à ton CSS :
            li.innerHTML = `
                <div class="info">
                    <span style="font-family:monospace; color:#ffcccc;">${nom}</span>
                </div>
                <div class="actions">
                    <button class="btn btn-secondary btn-unlock" style="background:#238636">🔓</button>
                    <button class="btn btn-danger btn-delete" style="width:auto">🗑️</button>
                </div>
            `;

            // Attachement des clics
            const btnLib = li.querySelector(".btn-unlock");
            const btnDel = li.querySelector(".btn-delete");

            btnLib.onclick = () => actionFichier(nom, "LIBERER");
            btnDel.onclick = () => actionFichier(nom, "DETRUIRE");

            quarantineList.appendChild(li);
        });

    } catch (e) {
        console.error("Erreur Liste:", e);
        quarantineList.innerHTML = `<li style="color:red">Erreur liaison Rust: ${e}</li>`;
    }
}

async function actionFichier(nom, action) {
    console.log(`⚡ Action : ${action} sur ${nom}`);
    try {
        const res = await invoke("gerer_fichier", { nom: nom, action: action });
        alert(res); // On garde l'alerte pour confirmer le succès
        chargerQuarantaine();
    } catch (e) {
        alert("Erreur : " + e);
    }
}

// Bouton Actualiser
if (btnRefreshQuarantine) {
    btnRefreshQuarantine.addEventListener("click", chargerQuarantaine);
}

// Chargement initial
chargerQuarantaine();

// --- 5. GESTION DES RAPPORTS (HISTORIQUE) ---
    const reportsList = document.getElementById("reports-list");
    const btnRefreshReports = document.getElementById("refresh-reports");

    async function chargerRapports() {
        if (!reportsList) return;
        console.log("📜 Chargement historique...");
        reportsList.innerHTML = '<li style="text-align:center; color:#888;">Chargement...</li>';

        try {
            // Appel à Rust
            const historique = await invoke("lire_historique");
            reportsList.innerHTML = "";

            if (historique.length === 0) {
                reportsList.innerHTML = '<li style="text-align:center; color:#888;">Aucun scan enregistré.</li>';
                return;
            }

            historique.forEach(entree => {
                const li = document.createElement("li");
                
                // Icône selon le statut
                const icon = entree.score > 0 ? "🛑" : "✅";
                const colorClass = entree.score > 0 ? "#ff4757" : "#00d4aa";

                li.innerHTML = `
                    <div class="info">
                        <div style="font-weight:bold; font-size:1.1em; color:${colorClass}">
                            ${icon} ${entree.url}
                        </div>
                        <div style="font-size:0.85em; color:#888; margin-top:4px;">
                            📅 ${entree.date} • Statut: ${entree.statut}
                        </div>
                    </div>
                    <div class="actions">
                        <span style="background:#333; padding:4px 8px; border-radius:4px; font-size:0.8em;">
                            Score: ${entree.score}
                        </span>
                    </div>
                `;
                reportsList.appendChild(li);
            });

        } catch (e) {
            console.error("Erreur Historique:", e);
            reportsList.innerHTML = `<li style="color:red">Erreur: ${e}</li>`;
        }
    }

    // Brancher le bouton Actualiser des rapports
    if (btnRefreshReports) {
        btnRefreshReports.addEventListener("click", chargerRapports);
    }

    // ASTUCE : Charger les rapports automatiquement quand on clique sur l'onglet
    const tabReports = document.querySelector('[data-tab="reports"]');
    if (tabReports) {
        tabReports.addEventListener("click", chargerRapports);
    }

    // --- 6. GESTION DES PARAMÈTRES ---
    const apiKeyInput = document.getElementById("api-key-input");
    const btnSaveSettings = document.getElementById("save-settings-btn");
    const btnClearData = document.getElementById("clear-data-btn");

    // Charger la clé au démarrage
    async function chargerSettings() {
        try {
            const settings = await invoke("charger_parametres");
            if (apiKeyInput && settings.api_key) {
                apiKeyInput.value = settings.api_key;
            }
        } catch (e) {
            console.error("Erreur settings:", e);
        }
    }
    chargerSettings();

    // Sauvegarder (Version avec Feedback Visuel)
    if (btnSaveSettings) {
        btnSaveSettings.addEventListener("click", async () => {
            const key = apiKeyInput.value.trim();
            if (!key) { 
                alert("La clé ne peut pas être vide."); 
                return; 
            }
            
            // On désactive le bouton pour éviter le double-clic
            btnSaveSettings.disabled = true;
            const originalText = btnSaveSettings.textContent;
            btnSaveSettings.textContent = "Enregistrement...";

            try {
                // Appel à Rust
                await invoke("sauvegarder_parametres", { apiKey: key });
                
                // ✅ SUCCÈS VISUEL
                btnSaveSettings.textContent = "✅ Sauvegardé !";
                btnSaveSettings.style.backgroundColor = "#00d4aa"; // Vert IsoLayer
                btnSaveSettings.style.color = "#000";

                // Après 2 secondes, on remet le bouton comme avant
                setTimeout(() => {
                    btnSaveSettings.textContent = originalText;
                    btnSaveSettings.style.backgroundColor = ""; // Revient à la couleur CSS par défaut
                    btnSaveSettings.style.color = "";
                    btnSaveSettings.disabled = false;
                }, 2000);

            } catch (e) { 
                // ❌ ERREUR
                console.error(e);
                btnSaveSettings.textContent = "❌ Erreur";
                btnSaveSettings.style.backgroundColor = "#ff4757";
                setTimeout(() => {
                    btnSaveSettings.textContent = originalText;
                    btnSaveSettings.style.backgroundColor = "";
                    btnSaveSettings.disabled = false;
                }, 2000);
            }
        });
    }

    // Vider historique (Version "Double-Clic de Sécurité")
    if (btnClearData) {
        let confirmationEnCours = false;
        let originalText = btnClearData.textContent;

        btnClearData.addEventListener("click", async () => {
            // ÉTAPE 1 : DEMANDE DE CONFIRMATION
            if (!confirmationEnCours) {
                confirmationEnCours = true;
                btnClearData.textContent = "⚠️ Sûr ? Cliquez encore";
                btnClearData.style.backgroundColor = "#ff9f43"; // Orange Avertissement
                btnClearData.style.color = "#000";

                // Si l'utilisateur ne clique pas, on annule au bout de 3 secondes
                setTimeout(() => {
                    confirmationEnCours = false;
                    btnClearData.textContent = originalText;
                    btnClearData.style.backgroundColor = ""; // Retour couleur CSS
                    btnClearData.style.color = "";
                }, 3000);
                return;
            }

            // ÉTAPE 2 : ACTION RÉELLE (Au 2ème clic)
            try {
                // Appel Rust
                await invoke("vider_donnees");
                
                // Feedback Visuel
                btnClearData.textContent = "🗑️ Historique Effacé !";
                btnClearData.style.backgroundColor = "#00d4aa"; // Vert Succès
                btnClearData.style.color = "#000";

                // On vide visuellement la liste si on est sur l'onglet Rapports
                const reportList = document.getElementById("reports-list");
                if (reportList) {
                    reportList.innerHTML = '<li style="text-align:center; color:#888;">Aucun scan enregistré.</li>';
                }

                // Reset du bouton après 2 secondes
                setTimeout(() => {
                    confirmationEnCours = false;
                    btnClearData.textContent = originalText;
                    btnClearData.style.backgroundColor = "";
                    btnClearData.style.color = "";
                }, 2000);

            } catch (e) { 
                console.error(e);
                btnClearData.textContent = "❌ Erreur";
                btnClearData.style.backgroundColor = "#ff4757";
            }
        });
    }

// --- 7. ÉCOUTEUR DE LIENS EXTERNES (DEEP LINK) ---
    await listen('demande-scan-externe', (event) => {
        console.log("🔗 Lien externe reçu :", event.payload);
        
        const urlRecue = event.payload; // ex: "google.com"
        
        // 1. On remplit le champ
        if (inputUrl) {
            inputUrl.value = urlRecue;
        }

        // 2. On simule un clic sur le bouton SCAN
        if (btnScan) {
            console.log("🤖 Lancement automatique du scan...");
            btnScan.click();
        }
        
        // 3. On met la fenêtre au premier plan (optionnel, géré par l'OS)
    });

// --- 5. ÉCOUTEUR GLOBAL (RADAR) ---
await listen('fichier-recu', (event) => {
        console.log("📦 Événement fichier-recu reçu :", event.payload);
        dashboard.style.display = "block";
        messageEl.textContent = "📦 " + event.payload;
        messageEl.style.color = "#00d4aa";
        console.log("Actualisation quarantaine après événement...");
        loadQuarantine();
    });