use crate::http::Asked;

const COOKIE: &str = "openworks";

const KEPT: &str = "Path=/; Max-Age=2592000; HttpOnly; Secure; SameSite=Strict";

const ENDED: &str = "Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict";

pub(crate) fn keep(token: &str) -> (&'static str, String) {
    ("Set-Cookie", format!("{COOKIE}={token}; {KEPT}"))
}

pub(crate) fn end() -> (&'static str, String) {
    ("Set-Cookie", format!("{COOKIE}=; {ENDED}"))
}

pub(crate) fn credential(asked: &Asked) -> &str {
    let bearer = asked.bearer();
    if !bearer.is_empty() || !same_origin(asked) {
        return bearer;
    }
    asked
        .header("cookie")
        .into_iter()
        .flat_map(|cookies| cookies.split(';'))
        .find_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            (name.trim() == COOKIE).then(|| value.trim())
        })
        .unwrap_or_default()
}

fn same_origin(asked: &Asked) -> bool {
    match asked.header("origin") {
        None => true,
        Some(origin) => {
            let host = origin.split_once("://").map_or("", |(_, host)| host);
            asked.header("host").is_some_and(|own| own.eq_ignore_ascii_case(host))
        }
    }
}
