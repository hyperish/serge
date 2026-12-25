//! `web_asset!("img/hero.png")`: a file of the crate's `web/` folder by the
//! address the web build gives it, with an image's size
//! (`docs/01-dx-and-dsl.md` §1 "콘텐츠 위젯과 head").

use std::path::Path;

use proc_macro2::TokenStream;
use quote::quote;
use serge_asset::Asset;
use syn::{Error, LitStr, Result};

pub(crate) fn expand(input: TokenStream) -> Result<TokenStream> {
    let path: LitStr = syn::parse2(input).map_err(|e| {
        Error::new(
            e.span(),
            "`web_asset!` takes one string: the file's path in the `web/` folder of this crate (`web_asset!(\"img/hero.png\")`)",
        )
    })?;
    let package = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| Error::new(path.span(), "`web_asset!` needs Cargo's CARGO_MANIFEST_DIR"))?;
    let asset = Asset::read(Path::new(&package), &path.value())
        .map_err(|message| Error::new(path.span(), message))?;
    let file = Path::new(&package).join("web").join(path.value());
    let file = file
        .to_str()
        .ok_or_else(|| Error::new(path.span(), "the crate's folder has a non-UTF-8 name"))?;
    let url = asset.url;
    let size = match asset.size {
        Some((w, h)) => quote!(::core::option::Option::Some((#w, #h))),
        None => quote!(::core::option::Option::None),
    };
    Ok(quote! {{
        // Not in the program: it makes Cargo build again when the file
        // changes.
        const _: &[u8] = ::core::include_bytes!(#file);
        ::serge::WebAsset::__file(#url, #size)
    }})
}
