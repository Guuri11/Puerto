//! The attribute macros of Puerto projects (ADR-0021 § 4). A project reaches them through
//! `puerto-web` — `puerto_web::requiere_rol` — never by depending on this crate.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{FnArg, ImplItemFn, LitStr, Pat, ReturnType, Type, parse_quote};

/// `#[requiere_rol("admin")]` on a handler that takes `auth: BearerAuth`: a caller without the role
/// is answered `403 auth.prohibido` before the body runs.
///
/// ```ignore
/// #[oai(path = "/productos/:id", method = "delete")]
/// #[requiere_rol("admin")]
/// async fn borrar(&self, auth: BearerAuth, id: Path<Uuid>) -> Result<SinContenido, ErrorBorrar> {
///     // …
/// }
/// ```
///
/// The handler returns a `Result` whose error is made from `(StatusCode, Json<RespuestaError>)`, as
/// those of `puerto_web::respuestas` are, or a response enum of its own with
/// `from_status(StatusCode, Json<RespuestaError>)`. The 403 is not documented by the macro: the
/// `Prohibido` variant is.
#[proc_macro_attribute]
pub fn requiere_rol(
    attr: proc_macro::TokenStream,
    item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    expand(attr.into(), item.into()).into()
}

fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut handler: ImplItemFn = match syn::parse2(item.clone()) {
        Ok(handler) => handler,
        Err(err) => return err.to_compile_error(),
    };
    match role_check(attr, &handler) {
        Ok(check) => {
            let body = &handler.block;
            handler.block = parse_quote!({ #check #body });
            handler.into_token_stream()
        }
        // The method is emitted unchanged next to the error: without it, rustc also reports every
        // call to it as "no method named …", which hides the one error that matters.
        Err(err) => {
            let err = err.to_compile_error();
            quote!(#err #handler)
        }
    }
}

/// The `if` that answers 403, or why it cannot be written for this handler.
fn role_check(attr: TokenStream, handler: &ImplItemFn) -> syn::Result<TokenStream> {
    let role: LitStr = syn::parse2(attr).map_err(|err| {
        syn::Error::new(
            err.span(),
            "#[requiere_rol] takes one role name: #[requiere_rol(\"admin\")]",
        )
    })?;
    if !is_role_name(&role.value()) {
        return Err(syn::Error::new_spanned(
            &role,
            "#[requiere_rol]: a role name is lowercase letters, digits, `_`, `:` or `-`, starting with a letter",
        ));
    }
    let auth = bearer_auth_param(handler)?;
    let ret = match &handler.sig.output {
        ReturnType::Type(_, ty) => ty,
        ReturnType::Default => {
            return Err(syn::Error::new_spanned(
                &handler.sig,
                "#[requiere_rol] needs a handler returning a `Result` or a response enum with `from_status`",
            ));
        }
    };
    let forbidden = if is_named(ret, "Result") {
        quote!(return ::core::result::Result::Err(::puerto_web::auth::prohibido().into());)
    } else {
        quote! {
            let (status, error) = ::puerto_web::auth::prohibido();
            return <#ret>::from_status(status, error);
        }
    };
    Ok(quote! {
        if !#auth.0.tiene_rol(#role) {
            #forbidden
        }
    })
}

/// The name the handler binds its `BearerAuth` parameter to.
fn bearer_auth_param(handler: &ImplItemFn) -> syn::Result<&syn::Ident> {
    for input in &handler.sig.inputs {
        let FnArg::Typed(param) = input else {
            continue;
        };
        if !is_named(&param.ty, "BearerAuth") {
            continue;
        }
        return match &*param.pat {
            Pat::Ident(binding) => Ok(&binding.ident),
            other => Err(syn::Error::new_spanned(
                other,
                "#[requiere_rol]: bind the `BearerAuth` parameter to a name: `auth: BearerAuth`",
            )),
        };
    }
    Err(syn::Error::new_spanned(
        &handler.sig,
        "#[requiere_rol] needs the handler to take `auth: BearerAuth`: a role is checked on an authenticated caller",
    ))
}

/// Whether the last segment of the type's path is `name`: `BearerAuth`, `puerto_web::auth::BearerAuth`.
fn is_named(ty: &Type, name: &str) -> bool {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == name),
        _ => false,
    }
}

/// `[a-z][a-z0-9_:-]*` — what `puerto validate` accepts in `roles`.
fn is_role_name(role: &str) -> bool {
    let mut chars = role.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | ':' | '-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(attr: TokenStream, item: TokenStream) -> String {
        expand(attr, item).to_string()
    }

    #[test]
    fn should_check_the_role_before_the_body_when_the_handler_takes_bearer_auth() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! {
                async fn delete(&self, auth: BearerAuth) -> DeleteResponse {
                    DeleteResponse::NoContent
                }
            },
        );

        // Assert
        let expected = quote! {
            async fn delete(&self, auth: BearerAuth) -> DeleteResponse {
                if !auth.0.tiene_rol("admin") {
                    let (status, error) = ::puerto_web::auth::prohibido();
                    return <DeleteResponse>::from_status(status, error);
                }
                {
                    DeleteResponse::NoContent
                }
            }
        };
        assert_eq!(output, expected.to_string());
    }

    #[test]
    fn should_answer_the_403_as_an_err_when_the_handler_returns_a_result() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! {
                async fn borrar(&self, auth: BearerAuth) -> Result<SinContenido, ErrorBorrar> {
                    Ok(SinContenido::SinContenido)
                }
            },
        );

        // Assert
        let check = quote! {
            if !auth.0.tiene_rol("admin") {
                return ::core::result::Result::Err(::puerto_web::auth::prohibido().into());
            }
        };
        assert!(output.contains(&check.to_string()), "{output}");
    }

    #[test]
    fn should_find_bearer_auth_by_its_last_segment_when_the_path_is_qualified() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! {
                async fn delete(&self, id: Path<Uuid>, caller: puerto_web::auth::BearerAuth) -> R { R::Ok }
            },
        );

        // Assert
        assert!(output.contains("caller . 0 . tiene_rol"), "{output}");
        assert!(!output.contains("compile_error"), "{output}");
    }

    #[test]
    fn should_fail_naming_the_attribute_when_the_handler_takes_no_bearer_auth() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! { async fn delete(&self, id: Path<Uuid>) -> R { R::Ok } },
        );

        // Assert
        assert!(output.contains("compile_error"), "{output}");
        assert!(
            output.contains("needs the handler to take `auth: BearerAuth`"),
            "{output}"
        );
    }

    #[test]
    fn should_still_emit_the_method_when_the_attribute_is_wrong() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! { async fn delete(&self) -> R { R::Ok } },
        );

        // Assert
        assert!(output.contains("async fn delete"), "{output}");
        assert!(!output.contains("tiene_rol"), "{output}");
    }

    #[test]
    fn should_fail_when_the_role_is_not_a_role_name() {
        for attr in [
            quote!("Admin"),
            quote!(""),
            quote!("1admin"),
            quote!("ad min"),
        ] {
            // Act
            let output = expanded(
                attr.clone(),
                quote! { async fn delete(&self, auth: BearerAuth) -> R { R::Ok } },
            );

            // Assert
            assert!(
                output.contains("a role name is lowercase"),
                "{attr}: {output}"
            );
        }
    }

    #[test]
    fn should_fail_when_the_attribute_is_not_one_string() {
        for attr in [quote!(), quote!(admin), quote!("admin", "editor")] {
            // Act
            let output = expanded(
                attr.clone(),
                quote! { async fn delete(&self, auth: BearerAuth) -> R { R::Ok } },
            );

            // Assert
            assert!(output.contains("takes one role name"), "{attr}: {output}");
        }
    }

    #[test]
    fn should_fail_when_bearer_auth_is_destructured() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! { async fn delete(&self, BearerAuth(p): BearerAuth) -> R { R::Ok } },
        );

        // Assert
        assert!(
            output.contains("bind the `BearerAuth` parameter to a name"),
            "{output}"
        );
    }

    #[test]
    fn should_fail_when_the_handler_returns_nothing() {
        // Act
        let output = expanded(
            quote!("admin"),
            quote! { async fn delete(&self, auth: BearerAuth) {} },
        );

        // Assert
        assert!(output.contains("needs a handler returning"), "{output}");
    }

    #[test]
    fn should_accept_role_names_with_digits_and_separators() {
        for role in ["admin", "a", "billing:read", "team-lead", "level_2"] {
            assert!(is_role_name(role), "{role}");
        }
    }
}
