import numpy as np
import time
import pandas as pd
import matplotlib.pyplot as plt
from scipy.interpolate import CubicSpline
from scipy.integrate import simpson, cumulative_trapezoid
from scipy.special import roots_legendre, roots_chebyt, roots_laguerre
from functools import lru_cache

# Configuration globale pour les graphiques
plt.style.use('ggplot')
plt.rcParams['font.family'] = 'sans-serif'

# --- CACHE ET OPTIMISATION DES POIDS ---
# On utilise lru_cache pour ne pas recalculer les racines/poids si N est déjà connu

@lru_cache(maxsize=128)
def get_legendre_params(n):
    return roots_legendre(n)

@lru_cache(maxsize=128)
def get_chebyshev_params(n):
    return roots_chebyt(n)

@lru_cache(maxsize=128)
def get_laguerre_params(n):
    return roots_laguerre(n)

# --- FONCTIONS D'INTÉGRATION OPTIMISÉES ---

def integration_gauss_legendre(func, a, b, n):
    """
    Gauss-Legendre avec changement de variable de [-1, 1] vers [a, b].
    Complexité : O(N) une fois les poids calculés.
    """
    roots, weights = get_legendre_params(n)
    # Changement de variable affine optimisé (vectorisé)
    factor = 0.5 * (b - a)
    x_real = factor * roots + 0.5 * (b + a)
    
    # Calcul vectoriel direct
    return factor * np.dot(weights, func(x_real))

def integration_gauss_chebyshev(func_pure, n):
    """
    Gauss-Chebyshev (1ère espèce) pour intégrale de f(x)/sqrt(1-x^2) sur [-1, 1].
    func_pure est la partie régulière f(x).
    """
    roots, weights = get_chebyshev_params(n)
    return np.dot(weights, func_pure(roots))

def integration_gauss_laguerre(func_pure, n):
    """
    Gauss-Laguerre pour intégrale de f(x)*exp(-x) sur [0, inf[.
    func_pure est la partie régulière f(x).
    """
    roots, weights = get_laguerre_params(n)
    return np.dot(weights, func_pure(roots))

def integration_simpson(func, a, b, n):
    """
    Simpson composite optimisé via scipy.
    On s'assure que n est impair pour correspondre aux intervalles (n points => n-1 intervalles).
    """
    if n < 3: n = 3
    if n % 2 == 0: n += 1  # Simpson requiert un nombre impair de points pour des intervalles pairs
    
    x = np.linspace(a, b, n)
    y = func(x)
    return simpson(y, x=x)

def integration_spline(func, a, b, n):
    """
    Interpolation Spline Cubique puis intégration exacte du polynôme par morceaux.
    """
    if n < 4: n = 4
    x = np.linspace(a, b, n)
    y = func(x)
    
    # BC_type natural est standard, mais 'not-a-knot' est souvent meilleur pour les fonctions lisses
    spl = CubicSpline(x, y, bc_type='not-a-knot') 
    
    # Intégration analytique exacte de la spline
    # La méthode .integrate(a, b) est plus directe que .antiderivative()(b)
    return spl.integrate(a, b)

# --- UTILITAIRE DE MESURE DU TEMPS ---

def benchmark_method(method_func, *args, repeats=10):
    """
    Mesure le temps d'exécution moyen pour lisser les pics CPU sur les petits N.
    """
    # Warm-up (compilation JIT ou mise en cache éventuelle)
    _ = method_func(*args)
    
    t_start = time.perf_counter()
    for _ in range(repeats):
        res = method_func(*args)
    t_end = time.perf_counter()
    
    avg_time_us = ((t_end - t_start) / repeats) * 1e6
    return res, avg_time_us

# --- DÉFINITION DES CAS DE TEST ---
# Utilisation de Numpy pure pour les fonctions (pas de math.exp)

test_cases = [
    {
        "name": "Standard (Lorentzienne)",
        "file_id": "standard",
        "type": "standard",
        "full_func": lambda x: 1.0 / (1.0 + x**2),
        "exact_val": np.pi / 2, # arctan(1) - arctan(-1)
        "interval": [-1, 1],
        "cutoff": 1
    },
    {
        "name": "Singularité (Tchebychev)",
        "file_id": "chebyshev",
        "type": "chebyshev",
        # Attention: pour tracer "full_func", on gère la division par zéro manuellement pour l'affichage
        "full_func": lambda x: np.divide(np.cos(x), np.sqrt(1 - x**2), out=np.zeros_like(x), where=(1-x**2)>0),
        "g_func_cheb": lambda x: np.cos(x), 
        "exact_val": 2.403939430634413, # Bessel J0(1) * pi
        "interval": [-1, 1],
        "cutoff": 1
    },
    {
        "name": "Infini (Laguerre)",
        "file_id": "laguerre",
        "type": "laguerre",
        "full_func": lambda x: np.exp(-x) * np.sin(x),
        "g_func": lambda x: np.sin(x),
        "exact_val": 0.5,
        "interval": [0, np.inf],
        "cutoff": 25 # On augmente le cutoff pour réduire l'erreur de troncature de Simpson/Spline
    },
    {
        "name": "Mixte (Exp + Singularité)",
        "file_id": "mixed",
        "type": "mixed",
        "full_func": lambda x: np.divide(np.exp(-x), np.sqrt(1 - x**2), out=np.zeros_like(x), where=(1-x**2)>0),
        "g_func_cheb": lambda x: np.exp(-x),
        "exact_val": 3.97746326, # Bessel I0(1) * pi
        "interval": [-1, 1],
        "cutoff": 1
    }
]

methods_config = ["Legendre", "Chebyshev", "Laguerre", "Simpson", "Spline"]
points_range = np.array([5, 10, 15, 20, 30, 40, 60, 100])

# --- MOTEUR PRINCIPAL ---

print(f"{'Simulation Analyse Numérique Optimisée':^60}")
print("="*60)

for case in test_cases:
    print(f"Traitement : {case['name']}...")
    
    # Structures de données
    results = {m: {"N": [], "val": [], "err": [], "time": []} for m in methods_config}
    
    # Bornes effectives pour les méthodes à intervalle fini
    a_eff = case["interval"][0]
    b_eff = case["cutoff"] if case["interval"][1] == np.inf else case["interval"][1]

    for n in points_range:
        # 1. Legendre
        res, t = benchmark_method(integration_gauss_legendre, case["full_func"], a_eff, b_eff, n)
        results["Legendre"]["val"].append(res)
        results["Legendre"]["err"].append(abs(res - case["exact_val"]))
        results["Legendre"]["time"].append(t)
        
        # 2. Simpson
        res, t = benchmark_method(integration_simpson, case["full_func"], a_eff, b_eff, n)
        results["Simpson"]["val"].append(res)
        results["Simpson"]["err"].append(abs(res - case["exact_val"]))
        results["Simpson"]["time"].append(t)

        # 3. Spline
        res, t = benchmark_method(integration_spline, case["full_func"], a_eff, b_eff, n)
        results["Spline"]["val"].append(res)
        results["Spline"]["err"].append(abs(res - case["exact_val"]))
        results["Spline"]["time"].append(t)

        # 4. Chebyshev (Spécifique)
        if case["type"] in ["chebyshev", "mixed"]:
            res, t = benchmark_method(integration_gauss_chebyshev, case.get("g_func_cheb"), n)
            results["Chebyshev"]["val"].append(res)
            results["Chebyshev"]["err"].append(abs(res - case["exact_val"]))
            results["Chebyshev"]["time"].append(t)
        else:
            # Remplissage vide pour garder l'alignement
            results["Chebyshev"]["val"].append(np.nan)
            results["Chebyshev"]["err"].append(np.nan)
            results["Chebyshev"]["time"].append(np.nan)

        # 5. Laguerre (Spécifique)
        if case["type"] == "laguerre":
            res, t = benchmark_method(integration_gauss_laguerre, case.get("g_func"), n)
            results["Laguerre"]["val"].append(res)
            results["Laguerre"]["err"].append(abs(res - case["exact_val"]))
            results["Laguerre"]["time"].append(t)
        else:
            results["Laguerre"]["val"].append(np.nan)
            results["Laguerre"]["err"].append(np.nan)
            results["Laguerre"]["time"].append(np.nan)

    # --- VISUALISATION ---
    
    fig = plt.figure(figsize=(15, 10))
    gs = fig.add_gridspec(2, 2)
    
    ax_func = fig.add_subplot(gs[0, 0])
    ax_err = fig.add_subplot(gs[0, 1])
    ax_time = fig.add_subplot(gs[1, :]) # Prend toute la largeur en bas
    
    # Graphique 1 : La fonction et l'aire
    x_plot = np.linspace(a_eff, b_eff, 200)
    # Éviter les singularités graphiques
    if case["type"] in ["chebyshev", "mixed"]:
        x_plot = x_plot[1:-1]
        
    y_plot = case["full_func"](x_plot)
    ax_func.plot(x_plot, y_plot, 'k-', lw=2, label="f(x)")
    ax_func.fill_between(x_plot, y_plot, alpha=0.2, color='gray')
    ax_func.set_title(f"Fonction: {case['name']}")
    ax_func.set_ylabel("f(x)")
    
    # Graphique 2 : Convergence de l'erreur (Log-Log)
    markers = {"Legendre": "o", "Chebyshev": "s", "Laguerre": "^", "Simpson": "d", "Spline": "x"}
    
    for m in methods_config:
        # On ne trace que si la méthode a été calculée (pas de NaN complet)
        if not np.all(np.isnan(results[m]["val"])):
            ax_err.loglog(points_range, results[m]["err"], f'-{markers[m]}', label=m, lw=1.5, markersize=6)
            
    ax_err.set_title("Convergence de l'erreur (échelle log)")
    ax_err.set_xlabel("N (points)")
    ax_err.set_ylabel("Erreur Absolue")
    ax_err.grid(True, which="both", ls="--", alpha=0.5)
    ax_err.legend()

    # Graphique 3 : Performance temporelle
    width = 0.15
    indices = np.arange(len(points_range))
    offset = -2 * width
    
    for i, m in enumerate(methods_config):
        times = results[m]["time"]
        if not np.all(np.isnan(times)):
            ax_time.bar(indices + offset, times, width, label=m, alpha=0.8)
            offset += width
            
    ax_time.set_title("Temps de calcul moyen (micro-secondes)")
    ax_time.set_xticks(indices)
    ax_time.set_xticklabels(points_range)
    ax_time.set_xlabel("N (points)")
    ax_time.set_ylabel("Temps (µs)")
    ax_time.set_yscale('log') # Log scale car les écarts peuvent être géants
    ax_time.legend()

    plt.tight_layout()
    plt.savefig(f"analyse_graph_{case['file_id']}.png", dpi=150)
    plt.close()

    # --- TABLEAU RÉCAPITULATIF (PANDAS & PNG) ---
    
    # Construction propre du DataFrame
    df_data = {"N": points_range, "Exact": [case["exact_val"]]*len(points_range)}
    
    for m in methods_config:
        vals = results[m]["val"]
        errs = results[m]["err"]
        times = results[m]["time"]
        
        # On formate directement en string pour l'affichage tableau
        col_res = []
        for v, e, t in zip(vals, errs, times):
            if np.isnan(v):
                col_res.append("-")
            else:
                # Format: Val (Err: x.xe-y)
                if e < 1e-15:
                    e_str = "0"
                else:
                    e_str = f"{e:.1e}"
                col_res.append(f"{v:.5f}\n(E={e_str})")
        
        df_data[m] = col_res

    df = pd.DataFrame(df_data)
    
    # Génération image tableau
    fig_tbl, ax_tbl = plt.subplots(figsize=(12, len(df)*0.8 + 1))
    ax_tbl.axis('off')
    table = ax_tbl.table(cellText=df.values, colLabels=df.columns, loc='center', cellLoc='center')
    
    # Styling du tableau
    table.auto_set_font_size(False)
    table.set_fontsize(9)
    table.scale(1, 2.5) # Plus de hauteur pour le texte sur deux lignes
    
    # Couleurs header
    for k, cell in table.get_celld().items():
        row, col = k
        if row == 0:
            cell.set_facecolor('#2c3e50')
            cell.set_text_props(color='white', weight='bold')
        elif row % 2 == 0:
            cell.set_facecolor('#f2f2f2') # Zebra striping
            
    plt.tight_layout()
    plt.savefig(f"analyse_table_{case['file_id']}.png", dpi=150, bbox_inches='tight')
    plt.close()

print("\n✓ Calculs terminés. Les résultats optimisés sont sauvegardés.")