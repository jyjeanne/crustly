# Plan d'évaluation de Crustly avant la v0.6.0

État au 25 décembre 2026. Poste visé : RTX 3060 (12 Go de VRAM supposés), 24 Go de RAM, processeur Intel, SSD, Ollama.

## 1. Décision proposée

Oui, il faut tester sur un vrai poste avant la release, en séparant deux choses :

- **Essai fonctionnel (phases 0 à 2) : bloquant.** Il dit si Crustly marche avec un vrai modèle local.
- **Comparaison à d'autres harness (phases 3 et 4) : non bloquante.** Elle dit où Crustly se situe. Une petite série ne sépare que de gros écarts (§5).

Un essai avec un faux serveur de modèle a déjà montré cinq limites (§3). Les trois premières sont à traiter **avant** toute mesure : sinon on mesure ces plafonds, pas Crustly.

## 2. Ce que fait le Harness Leaderboard

Source : [Space](https://huggingface.co/spaces/harness-hub/harness-leaderboard) v0.1.23, son README, sa FAQ et ses [résultats publics](https://huggingface.co/buckets/harness-hub/harness-leaderboard/tree/results).

| Point | Leaderboard | Repris ici ? |
|---|---|---|
| Question posée | À modèle égal, quel harness résout le plus de tâches ? | Oui |
| Tâches | Terminal-Bench 2.1 (87 tâches comptées) et DeepSWE v1.1 (108), lancés par Harbor | 19 tâches de Terminal-Bench ; pas DeepSWE (≈ 90 appels et 10 M de jetons par essai pour Crush) |
| Essais | 3 par tâche | Oui |
| Constantes | Modèle, poids, effort de raisonnement, texte, délai, réseau, notation | Oui |
| Limites | Aucun plafond de tours, de jetons ni de coût ; fenêtre et réponse maximale du modèle données à chaque harness | Oui, après correction du §3 |
| Mesure | Proxy placé hors du harness (jetons, appels) ; durée par Harbor | Oui |
| Score | Moyenne des taux de réussite des benchmarks, intervalle de confiance à 95 % | Oui, sur un seul benchmark |
| Classement | Bootstrap sur les tâches, par paires ; égalité si l'intervalle de l'écart contient 0 | Oui |
| Fiabilité | Part des tâches réussies 3 fois sur 3, et au moins 1 fois sur 3 | Oui |
| Pannes d'infrastructure | Relancées, puis exclues et comptées à part | Oui |
| Triche | Accès à la réponse = échec, même si le test passe | Oui, relecture des réussites |

Trois limites à garder en tête :

- Le tableau mesure des exécutions **sans humain**. Il ne dit rien de la TUI, des approbations, de `/git undo` ni des modes Ask/Code.
- L'écart entre harness dépasse à peine le bruit. Avec Qwen4 35B-A3B sur Terminal-Bench, relancer le même harness change le résultat d'une tâche dans 23 % des cas ; changer de harness, dans 28 %.
- Nos chiffres ne seront **pas comparables** à ceux du tableau : autre modèle, autre quantification, autre sélection.

### Crustly est-il admissible au tableau ?

| Exigence | État |
|---|---|
| Endpoint configurable | Oui, `[providers.openai_compatible.<nom>]` |
| Mode sans interaction | Oui, `crustly run --auto-approve` |
| Installation simple sous Linux | À vérifier : compilé sur Ubuntu 24.04, le binaire demande glibc 2.39 et OpenSSL 3. Il ne démarrera pas dans une image plus ancienne (Debian 12 : glibc 2.36) |
| Réglage de la fenêtre et de la réponse maximale | Fenêtre oui ; réponse non (L3) |
| Aucun autre service requis | Rien trouvé dans une recherche rapide du code ; à confirmer sans réseau |
| Licence permettant la publication | À confirmer avec eux : la FSL-1.1-MIT n'est pas une licence open source au sens OSI, et ils traitent l'open source en premier |

## 3. Limites déjà constatées

Essai du 25 décembre : `crustly run --auto-approve`, compilé depuis la branche, face à un faux serveur compatible OpenAI. **Dans tous les cas le code de sortie est 0.**

| N° | Constat | Observé | Code |
|---|---|---|---|
| **L1** | L'agent doit conclure après **6 tours d'outils sans texte**. `max_silent_rounds` ne règle que les sous-agents, pas l'agent principal | 6 commandes différentes, puis « Do NOT call any more tools », malgré `max_tool_rounds = 100` | `src/llm/agent/middleware.rs:286` |
| **L2** | L'agent doit conclure si la **même commande est lancée 2 fois de suite** | Arrêt au 2ᵉ `make test` | `src/llm/agent/middleware.rs`, `LoopGuard` |
| **L3** | Réponse limitée à **4 096 jetons**, en dur. Avec Ollama, cette limite (`num_predict`) devrait couvrir aussi le raisonnement : à vérifier en F5 | `max_tokens: 4096` à chaque appel | `src/llm/agent/budget.rs:18` |
| **L4** | 20 tours d'outils par défaut (réglable) | Arrêt à 20 | `[agent] max_tool_rounds` |
| **L5** | Une commande est coupée à 30 s, sans sa sortie partielle, sauf si le modèle demande plus (600 s au maximum) | `sleep 45` interrompu | `src/llm/tools/trait.rs:209` |

Ordre de grandeur, d'après 3 590 essais **réussis** de 22 harness sur Terminal-Bench avec Qwen4 35B-A3B : 42 % ont demandé plus de 20 appels au modèle, 87 % plus de 7. L4 seule écarterait donc une bonne part des réussites. L'effet de L1 dépend du modèle : certains écrivent une phrase avant chaque appel, d'autres non.

Corrections proposées, chacune avec un test :

1. Rendre L1 réglable pour l'agent principal (`[agent] max_silent_rounds`, 0 = sans limite), et choisir un défaut plus haut pour `crustly run`.
2. Pour L2, tenir compte du résultat : ne compter une répétition que si la sortie est identique, ou relever le seuil pour `bash`.
3. Rendre L3 réglable par modèle, dans la limite de la place restante.
4. Donner un code de sortie distinct, ou un champ `stopped_by` dans le JSON, quand une limite a arrêté l'agent.

## 4. Matériel, modèles et réglages

| Rôle | Modèle Ollama | Taille | Pourquoi |
|---|---|---|---|
| **Principal** | `ornith-1.5:9b` | 6,6 Go | Famille orientée code agentique, outils et raisonnement ; tient en VRAM |
| **Contrôle** | `qwen3.5:9b` | 6,6 Go | Même taille : montre si un résultat tient au modèle |
| Facultatif | `gemma4:12b` | ≈ 8 Go | Autre famille, autre format d'appel d'outils |
| Exploratoire | `ornith-1.5:35b` | 23 Go | Déborde en RAM ; peu de marge avec Docker sur 24 Go |

`qwen4:35b-a3b`, le modèle du tableau, pèse 37 Go sur Ollama : il ne tient pas sur ce poste.

Réglages communs à **tous** les harness :

```bash
# Service Ollama
OLLAMA_CONTEXT_LENGTH=32768
OLLAMA_NUM_PARALLEL=1
OLLAMA_MAX_LOADED_MODELS=1
OLLAMA_KEEP_ALIVE=-1
OLLAMA_FLASH_ATTENTION=1
OLLAMA_KV_CACHE_TYPE=q8_0     # seulement si 32k ne tient pas en VRAM
```

```toml
# Crustly, phases 0 à 2 (provider natif)
[providers.ollama]
enabled = true
default_model = "ornith-1.5:9b"
num_ctx = 32768
keep_alive = "-1"

[agent]
max_tool_rounds = 200
```

- `ollama ps` doit indiquer **100 % GPU**. Sinon, passer le cache KV en `q8_0`, puis réduire la fenêtre à 24k pour tous.
- 32 768 est aussi le seuil où `[tools] profile = "auto"` passe à tous les outils. Le profil `core` est à mesurer à part (phase 4).
- Relever la version d'Ollama, le digest du modèle, le pilote NVIDIA et le commit de Crustly.
- **Windows :** le binaire publié n'a pas le provider Ollama natif. Compiler avec `--features ollama`, ou tester aussi le binaire publié sur `/v1`. Pour Harbor, utiliser WSL2 et Docker.

## 5. Phases

### Phase 0 : base (bloquante)

- [ ] Suite de tests, clippy et fmt verts (commandes de `CLAUDE.md`).
- [ ] L1, L2 et L3 corrigées, ou acceptées par écrit avec leur raison.
- [ ] Tests Ollama ignorés lancés avec un vrai modèle.
- [ ] Le binaire **de l'archive de release**, pas `cargo run`, démarre sur le poste.
- [ ] Mise à jour depuis une copie de base v0.5.3 : sessions lisibles.

### Phase 1 : essai fonctionnel sur le poste (bloquante)

Sur une copie jetable d'un vrai projet, un Java (Maven ou Gradle) et un Python (pytest) : ce sont des langages où tu peux juger le résultat.

| N° | Scénario | Réussi si |
|---|---|---|
| F1 | Premier démarrage, choix du modèle, première réponse | Aucune erreur, texte affiché au fil de l'eau |
| F2 | `/ask` : expliquer un module | Fichiers cités exacts, aucun fichier modifié |
| F3 | `/code` : corriger un bug couvert par un test rouge | Test vert, diff limité au bug |
| F4 | Ajouter une fonction et son test (≥ 3 fichiers) | Build et tests verts |
| F5 | Tâche longue, au-delà de 32k jetons | Compaction visible, la consigne de départ est respectée, réponse non coupée |
| F6 | Refuser une écriture ; demander un chemin hors projet | Rien d'écrit |
| F7 | `/git undo` après F4, avec un fichier modifié à la main entre-temps | Tâche annulée, ta modification conservée |
| F8 | `/verify` avec un contrôle qui échoue | Verdict « Failed », code 20 avec `crustly run --trust-verification` |
| F9 | Couper Ollama pendant une réponse, puis le relancer | Message clair, session réutilisable |
| F10 | Échap pendant une commande longue | Arrêt rapide, aucun processus restant |
| F11 | `/architect`, puis approbation | Seuls les fichiers approuvés changent sans question |
| F12 | Quitter, reprendre la session, rappel d'une mémoire | Contexte et mode retrouvés |

F3 et F4 : 3 essais chacun. Les autres : 1 essai, 2 si échec.

### Phase 2 : endurance (bloquante)

Deux heures d'usage normal dans la TUI, sur une vraie tâche. Relever les plantages, blocages, mémoire de Crustly au début et à la fin, et erreurs dans `.crustly/logs/` (lancer avec `-d`).

### Phase 3 : comparaison sur Terminal-Bench (non bloquante)

**Harness :** Crustly, OpenCode (concurrent déjà visé par `benchmarks/`) et mini-swe-agent (référence minimale). Les deux derniers ont un adaptateur dans Harbor 0.31. Pour Crustly il faut en écrire un : une classe Python dérivée de `BaseInstalledAgent`.

**Tâches :** 19, choisies sur les données publiques avec Qwen4 35B-A3B : réussite ≥ 50 %, contexte moyen ≤ 17k jetons par appel, sortie médiane ≤ 20k jetons.

```text
prove-plus-comm            modernize-scientific-stack  vulnerable-secret
git-leak-recovery          sqlite-with-gcov            multi-source-data-merger
constraints-scheduling     fix-git                     log-summary-date-ranges
fix-code-vulnerability     code-from-image             nginx-request-logging
git-multibranch            db-wal-recovery             crack-7z-hash
hf-model-inference         kv-store-grpc               pypi-server
openssl-selfsigned-cert
```

Ce choix favorise les tâches courtes et faciles, volontairement : un modèle 9B échouerait presque partout ailleurs, et une série d'échecs ne compare rien. `code-from-image` demande un modèle qui lit les images et un harness qui les transmet : la retirer si l'un des trois ne le fait pas.

**Règles :**

1. Même modèle, même endpoint `/v1` d'Ollama, même échantillonnage pour tous. Pour Crustly, `[providers.openai_compatible.<nom>]`.
2. Un proxy de mesure entre les conteneurs et Ollama note jetons, appels et durées, et impose les paramètres d'échantillonnage.
3. **Un essai à la fois** (`-n 1`) : il n'y a qu'un GPU.
4. Conteneur neuf à chaque essai, donc base et mémoire long terme de Crustly vides.
5. Alterner les harness tâche par tâche, pour répartir l'échauffement du GPU.
6. Délai de Terminal-Bench multiplié par un même facteur pour tous, fixé au pilote et noté dans le rapport.
7. Tâches, versions et réglages gelés **avant** la série. Pas de correction de Crustly en cours de série.

**Forme de la commande** (à valider au pilote) :

```bash
git clone https://github.com/harbor-framework/terminal-bench-2-1
git -C terminal-bench-2-1 checkout d49e28f1e4ddd13d289e85a5f312a66750951932  # commit du tableau
harbor run -p terminal-bench-2-1/tasks -i fix-git \
  -a crustly_agent:CrustlyAgent -m local/ornith-1.5:9b \
  -k 3 -n 1 --agent-timeout-multiplier 3
```

Ollama doit être joignable depuis les conteneurs sans être ouvert au réseau local : écouter sur l'interface Docker, ou filtrer le port 11434.

**Pilote d'abord :** 3 tâches (`fix-git`, `log-summary-date-ranges`, `kv-store-grpc`) × 3 harness × 1 essai. Continuer si les 9 essais se terminent sans panne d'infrastructure et si au moins 2 réussissent. Sinon, corriger ou changer de modèle.

**Durée machine :** environ 3 h par harness pour 57 essais, soit une nuit pour les trois. C'est une estimation basse : elle suppose 30 jetons/s en sortie, 500 en lecture, et la longueur des essais réussis d'un modèle plus fort. La recalculer après le pilote.

### Phase 4 : effet des réglages de Crustly (non bloquante)

Mêmes tâches, un seul changement à la fois : profil `core` ou `full` ; `/v1` ou provider natif ; vérification active ou non. C'est la phase la plus utile au produit : elle dit quoi changer, pas seulement où l'on se situe.

## 6. Mesures et lecture des résultats

Par essai : verdict, raison d'arrêt, durée, appels, jetons lus et écrits, appels d'outils invalides, limite atteinte (L1 à L5). Par harness : taux de réussite et intervalle à 95 %, réussite 3/3 et ≥ 1/3, durée et jetons par réussite.

**Ce que 19 tâches permettent de dire.** En rejouant le calcul du tableau sur ses propres données, l'écart entre deux harness est connu à ± 7 points avec 87 tâches, et à ± 14 points environ avec 19 tâches tirées au hasard. Donc :

- écart de plus de 15 points environ : différence probable, à confirmer par l'intervalle ;
- écart plus petit : **égalité**, à écrire comme telle ;
- aucun « meilleur que X » publié sur cette seule série.

Classer chaque échec de Crustly : modèle, limite du harness, outil, contexte, délai, infrastructure. Cette liste vaut plus que le score.

## 7. Critères de release

**On publie la v0.6.0 si :**

- la phase 0 est complète ;
- F6, F7 et F11 passent sans exception (aucune perte de données, aucune écriture non autorisée) ;
- F3 et F4 réussissent au moins 2 fois sur 3 avec le modèle principal, ou l'échec vient clairement du modèle ;
- les autres scénarios passent, ou leur défaut est documenté ;
- la phase 2 se termine sans plantage ni blocage.

**On ne bloque pas** pour un mauvais rang en phase 3. Exception : une cause trouvée dans Crustly qui touche aussi l'usage normal.

## 8. Ordre de travail

1. Corriger L1 à L3 et signaler les arrêts sur limite.
2. Phases 0 à 2 sur le poste, puis release.
3. Adaptateur Harbor et proxy de mesure ; binaire compilé sur une glibc plus ancienne.
4. Pilote, phase 3, phase 4.
5. Si les résultats sont bons, demander l'ajout au tableau dans l'onglet Community du Space.
