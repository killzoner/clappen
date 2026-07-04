// local setup : rustup override set nightly
// undo : rustup override unset
// list overrides: rustup toolchain list
// #![feature(trace_macros)]
// trace_macros!(true);

#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::print_stderr)]
#![warn(clippy::print_stdout)]

mod clappen;
mod clappen_command;
mod clappen_impl;
mod clappen_struct;
mod clappen_template_impl;
mod helper;

use proc_macro::TokenStream;
use syn::{Item, ItemImpl, ItemMod, ItemStruct, parse_macro_input};

#[doc(hidden)]
#[proc_macro_attribute]
pub fn __clappen_struct(args: TokenStream, target: TokenStream) -> TokenStream {
    // handle attributes
    let attrs = parse_macro_input!(args as clappen_struct::attrs::Attributes);

    // handle fields
    let item = parse_macro_input!(target as ItemStruct);

    clappen_struct::item_struct::expand(item, attrs)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[doc(hidden)]
#[proc_macro_attribute]
pub fn __clappen_impl(args: TokenStream, target: TokenStream) -> TokenStream {
    // handle attributes
    let attrs = parse_macro_input!(args as clappen_impl::attrs::Attributes);

    // handle fields
    let item = parse_macro_input!(target as ItemImpl);

    clappen_impl::item_impl::expand(item, attrs)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[doc(hidden)]
#[proc_macro_attribute]
pub fn __clappen_template_impl(args: TokenStream, target: TokenStream) -> TokenStream {
    // handle attributes
    let attrs = parse_macro_input!(args as clappen_template_impl::attrs::Attributes);

    // handle fields
    let item = parse_macro_input!(target as ItemImpl);

    clappen_template_impl::template_impl::expand(item, attrs)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates the macro defining prefixed struct.
///
/// - content should start with a `mod` definition (which is not used in generated code, so put whatever you want)
///     - `export` argument is required and defines the name of the exported macro
///     - `default_prefix` argument is optional: adds prefix to all fields if specified
///
/// - invoke the generated macro: `NAME!()` for the base struct, `NAME!("prefix")` for the prefixed struct
///
/// - fields can use `#[clappen_command(apply = <my_exported_macro_name>)]` with `flatten` from `clap`
///   to reference already exported macros and generate a prefix
///     - `apply` is mandatory
///     - `prefix` is optional
///
/// - impl blocks tagged `#[clappen_template_impl]` are generated for prefixed instantiations,
///   so one trait impl (for example `From<Prefixed> for Base`) gives each prefixed struct its own impl
///     - `Prefixed` is the prefixed struct, `Base` is the struct that `NAME!()` generates
///     - `Base` must be in scope where the macro is invoked, also for a flattened struct
///     - `base_tag = <name>` and `prefixed_tag = <name>` are optional: use other names than `Base` and `Prefixed`
///     - limitations: see [LIMITATIONS.md](https://github.com/killzoner/clappen/blob/master/LIMITATIONS.md)
///
/// Prefixes are preserved across multiple levels of nested structs.
#[proc_macro_attribute]
pub fn clappen(args: TokenStream, target: TokenStream) -> TokenStream {
    // handle mod definition
    let item = parse_macro_input!(target as Item);
    let Item::Mod(ItemMod {
        content: Some((_, items)),
        ..
    }) = item
    else {
        return syn::Error::new_spanned(item, "clappen must be used on mod only")
            .into_compile_error()
            .into();
    };

    // handle attributes
    let cloned_args = args.clone();
    let attrs = parse_macro_input!(cloned_args as clappen::attrs::Attributes);

    clappen::expand(args.into(), attrs, items)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
