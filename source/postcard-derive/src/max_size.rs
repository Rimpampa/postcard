use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::{
    Data, DeriveInput, Fields, GenericParam, Generics, Path, WherePredicate, parse_quote,
    spanned::Spanned,
};

pub fn do_derive_max_size(input: DeriveInput) -> syn::Result<TokenStream> {
    let span = input.span();
    let name = &input.ident;
    let postcard = postcard_path(&input)?;

    let mut generator = Generator::new(postcard.clone());
    let max_size = match &input.data {
        Data::Struct(data) => generator.sum_fields(&data.fields),
        Data::Enum(data) => {
            let variant_sizes = data
                .variants
                .iter()
                .map(|variant| generator.sum_fields(&variant.fields))
                .collect::<Vec<_>>();
            let variants_max = generator.max_of(variant_sizes);

            // Enums are serialized as a `varint(u32)` discriminant followed by the
            // variant's fields.
            let discriminant = discriminant_size(data.variants.len());
            let discriminant = format_ident!("U{}", discriminant, span = span);
            let discriminant = quote!(#postcard::max_size::typenum::#discriminant);
            generator.sum_of([discriminant, variants_max])
        }
        Data::Union(_) => {
            return Err(syn::Error::new(
                span,
                "#[derive(MaxSize)] does not support unions",
            ));
        }
    };

    let mut generics = add_trait_bounds(input.generics, &postcard);
    generics
        .make_where_clause()
        .predicates
        .extend(generator.bounds);

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    Ok(quote! {
        impl #impl_generics #postcard::max_size::MaxSize for #name #ty_generics #where_clause {
            type MaxSize = #max_size;
        }
    })
}

struct Generator {
    postcard: Path,
    bounds: Vec<WherePredicate>,
}

impl Generator {
    fn new(postcard: Path) -> Self {
        Self {
            postcard,
            bounds: Vec::new(),
        }
    }

    /// The sum of all the fields' maximum sizes.
    fn sum_fields(&mut self, fields: &Fields) -> TokenStream {
        let field_sizes = fields
            .iter()
            .map(|field| {
                let ty = &field.ty;
                let postcard = &self.postcard;
                quote_spanned! {field.span()=> <#ty as #postcard::max_size::MaxSize>::MaxSize}
            })
            .collect::<Vec<_>>();

        self.sum_of(field_sizes)
    }

    /// The sum of a list of type-level sizes.
    fn sum_of<I>(&mut self, sizes: I) -> TokenStream
    where
        I: IntoIterator<Item = TokenStream>,
    {
        let tarr = self.tarr(sizes);
        let postcard = &self.postcard;
        self.bounds
            .push(parse_quote!(#tarr: #postcard::max_size::MaxSizeFoldAdd));
        quote!(<#tarr as #postcard::max_size::MaxSizeFoldAdd>::Output)
    }

    /// The maximum of a list of type-level sizes.
    fn max_of<I>(&mut self, sizes: I) -> TokenStream
    where
        I: IntoIterator<Item = TokenStream>,
    {
        let tarr = self.tarr(sizes);
        let postcard = &self.postcard;
        self.bounds
            .push(parse_quote!(#tarr: #postcard::max_size::MaxSizeFoldMax));
        quote!(<#tarr as #postcard::max_size::MaxSizeFoldMax>::Output)
    }

    /// Build a `typenum::TArr` type from a list of type-level sizes.
    fn tarr<I>(&self, sizes: I) -> TokenStream
    where
        I: IntoIterator<Item = TokenStream>,
    {
        let postcard = &self.postcard;
        let mut tarr = quote!(#postcard::max_size::typenum::ATerm);

        for size in sizes.into_iter().collect::<Vec<_>>().into_iter().rev() {
            tarr = quote!(#postcard::max_size::typenum::TArr<#size, #tarr>);
        }

        tarr
    }
}

/// Add a `T: MaxSize` bound to every type parameter `T`.
fn add_trait_bounds(mut generics: Generics, postcard: &Path) -> Generics {
    for param in &mut generics.params {
        if let GenericParam::Type(type_param) = param {
            type_param
                .bounds
                .push(parse_quote!(#postcard::max_size::MaxSize));
        }
    }

    generics
}

/// Get the `#[postcard(crate = ...)]` path, defaulting to `::postcard`.
fn postcard_path(input: &DeriveInput) -> syn::Result<Path> {
    let mut postcard = parse_quote!(::postcard);

    for attr in &input.attrs {
        if attr.path().is_ident("postcard") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("crate") {
                    postcard = meta.value()?.parse()?;
                }
                Ok(())
            })?;
        }
    }

    Ok(postcard)
}

/// The maximum number of bytes needed to encode a `varint(u32)` discriminant for an
/// enum with `variant_count` variants.
fn discriminant_size(variant_count: usize) -> u32 {
    const BITS_PER_VARINT_BYTE: u32 = 7;

    // An empty enum can never be serialized, so it needs no space.
    let max_n = match variant_count {
        0 => return 0,
        // The largest discriminant is `variant_count - 1`. Zero still needs one
        // byte on the wire.
        1 => return 1,
        n => u32::try_from(n - 1).unwrap_or(u32::MAX),
    };

    let bits = u32::BITS - max_n.leading_zeros();
    let roundup_bits = bits + (BITS_PER_VARINT_BYTE - 1);
    roundup_bits / BITS_PER_VARINT_BYTE
}
