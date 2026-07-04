// The tag-typed names at each point of pass 1, so it knows whose fields to prefix.

use std::collections::HashMap;

use syn::{
    Expr, FnArg, GenericArgument, Ident, ImplItem, ItemImpl, Pat, Path, PathArguments, Signature,
    Type,
};

use crate::clappen_template_impl::resolve::Tags;
use crate::helper::prefix::FieldPrefix;

// the key of a binding
#[derive(Clone, PartialEq, Eq, Hash)]
enum BindingKey {
    // `self`, also read by `Self`
    SelfValue,
    // the impl's `type X = Tag;`, read by `Self::X`
    Assoc(Ident),
    // a param, a `let` or a closure param
    Local(Ident),
}

// the tag-typed names of the current method, up to its end:
// - `self`, and the impl's `type X = Tag;` as `Self::X`
// - each `name: Tag` param, `let` or closure param
// - an untyped binding (`let value = Fallback::default();`, `Some(value) =>`) changes nothing,
//   so a tag-typed name cannot be reused for another type
#[derive(Clone)]
pub(crate) struct Scope<'a> {
    tags: &'a Tags,
    in_scope: HashMap<BindingKey, &'a FieldPrefix>,
}

impl<'a> Scope<'a> {
    // `self` gets the impl type's tag, so `self.field` and `Self { .. }` resolve like a param
    pub(crate) fn for_impl(item: &ItemImpl, tags: &'a Tags) -> Self {
        let mut scope = Self {
            tags,
            in_scope: HashMap::new(),
        };
        if let Some(prefix) = scope.type_prefix(&item.self_ty) {
            scope.in_scope.insert(BindingKey::SelfValue, prefix);
        }
        for impl_item in &item.items {
            if let ImplItem::Type(assoc) = impl_item
                && let Some(prefix) = scope.type_prefix(&assoc.ty)
            {
                scope
                    .in_scope
                    .insert(BindingKey::Assoc(assoc.ident.clone()), prefix);
            }
        }

        scope
    }

    // a method: the impl's `self` and `Self::X`, then its params
    pub(crate) fn for_method(&self, sig: &Signature) -> Self {
        let mut scope = self.clone();
        for arg in &sig.inputs {
            if let FnArg::Typed(pat_type) = arg {
                scope.bind_typed(&pat_type.pat, &pat_type.ty);
            }
        }

        scope
    }

    // a `let` or a closure param: only a typed one binds
    pub(crate) fn bind(&mut self, pat: &Pat) {
        if let Pat::Type(pat_type) = pat {
            self.bind_typed(&pat_type.pat, &pat_type.ty);
        }
    }

    // the prefix of a tag, or of `Self` / `Self::X` when they name a tag
    pub(crate) fn path_prefix(&self, path: &Path) -> Option<&'a FieldPrefix> {
        match self.tags.for_path(path) {
            Some(tag) => Some(&tag.field_prefix),
            None => self.self_prefix(path),
        }
    }

    // the field prefix of a name in scope that an expression reads: `value` in `value.url`
    pub(crate) fn expr_prefix(&self, expr: &Expr) -> Option<&'a FieldPrefix> {
        let Expr::Path(path) = expr else {
            return None;
        };
        self.prefix(path.path.get_ident()?)
    }

    // the field prefix of a name read in the code
    fn prefix(&self, ident: &Ident) -> Option<&'a FieldPrefix> {
        let key = if ident == "self" {
            BindingKey::SelfValue
        } else {
            BindingKey::Local(ident.clone())
        };
        self.in_scope.get(&key).copied()
    }

    // `name: Tag` binds the tag's prefix; `(a, b): (Prefixed, u8)` and `[a, b]: [Prefixed; 2]`
    // bind each element
    fn bind_typed(&mut self, pat: &Pat, ty: &Type) {
        match (pat, ty) {
            (Pat::Ident(pat_ident), ty) => {
                if let Some(prefix) = self.type_prefix(ty) {
                    // in place of an earlier binding with that key
                    self.in_scope
                        .insert(BindingKey::Local(pat_ident.ident.clone()), prefix);
                }
            }
            (Pat::Tuple(pats), Type::Tuple(types)) => {
                for (pat, ty) in pats.elems.iter().zip(&types.elems) {
                    self.bind_typed(pat, ty);
                }
            }
            (Pat::Slice(pats), Type::Array(array)) => {
                for pat in &pats.elems {
                    self.bind_typed(pat, &array.elem);
                }
            }
            (Pat::Slice(pats), Type::Slice(slice)) => {
                for pat in &pats.elems {
                    self.bind_typed(pat, &slice.elem);
                }
            }
            (pat, Type::Reference(reference)) => self.bind_typed(pat, &reference.elem),
            _ => {}
        }
    }

    // the prefix of a type, with the wrappers `inner_type` skips: `&Prefixed`, `Box<Self>`
    fn type_prefix(&self, ty: &Type) -> Option<&'a FieldPrefix> {
        match inner_type(ty) {
            Type::Path(type_path) => self.path_prefix(&type_path.path),
            _ => None,
        }
    }

    // `Self` and `Self::X` resolve through the impl's own bindings
    fn self_prefix(&self, path: &Path) -> Option<&'a FieldPrefix> {
        let mut segments = path.segments.iter().map(|segment| &segment.ident);
        let key = match (segments.next(), segments.next(), segments.next()) {
            (Some(first), None, _) if first == "Self" => BindingKey::SelfValue,
            (Some(first), Some(assoc), None) if first == "Self" => BindingKey::Assoc(assoc.clone()),
            _ => return None,
        };
        self.in_scope.get(&key).copied()
    }
}

// `&Prefixed`, `Box<Prefixed>`, `Rc<Prefixed>` and `Arc<Prefixed>` read their fields like a
// `Prefixed`; other wrappers (`Option<Prefixed>`) do not
fn inner_type(ty: &Type) -> &Type {
    match ty {
        Type::Reference(reference) => inner_type(&reference.elem),
        Type::Path(type_path) => {
            if let Some(last) = type_path.path.segments.last()
                && ["Box", "Rc", "Arc"].iter().any(|name| last.ident == name)
                && let PathArguments::AngleBracketed(args) = &last.arguments
                && args.args.len() == 1
                && let Some(GenericArgument::Type(inner)) = args.args.first()
            {
                return inner_type(inner);
            }
            ty
        }
        ty => ty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::format_ident;
    use syn::parse_quote;

    use crate::clappen_template_impl::resolve::test_helpers::{tags, value};

    // a base binding `base_arg`, a prefixed binding `prefixed_arg`, and `self` bound to the base
    // (so `Self` uses the empty prefix)
    fn scope(tags: &Tags) -> Scope<'_> {
        Scope::for_impl(&parse_quote!(impl Base {}), tags).for_method(&parse_quote!(
            fn a(base_arg: Base, prefixed_arg: Prefixed)
        ))
    }

    #[test]
    fn type_prefix_maps_a_bare_or_referenced_tag_type_to_its_prefix() {
        let tags = tags();
        let scope = Scope::for_impl(&parse_quote!(impl Other {}), &tags);
        let prefix = |ty: Type| value(scope.type_prefix(&ty));

        assert_eq!(prefix(parse_quote!(Base)), Some(""));
        assert_eq!(prefix(parse_quote!(Prefixed)), Some("svc"));
        // a leading reference is ignored, so `&Prefixed` / `&mut Base` bind like the bare tag
        assert_eq!(prefix(parse_quote!(&Prefixed)), Some("svc"));
        assert_eq!(prefix(parse_quote!(&mut Base)), Some(""));
        assert_eq!(prefix(parse_quote!(String)), None);
        // `Box`, `Rc` and `Arc` are skipped like a reference, other wrappers are not tags
        assert_eq!(prefix(parse_quote!(Box<Prefixed>)), Some("svc"));
        assert_eq!(prefix(parse_quote!(std::sync::Arc<&Prefixed>)), Some("svc"));
        assert_eq!(prefix(parse_quote!(Option<Prefixed>)), None);
        // generic args do not change the tag
        assert_eq!(prefix(parse_quote!(Prefixed<T>)), Some("svc"));
    }

    #[test]
    fn scope_prefix_looks_up_the_names_in_scope() {
        let tags = tags();
        let scope = scope(&tags);
        let prefix = |name: &str| value(scope.prefix(&format_ident!("{name}")));

        // `prefixed_arg` is a prefixed binding, `base_arg` a base binding
        assert_eq!(prefix("prefixed_arg"), Some("svc"));
        assert_eq!(prefix("base_arg"), Some(""));
        // `self` reads the `self` binding
        assert_eq!(prefix("self"), Some(""));
        // a name that is not in scope yields nothing
        assert_eq!(prefix("unknown"), None);
    }

    #[test]
    fn path_prefix_covers_tags_and_self() {
        let tags = tags();
        let scope = scope(&tags);
        let prefix = |path: Path| value(scope.path_prefix(&path));

        assert_eq!(prefix(parse_quote!(Prefixed)), Some("svc"));
        assert_eq!(prefix(parse_quote!(Base)), Some(""));
        // `Self` resolves through the `self` binding (base -> empty here)
        assert_eq!(prefix(parse_quote!(Self)), Some(""));
        assert_eq!(prefix(parse_quote!(Other)), None);

        // with no `self` binding, `Self` yields nothing
        let empty = Scope::for_impl(&parse_quote!(impl Other {}), &tags);
        assert_eq!(value(empty.path_prefix(&parse_quote!(Self))), None);
    }
}
