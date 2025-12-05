use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemFn, parse_macro_input};

/// A procedural macro that transforms async test functions to use TestServer::run
///
/// # Usage
///
/// ```ignore
/// #[server_test]
/// async fn my_test(server: &TestServer) -> TestResult {
///     // test body
/// }
/// ```
///
/// This expands to:
///
/// ```ignore
/// #[tokio::test]
/// async fn my_test() -> TestResult {
///     TestServer::run(|server| {
///         Box::pin(async move {
///             // test body
///         })
///     }).await
/// }
/// ```
#[proc_macro_attribute]
pub fn server_test(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as ItemFn);

    let vis = &input.vis;
    let sig = &input.sig;
    let body = &input.block;

    // Extract the function body without the first parameter
    // The original function signature is: async fn name(server: &TestServer) -> TestResult
    // We need to transform it to: async fn name() -> TestResult

    // Create new signature without the server parameter
    let mut new_sig = sig.clone();
    new_sig.inputs.clear();

    let expanded = quote! {
        #[tokio::test]
        #vis #new_sig {
            TestServer::run(|server| {
                Box::pin(async move #body)
            }).await
        }
    };

    TokenStream::from(expanded)
}
