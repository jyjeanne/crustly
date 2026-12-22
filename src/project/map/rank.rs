//! Which symbols matter (spec §8.3): a graph from files to the symbols they
//! use, and a personalised rank over it.
//!
//! Deterministic: everything is processed in sorted order on one thread,
//! with only `+ - * /` and `sqrt`, which IEEE 754 defines exactly.

use crate::project::inventory::{file_name, parent_dir};
use crate::project::symbols::{FileSymbols, Language, RefGroup, RefKind, Symbol, SymbolKind};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, LazyLock};

/// Part of the map generation. Increment on any change to a constant or
/// rule here, or to `common_names.toml`.
pub const RANKING_VERSION: u32 = 1;

/// Rank a file keeps for `p` instead of passing it on through few links.
const LEAK: f64 = 20.0;
const DAMPING: f64 = 0.85;
const COMMON_NAME: f64 = 0.05;
const HIDDEN: f64 = 0.1;
const FROM_TEST: f64 = 0.2;
const IMPLAUSIBLE: f64 = 0.1;
const EPSILON: f64 = 1e-9;
const MAX_ITERATIONS: usize = 100;

/// Past this many same-named definitions, those that nothing supports are
/// not linked: together they would weigh at most `IMPLAUSIBLE`, and a name
/// such as `get` would cost files × definitions.
const MANY_CANDIDATES: usize = 64;

static COMMON: LazyLock<HashMap<String, HashSet<String>>> = LazyLock::new(|| {
    toml::from_str(include_str!("common_names.toml")).expect("valid common_names.toml")
});

/// One file of the graph.
#[derive(Debug, Clone)]
pub struct MapFile {
    pub path: String,
    pub language: Language,
    pub symbols: Arc<FileSymbols>,
}

/// A symbol by its file and position in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolRef {
    pub file: usize,
    pub symbol: usize,
}

/// The links of a repository. Independent of the focus.
pub struct Graph {
    /// Sorted by path.
    pub files: Vec<MapFile>,
    /// For each file, its links `(symbol, weight)` in order.
    links: Vec<Vec<(SymbolRef, f64)>>,
}

/// Ranks for one focus.
pub struct Ranking {
    pub files: Vec<f64>,
    pub symbols: BTreeMap<SymbolRef, f64>,
    pub iterations: usize,
}

/// The directories and stem of a file, without what its language leaves out
/// of a module path (`mod.rs`, `index.ts`, `__init__.py`).
fn module_parts(path: &str, language: Language) -> Vec<&str> {
    let mut parts: Vec<&str> = parent_dir(path).split('/').filter(|p| *p != ".").collect();
    let stem = file_name(path).split('.').next().unwrap_or_default();
    let implied = match language {
        Language::Rust => matches!(stem, "mod" | "lib" | "main"),
        Language::Python => stem == "__init__",
        Language::Go => true,
        Language::TypeScript | Language::Tsx | Language::JavaScript => stem == "index",
        _ => false,
    };
    if !implied {
        parts.push(stem);
    }
    parts
}

fn compatible(reference: &RefGroup, symbol: &Symbol) -> bool {
    match reference.kind {
        RefKind::Macro => symbol.kind == SymbolKind::Macro,
        RefKind::Type => symbol.kind.is_type(),
        RefKind::Method => symbol.kind == SymbolKind::Method,
        // `Store(x)`: a constructor call names the type.
        RefKind::Call => match symbol.kind {
            SymbolKind::Method => reference.qualifier.is_some(),
            SymbolKind::Macro => false,
            _ => true,
        },
    }
}

/// Whether `symbol` of `definer` can be used from `user` (§8.3, table).
fn accessible(symbol: &Symbol, definer: &MapFile, user: &MapFile) -> bool {
    if symbol.is_public {
        return true;
    }
    match definer.language {
        // Private in Rust: the defining module and its submodules.
        Language::Rust => {
            let module = module_parts(&definer.path, Language::Rust);
            module_parts(&user.path, Language::Rust).starts_with(&module)
        }
        Language::Go => parent_dir(&definer.path) == parent_dir(&user.path),
        _ => false,
    }
}

impl Graph {
    pub fn build(mut files: Vec<MapFile>) -> Self {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let modules: Vec<Vec<&str>> = files
            .iter()
            .map(|f| module_parts(&f.path, f.language))
            .collect();
        let mut by_name: HashMap<(&str, &str), Vec<SymbolRef>> = HashMap::new();
        for (file, f) in files.iter().enumerate() {
            for (symbol, s) in f.symbols.symbols.iter().enumerate() {
                by_name
                    .entry((f.language.family(), s.name.as_str()))
                    .or_default()
                    .push(SymbolRef { file, symbol });
            }
        }

        let mut links = Vec::with_capacity(files.len());
        for (index, user) in files.iter().enumerate() {
            let mut weights: BTreeMap<SymbolRef, f64> = BTreeMap::new();
            let family = user.language.family();
            let common = COMMON.get(family);
            let known = |list: &[String], name: &str| {
                list.binary_search_by(|x| x.as_str().cmp(name)).is_ok()
            };
            for group in &user.symbols.refs {
                let Some(named) = by_name.get(&(family, group.name.as_str())) else {
                    continue;
                };
                // (candidate, plausibility)
                let mut candidates: Vec<(SymbolRef, f64)> = Vec::new();
                for &candidate in named {
                    let definer = &files[candidate.file];
                    let symbol = &definer.symbols.symbols[candidate.symbol];
                    if !compatible(group, symbol) {
                        continue;
                    }
                    let owner = symbol.owner.as_deref();
                    if let Some(qualifier) = group.qualifier.as_deref() {
                        let matches = match owner {
                            Some(owner) => owner == qualifier,
                            None => modules[candidate.file].contains(&qualifier),
                        };
                        if !matches {
                            continue;
                        }
                    }
                    let supported = candidate.file == index
                        || match owner {
                            Some(owner) => known(&user.symbols.idents, owner),
                            None => {
                                known(&user.symbols.imports, &symbol.name)
                                    || modules[candidate.file]
                                        .last()
                                        .is_some_and(|m| known(&user.symbols.imports, m))
                                    || parent_dir(&definer.path) == parent_dir(&user.path)
                            }
                        };
                    candidates.push((candidate, if supported { 1.0 } else { IMPLAUSIBLE }));
                }
                if candidates.len() > MANY_CANDIDATES {
                    candidates.retain(|(_, e)| *e == 1.0);
                }
                let total: f64 = candidates.iter().map(|(_, e)| e).sum();
                if candidates.is_empty() {
                    continue;
                }
                let is_common = group.qualifier.is_none()
                    && common.is_some_and(|names| names.contains(&group.name));
                let base = f64::from(group.count).sqrt()
                    * if is_common { COMMON_NAME } else { 1.0 }
                    * if group.in_test { FROM_TEST } else { 1.0 };
                for (candidate, e) in candidates {
                    // Dropped after shares are computed: a file's own
                    // definition takes its part of the name.
                    if candidate.file == index {
                        continue;
                    }
                    let definer = &files[candidate.file];
                    let symbol = &definer.symbols.symbols[candidate.symbol];
                    let visible = if accessible(symbol, definer, user) {
                        1.0
                    } else {
                        HIDDEN
                    };
                    *weights.entry(candidate).or_default() += base * visible * e * e / total;
                }
            }
            links.push(weights.into_iter().collect());
        }
        Self { files, links }
    }

    pub fn symbol(&self, at: SymbolRef) -> &Symbol {
        &self.files[at.file].symbols.symbols[at.symbol]
    }

    pub fn symbol_count(&self, include_tests: bool) -> usize {
        self.files
            .iter()
            .flat_map(|f| &f.symbols.symbols)
            .filter(|s| include_tests || !s.in_test)
            .count()
    }

    /// Rank files and symbols. `focus` gives weights to some files by index;
    /// without any, the start is uniform.
    pub fn rank(&self, focus: &BTreeMap<usize, f64>) -> Ranking {
        let n = self.files.len();
        if n == 0 {
            return Ranking {
                files: Vec::new(),
                symbols: BTreeMap::new(),
                iterations: 0,
            };
        }
        let uniform = 1.0 / n as f64;
        let focus_total: f64 = focus.values().sum();
        let p: Vec<f64> = (0..n)
            .map(|i| {
                if focus_total > 0.0 {
                    let weight = focus.get(&i).copied().unwrap_or(0.0);
                    0.2 * uniform + 0.8 * weight / focus_total
                } else {
                    uniform
                }
            })
            .collect();
        let out: Vec<f64> = self
            .links
            .iter()
            .map(|links| links.iter().map(|(_, w)| w).sum::<f64>() + LEAK)
            .collect();

        let mut rank = p.clone();
        let mut iterations = 0;
        while iterations < MAX_ITERATIONS {
            iterations += 1;
            let mut next = vec![0.0; n];
            let mut lost = 0.0;
            for (file, links) in self.links.iter().enumerate() {
                let share = rank[file] / out[file];
                lost += share * LEAK;
                for (to, weight) in links {
                    next[to.file] += share * weight;
                }
            }
            let mut change = 0.0;
            for i in 0..n {
                next[i] = (1.0 - DAMPING) * p[i] + DAMPING * next[i] + DAMPING * lost * p[i];
                change += (next[i] - rank[i]).abs();
            }
            rank = next;
            if change < EPSILON {
                break;
            }
        }

        let mut symbols: BTreeMap<SymbolRef, f64> = BTreeMap::new();
        for (file, links) in self.links.iter().enumerate() {
            for (to, weight) in links {
                *symbols.entry(*to).or_default() += rank[file] * weight / out[file];
            }
        }
        Ranking {
            files: rank,
            symbols,
            iterations,
        }
    }

    /// Every symbol, best first. Ranks are compared rounded to 1e-12, then
    /// by path, then by line.
    pub fn ordered(&self, ranking: &Ranking, include_tests: bool) -> Vec<(SymbolRef, f64)> {
        let mut all: Vec<(SymbolRef, f64)> = Vec::new();
        for (file, f) in self.files.iter().enumerate() {
            for (symbol, s) in f.symbols.symbols.iter().enumerate() {
                if include_tests || !s.in_test {
                    let at = SymbolRef { file, symbol };
                    all.push((at, ranking.symbols.get(&at).copied().unwrap_or(0.0)));
                }
            }
        }
        let rounded = |rank: f64| (rank * 1e12).round() as i64;
        // Files are sorted by path and symbols by line, so indices order both.
        all.sort_by_key(|(at, rank)| (std::cmp::Reverse(rounded(*rank)), *at));
        all
    }

    /// The files that contribute most to a symbol, with their share.
    pub fn referrers(&self, ranking: &Ranking, at: SymbolRef, limit: usize) -> Vec<(&str, f64)> {
        let mut found = Vec::new();
        for (file, links) in self.links.iter().enumerate() {
            if let Ok(i) = links.binary_search_by(|(to, _)| to.cmp(&at)) {
                let total: f64 = links.iter().map(|(_, w)| w).sum::<f64>() + LEAK;
                found.push((
                    self.files[file].path.as_str(),
                    ranking.files[file] * links[i].1 / total,
                ));
            }
        }
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        found.truncate(limit);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(name: &str, owner: Option<&str>, public: bool) -> Symbol {
        Symbol {
            name: name.into(),
            owner: owner.map(Into::into),
            kind: if owner.is_some() {
                SymbolKind::Method
            } else {
                SymbolKind::Function
            },
            line: 1,
            signature: format!("fn {name}()"),
            is_public: public,
            in_test: false,
        }
    }

    fn reference(kind: RefKind, qualifier: Option<&str>, name: &str, count: u32) -> RefGroup {
        RefGroup {
            kind,
            qualifier: qualifier.map(Into::into),
            name: name.into(),
            in_test: false,
            count,
        }
    }

    fn file(path: &str, symbols: Vec<Symbol>, refs: Vec<RefGroup>, idents: &[&str]) -> MapFile {
        MapFile {
            path: path.into(),
            language: Language::from_path(path).unwrap(),
            symbols: Arc::new(FileSymbols {
                symbols,
                refs,
                imports: Vec::new(),
                idents: idents.iter().map(|s| s.to_string()).collect(),
            }),
        }
    }

    fn weight(graph: &Graph, from: &str, to: &str) -> f64 {
        let from = graph.files.iter().position(|f| f.path == from).unwrap();
        graph.links[from]
            .iter()
            .filter(|(at, _)| graph.files[at.file].path == to)
            .map(|(_, w)| w)
            .sum()
    }

    #[test]
    fn a_name_is_shared_among_its_candidates_and_weakened_when_implausible() {
        let mut files = vec![file(
            "u/user.rs",
            vec![],
            vec![reference(RefKind::Method, None, "fetch", 1)],
            &[],
        )];
        for i in 0..4 {
            files.push(file(
                &format!("d{i}/x.rs"),
                vec![symbol("fetch", Some("Store"), true)],
                vec![],
                &[],
            ));
        }
        let graph = Graph::build(files.clone());
        assert!((weight(&graph, "u/user.rs", "d0/x.rs") - 0.025).abs() < 1e-12);
        // One plausible candidate among several owners.
        files[0] = file(
            "u/user.rs",
            vec![],
            vec![reference(RefKind::Method, None, "fetch", 4)],
            &["Other"],
        );
        files.truncate(2);
        files.push(file(
            "o/other.rs",
            vec![symbol("fetch", Some("Other"), true)],
            vec![],
            &[],
        ));
        let graph = Graph::build(files);
        let good = weight(&graph, "u/user.rs", "o/other.rs");
        assert!(
            (good - 2.0 / 1.1).abs() < 1e-12,
            "sqrt(4)·1/1.1, got {good}"
        );
    }

    #[test]
    fn a_qualifier_that_matches_nothing_gives_no_link() {
        let graph = Graph::build(vec![
            file(
                "a.rs",
                vec![],
                vec![reference(RefKind::Call, Some("HashMap"), "open", 9)],
                &["Store"],
            ),
            file(
                "b.rs",
                vec![symbol("open", Some("Store"), true)],
                vec![],
                &[],
            ),
        ]);
        assert_eq!(weight(&graph, "a.rs", "b.rs"), 0.0);
    }

    #[test]
    fn visibility_follows_each_language() {
        let hidden = |def: &str, user: &str, name: &str, public: bool| {
            let mut definition = symbol(name, None, public);
            definition.kind = SymbolKind::Function;
            let definer = file(def, vec![definition.clone()], vec![], &[]);
            !accessible(&definition, &definer, &file(user, vec![], vec![], &[]))
        };
        // Rust: the module and its submodules see private items.
        assert!(!hidden(
            "src/memory/mod.rs",
            "src/memory/recall.rs",
            "f",
            false
        ));
        assert!(!hidden("src/service.rs", "src/service/run.rs", "f", false));
        assert!(hidden(
            "src/memory/recall.rs",
            "src/memory/mod.rs",
            "f",
            false
        ));
        assert!(!hidden("src/a.rs", "src/b.rs", "f", true));
        // Go: the package does.
        assert!(!hidden("pkg/a.go", "pkg/b.go", "f", false));
        assert!(hidden("pkg/a.go", "cmd/b.go", "f", false));
        for ext in ["py", "ts", "java"] {
            assert!(hidden(&format!("a.{ext}"), &format!("b.{ext}"), "f", false));
            assert!(!hidden(&format!("a.{ext}"), &format!("b.{ext}"), "f", true));
        }
    }

    #[test]
    fn ranks_sum_to_one_and_a_weak_link_keeps_little() {
        let graph = Graph::build(vec![
            file(
                "a.rs",
                vec![],
                vec![reference(RefKind::Call, None, "target", 1)],
                &[],
            ),
            file("b.rs", vec![symbol("target", None, true)], vec![], &[]),
            file("c.rs", vec![], vec![], &[]),
        ]);
        for focus in [BTreeMap::new(), BTreeMap::from([(2, 1.0)])] {
            let ranking = graph.rank(&focus);
            let sum: f64 = ranking.files.iter().sum();
            assert!((sum - 1.0).abs() < 1e-6, "{sum}");
            let passed: f64 = ranking.symbols.values().sum();
            assert!(passed <= ranking.files[0] * 1.0 / (1.0 + LEAK) + 1e-12);
        }
        let focused = graph.rank(&BTreeMap::from([(2, 1.0)]));
        assert!(focused.files[2] > focused.files[0]);
    }

    #[test]
    fn input_order_does_not_matter() {
        let mut files: Vec<MapFile> = (0..30)
            .map(|i| {
                file(
                    &format!("m{}/f{i:02}.rs", i % 4),
                    vec![symbol(&format!("f{}", i % 7), None, i % 3 == 0)],
                    (0..7)
                        .map(|k| reference(RefKind::Call, None, &format!("f{k}"), i + 1))
                        .collect(),
                    &[],
                )
            })
            .collect();
        let ordered = |files: &[MapFile]| {
            let graph = Graph::build(files.to_vec());
            let ranking = graph.rank(&BTreeMap::new());
            graph
                .ordered(&ranking, false)
                .into_iter()
                .map(|(at, rank)| (graph.files[at.file].path.clone(), rank.to_bits()))
                .collect::<Vec<_>>()
        };
        let expected = ordered(&files);
        files.reverse();
        assert_eq!(ordered(&files), expected);
        files.rotate_left(11);
        assert_eq!(ordered(&files), expected);
    }
}
