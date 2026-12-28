use crate::http::Response;

const INDEX_HTML: &str = include_str!("../static/index.html");
const STYLES_CSS: &str = include_str!("../static/styles.css");
const CHARTS_JS: &str = include_str!("../static/charts.js");
const APP_JS: &str = include_str!("../static/app.js");

pub fn serve_static(path: &str) -> Response {
    match path {
        "/" | "/index.html" => Response::text(200, "text/html; charset=utf-8", INDEX_HTML),
        "/styles.css" => Response::text(200, "text/css; charset=utf-8", STYLES_CSS),
        "/charts.js" => Response::text(200, "application/javascript; charset=utf-8", CHARTS_JS),
        "/app.js" => Response::text(200, "application/javascript; charset=utf-8", APP_JS),
        "/favicon.ico" => Response::text(
            200,
            "image/svg+xml",
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none'><rect width='24' height='24' rx='6' fill='#0f766e'/><ellipse cx='12' cy='12' rx='8' ry='3.5' transform='rotate(-28 12 12)' stroke='white' stroke-width='2'/><circle cx='17' cy='7.5' r='2' fill='white'/></svg>",
        ),
        _ => {
            // SPA fallback for client routes
            if !path.contains('.') {
                Response::text(200, "text/html; charset=utf-8", INDEX_HTML)
            } else {
                Response::not_found("Asset not found")
            }
        }
    }
}
