# Université — Analyse Numérique
## Rapport d'Étude et d'Analyse des Méthodes d'Intégration Numérique

**Auteur :** KAMAGATÉ INZA  
**Date :** 4 Décembre 2025

---

## 1. Introduction Générale

L’intégration numérique constitue l’un des piliers fondamentaux de l’analyse numérique moderne. Lorsqu’une primitive exacte n'est pas accessible — ce qui est très fréquent en pratique — il devient nécessaire d’approcher l’intégrale d’une fonction par des méthodes discrètes.

Ce rapport propose une étude complète et comparative de cinq méthodes majeures :

* La méthode de Simpson (Newton–Cotes)
* L’intégration par Spline cubique
* La quadrature de Gauss–Legendre
* La quadrature de Gauss–Chebyshev
* La quadrature de Gauss–Laguerre

L’objectif est triple :

1. Comprendre les fondements mathématiques de chaque méthode ;
2. Analyser leur stabilité, leur précision et leur domaine optimal d’application ;
3. Confronter chaque méthode à quatre cas tests classiques incluant des singularités et des domaines infinis.

Le rapport s’appuie sur un script Python exhaustif développé pour mesurer précision, convergence et temps de calcul.

## 2. Notions Fondamentales

### 2.1 Erreur d'intégration
La plupart des méthodes approchent l’intégrale

$$
I = \int_a^b f(x) \, \mathrm{d}x
$$

par une somme discrète

$$
I_N = \sum_{i=1}^N w_i f(x_i).
$$

L’erreur globale vaut :

$$
E_N = |I - I_N|.
$$

On distingue :
* **Erreur de troncature** : due à l’approximation mathématique.
* **Erreur d’arrondi** : due au calcul flottant.
* **Conditionnement** : amplification des erreurs selon la forme du problème.

### 2.2 Convergence
Une méthode est dite d'ordre $p$ si :

$$
E_N = O(N^{-p}) \quad \text{ou} \quad E_h = O(h^p)
$$

avec $h = (b-a)/N$.

## 3. Méthodes Classiques : Newton–Cotes

### 3.1 Méthode de Simpson Composite

La formule de Simpson consiste à approximer la fonction par un polynôme de degré 2 sur chaque sous-intervalle. La formule composite est :

$$
I \approx \frac{h}{3}\left[f(x_0) + 4 \sum_{\text{impair}} f(x_i) + 2\sum_{\text{pair}} f(x_i) + f(x_n)\right].
$$

* **Ordre :** 4
* **Avantages :** simple, stable pour fonctions régulières.
* **Limites :** inefficace sur intervalles très grands ou fonctions peu lisses.

## 4. Méthodes basées sur l'interpolation : Spline Cubique

Une spline cubique est un assemblage de polynômes de degré 3 imposant continuité de la fonction, de sa dérivée et de sa seconde dérivée.

On construit une spline $S(x)$ interpolant $f(x_i)$ puis :

$$
I = \int_a^b S(x) \, \mathrm{d}x
$$

ce qui donne une intégrale exacte par morceaux.

**Avantages :**
* Excellente stabilité pour des données discrètes.
* Régularité élevée.

**Inconvénients :**
* Coût élevé (système linéaire tri-diagonal).
* Souvent moins précis que les méthodes Gaussiennes.

## 5. Quadratures de Gauss

La quadrature de Gauss choisit les points d’évaluation $x_i$ et les poids $w_i$ de manière optimale : la formule est exacte pour tout polynôme jusqu’au degré $2N-1$.

### 5.1 Gauss–Legendre

Poids : $w(x)=1$ sur $[-1,1]$.

Changement de variable pour un intervalle générique :

$$
\int_a^b f(x) \, \mathrm{d}x = \frac{b-a}{2} \sum_{i=1}^N w_i\, f\left(\frac{b-a}{2}x_i + \frac{a+b}{2}\right).
$$

### 5.2 Gauss–Chebyshev (1ère espèce)

Adaptée aux intégrales :

$$
\int_{-1}^{1} \frac{f(x)}{\sqrt{1-x^2}} \, \mathrm{d}x.
$$

Idéale pour les singularités en $x=\pm1$.

### 5.3 Gauss–Laguerre

Adaptée aux intégrales sur $[0,\infty[$ avec le poids $\mathrm{e}^{-x}$ :

$$
\int_0^\infty f(x) \mathrm{e}^{-x} \, \mathrm{d}x.
$$

Très utilisée en physique quantique et en finance.

## 6. Description du Code Python

Le programme implémente les cinq méthodes, effectue une campagne de tests sur différents $N$, et génère automatiquement :

* Les graphes des fonctions,
* Les courbes de convergence,
* Les mesures de temps,
* Les tableaux comparatifs.

Le code utilise :
* **SciPy** pour Simpson, splines et quadratures,
* **NumPy** pour le vectoriel,
* **Matplotlib** pour les figures,
* **Pandas** pour les tableaux.

Les quatre cas d’étude sont :
1. Fonction régulière (Lorentzienne),
2. Singularité en $x=\pm1$,
3. Domaine infini ($\mathrm{e}^{-x}\sin x$),
4. Singularité + exponentielle.

## 7. Analyse Expérimentale : Résultats et Figures

### 7.1 Cas 1 : Fonction Standard

$$
\int_{-1}^{1} \frac{1}{1+x^2} \, \mathrm{d}x = \frac{\pi}{2}
$$

![Analyse graphique — Cas standard](analyse_graph_standard.png)

![Tableau comparatif — Cas standard](analyse_table_standard.png)

### 7.2 Cas 2 : Singularité aux bornes

![Analyse graphique — Cas Chebyshev](analyse_graph_chebyshev.png)

![Tableau comparatif — Cas Chebyshev](analyse_table_chebyshev.png)

### 7.3 Cas 3 : Domaine Infini

![Analyse graphique — Cas Laguerre](analyse_graph_laguerre.png)

![Tableau comparatif — Cas Laguerre](analyse_table_laguerre.png)

### 7.4 Cas 4 : Cas Mixte

![Analyse graphique — Cas mixte](analyse_graph_mixed.png)

![Tableau comparatif — Cas mixte](analyse_table_mixed.png)

## 8. Discussion et Interprétation

Les résultats montrent clairement que :

* **Gauss–Legendre** est optimal pour les fonctions lisses.
* **Gauss–Chebyshev** est la seule méthode vraiment viable pour les singularités.
* **Gauss–Laguerre** surpasse toutes les autres sur les domaines infinis.
* **Simpson** reste robuste mais peu performant pour des fonctions difficiles.
* **Spline cubique** est la moins adaptée pour l'intégration (trop coûteuse).

## 9. Conclusion Générale

L’étude met en évidence une règle simple :

**Il n’existe pas de méthode universelle.**

Chaque méthode possède un domaine d’excellence :
* Simpson pour les fonctions boîte noire,
* Spline pour les données discrètes,
* Gauss–Legendre pour les fonctions régulières,
* Gauss–Chebyshev pour les singularités en bord,
* Gauss–Laguerre pour les intégrales sur domaines infinis.

Les méthodes Gaussiennes dominent en précision, stabilité et performance quand leurs conditions d’application sont réunies.

## Références

* Heath, *Scientific Computing*.
* Atkinson, *An Introduction to Numerical Analysis*.
* Press et al., *Numerical Recipes*.
* Documentation SciPy.