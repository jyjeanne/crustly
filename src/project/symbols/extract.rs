//! Tree-sitter extraction for Rust, Python, TypeScript/JavaScript, Java and
//! Go.
//!
//! One iterative walk per file, so a deeply nested file cannot exhaust the
//! stack, and each node is visited once with the context it needs (owner,
//! test code, visibility) already known.

use super::signature::between;
use super::{is_test_path, ExtractError, FileSymbols, Language, RefGroup, RefKind, Symbol};
use super::{SymbolKind, SymbolKind as K};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::ControlFlow;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tree_sitter::{Node, ParseOptions, Parser};

/// A safety net; the file size limit is what normally excludes a file.
const PARSE_TIMEOUT: Duration = Duration::from_secs(2);

/// Steps of the parser and nodes visited before the time counts. On a machine
/// that is busy, or under a coverage tool, two seconds can pass over a file of
/// a few lines, and it would be missing from the map until its next edit.
const MIN_STEPS: u32 = 10_000;

/// When to give up on a file: late, and after real work.
struct Limit {
    deadline: Instant,
    steps: u32,
}

impl Limit {
    /// Count a step. True when the file has taken too long.
    fn step(&mut self) -> bool {
        self.steps = self.steps.saturating_add(1);
        self.steps > MIN_STEPS && Instant::now() > self.deadline
    }
}

pub fn extract(path: &str, language: Language, text: &str) -> Result<FileSymbols, ExtractError> {
    extract_until(path, language, text, Instant::now() + PARSE_TIMEOUT)
}

fn extract_until(
    path: &str,
    language: Language,
    text: &str,
    deadline: Instant,
) -> Result<FileSymbols, ExtractError> {
    let grammar = match language {
        Language::Rust => tree_sitter_rust::LANGUAGE,
        Language::Python => tree_sitter_python::LANGUAGE,
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX,
        Language::JavaScript => tree_sitter_javascript::LANGUAGE,
        Language::Java => tree_sitter_java::LANGUAGE,
        Language::Go => tree_sitter_go::LANGUAGE,
        _ => return Err(ExtractError::Unsupported),
    };
    let mut parser = Parser::new();
    parser
        .set_language(&grammar.into())
        .map_err(|_| ExtractError::Failed)?;
    let mut limit = Limit { deadline, steps: 0 };
    let mut check = |_: &tree_sitter::ParseState| {
        if limit.step() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let bytes = text.as_bytes();
    let tree = parser
        .parse_with_options(
            &mut |offset, _| bytes.get(offset..).unwrap_or_default(),
            None,
            Some(ParseOptions::new().progress_callback(&mut check)),
        )
        .ok_or(ExtractError::Timeout)?;

    let mut walk = Walk {
        text,
        language,
        out: FileSymbols::default(),
        refs: BTreeMap::new(),
        imports: BTreeSet::new(),
        idents: BTreeSet::new(),
        bound: BTreeSet::new(),
        definition_names: HashSet::new(),
        exported: BTreeSet::new(),
    };
    let mut stack = vec![(
        tree.root_node(),
        Scope {
            in_test: is_test_path(path),
            ..Scope::default()
        },
    )];
    while let Some((node, scope)) = stack.pop() {
        if limit.step() {
            return Err(ExtractError::Timeout);
        }
        let Some(inner) = walk.visit(node, &scope) else {
            continue;
        };
        let first = stack.len();
        let mut cursor = node.walk();
        let mut test_attribute = false;
        for child in node.children(&mut cursor) {
            let mut scope = inner.clone();
            // `#[cfg(test)]` and `#[test]` apply to the next item.
            if language == Language::Rust {
                match child.kind() {
                    "attribute_item" => {
                        test_attribute |= is_test_attribute(walk.str(child));
                    }
                    "line_comment" | "block_comment" => {}
                    _ => scope.in_test |= std::mem::take(&mut test_attribute),
                }
            }
            stack.push((child, scope));
        }
        stack[first..].reverse();
    }
    Ok(walk.finish())
}

fn is_test_attribute(text: &str) -> bool {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    text == "#[test]"
        || text.ends_with("::test]")
        || text.contains("::test(")
        || (text.starts_with("#[cfg(") && !text.contains("not(test") && {
            text.contains("(test)") || text.contains("(test,") || text.contains(",test")
        })
}

fn has_child(node: Node, kind: &str) -> bool {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).any(|c| c.kind() == kind);
    found
}

/// What a node inherits from its ancestors.
#[derive(Clone, Default)]
struct Scope {
    owner: Option<Rc<str>>,
    /// In a trait or in `impl Trait for`: items follow the trait.
    in_trait: bool,
    in_test: bool,
    exported: bool,
    /// Inside a function body: nested definitions are not outlined.
    in_body: bool,
    /// A Java interface: its methods are public without saying so.
    in_interface: bool,
}

struct Walk<'t> {
    text: &'t str,
    language: Language,
    out: FileSymbols,
    refs: BTreeMap<(RefKind, Option<String>, String, bool), u32>,
    imports: BTreeSet<String>,
    idents: BTreeSet<String>,
    /// Names an import puts in scope: `store.load()` calls a function of
    /// module `store` only when `store` is one of them.
    bound: BTreeSet<String>,
    /// Nodes that name a definition: never also a reference.
    definition_names: HashSet<usize>,
    /// JavaScript names in `export { a, b }`.
    exported: BTreeSet<String>,
}

impl<'t> Walk<'t> {
    fn str(&self, node: Node) -> &'t str {
        self.text
            .get(node.start_byte()..node.end_byte())
            .unwrap_or_default()
    }

    fn field(&self, node: Node, name: &str) -> Option<&'t str> {
        node.child_by_field_name(name).map(|n| self.str(n))
    }

    fn finish(mut self) -> FileSymbols {
        for symbol in &mut self.out.symbols {
            if symbol.owner.is_none() && self.exported.contains(&symbol.name) {
                symbol.is_public = true;
            }
        }
        self.out.refs = self
            .refs
            .into_iter()
            .map(|((kind, qualifier, name, in_test), count)| RefGroup {
                kind,
                qualifier,
                name,
                in_test,
                count,
            })
            .collect();
        self.out.imports = self.imports.into_iter().collect();
        self.out.idents = self.idents.into_iter().collect();
        self.out
    }

    fn reference(&mut self, scope: &Scope, kind: RefKind, qualifier: Option<&str>, name: &str) {
        if name.is_empty() {
            return;
        }
        let key = (
            kind,
            qualifier.map(String::from),
            name.to_string(),
            scope.in_test,
        );
        *self.refs.entry(key).or_default() += 1;
    }

    /// Add a definition whose signature runs up to `end`.
    fn define(
        &mut self,
        scope: &Scope,
        node: Node,
        kind: SymbolKind,
        is_public: bool,
        end: usize,
    ) -> Option<&'t str> {
        let name_node = node.child_by_field_name("name")?;
        let name = self.str(name_node);
        self.definition_names.insert(name_node.id());
        self.push(scope, node, name, kind, is_public, node.start_byte(), end);
        Some(name)
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        scope: &Scope,
        node: Node,
        name: &str,
        kind: SymbolKind,
        is_public: bool,
        start: usize,
        end: usize,
    ) {
        if name.is_empty() || scope.in_body {
            return;
        }
        let mut signature = between(node, self.text, start, end);
        for prefix in ["pub ", "public ", "export default ", "export "] {
            if let Some(rest) = signature.strip_prefix(prefix) {
                signature = rest.to_string();
            }
        }
        self.out.symbols.push(Symbol {
            name: name.to_string(),
            owner: scope.owner.as_deref().map(String::from),
            kind,
            line: node.start_position().row as u32 + 1,
            signature,
            is_public,
            in_test: scope.in_test,
        });
    }

    /// Handle one node. Returns the scope of its children, or `None` when
    /// they must not be visited.
    fn visit(&mut self, node: Node, scope: &Scope) -> Option<Scope> {
        let kind = node.kind();
        if node.child_count() == 0 && kind.ends_with("identifier") {
            let text = self.str(node);
            if kind == "type_identifier" || text.starts_with(char::is_uppercase) {
                self.idents.insert(text.to_string());
            }
        }
        match self.language {
            Language::Rust => self.rust(node, kind, scope),
            Language::Python => self.python(node, kind, scope),
            Language::Java => self.java(node, kind, scope),
            Language::Go => self.go(node, kind, scope),
            _ => self.javascript(node, kind, scope),
        }
    }

    /// Record every identifier under an import statement.
    fn import(&mut self, node: Node) {
        // `from app.store import x` binds `x`, not `app` or `store`; a Java
        // import binds a type, which its capital already tells.
        let module = node.child_by_field_name("module_name");
        let binds = self.language != Language::Java;
        let mut stack = vec![(node, binds)];
        while let Some((node, binds)) = stack.pop() {
            let binds = binds && Some(node) != module;
            if node.child_count() == 0 {
                if node.kind().ends_with("identifier") {
                    let text = self.str(node);
                    self.imports.insert(text.to_string());
                    if binds {
                        self.bound.insert(text.to_string());
                    }
                    if text.starts_with(char::is_uppercase) {
                        self.idents.insert(text.to_string());
                    }
                } else if matches!(node.kind(), "string_fragment" | "string_content")
                    || node.kind().ends_with("string_literal_content")
                {
                    // `import x from "./store/user"` names module `user`.
                    let module = self.str(node).rsplit('/').next().unwrap_or_default();
                    let module = module.split('.').next().unwrap_or_default();
                    self.imports.insert(module.to_string());
                    if self.language == Language::Go {
                        self.bound.insert(module.to_string());
                    }
                }
                continue;
            }
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor).map(|c| (c, binds)));
        }
    }

    // ---- Rust ----

    fn rust(&mut self, node: Node, kind: &str, scope: &Scope) -> Option<Scope> {
        let mut inner = scope.clone();
        let end = || {
            node.child_by_field_name("body")
                .map_or(node.end_byte(), |b| b.start_byte())
        };
        let has_visibility = || has_child(node, "visibility_modifier");
        match kind {
            "function_item" | "function_signature_item" => {
                let is_public = scope.in_trait || has_visibility();
                let symbol = if scope.owner.is_some() {
                    K::Method
                } else {
                    K::Function
                };
                self.define(scope, node, symbol, is_public, end());
                inner.in_body = true;
            }
            "struct_item" | "enum_item" | "union_item" | "type_item" => {
                // An associated type in an impl says nothing on its own.
                if scope.owner.is_none() {
                    let is_public = has_visibility();
                    self.define(scope, node, K::Type, is_public, end());
                } else if let Some(name) = node.child_by_field_name("name") {
                    self.definition_names.insert(name.id());
                }
            }
            "trait_item" => {
                let is_public = has_visibility();
                let name = self.define(scope, node, K::Trait, is_public, end())?;
                inner.owner = Some(name.into());
                inner.in_trait = true;
            }
            "impl_item" => {
                let target = node.child_by_field_name("type")?;
                let target = target.child_by_field_name("type").unwrap_or(target);
                let name = target.child_by_field_name("name").unwrap_or(target);
                inner.owner = Some(self.str(name).into());
                inner.in_trait = node.child_by_field_name("trait").is_some();
            }
            "macro_definition" => {
                let name = self.str(node.child_by_field_name("name")?);
                if !scope.in_body {
                    self.out.symbols.push(Symbol {
                        name: name.to_string(),
                        owner: None,
                        kind: K::Macro,
                        line: node.start_position().row as u32 + 1,
                        signature: format!("macro_rules! {name}"),
                        is_public: true,
                        in_test: scope.in_test,
                    });
                }
                return None;
            }
            "use_declaration" => {
                self.import(node);
                return None;
            }
            "attribute_item" | "inner_attribute_item" => return None,
            "call_expression" => {
                let mut function = node.child_by_field_name("function")?;
                if function.kind() == "generic_function" {
                    function = function.child_by_field_name("function")?;
                }
                match function.kind() {
                    "identifier" => {
                        self.reference(scope, RefKind::Call, None, self.str(function));
                    }
                    "scoped_identifier" => {
                        let qualifier = function
                            .child_by_field_name("path")
                            .and_then(|p| self.rust_qualifier(p, scope));
                        let name = self.field(function, "name")?;
                        self.reference(scope, RefKind::Call, qualifier.as_deref(), name);
                    }
                    "field_expression" => {
                        let name = self.field(function, "field")?;
                        let on_self = self.field(function, "value") == Some("self");
                        let owner = scope.owner.clone().filter(|_| on_self);
                        self.reference(scope, RefKind::Method, owner.as_deref(), name);
                    }
                    _ => {}
                }
            }
            "macro_invocation" => {
                let name = self.str(node.child_by_field_name("macro")?);
                let name = name.rsplit("::").next().unwrap_or(name);
                self.reference(scope, RefKind::Macro, None, name);
            }
            "token_tree" => self.rust_tokens(node, scope),
            "scoped_type_identifier" => {
                let qualifier = node
                    .child_by_field_name("path")
                    .and_then(|p| self.rust_qualifier(p, scope));
                let name = node.child_by_field_name("name")?;
                self.definition_names.insert(name.id());
                self.reference(scope, RefKind::Type, qualifier.as_deref(), self.str(name));
            }
            "type_identifier" if !self.definition_names.contains(&node.id()) => {
                self.reference(scope, RefKind::Type, None, self.str(node));
            }
            // `Type { .. }`, `Type::Variant`, `Type::f`: a use of the type.
            "scoped_identifier" => {
                if let Some(path) = node.child_by_field_name("path") {
                    if path.kind() == "identifier" && self.str(path).starts_with(char::is_uppercase)
                    {
                        self.reference(scope, RefKind::Type, None, self.str(path));
                    }
                }
            }
            _ => {}
        }
        Some(inner)
    }

    /// The last segment of a path; `Self` is the enclosing type, and
    /// `self`, `super` and `crate` qualify nothing.
    fn rust_qualifier(&self, path: Node, scope: &Scope) -> Option<String> {
        let path = path.child_by_field_name("type").unwrap_or(path);
        let last = path.child_by_field_name("name").unwrap_or(path);
        match self.str(last) {
            "Self" => scope.owner.as_deref().map(String::from),
            "self" | "super" | "crate" => None,
            name => Some(name.trim_matches(['<', '>']).to_string()),
        }
    }

    /// Calls inside macro arguments, which the grammar leaves as tokens.
    fn rust_tokens(&mut self, tree: Node, scope: &Scope) {
        let mut cursor = tree.walk();
        let tokens: Vec<Node> = tree.children(&mut cursor).collect();
        for (i, token) in tokens.iter().enumerate() {
            if token.kind() != "identifier" {
                continue;
            }
            let name = self.str(*token);
            let called = tokens
                .get(i + 1)
                .is_some_and(|n| n.kind() == "token_tree" && self.str(*n).starts_with('('));
            let before = |n: usize| i.checked_sub(n).map(|j| self.str(tokens[j]));
            if called {
                match before(1) {
                    Some(".") => {
                        let owner = scope.owner.clone().filter(|_| before(2) == Some("self"));
                        self.reference(scope, RefKind::Method, owner.as_deref(), name);
                    }
                    Some("::") => {
                        let qualifier = match before(2) {
                            Some("Self") => scope.owner.as_deref().map(String::from),
                            Some("self" | "super" | "crate") | None => None,
                            Some(name) => Some(name.to_string()),
                        };
                        self.reference(scope, RefKind::Call, qualifier.as_deref(), name);
                    }
                    _ => self.reference(scope, RefKind::Call, None, name),
                }
            } else if name.starts_with(char::is_uppercase) && before(1) != Some("::") {
                self.reference(scope, RefKind::Type, None, name);
            }
        }
    }

    // ---- Python ----

    fn python(&mut self, node: Node, kind: &str, scope: &Scope) -> Option<Scope> {
        let mut inner = scope.clone();
        let end = || {
            node.child_by_field_name("body")
                .map_or(node.end_byte(), |b| b.start_byte())
        };
        let public =
            |name: &str| !name.starts_with('_') || (name.starts_with("__") && name.ends_with("__"));
        match kind {
            "class_definition" => {
                let name = self.field(node, "name")?;
                self.define(scope, node, K::Type, public(name), end());
                if !scope.in_body {
                    inner.owner = Some(name.into());
                    inner.in_test |= name.starts_with("Test");
                }
            }
            "function_definition" => {
                let name = self.field(node, "name")?;
                let symbol = if scope.owner.is_some() {
                    K::Method
                } else {
                    K::Function
                };
                self.define(scope, node, symbol, public(name), end());
                inner.in_body = true;
                inner.in_test |= name.starts_with("test_");
            }
            "import_statement" | "import_from_statement" => {
                self.import(node);
                return None;
            }
            "call" => {
                let function = node.child_by_field_name("function")?;
                match function.kind() {
                    "identifier" => {
                        self.reference(scope, RefKind::Call, None, self.str(function));
                    }
                    "attribute" => {
                        let name = self.field(function, "attribute")?;
                        let object = self.field(function, "object")?;
                        self.member_call(scope, object, name, &["self", "cls"]);
                    }
                    _ => {}
                }
            }
            // Annotations and base classes.
            "type" => self.python_types(node, scope),
            "argument_list" => {
                let parent_is_class = node
                    .prev_sibling()
                    .is_some_and(|n| self.definition_names.contains(&n.id()));
                if parent_is_class {
                    self.python_types(node, scope);
                }
            }
            _ => {}
        }
        Some(inner)
    }

    fn python_types(&mut self, node: Node, scope: &Scope) {
        let mut stack = vec![node];
        while let Some(node) = stack.pop() {
            if node.kind() == "identifier" {
                self.reference(scope, RefKind::Type, None, self.str(node));
            }
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
        }
    }

    /// `object.name()`: a method, or a function of an imported module, or a
    /// static method of a type.
    fn member_call(&mut self, scope: &Scope, object: &str, name: &str, this: &[&str]) {
        if this.contains(&object) {
            let owner = scope.owner.clone();
            self.reference(scope, RefKind::Method, owner.as_deref(), name);
        } else if self.bound.contains(object) || object.starts_with(char::is_uppercase) {
            let simple = object
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$');
            let qualifier = simple.then_some(object);
            self.reference(
                scope,
                if simple {
                    RefKind::Call
                } else {
                    RefKind::Method
                },
                qualifier,
                name,
            );
        } else {
            self.reference(scope, RefKind::Method, None, name);
        }
    }

    // ---- JavaScript, TypeScript ----

    fn javascript(&mut self, node: Node, kind: &str, scope: &Scope) -> Option<Scope> {
        let mut inner = scope.clone();
        // Only the direct declaration of an `export` is exported.
        inner.exported = matches!(kind, "export_statement" | "ambient_declaration")
            || (scope.exported && matches!(kind, "lexical_declaration" | "variable_declaration"));
        let end = || {
            node.child_by_field_name("body")
                .map_or(node.end_byte(), |b| b.start_byte())
        };
        match kind {
            "class_declaration" | "abstract_class_declaration" | "enum_declaration" => {
                let name = self.define(scope, node, K::Type, scope.exported, end());
                if !scope.in_body {
                    inner.owner = name.map(Into::into);
                }
            }
            "interface_declaration" => {
                let name = self.define(scope, node, K::Trait, scope.exported, end());
                if !scope.in_body {
                    inner.owner = name.map(Into::into);
                }
            }
            "type_alias_declaration" => {
                self.define(scope, node, K::Type, scope.exported, node.end_byte());
            }
            "function_declaration" | "generator_function_declaration" | "function_signature" => {
                self.define(scope, node, K::Function, scope.exported, end());
                inner.in_body = true;
            }
            "method_definition" | "method_signature" | "abstract_method_signature" => {
                let name = self.field(node, "name")?;
                let mut cursor = node.walk();
                let private = name.starts_with(['#', '_'])
                    || node
                        .children(&mut cursor)
                        .any(|c| c.kind() == "accessibility_modifier" && self.str(c) == "private");
                if scope.owner.is_some() {
                    self.define(scope, node, K::Method, !private, end());
                }
                inner.in_body = true;
            }
            "variable_declarator" => {
                let value = node.child_by_field_name("value");
                if let Some(value) = value.filter(|v| {
                    matches!(
                        v.kind(),
                        "arrow_function" | "function_expression" | "generator_function"
                    )
                }) {
                    let end = value
                        .child_by_field_name("body")
                        .map_or(value.end_byte(), |b| b.start_byte());
                    self.define(scope, node, K::Function, scope.exported, end);
                    if let Some(last) = self.out.symbols.last_mut() {
                        if last.line == node.start_position().row as u32 + 1 && !scope.in_body {
                            last.signature = format!(
                                "const {}",
                                last.signature.trim_end_matches("=>").trim_end()
                            );
                        }
                    }
                    inner.in_body = true;
                }
            }
            "import_statement" => {
                self.import(node);
                return None;
            }
            "export_specifier" => {
                if let Some(name) = self.field(node, "name") {
                    self.exported.insert(name.to_string());
                }
                return None;
            }
            "call_expression" => {
                let function = node.child_by_field_name("function")?;
                match function.kind() {
                    "identifier" => {
                        self.reference(scope, RefKind::Call, None, self.str(function));
                    }
                    "member_expression" => {
                        let name = self.field(function, "property")?;
                        let object = self.field(function, "object")?;
                        self.member_call(scope, object, name, &["this"]);
                    }
                    _ => {}
                }
            }
            "new_expression" => {
                let constructor = node.child_by_field_name("constructor")?;
                if constructor.kind() == "identifier" {
                    self.reference(scope, RefKind::Type, None, self.str(constructor));
                }
            }
            // `<Button />`
            "jsx_opening_element" | "jsx_self_closing_element" => {
                if let Some(name) = self.field(node, "name") {
                    if name.starts_with(char::is_uppercase) {
                        self.reference(scope, RefKind::Call, None, name);
                    }
                }
            }
            "class_heritage" => {
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "identifier" {
                        self.reference(scope, RefKind::Type, None, self.str(child));
                    } else if child.kind() == "extends_clause" {
                        if let Some(name) = self.field(child, "value") {
                            self.reference(scope, RefKind::Type, None, name);
                        }
                    }
                }
            }
            "type_identifier" if !self.definition_names.contains(&node.id()) => {
                self.reference(scope, RefKind::Type, None, self.str(node));
            }
            _ => {}
        }
        Some(inner)
    }

    // ---- Java ----

    fn java(&mut self, node: Node, kind: &str, scope: &Scope) -> Option<Scope> {
        let mut inner = scope.clone();
        let end = || {
            node.child_by_field_name("body")
                .map_or(node.end_byte(), |b| b.start_byte())
        };
        let private = || {
            // Modifiers come first.
            node.child(0)
                .filter(|c| c.kind() == "modifiers")
                .is_some_and(|m| self.str(m).split_whitespace().any(|w| w == "private"))
        };
        match kind {
            "class_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "annotation_type_declaration" => {
                let is_interface = kind == "interface_declaration";
                let symbol = if is_interface { K::Trait } else { K::Type };
                // A nested class stands on its own in the outline.
                let flat = Scope {
                    owner: None,
                    ..scope.clone()
                };
                let is_public = !private();
                let name = self.define(&flat, node, symbol, is_public, end());
                if !scope.in_body {
                    inner.owner = name.map(Into::into);
                    inner.in_interface = is_interface;
                }
            }
            "method_declaration" | "constructor_declaration" => {
                let is_public = scope.in_interface || !private();
                self.define(scope, node, K::Method, is_public, end());
                inner.in_body = true;
            }
            "import_declaration" => {
                self.import(node);
                return None;
            }
            "annotation" | "marker_annotation" => return None,
            "method_invocation" => {
                let name = self.field(node, "name")?;
                match node.child_by_field_name("object") {
                    None => {
                        let owner = scope.owner.clone();
                        self.reference(scope, RefKind::Method, owner.as_deref(), name);
                    }
                    Some(object) => {
                        self.member_call(scope, self.str(object), name, &["this"]);
                    }
                }
            }
            "type_identifier" => self.reference(scope, RefKind::Type, None, self.str(node)),
            _ => {}
        }
        Some(inner)
    }

    // ---- Go ----

    fn go(&mut self, node: Node, kind: &str, scope: &Scope) -> Option<Scope> {
        let mut inner = scope.clone();
        let end = || {
            node.child_by_field_name("body")
                .map_or(node.end_byte(), |b| b.start_byte())
        };
        let public = |name: &str| name.starts_with(char::is_uppercase);
        match kind {
            "function_declaration" => {
                let name = self.field(node, "name")?;
                self.define(scope, node, K::Function, public(name), end());
                inner.in_body = true;
            }
            "method_declaration" => {
                let name = self.field(node, "name")?;
                let receiver = self.field(node, "receiver")?;
                // `(s *Store[T])`: the type is the last word before `[`.
                let owner = receiver
                    .trim_matches(['(', ')'])
                    .split('[')
                    .next()
                    .and_then(|r| r.split([' ', '*']).rfind(|w| !w.is_empty()))?;
                let scope = Scope {
                    owner: Some(owner.into()),
                    ..scope.clone()
                };
                self.define(&scope, node, K::Method, public(name), end());
                inner.in_body = true;
            }
            "type_spec" | "type_alias" => {
                let name = self.field(node, "name")?;
                let target = node.child_by_field_name("type")?;
                let (symbol, end) = match target.kind() {
                    "interface_type" => (K::Trait, target.start_byte() + "interface".len()),
                    "struct_type" => (K::Type, target.start_byte() + "struct".len()),
                    _ => (K::Type, node.end_byte()),
                };
                self.define(scope, node, symbol, public(name), end);
                if let Some(last) = self.out.symbols.last_mut().filter(|_| !scope.in_body) {
                    // The keyword is its own token, inside the cut type.
                    let keyword = match target.kind() {
                        "interface_type" => " interface",
                        "struct_type" => " struct",
                        _ => "",
                    };
                    let bare = last
                        .signature
                        .trim_end_matches(" interface")
                        .trim_end_matches(" struct");
                    last.signature = format!("type {bare}{keyword}");
                    if symbol == K::Trait {
                        inner.owner = Some(name.into());
                    }
                }
            }
            "method_elem" => {
                let name = self.field(node, "name")?;
                if scope.owner.is_some() {
                    self.define(scope, node, K::Method, public(name), node.end_byte());
                }
            }
            "import_spec" => {
                self.import(node);
                return None;
            }
            "call_expression" => {
                let function = node.child_by_field_name("function")?;
                match function.kind() {
                    "identifier" => {
                        self.reference(scope, RefKind::Call, None, self.str(function));
                    }
                    "selector_expression" => {
                        let name = self.field(function, "field")?;
                        let object = self.field(function, "operand")?;
                        self.member_call(scope, object, name, &[]);
                    }
                    _ => {}
                }
            }
            "qualified_type" => {
                let name = node.child_by_field_name("name")?;
                self.definition_names.insert(name.id());
                let package = self.field(node, "package");
                self.reference(scope, RefKind::Type, package, self.str(name));
            }
            "type_identifier" if !self.definition_names.contains(&node.id()) => {
                self.reference(scope, RefKind::Type, None, self.str(node));
            }
            _ => {}
        }
        Some(inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `owner.name | kind | public | test | signature`, one per line.
    fn outline(path: &str, text: &str) -> String {
        let language = Language::from_path(path).unwrap();
        let found = extract(path, language, text).unwrap();
        let mut out = String::new();
        for s in &found.symbols {
            let owner = s
                .owner
                .as_ref()
                .map(|o| format!("{o}."))
                .unwrap_or_default();
            out.push_str(&format!(
                "{owner}{} | {} | {}{} | {}\n",
                s.name,
                s.kind.as_str(),
                if s.is_public { "public" } else { "private" },
                if s.in_test { " test" } else { "" },
                s.signature
            ));
        }
        out
    }

    #[test]
    fn only_a_file_that_costs_work_times_out() {
        let late = Instant::now();
        let functions = |count: usize| "fn f(a: u32) -> u32 { a + 1 }\n".repeat(count);
        let extract = |text: &str| extract_until("src/a.rs", Language::Rust, text, late);
        assert_eq!(extract(&functions(3)).unwrap().symbols.len(), 3);
        assert_eq!(
            extract(&functions(5_000)).unwrap_err(),
            ExtractError::Timeout
        );
    }

    fn refs(path: &str, text: &str) -> Vec<String> {
        let language = Language::from_path(path).unwrap();
        extract(path, language, text)
            .unwrap()
            .refs
            .iter()
            .map(|r| {
                format!(
                    "{} {}{}{}",
                    r.kind.as_str(),
                    r.qualifier
                        .as_ref()
                        .map(|q| format!("{q}::"))
                        .unwrap_or_default(),
                    r.name,
                    if r.in_test { " (test)" } else { "" }
                )
            })
            .collect()
    }

    #[test]
    fn rust_definitions() {
        insta::assert_snapshot!(outline(
            "src/a.rs",
            r#"
use std::fmt;
/// Docs.
#[derive(Debug)]
pub struct Store<T: Clone> { secret: T }
struct Unit(u8);
pub enum Kind { A, B }
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) trait Tool: Send + Sync {
    /// Docs.
    async fn run(&self, input: &str) -> Result<()>;
}
impl<T: Clone> Store<T> {
    pub const fn new(
        value: T, // why
        n: [u8; 32],
    ) -> Self { fn nested() {} Self { secret: value } }
    unsafe fn hidden(&self) {}
}
impl<T: Clone> fmt::Display for Store<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) }
}
macro_rules! check { ($x:expr) => { $x } }
fn free() {}
#[cfg(test)]
mod tests { fn helper() {} #[test] fn works() {} }
"#
        ));
    }

    #[test]
    fn rust_references() {
        let found = refs(
            "src/a.rs",
            r#"
use crate::store::Store;
struct A;
impl A {
    fn go(&self, s: &Store, x: memory::Entry) {
        Store::open(); Self::make(); self.step(); s.load::<u8>(); helper(); super::top();
        project::identify(x);
        println!("{}", s.size(Self::other(), Config::load()));
        let k = Kind::One;
    }
}
#[cfg(test)]
mod tests { fn t() { helper(); } }
"#,
        );
        for expected in [
            "call Store::open",
            "call A::make",
            "method A::step",
            "method load",
            "call helper",
            "call top",
            "call project::identify",
            "macro println",
            "method size",
            "call A::other",
            "call Config::load",
            "type Store",
            "type memory::Entry",
            "type Kind",
            "call helper (test)",
        ] {
            assert!(
                found.contains(&expected.to_string()),
                "{expected}: {found:#?}"
            );
        }
        assert!(!found.contains(&"call go".to_string()));
    }

    #[test]
    fn python_definitions_and_references() {
        let source = r#"
import os.path
from app.store import Store, open_store as opener

class Service(Base):
    """Docs."""
    @property
    def name(self) -> str:
        return self._load()
    def _load(self, password="hunter2", retries: int = 3): pass
    def __init__(self): pass

def connect(url: str, *, timeout=30) -> Store:
    store.fetch(); opener(); Store.create(); path.join(url)
    return Store(url)
"#;
        insta::assert_snapshot!(outline("app/service.py", source));
        let found = refs("app/service.py", source);
        for expected in [
            "type Base",
            "method Service::_load",
            "method fetch",
            "call opener",
            "call Store::create",
            "call path::join",
            "call Store",
            "type Store",
        ] {
            assert!(
                found.contains(&expected.to_string()),
                "{expected}: {found:#?}"
            );
        }
    }

    #[test]
    fn typescript_definitions_and_references() {
        let source = r#"
import { Store } from "./store/user";
import * as api from "./api";
export interface Repo<T> { find(id: string): Promise<T>; }
export abstract class UserRepo extends Base implements Repo<User> {
  private secret = "x";
  constructor(private store: Store, token = "abc123") { super(); }
  async find(id: string): Promise<User> { return this.load(id); }
  private load(id: string) { return api.get(id); }
  #hidden() {}
}
export type Id = "a" | number;
export const useUser = async (id: Id, retries = 3): Promise<User> => { fetchUser(id); return new User(); };
function internal() {}
function listed() {}
export { listed };
"#;
        insta::assert_snapshot!(outline("src/user.ts", source));
        let found = refs("src/user.ts", source);
        for expected in [
            "method UserRepo::load",
            "call api::get",
            "call fetchUser",
            "type User",
            "type Base",
            "type Store",
        ] {
            assert!(
                found.contains(&expected.to_string()),
                "{expected}: {found:#?}"
            );
        }
        assert!(!outline("src/user.ts", source).contains("abc123"));
    }

    #[test]
    fn java_definitions_and_references() {
        let source = r#"
package com.example;
import com.example.store.Store;
@Service("name")
public class UserService extends Base implements Api {
  private final Store store = null;
  @Autowired
  public UserService(Store store) { this.store = store; }
  public List<User> find(@Nullable String id) throws IOException { return Users.of(store.load(id)); }
  private void hidden() { find(""); }
  static class Inner { void go() {} }
}
interface Api { List<User> find(String id); }
record Point(int x, int y) {}
"#;
        insta::assert_snapshot!(outline(
            "src/main/java/com/example/UserService.java",
            source
        ));
        let found = refs("src/UserService.java", source);
        for expected in [
            "call Users::of",
            "method load",
            "method UserService::find",
            "type Store",
            "type Base",
        ] {
            assert!(
                found.contains(&expected.to_string()),
                "{expected}: {found:#?}"
            );
        }
    }

    #[test]
    fn go_definitions_and_references() {
        let source = r#"
package store
import (
	"fmt"
	"example.com/app/config"
)
type Store struct { path string }
type Loader interface { Load(id string) (Item, error) }
type ID = string
func Open(cfg config.Config) (*Store, error) { fmt.Println(); return newStore(config.Path()), nil }
func (s *Store) Load(id string) (Item, error) { return s.read(id) }
func newStore(p string) *Store { return nil }
"#;
        insta::assert_snapshot!(outline("store/store.go", source));
        let found = refs("store/store.go", source);
        for expected in [
            "call newStore",
            "call config::Path",
            "type config::Config",
            "method read",
            "type Item",
        ] {
            assert!(
                found.contains(&expected.to_string()),
                "{expected}: {found:#?}"
            );
        }
    }

    #[test]
    fn deep_nesting_and_broken_code_do_not_fail() {
        let deep = format!(
            "fn a() {{ {}{} }}\nfn b() {{}}",
            "(".repeat(20_000),
            ")".repeat(20_000)
        );
        let _ = extract("a.rs", Language::Rust, &deep);
        let broken = extract("a.rs", Language::Rust, "pub fn ok() {}\nfn ( {{{ struct").unwrap();
        assert!(broken.symbols.iter().any(|s| s.name == "ok"));
    }

    #[test]
    fn test_attributes_are_recognised() {
        for yes in [
            "#[test]",
            "#[cfg(test)]",
            "#[tokio::test]",
            "#[cfg(all(test, unix))]",
        ] {
            assert!(is_test_attribute(yes), "{yes}");
        }
        for no in [
            "#[cfg(not(test))]",
            "#[derive(Debug)]",
            "#[cfg(feature = \"test-x\")]",
        ] {
            assert!(!is_test_attribute(no), "{no}");
        }
    }
}
