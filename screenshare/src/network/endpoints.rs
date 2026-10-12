use url::Url;

#[derive(Clone)]
pub struct Endpoints {
    pub api: Url,
    pub realtime: Url,
    pub media_origin: Url,
    pub storage_origin: Url,
}

impl Endpoints {
    pub fn new(api: &str, development: bool) -> Result<Self, String> {
        let api = Url::parse(api).map_err(|_| "Invalid API URL")?;
        let loopback = matches!(api.host(), Some(url::Host::Domain("localhost")))
            || matches!(api.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback())
            || matches!(api.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback());
        if !api.username().is_empty()
            || api.password().is_some()
            || api.query().is_some()
            || api.fragment().is_some()
            || api.path() != "/api/v1/"
            || !(api.scheme() == "https" || (development && loopback && api.scheme() == "http"))
        {
            return Err(
                "API requires HTTPS, exact /api/v1/ path and no credentials/query/fragment".into(),
            );
        }
        let mut realtime = api.join("realtime").map_err(|_| "Invalid realtime URL")?;
        realtime
            .set_scheme(if api.scheme() == "https" { "wss" } else { "ws" })
            .map_err(|_| "Invalid WebSocket scheme")?;
        let production = api.as_str() == "https://ghostdrive.zapto.org/api/v1/";
        let mut media_origin = api.join("/").map_err(|_| "Invalid media origin")?;
        media_origin
            .set_scheme(if api.scheme() == "https" { "wss" } else { "ws" })
            .map_err(|_| "Invalid media scheme")?;
        // Standard Compose exposes the API on 8000 and LiveKit on 7880.
        // Remote deployments continue to require an explicit trusted origin.
        if development && loopback && api.scheme() == "http" && api.port() == Some(8000) {
            media_origin
                .set_port(Some(7880))
                .map_err(|_| "Invalid media port")?;
        }
        let storage_origin = api.join("/").map_err(|_| "Invalid storage origin")?;
        Ok(Self {
            api,
            realtime,
            media_origin: if production {
                Url::parse("wss://ghostdrive.zapto.org:9447").unwrap()
            } else {
                media_origin
            },
            storage_origin: if production {
                Url::parse("https://ghostdrive.zapto.org:9443").unwrap()
            } else {
                storage_origin
            },
        })
    }
    pub fn from_environment() -> Result<Self, String> {
        let development = std::env::var("ORBITCHAT_DEVELOPMENT").as_deref() == Ok("1");
        let api = std::env::var("ORBITCHAT_API_BASE_URL").unwrap_or_else(|_| {
            if development {
                "http://127.0.0.1:8000/api/v1/"
            } else {
                "https://ghostdrive.zapto.org/api/v1/"
            }
            .into()
        });
        let mut endpoints = Self::new(&api, development)?;
        if let Ok(media) = std::env::var("ORBITCHAT_MEDIA_URL") {
            endpoints.media_origin = Self::validate_origin(&media, development, true)?;
        }
        if let Ok(storage) = std::env::var("ORBITCHAT_STORAGE_URL") {
            endpoints.storage_origin = Self::validate_origin(&storage, development, false)?;
        }
        Ok(endpoints)
    }
    fn validate_origin(value: &str, development: bool, websocket: bool) -> Result<Url, String> {
        let url = Url::parse(value).map_err(|_| "Invalid service origin")?;
        let secure = if websocket { "wss" } else { "https" };
        let insecure = if websocket { "ws" } else { "http" };
        let loopback = matches!(url.host(), Some(url::Host::Domain("localhost")))
            || matches!(url.host(),Some(url::Host::Ipv4(ip))if ip.is_loopback())
            || matches!(url.host(),Some(url::Host::Ipv6(ip))if ip.is_loopback());
        if !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.path() != "/"
            || !(url.scheme() == secure || (development && loopback && url.scheme() == insecure))
        {
            return Err("Invalid service origin security policy".into());
        }
        Ok(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn issue167_compose_media_origin_and_explicit_tls_origins_remain_scoped() {
        let e = Endpoints::new("http://127.0.0.1:8000/api/v1/", true).unwrap();
        assert_eq!(e.media_origin.as_str(), "ws://127.0.0.1:7880/");
        assert_eq!(
            Endpoints::validate_origin("wss://media.private.example:9447", false, true)
                .unwrap()
                .port(),
            Some(9447)
        );
        for bad in [
            "ws://remote.example",
            "wss://user:pass@example.org",
            "wss://example.org/?token=x",
            "wss://example.org/#x",
        ] {
            assert!(Endpoints::validate_origin(bad, true, true).is_err());
        }
    }
    #[test]
    fn production_preserves_exact_api_realtime_and_media_origins() {
        let endpoints = Endpoints::new("https://ghostdrive.zapto.org/api/v1/", false).unwrap();
        assert_eq!(
            endpoints.realtime.as_str(),
            "wss://ghostdrive.zapto.org/api/v1/realtime"
        );
        assert_eq!(
            endpoints.media_origin.as_str(),
            "wss://ghostdrive.zapto.org:9447/"
        );
    }
    #[test]
    fn rejects_credentials_query_fragments_wrong_path_and_non_tls_remote_hosts() {
        for value in [
            "https://user:password@example.org/api/v1/",
            "https://example.org/api/v1/?token=x",
            "https://example.org/api/v1/#x",
            "https://example.org/",
            "http://example.org/api/v1/",
        ] {
            assert!(
                Endpoints::new(value, false).is_err(),
                "Unsafe endpoint must be rejected"
            );
        }
    }
    #[test]
    fn http_loopback_is_only_allowed_for_explicit_development() {
        assert!(Endpoints::new("http://127.0.0.1:8000/api/v1/", false).is_err());
        assert!(Endpoints::new("http://127.0.0.1:8000/api/v1/", true).is_ok());
        assert!(Endpoints::new("http://[::1]:8000/api/v1/", true).is_ok());
        assert!(Endpoints::new("http://192.168.1.1/api/v1/", true).is_err());
    }
}
