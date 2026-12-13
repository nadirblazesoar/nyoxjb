//! The trade site's session for a visitor who is not logged in.
//!
//! The site hands every visitor a session cookie (`POESESSID`, the name a login uses
//! too) and expects it back. A client that never returns one is blocked for ten minutes
//! after 30 requests, far below the announced limits (seen in December 2026: three times
//! out of three without the cookie, never with it). So the cookies the site sets are
//! sent back, as a browser does for a visitor without an account.
//!
//! They live in memory only, until the app closes. Nothing is written to disk, nothing
//! is taken from the user's browser, there is no login, and a value is never logged or
//! handed to any code but the request to the site that set it.

use std::sync::Mutex;

/// Cookies the site has set: name and value.
#[derive(Default)]
pub(crate) struct CookieJar(Mutex<Vec<(String, String)>>);

/// Names only: a value must not reach a log through a debug print either.
impl std::fmt::Debug for CookieJar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let jar = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_list().entries(jar.iter().map(|(name, _)| name)).finish()
    }
}

impl CookieJar {
    /// The `Cookie` header to send; `None` while the site has set nothing.
    pub(crate) fn header(&self) -> Option<String> {
        let jar = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let pairs: Vec<String> = jar.iter().map(|(n, v)| format!("{n}={v}")).collect();
        (!pairs.is_empty()).then(|| pairs.join("; "))
    }

    /// Takes one `Set-Cookie` header. Returns the cookie's name when it is a new one.
    /// Only the name and the value are kept: every request goes to the one site that set
    /// the cookie and nothing outlives the app, so the other attributes do not matter. A
    /// cookie the site takes back (no value, or a `Max-Age` of zero) is dropped.
    pub(crate) fn absorb(&self, set_cookie: &str) -> Option<String> {
        let mut parts = set_cookie.split(';');
        let (name, value) = parts.next()?.split_once('=')?;
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() {
            return None;
        }
        let expired = parts.any(|attr| {
            attr.split_once('=').is_some_and(|(k, v)| {
                k.trim().eq_ignore_ascii_case("max-age") && v.trim().parse::<i64>().is_ok_and(|n| n <= 0)
            })
        });
        let mut jar = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let known = jar.iter().position(|(n, _)| n == name);
        if value.is_empty() || expired {
            if let Some(i) = known {
                jar.remove(i);
            }
            return None;
        }
        match known {
            Some(i) => {
                jar[i].1 = value.to_owned();
                None
            }
            None => {
                jar.push((name.to_owned(), value.to_owned()));
                Some(name.to_owned())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_values_are_kept_and_sent_back() {
        let jar = CookieJar::default();
        assert_eq!(jar.header(), None);
        let new = jar.absorb("POESESSID=abc; path=/; domain=.example.com; secure; HttpOnly");
        assert_eq!(new.as_deref(), Some("POESESSID"));
        assert_eq!(jar.absorb("other = 1 ; Max-Age=3600"), Some("other".into()));
        assert_eq!(jar.header().as_deref(), Some("POESESSID=abc; other=1"));
        // A new value replaces the old one and is not a new cookie.
        assert_eq!(jar.absorb("POESESSID=def; path=/"), None);
        assert_eq!(jar.header().as_deref(), Some("POESESSID=def; other=1"));
        assert_eq!(
            format!("{jar:?}"),
            r#"["POESESSID", "other"]"#,
            "no values in a debug print"
        );
    }

    #[test]
    fn a_cookie_the_site_takes_back_is_dropped() {
        let jar = CookieJar::default();
        jar.absorb("a=1");
        jar.absorb("b=2");
        assert_eq!(jar.absorb("a=gone; Max-Age=0"), None);
        assert_eq!(jar.absorb("b=; Path=/"), None);
        assert_eq!(jar.header(), None);
        // Not cookies at all.
        assert_eq!(jar.absorb("novalue"), None);
        assert_eq!(jar.absorb("=x"), None);
        assert_eq!(jar.header(), None);
    }
}
