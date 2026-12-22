//! Symbols, references and imports of one source file (spec §8.2).

#[cfg(feature = "repo-map")]
mod extract;
#[cfg(feature = "repo-map")]
mod signature;

use super::inventory::file_name;

/// Part of every cache key: a change to a grammar or to the extraction
/// invalidates results.
pub const EXTRACTOR_VERSION: u32 = 1;

macro_rules! languages {
    ($($variant:ident $name:literal [$($ext:literal),*]),* $(,)?) => {
        /// A language, known by file extension.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Language { $($variant),* }

        impl Language {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $name),* }
            }

            pub fn from_extension(ext: &str) -> Option<Self> {
                match ext { $($($ext)|* => Some(Self::$variant),)* _ => None }
            }

            pub fn parse(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$variant),)* _ => None }
            }
        }
    };
}

languages! {
    Rust "rust" ["rs"],
    Python "python" ["py", "pyi"],
    TypeScript "typescript" ["ts", "mts", "cts"],
    Tsx "tsx" ["tsx"],
    JavaScript "javascript" ["js", "jsx", "mjs", "cjs"],
    Java "java" ["java"],
    Go "go" ["go"],
    C "c" ["c", "h"],
    Cpp "cpp" ["cc", "cpp", "cxx", "hh", "hpp", "hxx"],
    CSharp "csharp" ["cs"],
    Ruby "ruby" ["rb"],
    Php "php" ["php"],
    Kotlin "kotlin" ["kt", "kts"],
    Swift "swift" ["swift"],
    Scala "scala" ["scala"],
    Dart "dart" ["dart"],
    Elixir "elixir" ["ex", "exs"],
    Haskell "haskell" ["hs"],
    Lua "lua" ["lua"],
    Zig "zig" ["zig"],
    Shell "shell" ["sh", "bash"],
    Sql "sql" ["sql"],
}

impl Language {
    pub fn from_path(path: &str) -> Option<Self> {
        let (stem, ext) = file_name(path).rsplit_once('.')?;
        (!stem.is_empty())
            .then(|| Self::from_extension(&ext.to_ascii_lowercase()))
            .flatten()
    }

    /// Whether it counts as one of a project's languages.
    pub fn is_code(self) -> bool {
        !matches!(self, Self::Shell | Self::Sql)
    }

    /// Languages whose files can refer to each other's symbols.
    pub fn family(self) -> &'static str {
        match self {
            Self::TypeScript | Self::Tsx | Self::JavaScript => "javascript",
            other => other.as_str(),
        }
    }
}

macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident $text:literal),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name { $($variant),* }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),* }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)* _ => None }
            }
        }
    };
}

text_enum! {
    SymbolKind { Type "type", Trait "trait", Function "function", Method "method", Macro "macro" }
}

impl SymbolKind {
    pub fn is_type(self) -> bool {
        matches!(self, Self::Type | Self::Trait)
    }
}

text_enum! {
    RefKind { Call "call", Method "method", Type "type", Macro "macro" }
}

/// A definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    /// The `impl`, class or trait it belongs to.
    pub owner: Option<String>,
    pub kind: SymbolKind,
    /// 1-based.
    pub line: u32,
    /// One line, without body, comments or literal defaults.
    pub signature: String,
    /// Accessible from other files by the language's rules (§8.3). For Rust
    /// and Go, a `false` still allows the module or package itself.
    pub is_public: bool,
    pub in_test: bool,
}

/// The uses of one name, with the same kind and qualifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RefGroup {
    pub kind: RefKind,
    pub qualifier: Option<String>,
    pub name: String,
    pub in_test: bool,
    pub count: u32,
}

/// All that ranking and rendering know about a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileSymbols {
    /// In source order.
    pub symbols: Vec<Symbol>,
    /// Sorted.
    pub refs: Vec<RefGroup>,
    /// Sorted identifiers of the import statements.
    pub imports: Vec<String>,
    /// Sorted type-like identifiers that occur in the file, to tell whether
    /// a method's owner is known to it.
    pub idents: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExtractError {
    #[error("no grammar for this language")]
    Unsupported,
    #[error("E_PARSE_TIMEOUT")]
    Timeout,
    #[error("the parser failed")]
    Failed,
}

/// Whether symbols can be read from files in `language`.
pub fn supports(language: Language) -> bool {
    cfg!(feature = "repo-map")
        && matches!(
            language,
            Language::Rust
                | Language::Python
                | Language::TypeScript
                | Language::Tsx
                | Language::JavaScript
                | Language::Java
                | Language::Go
        )
}

/// Symbols, references and imports, in source order. `path` tells test
/// files by the ecosystem's naming conventions.
pub fn extract(path: &str, language: Language, text: &str) -> Result<FileSymbols, ExtractError> {
    if !supports(language) {
        return Err(ExtractError::Unsupported);
    }
    // Minified or generated: a few enormous lines and nothing to outline.
    if text.len() > 5_000 && text.len() / (text.matches('\n').count() + 1) > 500 {
        return Ok(FileSymbols::default());
    }
    #[cfg(feature = "repo-map")]
    return extract::extract(path, language, text);
    #[cfg(not(feature = "repo-map"))]
    {
        let _ = path;
        Err(ExtractError::Unsupported)
    }
}

/// Whether `path` is test code by its directory or name.
pub fn is_test_path(path: &str) -> bool {
    let mut dirs = path.split('/').rev().skip(1);
    if dirs.any(|d| {
        matches!(
            d,
            "test" | "tests" | "__tests__" | "spec" | "testdata" | "benches"
        )
    }) {
        return true;
    }
    let name = file_name(path);
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    match ext {
        "rs" => stem == "tests" || stem.ends_with("_tests") || stem.ends_with("_test"),
        "py" => stem.starts_with("test_") || stem.ends_with("_test") || stem == "conftest",
        "go" => stem.ends_with("_test"),
        "java" => ["Test", "Tests", "IT"].iter().any(|s| stem.ends_with(s)),
        _ => stem.ends_with(".test") || stem.ends_with(".spec"),
    }
}
