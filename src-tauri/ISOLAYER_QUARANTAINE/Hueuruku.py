import numpy as np
import matplotlib.pyplot as plt

# ==============================================================================
# 1. DÉFINITION DU PROBLÈME
# ==============================================================================

def exact_solution(t):
    """La solution analytique : y(t) = exp(sin(pi * t))"""
    return np.exp(np.sin(np.pi * t))

def ode_derivative(t, y):
    """L'équation différentielle : y' = pi * cos(pi * t) * y"""
    return np.pi * np.cos(np.pi * t) * y

# ==============================================================================
# 2. LES TROIS SOLVEURS
# ==============================================================================

def solve_euler(func, t0, y0, t_end, h):
    times = np.arange(t0, t_end + h/100, h)
    y_values = [y0]
    
    y = y0
    for t in times[:-1]:
        slope = func(t, y)
        y = y + h * slope
        y_values.append(y)
        
    return times, np.array(y_values)

def solve_heun(func, t0, y0, t_end, h):
    times = np.arange(t0, t_end + h/100, h)
    y_values = [y0]
    
    y = y0
    for t in times[:-1]:
        # Pente au début (prédicteur)
        slope1 = func(t, y)
        y_predict = y + h * slope1
        
        # Pente à la fin estimée (correcteur)
        slope2 = func(t + h, y_predict)
        
        # Mise à jour avec la moyenne
        y = y + (h / 2) * (slope1 + slope2)
        y_values.append(y)
        
    return times, np.array(y_values)

def solve_rk4(func, t0, y0, t_end, h):
    times = np.arange(t0, t_end + h/100, h)
    y_values = [y0]
    
    y = y0
    for t in times[:-1]:
        k1 = func(t, y)
        k2 = func(t + 0.5*h, y + 0.5*h*k1)
        k3 = func(t + 0.5*h, y + 0.5*h*k2)
        k4 = func(t + h, y + h*k3)
        
        y = y + (h / 6) * (k1 + 2*k2 + 2*k3 + k4)
        y_values.append(y)
        
    return times, np.array(y_values)

# ==============================================================================
# 3. CONFIGURATION DES SCÉNARIOS (Comme sur vos images)
# ==============================================================================

# Paramètres globaux
t_start = 0
t_stop = 6
y_init = 1.0  # exp(sin(0)) = 1

# Liste des graphiques à générer
scenarios = [
    # EULER
    {"method": "Euler", "func": solve_euler, "h": 0.15, "file": "euler_015"},
    
    # HEUN (Pas grand, moyen, petit)
    {"method": "Heun", "func": solve_heun, "h": 0.5,  "file": "heun_050"},
    {"method": "Heun", "func": solve_heun, "h": 0.3,  "file": "heun_030"},
    {"method": "Heun", "func": solve_heun, "h": 0.15, "file": "heun_015"},
    
    # RUNGE-KUTTA (Mêmes pas pour comparer)
    {"method": "RK4", "func": solve_rk4, "h": 0.5,  "file": "rk4_050"},
    {"method": "RK4", "func": solve_rk4, "h": 0.3,  "file": "rk4_030"},
    {"method": "RK4", "func": solve_rk4, "h": 0.06, "file": "rk4_006"}, # Le très précis
]

# ==============================================================================
# 4. GÉNÉRATION ET SAUVEGARDE
# ==============================================================================

# Courbe exacte haute résolution pour le fond (Ligne Bleue)
t_exact = np.linspace(t_start, t_stop, 500)
y_exact_vals = exact_solution(t_exact)

print("Génération des graphiques...")

for scen in scenarios:
    # Calcul numérique
    t_num, y_num = scen["func"](ode_derivative, t_start, y_init, t_stop, scen["h"])
    
    # Création de la figure
    plt.figure(figsize=(10, 4))
    
    # 1. Tracer la solution exacte (Bleu continu)
    plt.plot(t_exact, y_exact_vals, 'b-', linewidth=1.5, label='Solution Exacte')
    
    # 2. Tracer la solution numérique (Points rouges reliés)
    # On utilise 'ro-' : r=red, o=points ronds, -=ligne
    plt.plot(t_num, y_num, 'o-', color='#c0392b', markersize=5, linewidth=1.5, label=f'Numérique (h={scen["h"]})')
    
    # Mise en forme style "Cours"
    plt.title(f"Méthode : {scen['method']} (pas h = {scen['h']})", fontsize=14)
    plt.xlim(0, 6)
    plt.ylim(0, 3.5) # Pour laisser de la place au-dessus des pics
    plt.axhline(0, color='black', linewidth=1)
    
    # Grille et légendes
    plt.grid(True, linestyle='--', alpha=0.5)
    plt.legend(loc="upper right")
    
    # Sauvegarde
    filename = f"ode_{scen['file']}.png"
    plt.tight_layout()
    plt.savefig(filename, dpi=150)
    plt.close()
    print(f" -> Sauvegardé : {filename}")

print("Terminé ! Vous pouvez maintenant compiler le LaTeX.")