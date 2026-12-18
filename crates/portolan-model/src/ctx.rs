//! The lowering context: the declarations of every file, per-file name scopes, diagnostics.

use crate::ir::{Class, Loc};
use portolan_syntax::ast::{Enum, File, Item, Record, TypeAlias};
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy)]
pub enum DefAst<'a> {
    Alias(&'a TypeAlias),
    Record(&'a Record),
    Enum(&'a Enum),
}

#[derive(Debug, Clone)]
pub struct Def<'a> {
    pub ast: DefAst<'a>,
    pub file: FileId,
    pub package: String,
    pub name: String,
}

#[derive(Debug)]
pub struct Ctx<'a> {
    pub diags: Vec<Diagnostic>,
    pub defs: BTreeMap<String, Def<'a>>,
    /// Per file: a short type name to its `package.Name` key.
    pub scopes: HashMap<FileId, HashMap<String, String>>,
    pub file_packages: HashMap<FileId, String>,
    pub class_memo: HashMap<String, Option<Class>>,
}

impl<'a> Ctx<'a> {
    pub fn new(files: &'a [(FileId, File)]) -> Self {
        let mut ctx = Ctx {
            diags: Vec::new(),
            defs: BTreeMap::new(),
            scopes: HashMap::new(),
            file_packages: HashMap::new(),
            class_memo: HashMap::new(),
        };
        for (fid, file) in files {
            let Some(pkg) = &file.package else { continue };
            let package = pkg.name.dotted();
            ctx.file_packages.insert(*fid, package.clone());
            for item in &file.items {
                let (name, ast) = match item {
                    Item::Type(t) => (&t.name, DefAst::Alias(t)),
                    Item::Record(r) => (&r.name, DefAst::Record(r)),
                    Item::Enum(e) => (&e.name, DefAst::Enum(e)),
                    _ => continue,
                };
                let key = format!("{package}.{}", name.text);
                if let Some(prev) = ctx.defs.get(&key) {
                    let prev_loc = Loc {
                        file: prev.file,
                        span: def_name_span(prev.ast),
                    };
                    let here = Loc {
                        file: *fid,
                        span: name.span,
                    };
                    ctx.duplicate(&key, here, prev_loc);
                    continue;
                }
                let def = Def {
                    ast,
                    file: *fid,
                    package: package.clone(),
                    name: name.text.clone(),
                };
                ctx.defs.insert(key, def);
            }
        }
        ctx.build_scopes(files);
        ctx
    }

    fn build_scopes(&mut self, files: &'a [(FileId, File)]) {
        for (fid, file) in files {
            let Some(package) = self.file_packages.get(fid).cloned() else {
                continue;
            };
            let mut scope: HashMap<String, String> = self
                .defs
                .iter()
                .filter(|(_, d)| d.package == package)
                .map(|(k, d)| (d.name.clone(), k.clone()))
                .collect();
            for item in &file.items {
                let Item::Use(u) = item else { continue };
                let from = u.package.dotted();
                for name in &u.names {
                    let key = format!("{from}.{}", name.text);
                    if self.defs.contains_key(&key) {
                        scope.insert(name.text.clone(), key);
                    } else {
                        let loc = Loc {
                            file: *fid,
                            span: name.span,
                        };
                        let msg = format!("`{from}` declares no type `{}`", name.text);
                        self.error(Code::UnknownImport, msg, loc, "not found");
                    }
                }
            }
            self.scopes.insert(*fid, scope);
        }
    }

    pub fn error(&mut self, code: Code, msg: impl Into<String>, loc: Loc, label: &str) {
        self.diags.push(Diagnostic::error(
            code,
            msg,
            Label::new(loc.file, loc.span, label),
        ));
    }

    pub fn error_hint(
        &mut self,
        code: Code,
        msg: impl Into<String>,
        loc: Loc,
        label: &str,
        hint: &str,
    ) {
        let d = Diagnostic::error(code, msg, Label::new(loc.file, loc.span, label)).with_hint(hint);
        self.diags.push(d);
    }

    pub fn duplicate(&mut self, what: &str, here: Loc, prev: Loc) {
        let d = Diagnostic::error(
            Code::DuplicateDefinition,
            format!("`{what}` is declared twice"),
            Label::new(here.file, here.span, "declared again here"),
        )
        .with_secondary(Label::new(prev.file, prev.span, "first declared here"));
        self.diags.push(d);
    }

    pub fn resolve(&self, file: FileId, name: &str) -> Option<String> {
        self.scopes.get(&file).and_then(|s| s.get(name)).cloned()
    }
}

pub fn def_name_span(ast: DefAst<'_>) -> Span {
    match ast {
        DefAst::Alias(t) => t.name.span,
        DefAst::Record(r) => r.name.span,
        DefAst::Enum(e) => e.name.span,
    }
}
