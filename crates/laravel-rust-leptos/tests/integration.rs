//! Integration tests for `laravel-rust-leptos`: view mode, islands, server functions, CSRF,
//! head metadata bridge, asset serving, and router mode.

#![cfg(feature = "ssr")]

use http::{HeaderName, HeaderValue};
use laravel::foundation::ApplicationBuilder;
use laravel::head::{self, Head};
use laravel::http::{IntoResponse, Next, Request, Response, StatusCode, middleware};
use laravel::testing::prelude::*;
use laravel_leptos::prelude::*;
use leptos::prelude::*;
use leptos::server_fn::ServerFn;
use leptos_meta::{Meta, Title};
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Tenant {
    locale: String,
    name: String,
}

#[middleware]
async fn attach_tenant(mut request: Request, next: Next) -> Response {
    let locale = request.header("x-tenant-locale").unwrap_or("en").to_owned();
    request.extensions_mut().insert(Tenant {
        locale,
        name: "Acme Studio".to_owned(),
    });
    next.run(request).await
}

#[middleware]
async fn tag_server_fn_response(request: Request, next: Next) -> Response {
    next.run(request).await.with_header("x-server-fn-mw", "applied")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RatingResult {
    score: u8,
    ip: String,
    tenant: String,
}

#[server(prefix = "/_leptos", client = laravel_leptos::client::CsrfClient)]
async fn submit_rating(item_id: i64, score: u8) -> Result<RatingResult, ServerFnError> {
    if !(1..=5).contains(&score) {
        let mut errors = ValidationErrors::new();
        errors.add("score", "The score must be between 1 and 5.");
        return Err(errors.to_server_fn_error());
    }

    let req = laravel_leptos::request().map_err(ServerFnError::new)?;
    let tenant = use_context::<Tenant>()
        .map(|tenant| tenant.name)
        .unwrap_or_default();
    if let Some(session) = req.session() {
        session.put("last_rated_item", item_id);
    }

    append_recipe_headers();
    Ok(RatingResult {
        score,
        ip: req.ip().to_string(),
        tenant,
    })
}

fn append_recipe_headers() {
    if let Some(options) = laravel_leptos::response_options() {
        let header = HeaderName::from_static("x-recipe");
        options.append_header(header.clone(), HeaderValue::from_static("one"));
        options.append_header(header, HeaderValue::from_static("two"));
    }
}

fn formatted_title() -> impl IntoView {
    let count = RwSignal::new(4);
    view! {
        <Title formatter=|title| format!("{title} & notes") text=move || format!("Scores < {}", count.get()) />
        <p>"Scores"</p>
    }
}

#[cfg(feature = "islands")]
#[island]
fn RatingWidget(item_id: i64, initial_score: u8) -> impl IntoView {
    view! {
        <div data-item=item_id>
            <span>{format!("Score: {initial_score}")}</span>
            <CsrfInput />
        </div>
    }
}

fn app_shell(content: AnyView) -> impl IntoView {
    let lang = use_context::<Tenant>()
        .map(|tenant| tenant.locale)
        .unwrap_or_else(|| "en".to_owned());

    view! {
        <!DOCTYPE html>
        <html lang=lang>
            <head>
                <meta charset="utf-8" />
                <CsrfMeta />
                <LaravelHead />
                <LeptosStylesheet />
                <LeptosScripts />
            </head>
            <body>
                <main>{content}</main>
            </body>
        </html>
    }
}

#[component]
fn RouterApp() -> impl IntoView {
    view! {
        <Router>
            <Routes fallback=|| "Not found">
                <Route path=path!("/") view=|| view! {
                    <Title text="Router Home" />
                    <h1>"Router Index"</h1>
                } />
                <Route path=path!("/items/:id") view=|| view! {
                    <Title text="Router Item" />
                    <Meta name="robots" content="noindex" />
                    <h1>"Router Item Detail"</h1>
                } />
            </Routes>
        </Router>
    }
}

fn configure_base(asset_dir: Option<String>, skip_without_islands: bool) -> ApplicationBuilder {
    let mut provider = LeptosServiceProvider::new()
        .shell(app_shell)
        .output_name("demo")
        .provide_extension::<Tenant>()
        .skip_wasm_without_islands(skip_without_islands)
        .server_fn_middleware::<SubmitRating, _>(tag_server_fn_response);

    if let Some(root) = asset_dir {
        provider = provider.assets_dir(root, "pkg");
    }

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(provider);
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["*"]);
            middleware.web(|web| {
                web.append(attach_tenant);
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/view", |request: Request| async move {
                    head::merge(
                        Head::new()
                            .exact_title("Picture Detail")
                            .description("Printable line art")
                            .canonical_url("https://example.test/view")
                            .alternate("nl", "https://example.nl/view"),
                    );

                    laravel_leptos::render(&request, || {
                        let tenant = use_context::<Tenant>().map(|t| t.name).unwrap_or_default();
                        view! {
                            <h1>"Unicorn Page"</h1>
                            <p>{format!("Publisher: {tenant}")}</p>
                        }
                    })
                    .with_header("x-custom-view", "yes")
                });

                route.get("/meta-override", |request: Request| async move {
                    head::merge(Head::new().exact_title("Fallback Title"));
                    laravel_leptos::render(&request, || {
                        view! {
                            <Title text="Component Title" />
                            <Meta name="robots" content="noindex, follow" />
                            <p>"Meta body"</p>
                        }
                    })
                });

                route.get("/titles/sync", |request: Request| async move {
                    laravel_leptos::render(&request, || {
                        append_recipe_headers();
                        formatted_title()
                    })
                });
                route.get("/titles/async", |request: Request| async move {
                    match laravel_leptos::render_async(&request, formatted_title).await {
                        Ok(response) => response.into_response(),
                        Err(error) => Response::new((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
                    }
                });
                route.get("/titles/fragment", |request: Request| async move {
                    match laravel_leptos::render_fragment_async(&request, || view! { <p>"Preview"</p> }).await
                    {
                        Ok(response) => response.into_response(),
                        Err(error) => Response::new((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
                    }
                });

                #[cfg(feature = "islands")]
                route.get("/island", |request: Request| async move {
                    head::merge(Head::new().exact_title("Interactive Page"));
                    laravel_leptos::render(&request, || {
                        view! {
                            <h1>"Rate This"</h1>
                            <RatingWidget item_id=42 initial_score=5 />
                        }
                    })
                });

                route.get("/session-check", |request: Request| async move {
                    let last = request
                        .extension::<laravel::session::Session>()
                        .and_then(|s| s.get::<i64>("last_rated_item"))
                        .unwrap_or(-1);
                    format!("last={last}")
                });

                let _ = route.leptos("/spa", RouterApp);
            });
        })
}

fn create_app() -> Application {
    configure_base(None, false).create()
}

#[laravel::test(app = create_app)]
async fn view_mode_renders_shell_head_context_and_csrf(app: Application) {
    let response = app.get("/view").header("x-tenant-locale", "nl").await;
    response.assert_ok().assert_header("x-custom-view", "yes");

    let page = response.assert_leptos();
    page.title("Picture Detail")
        .see_text("Unicorn Page")
        .see_text("Publisher: Acme Studio")
        .see_html(r#"<html lang="nl">"#)
        .has_csrf_meta()
        .has_canonical("https://example.test/view")
        .has_alternate("nl", "https://example.nl/view")
        .has_hydration_scripts();
}

#[laravel::test(app = create_app)]
async fn leptos_meta_overrides_title_without_duplicating_tag(app: Application) {
    let response = app.get("/meta-override").await;
    response.assert_ok();

    let page = response.assert_leptos();
    page.title("Component Title")
        .see_html(r#"<meta name="robots" content="noindex, follow""#)
        .see_text("Meta body");
    assert_eq!(page.html().matches("<title").count(), 1);
}

#[laravel::test(app = create_app)]
async fn rendered_titles_use_text_encoding_and_keep_repeated_headers(app: Application) {
    for uri in ["/titles/sync", "/titles/async"] {
        let response = app.get(uri).await;
        response
            .assert_ok()
            .assert_leptos()
            .see_html("<title>Scores &lt; 4 &amp; notes</title>")
            .title("Scores < 4 & notes");
        if uri.ends_with("/sync") {
            assert_eq!(
                response.headers().get_all("x-recipe").iter().collect::<Vec<_>>(),
                ["one", "two"]
            );
        }
    }

    app.get("/titles/fragment")
        .await
        .assert_ok()
        .assert_leptos()
        .see_text("Preview")
        .dont_see_html("<html");
}

#[cfg(feature = "islands")]
#[laravel::test]
async fn islands_render_and_skip_scripts_when_no_islands_present() {
    let app = configure_base(None, true).create();

    let static_page = app.get("/view").await;
    static_page
        .assert_ok()
        .assert_leptos()
        .island_count(0)
        .no_hydration_scripts();

    let island_page = app.get("/island").await;
    let leptos = island_page.assert_ok().assert_leptos();
    leptos
        .title("Interactive Page")
        .see_text("Rate This")
        .see_text("Score: 5")
        .has_island("RatingWidget")
        .island_count(1)
        .has_hydration_scripts()
        .see_html(r#"name="_token""#);

    #[derive(Deserialize)]
    struct WidgetProps {
        item_id: i64,
        initial_score: u8,
    }
    let props: WidgetProps = leptos.island_props("RatingWidget");
    assert_eq!(props.item_id, 42);
    assert_eq!(props.initial_score, 5);
}

#[laravel::test(app = create_app)]
async fn server_functions_run_inside_laravel_web_middleware_with_csrf_and_session(app: Application) {
    let initial = app.get("/view").await;
    initial.assert_ok();
    let csrf = initial.assert_leptos().csrf_token();

    // Missing CSRF token on cross-site request is rejected by Laravel's PreventRequestForgery.
    app.post(SubmitRating::PATH)
        .header("Sec-Fetch-Site", "cross-site")
        .with_cookies_from(&initial)
        .form([("item_id", "7"), ("score", "5")])
        .await
        .assert_status(StatusCode::FORBIDDEN)
        .assert_header("x-csrf-error", "token-mismatch");

    // Valid CSRF token passes middleware, sees trusted IP + tenant extension + persists session.
    let ok = app
        .post(SubmitRating::PATH)
        .header("Sec-Fetch-Site", "cross-site")
        .header("X-CSRF-TOKEN", &csrf)
        .header("X-Forwarded-For", "203.0.113.42")
        .with_cookies_from(&initial)
        .form([("item_id", "7"), ("score", "5")])
        .await;
    ok.assert_ok().assert_header("x-server-fn-mw", "applied");
    assert_eq!(
        ok.headers().get_all("x-recipe").iter().collect::<Vec<_>>(),
        ["one", "two"]
    );
    let body: RatingResult = serde_json::from_str(&ok.text()).expect("server fn JSON response");
    assert_eq!(
        body,
        RatingResult {
            score: 5,
            ip: "203.0.113.42".to_owned(),
            tenant: "Acme Studio".to_owned(),
        }
    );

    // Verify session write persisted across requests.
    app.get("/session-check")
        .with_cookies_from(&ok)
        .await
        .assert_ok()
        .assert_see("last=7");

    // Validation errors serialize cleanly in the server fn error envelope.
    let invalid = app
        .post(SubmitRating::PATH)
        .header("Sec-Fetch-Site", "cross-site")
        .header("X-CSRF-TOKEN", &csrf)
        .with_cookies_from(&initial)
        .form([("item_id", "7"), ("score", "9")])
        .await;
    invalid.assert_status(StatusCode::INTERNAL_SERVER_ERROR);
    assert!(invalid.text().contains("laravel_validation:"));
    assert!(invalid.text().contains("between 1 and 5"));
}

#[laravel::test(app = create_app)]
async fn html_forms_return_to_a_local_page_after_success(app: Application) {
    let initial = app.get("/view").await;
    let csrf = initial.assert_ok().assert_leptos().csrf_token();
    app.post(SubmitRating::PATH)
        .header("Accept", "text/html")
        .header("Referer", "/view?tab=ratings")
        .header("X-CSRF-TOKEN", &csrf)
        .with_cookies_from(&initial)
        .form([("item_id", "7"), ("score", "5")])
        .await
        .assert_status(StatusCode::SEE_OTHER)
        .assert_header("location", "/view?tab=ratings");
}

#[laravel::test]
async fn asset_serving_hashes_caches_etags_and_blocks_traversal() {
    let root = std::env::temp_dir().join(format!("laravel-leptos-it-{}", std::process::id()));
    let pkg = root.join("pkg");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("demo.js"), b"export function hydrate() {}").unwrap();
    std::fs::write(pkg.join("demo.wasm"), b"\0asm\x01\0\0\0").unwrap();
    std::fs::write(pkg.join("demo.css"), b"body{color:#111}").unwrap();

    let app = configure_base(Some(root.to_string_lossy().into_owned()), false).create();

    let page = app.get("/view").await;
    page.assert_ok();
    let html = page.text();
    assert!(html.contains("/pkg/demo.css?v="));
    assert!(html.contains("/pkg/demo.js?v="));
    assert!(html.contains("/pkg/demo.wasm?v="));

    let wasm_href = html
        .split(r#"href=""#)
        .find_map(|chunk| {
            chunk
                .starts_with("/pkg/demo.wasm?v=")
                .then(|| chunk.split('"').next())
                .flatten()
        })
        .expect("wasm preload href");

    let wasm = app.get(wasm_href).await;
    wasm.assert_ok()
        .assert_header("content-type", "application/wasm")
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    let etag = wasm.header("etag").expect("etag header").to_owned();

    app.get(wasm_href)
        .header("if-none-match", &etag)
        .await
        .assert_status(StatusCode::NOT_MODIFIED);

    app.get("/pkg/demo.js")
        .await
        .assert_ok()
        .assert_header("content-type", "text/javascript; charset=utf-8")
        .assert_header("cache-control", "no-cache");

    app.get("/pkg/../secret.txt").await.assert_not_found();

    let _ = std::fs::remove_dir_all(&root);
}

#[laravel::test(app = create_app)]
async fn router_mode_mounts_leptos_routes_on_laravel_router(app: Application) {
    app.get("/spa")
        .await
        .assert_ok()
        .assert_leptos()
        .title("Router Home")
        .see_text("Router Index");

    app.get("/spa/items/99")
        .await
        .assert_ok()
        .assert_leptos()
        .title("Router Item")
        .see_text("Router Item Detail")
        .see_html(r#"<meta name="robots" content="noindex""#);
}

#[laravel::test]
async fn empty_output_name_fails_at_boot() {
    let result = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LeptosServiceProvider::new().output_name(""));
        })
        .create()
        .boot()
        .await;

    assert!(result.is_err());
}
