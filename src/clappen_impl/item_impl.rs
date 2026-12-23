use proc_macro2::{Group, Span, TokenStream, TokenTree};
use quote::{ToTokens, format_ident, quote};
use syn::{
    Ident, ItemImpl, Token, Type,
    parse::{ParseStream, Parser},
    token::Paren,
};

use crate::clappen_impl::attrs;
use crate::helper::{PrefixValue, prefix::FieldPrefix};

// Prefixes the impl type and the `self.field` reads inside its methods.
pub(crate) fn expand(mut item: ItemImpl, attrs: attrs::Attributes) -> syn::Result<TokenStream> {
    let attrs::Attributes {
        prefix: attrs_prefix,
        prefixed_fields,
        default_prefix,
    } = attrs;

    let field_prefix = FieldPrefix::new(&default_prefix, &attrs_prefix);

    // handle impl ty prefix
    if field_prefix.value().is_some()
        && let Type::Path(path) = item.self_ty.as_mut()
        && let Some(segment) = path.path.segments.last_mut()
    {
        segment.ident = field_prefix.type_ident(&segment.ident.to_string());
    }

    // handle renaming of self fields references
    if field_prefix.value().is_some() {
        for i in item.items.iter_mut() {
            let tokens = prefix_self_fields(i.to_token_stream(), &prefixed_fields, &field_prefix)?;
            *i = syn::parse2(tokens)?;
        }
    }

    let doc_prefixed_fields = prefixed_fields
        .iter()
        .map(Ident::to_string)
        .collect::<Vec<_>>()
        .join(",");
    // re-emit whole impl to keep trait and generics
    let item = &item;

    Ok(quote! {
        #[doc=concat!(concat!(" Fields with prefix: [", #doc_prefixed_fields, "]"))]
        #item
    })
}

// `self.url` becomes `self.test_url`
fn prefix_self_fields(
    tokens: TokenStream,
    fields: &[Ident],
    field_prefix: &FieldPrefix,
) -> syn::Result<TokenStream> {
    let parser = |input: ParseStream| {
        let mut output = TokenStream::new();

        while !input.is_empty() {
            let mut token = match input.parse()? {
                // `(self.url)` or `{ self.url }`: rename inside
                TokenTree::Group(group) => {
                    let content = prefix_self_fields(group.stream(), fields, field_prefix)?;
                    Group::new(group.delimiter(), content).into()
                }
                // `self.url`
                TokenTree::Ident(receiver)
                    if receiver == "self" && is_field_access(&input.fork(), fields) =>
                {
                    input.parse::<Token![.]>()?;
                    let name: Ident = input.parse()?;

                    output.extend(quote!(self.));
                    format_ident!("{}", field_prefix.field_name(&name.to_string())).into()
                }
                // any other token: `let`, `+`, `"self.url"`
                token => token,
            };

            // no `dead_code` for a method that only one copy leaves unused
            token.set_span(Span::call_site());
            output.extend([token]);
        }

        Ok(output)
    };

    parser.parse2(tokens)
}

// true for `.url`, false for `.url()` and `..`
fn is_field_access(input: ParseStream, fields: &[Ident]) -> bool {
    input.parse::<Token![.]>().is_ok()
        && input
            .parse()
            .is_ok_and(|name: Ident| fields.contains(&name))
        && !input.peek(Paren)
}
