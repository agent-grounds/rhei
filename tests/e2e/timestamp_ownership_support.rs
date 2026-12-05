//! Bounded source proof of shared formatting (§FS-rhei-run-tui.1.7).
//!
//! Follow named functions, ordinary imports/reexports, aliases and forwarding
//! calls. This is not rustc name resolution: type aliases, wildcard imports,
//! generated modules and dynamic dispatch need an explicit extension if used
//! on the formatting path. Literals/comments are never interpreted as calls.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{Item, ReturnType, Type, UseTree};

#[derive(Default)]
pub(super) struct Graph {
    functions: BTreeMap<String, Function>,
    imports: BTreeMap<String, BTreeMap<String, String>>,
}

struct Function {
    owner: String,
    formatter: bool,
    calls: Vec<String>,
}

fn type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => path.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

fn imports(tree: &UseTree, prefix: &str, found: &mut BTreeMap<String, String>) {
    match tree {
        UseTree::Path(path) => imports(&path.tree, &format!("{prefix}{}::", path.ident), found),
        UseTree::Group(group) => {
            for tree in &group.items {
                imports(tree, prefix, found);
            }
        }
        UseTree::Name(name) => {
            found.insert(name.ident.to_string(), format!("{prefix}{}", name.ident));
        }
        UseTree::Rename(name) => {
            found.insert(name.rename.to_string(), format!("{prefix}{}", name.ident));
        }
        UseTree::Glob(_) => {} // Never supplies evidence of a shared formatter.
    }
}

// Token groups also expose calls within json!/format!, which an expression-only
// AST visitor would miss. Strings remain opaque Literal tokens.
fn calls(tokens: TokenStream) -> Vec<String> {
    let tokens: Vec<_> = tokens.into_iter().collect();
    let mut found = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            found.extend(calls(group.stream()));
        }
        let TokenTree::Ident(first) = token else { continue };
        if i > 0
            && matches!(&tokens[i - 1], TokenTree::Punct(p) if p.as_char() == '.' || p.as_char() == ':')
        {
            continue;
        }
        let mut name = first.to_string();
        let mut end = i + 1;
        while end + 2 < tokens.len()
            && matches!(&tokens[end], TokenTree::Punct(p) if p.as_char() == ':')
            && matches!(&tokens[end + 1], TokenTree::Punct(p) if p.as_char() == ':')
        {
            let TokenTree::Ident(next) = &tokens[end + 2] else { break };
            name.push_str(&format!("::{next}"));
            end += 3;
        }
        if matches!(tokens.get(end), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
        {
            found.push(name);
        }
    }
    found
}

impl Graph {
    pub(super) fn source(&mut self, owner: &str, source: &str) -> Vec<String> {
        let file = syn::parse_file(source).expect("parse timestamp dependency module");
        let mut children = Vec::new();
        for item in file.items {
            match item {
                Item::Use(item) => {
                    imports(&item.tree, "", self.imports.entry(owner.into()).or_default());
                }
                Item::Fn(item) => self.function(owner, &item.sig, &item.block),
                Item::Impl(item) => {
                    for item in item.items {
                        if let syn::ImplItem::Fn(item) = item {
                            self.function(owner, &item.sig, &item.block);
                        }
                    }
                }
                Item::Mod(item) if item.ident != "tests" && item.ident != "test" => {
                    // Production TUI modules are ordinary external modules.
                    if item.content.is_none() {
                        children.push(item.ident.to_string());
                    }
                }
                _ => {}
            }
        }
        children
    }

    fn function(&mut self, owner: &str, sig: &syn::Signature, block: &syn::Block) {
        let formatter = sig.inputs.len() == 1
            && sig.inputs.iter().any(|arg| {
                matches!(arg, syn::FnArg::Typed(arg)
                if type_name(&arg.ty).as_deref() == Some("SystemTime"))
            })
            && matches!(&sig.output, ReturnType::Type(_, ty)
                if type_name(ty).as_deref() == Some("String"));
        let key = format!("{owner}::{}", sig.ident);
        self.functions.insert(
            key,
            Function { owner: owner.into(), formatter, calls: calls(block.to_token_stream()) },
        );
    }

    pub(super) fn load(&mut self, path: &Path, owner: &str) {
        let source = std::fs::read_to_string(path).expect("read timestamp dependency module");
        let children = self.source(owner, &source);
        let base = if path.file_name().unwrap() == "mod.rs" {
            path.parent().unwrap().to_owned()
        } else {
            path.with_extension("")
        };
        for name in children {
            let direct = base.join(format!("{name}.rs"));
            let child = if direct.exists() { direct } else { base.join(&name).join("mod.rs") };
            self.load(&child, &format!("{owner}::{name}"));
        }
    }

    fn resolve(&self, owner: &str, name: &str, seen: &mut BTreeSet<String>) -> Option<String> {
        if !seen.insert(format!("{owner}|{name}")) {
            return None;
        }
        let (head, tail) = name.split_once("::").unwrap_or((name, ""));
        let key = match head {
            "crate" => name.to_owned(),
            "super" => return self.resolve(owner.rsplit_once("::")?.0, tail, seen),
            "self" => format!("{owner}::{tail}"),
            _ => {
                if let Some(import) = self.imports.get(owner).and_then(|map| map.get(head)) {
                    let expanded =
                        if tail.is_empty() { import.clone() } else { format!("{import}::{tail}") };
                    return self.resolve(owner, &expanded, seen);
                }
                format!("{owner}::{name}")
            }
        };
        if self.functions.contains_key(&key) {
            return Some(key);
        }
        let (target_owner, item) = key.rsplit_once("::")?;
        if target_owner != owner {
            return self.resolve(target_owner, item, seen);
        }
        None
    }

    fn callees(&self, key: &str) -> BTreeSet<String> {
        let function = self.functions.get(key).expect("anchored sink/encoder function exists");
        function
            .calls
            .iter()
            .filter_map(|call| self.resolve(&function.owner, call, &mut BTreeSet::new()))
            .collect()
    }

    fn closure(&self, key: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![key.to_owned()];
        while let Some(key) = todo.pop() {
            if seen.insert(key.clone()) {
                todo.extend(self.callees(&key));
            }
        }
        seen
    }

    pub(super) fn sharing(&self) -> Result<BTreeSet<String>, String> {
        let mut entries = BTreeSet::new();
        for surface in ["crate::rhei_tui::journal::emit", "crate::rhei_tui::event_json::encode"] {
            let formatters: BTreeSet<_> = self
                .callees(surface)
                .into_iter()
                .filter(|key| self.functions[key].formatter)
                .collect();
            if formatters.is_empty() {
                return Err(format!(
                    "no formatter identified at {surface}; extend the ownership probe"
                ));
            }
            entries.extend(formatters);
        }
        let mut paths = entries.iter().map(|key| self.closure(key));
        let mut common = paths.next().unwrap();
        for path in paths {
            common = common.intersection(&path).cloned().collect();
        }
        common.retain(|key| self.functions[key].formatter);
        if common.is_empty() {
            Err(format!(
                "timestamp paths have no common SystemTime -> String implementation; entries: {}",
                entries.into_iter().collect::<Vec<_>>().join(", ")
            ))
        } else {
            Ok(common)
        }
    }
}
