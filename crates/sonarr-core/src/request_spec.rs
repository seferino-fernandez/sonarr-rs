//! One request described as plain data.
//!
//! Every client method builds a [`RequestSpec`] and hands it to the
//! transport, which is the only place that does I/O. Keeping the description
//! separate lets an in-memory transport record exactly what would be sent.

use std::pin::Pin;

use reqwest::Method;
use serde::Serialize;
use tokio::io::AsyncRead;

use crate::transport::ApiBase;
use crate::{Error, Result};

/// A [`RequestSpec`] for `METHOD BASE segment...`, whose route label is
/// spelled from the same tokens, so the label cannot disagree with what is
/// sent.
///
/// `BASE` is `Root`, `V3` or `V5`. A string literal segment is sent as is.
/// `{name}` sends the `Display` value of the variable `name`, and
/// `{name = expr}` that of `expr`; both appear as `{name}` in the label.
///
/// `spec!(POST V3 "history" "failed" {id})` sends `POST /api/v3/history/failed/7`
/// labelled `POST /api/v3/history/failed/{id}`.
macro_rules! spec {
    ($method:ident $base:ident $($segment:tt)*) => {
        $crate::request_spec::RequestSpec::new(
            $crate::request_spec::route!($method $base $($segment)*),
            ::reqwest::Method::$method,
            $crate::transport::ApiBase::$base,
            vec![$($crate::request_spec::spec!(@value $segment)),*],
        )
    };
    (@value $literal:literal) => {
        ::std::string::String::from($literal)
    };
    (@value {$name:ident}) => {
        $name.to_string()
    };
    (@value {$name:ident = $value:expr}) => {
        $value.to_string()
    };
}

/// The route label [`spec!`] gives the same tokens, for a handle that
/// labels requests built from a per-type path.
macro_rules! route {
    ($method:ident $base:ident $($segment:tt)*) => {
        concat!(
            stringify!($method),
            " ",
            $crate::request_spec::route!(@base $base)
            $(, "/", $crate::request_spec::route!(@label $segment))*
        )
    };
    (@base Root) => { "/api" };
    (@base V3) => { "/api/v3" };
    (@base V5) => { "/api/v5" };
    (@label $literal:literal) => { $literal };
    (@label {$name:ident $(= $value:expr)?}) => { concat!("{", stringify!($name), "}") };
}

pub(crate) use {route, spec};

/// Everything one request sends, apart from the client's authentication.
pub(crate) struct RequestSpec {
    pub(crate) method: Method,
    /// The method and route template, such as `GET /api/v3/series/{id}`,
    /// that tracing and decode failures name.
    pub(crate) route: &'static str,
    pub(crate) base: ApiBase,
    /// Unencoded path segments under `base`.
    pub(crate) segments: Vec<String>,
    /// Query pairs, in the order they are sent; a name may repeat.
    pub(crate) query: Vec<(String, String)>,
    pub(crate) body: Body,
}

/// What a request carries after its headers.
pub(crate) enum Body {
    None,
    /// A serialized JSON document.
    Json(Vec<u8>),
    /// One multipart file part.
    Upload(Upload),
}

/// A multipart file part streamed from `reader`.
pub(crate) struct Upload {
    pub(crate) field: &'static str,
    pub(crate) file_name: String,
    pub(crate) reader: Pin<Box<dyn AsyncRead + Send>>,
}

impl RequestSpec {
    /// A `method` request to `segments` under `base`, labelled `route`, with
    /// no query or body. [`spec!`] builds one with a label that matches.
    pub(crate) fn new(
        route: &'static str,
        method: Method,
        base: ApiBase,
        segments: Vec<String>,
    ) -> Self {
        Self {
            method,
            route,
            base,
            segments,
            query: Vec::new(),
            body: Body::None,
        }
    }

    /// Appends `pairs` to the query, in order.
    pub(crate) fn query<K: AsRef<str>, V: AsRef<str>>(mut self, pairs: &[(K, V)]) -> Self {
        self.query.extend(
            pairs
                .iter()
                .map(|(name, value)| (name.as_ref().to_owned(), value.as_ref().to_owned())),
        );
        self
    }

    /// Sends `body` as JSON.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for the field `body` when it cannot be
    /// serialized as JSON.
    pub(crate) fn json<B: Serialize + ?Sized>(mut self, body: &B) -> Result<Self> {
        let bytes = serde_json::to_vec(body).map_err(|_unserializable| {
            Error::invalid_input("body", "the request body cannot be serialized as JSON")
        })?;
        self.body = Body::Json(bytes);
        Ok(self)
    }

    /// Sends `reader` as the multipart file `field` named `file_name`.
    pub(crate) fn upload<R>(mut self, field: &'static str, file_name: String, reader: R) -> Self
    where
        R: AsyncRead + Send + 'static,
    {
        self.body = Body::Upload(Upload {
            field,
            file_name,
            reader: Box::pin(reader),
        });
        self
    }

    /// The route template without its method, such as
    /// `/api/v3/series/{id}`.
    #[cfg(feature = "test-util")]
    pub(crate) fn template(&self) -> &'static str {
        self.route
            .split_once(' ')
            .map_or(self.route, |(_method, template)| template)
    }
}

#[cfg(test)]
mod tests {
    use reqwest::Method;

    use super::{Body, RequestSpec};
    use crate::Error;
    use crate::transport::ApiBase;

    fn spec() -> RequestSpec {
        let id = 7;
        spec!(PUT V3 "series" {id})
    }

    #[test]
    fn query_pairs_keep_their_order_and_repeats() {
        let spec = spec().query(&[("b", "1"), ("a", "2")]).query(&[("b", "3")]);
        assert_eq!(
            spec.query,
            [("b", "1"), ("a", "2"), ("b", "3")].map(|(k, v)| (k.to_owned(), v.to_owned()))
        );
        assert_eq!(spec.segments, ["series", "7"]);
    }

    #[test]
    fn the_label_spells_the_method_base_and_placeholders_of_what_is_sent() {
        let put = spec();
        assert_eq!(put.route, "PUT /api/v3/series/{id}");
        assert_eq!(put.method, Method::PUT);
        assert!(matches!(put.base, ApiBase::V3));

        let file = "sonarr.txt";
        let named = spec!(GET Root "log" {filename = file});
        assert_eq!(named.route, "GET /api/log/{filename}");
        assert_eq!(named.method, Method::GET);
        assert!(matches!(named.base, ApiBase::Root));
        assert_eq!(named.segments, ["log", "sonarr.txt"]);

        let bare = spec!(DELETE Root);
        assert_eq!(bare.route, "DELETE /api");
        assert_eq!(bare.segments, Vec::<String>::new());
        assert!(matches!(bare.body, Body::None));
        assert_eq!(bare.query, Vec::new());
    }

    #[test]
    fn a_json_body_is_serialized() {
        let with_body = spec()
            .json(&serde_json::json!({"b": 1, "a": [true]}))
            .unwrap();
        let Body::Json(bytes) = with_body.body else {
            panic!("expected a JSON body");
        };
        assert_eq!(bytes, br#"{"a":[true],"b":1}"#);
    }

    #[test]
    fn an_unserializable_body_is_invalid_input() {
        let mut map = std::collections::HashMap::new();
        map.insert((1, 2), 3);
        let Err(error) = spec().json(&map) else {
            panic!("an unserializable body is refused");
        };
        assert!(
            matches!(&error, Error::InvalidInput { field, .. } if field == "body"),
            "{error:?}"
        );
    }

    #[cfg(feature = "test-util")]
    #[test]
    fn the_template_drops_the_method() {
        assert_eq!(spec().template(), "/api/v3/series/{id}");
        let mut bare = spec();
        bare.route = "/{path}";
        assert_eq!(bare.template(), "/{path}");
    }
}
